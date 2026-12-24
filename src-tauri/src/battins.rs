//! Battery insights pack (F15-F19), module `battins` (the `insights` module is the system pack): charger wattage, charge-rate graph, sleep/wake diagnostics,
//! overnight drain and the aging forecast.
//!
//! Everything here is read-only and degrades honestly: a datum that is not available is `null`
//! with a plain `reason`, never a guess. The expensive probe (`pmset -g log`, about 13 s) is
//! opt-in through `settings.battery.power_log` and cached for five minutes; the resting features
//! only read files the app already recorded.

use crate::{dvr, history, iokit, tools};
use chrono::TimeZone;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

/// `pmset -g log` takes about 13 s and prints ~39 000 lines, so its parsed events are reused.
const POWER_CACHE_TTL: Duration = Duration::from_secs(300);
/// Bound on the cached event list: two days at a few events an hour fits with room to spare.
const POWER_EVENTS_MAX: usize = 400;
/// Hard timeout for the power probe. The command itself is faster, but a loaded Mac can drag.
const PMS_TIMEOUT_S: u64 = 40;
/// Half a day is the widest window worth a look for the charge graph and the overnight drain.
const MAX_WINDOW_MIN: u64 = 1440;
/// Before 07:00 the last completed night began up to 32 hours ago.
const NIGHT_WINDOW_MIN: u64 = 33 * 60;

// ------------------------------------------------------------------ F15 charger wattage

/// The charger as the pack sees it. `pack_watts` is the absolute flow in or out of the pack
/// (its direction follows `state`), `system_in_watts` the instantaneous system draw while on AC.
#[derive(Serialize, Debug, PartialEq)]
pub struct Charger {
    /// One of `charging`, `full`, `on-adapter`, `on-battery`, `unknown`.
    pub state: &'static str,
    /// The adapter's rated wattage (`AdapterDetails.Watts`).
    pub rated_watts: Option<u32>,
    pub pack_watts: Option<f32>,
    pub system_in_watts: Option<f32>,
    pub percent: Option<f32>,
    /// Why a value is missing, or a caveat about the state; `null` when everything is clear.
    pub note: Option<String>,
}

pub fn charger(b: Option<&iokit::Battery>) -> Charger {
    let Some(b) = b else {
        return Charger {
            state: "unknown",
            rated_watts: None,
            pack_watts: None,
            system_in_watts: None,
            percent: None,
            note: Some("no battery on this Mac".into()),
        };
    };
    let state = if b.charging {
        "charging"
    } else if b.plugged && b.full {
        "full"
    } else if b.on_ac {
        "on-adapter"
    } else {
        "on-battery"
    };
    let note = if state == "on-battery" {
        Some(if b.plugged { "plugged in, but drawing from the battery (charge limit)".into() } else { "no adapter connected".into() })
    } else if b.adapter_watts.is_none() {
        Some("this adapter reports no rated wattage".into())
    } else {
        None
    };
    Charger {
        state,
        rated_watts: b.adapter_watts,
        pack_watts: b.watts,
        system_in_watts: b.sys_mw.map(|mw| mw as f32 / 1000.0),
        percent: Some(b.percent),
        note,
    }
}

// ------------------------------------------------------------------ F16 charge-rate graph

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct ChargePoint {
    pub ts: u64,
    pub percent: f32,
    pub watts: Option<f32>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ChargeGraph {
    pub available: bool,
    pub reason: Option<String>,
    pub minutes: u32,
    pub points: Vec<ChargePoint>,
    /// Charge rate over the rising stretch of the window, percent per hour.
    pub rate_pct_per_h: Option<f32>,
    pub watts_avg: Option<f32>,
}

/// `battery` and `charger_watts` from the recorded samples, inside the window ending at `now`.
/// The graph is the stretch between the window's lowest and highest charge: a pack that charged
/// and then discharged still shows the charging part, and a flat window says so instead of lying.
pub fn charge_graph(samples: &[Value], now: u64, minutes: u32, recording: bool) -> ChargeGraph {
    let minutes = minutes.clamp(15, MAX_WINDOW_MIN as u32);
    let mut graph = ChargeGraph { available: false, reason: None, minutes, points: vec![], rate_pct_per_h: None, watts_avg: None };
    if !recording {
        graph.reason = Some("recording is off (turn on Timeline or the DVR)".into());
        return graph;
    }
    let from = now.saturating_sub(u64::from(minutes) * 60);
    for v in samples {
        let (Some(ts), Some(percent)) = (v["ts"].as_u64(), v["battery"].as_f64()) else { continue };
        if ts < from || ts > now {
            continue;
        }
        graph.points.push(ChargePoint { ts, percent: percent as f32, watts: v["charger_watts"].as_f64().map(|w| w as f32) });
    }
    graph.points.sort_by_key(|p| p.ts);
    if graph.points.len() < 2 {
        graph.reason = Some("no recorded samples in this window".into());
        return graph;
    }
    graph.available = true;
    // The graph is the largest chronological rise in the window: scan once keeping the lowest
    // point seen so far, and keep the biggest later-minus-earlier difference. Starting at the
    // window's global minimum missed a real charge that was followed by a deeper discharge
    // (Astra F24/F22).
    let mut best: Option<(usize, usize)> = None;
    let mut lowest = 0usize;
    for i in 1..graph.points.len() {
        if graph.points[i].percent < graph.points[lowest].percent {
            lowest = i;
        }
        let rise = graph.points[i].percent - graph.points[lowest].percent;
        if rise > 0.0 {
            let better = match best {
                None => true,
                Some((lo, hi)) => rise > graph.points[hi].percent - graph.points[lo].percent,
            };
            if better {
                best = Some((lowest, i));
            }
        }
    }
    if let Some((lo, hi)) = best {
        let (a, b) = (&graph.points[lo], &graph.points[hi]);
        let hours = (b.ts - a.ts) as f32 / 3600.0;
        if hours > 0.0 && b.percent > a.percent {
            graph.rate_pct_per_h = Some((b.percent - a.percent) / hours);
        }
        let watts: Vec<f32> = graph.points[lo..=hi].iter().filter_map(|p| p.watts).collect();
        if !watts.is_empty() {
            graph.watts_avg = Some(watts.iter().sum::<f32>() / watts.len() as f32);
        }
    }
    if graph.rate_pct_per_h.is_none() {
        graph.reason = Some("the charge did not rise in this window".into());
    }
    graph
}

// ------------------------------------------------------------------ F17 sleep/wake diagnostics

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct PowerEvent {
    pub ts: i64,
    /// `Sleep`, `Wake` or `DarkWake`.
    pub kind: String,
    pub reason: String,
    pub on_battery: bool,
    pub charge: Option<u8>,
    /// Seconds the Mac had been asleep, from a `Sleep` line's trailing `N secs`.
    pub secs: Option<u64>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Sleep {
    pub available: bool,
    pub reason: Option<String>,
    /// Newest first, capped; the raw feed for a details list.
    pub events: Vec<PowerEvent>,
    pub sleeps_24h: u32,
    pub darkwakes_24h: u32,
    pub asleep_24h_s: u64,
    pub last_sleep: Option<PowerEvent>,
    pub last_wake: Option<PowerEvent>,
    pub top_wake_reason: Option<String>,
}

impl Sleep {
    fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            reason: Some(reason.into()),
            events: vec![],
            sleeps_24h: 0,
            darkwakes_24h: 0,
            asleep_24h_s: 0,
            last_sleep: None,
            last_wake: None,
            top_wake_reason: None,
        }
    }
}

/// Parses the lines of `pmset -g log` that record a sleep, wake or dark wake. Oldest first.
/// Pure, so the format can be pinned by a fixture instead of by the hardware.
pub fn parse_pmset(log: &str) -> Vec<PowerEvent> {
    log.lines().filter_map(parse_pmset_line).collect()
}

fn parse_pmset_line(line: &str) -> Option<PowerEvent> {
    // `2026-12-11 10:23:27 -0500 Wake                \tWake from Deep Idle [...] : due to ...`
    // The kind first: the log has tens of thousands of lines, and few of them are about sleep.
    let (kind, msg) = line.get(25..)?.trim_start().split_once('\t')?;
    let kind = kind.trim();
    if !matches!(kind, "Sleep" | "Wake" | "DarkWake") {
        return None;
    }
    let ts = chrono::DateTime::parse_from_str(line.get(..25)?, "%Y-%m-%d %H:%M:%S %z").ok()?.timestamp();
    // `Using BATT` on some versions of macOS, `Using Batt` on others.
    let on_battery = msg.split(" Using ").skip(1).any(|rest| rest.get(..4).is_some_and(|w| w.eq_ignore_ascii_case("batt")));
    let charge: Option<u8> = between(msg, "(Charge:", "%)").and_then(|v| v.trim().parse().ok());
    let secs = {
        let mut tail = msg.trim_end().rsplit(' ');
        (tail.next() == Some("secs")).then(|| tail.next().and_then(|n| n.parse().ok())).flatten()
    };
    let reason = msg
        .split(" due to ")
        .nth(1)
        .map(|r| r.split(" Using ").next().unwrap_or(r).trim().trim_start_matches('\''))
        .map(|r| r.split(['\'', ':']).next().unwrap_or(r).trim())
        .filter(|r| !r.is_empty())
        .unwrap_or(kind);
    Some(PowerEvent { ts, kind: kind.to_string(), reason: reason.chars().take(80).collect(), on_battery, charge, secs })
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let (_, rest) = s.split_once(open)?;
    Some(rest.split_once(close).map_or(rest, |(v, _)| v))
}

/// The 24-hour summary the diagnostics card shows. Pure over already-parsed events.
pub fn sleep_diag(events: &[PowerEvent], now: u64) -> Sleep {
    let now = now as i64;
    let since = now - 86_400;
    let in_window = |e: &PowerEvent| e.ts >= since && e.ts <= now + 3600;
    let sleeps_24h = events.iter().filter(|e| e.kind == "Sleep" && in_window(e)).count() as u32;
    let darkwakes_24h = events.iter().filter(|e| e.kind == "DarkWake" && in_window(e)).count() as u32;
    let asleep_24h_s: u64 = events
        .iter()
        .filter(|e| e.kind == "Sleep")
        .filter_map(|e| {
            let secs = e.secs? as i64;
            let overlap = (e.ts + secs).min(now) - e.ts.max(since);
            (overlap > 0).then_some(overlap as u64)
        })
        .sum();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for e in events.iter().filter(|e| matches!(e.kind.as_str(), "Wake" | "DarkWake") && e.ts >= since && e.ts <= now + 3600) {
        *counts.entry(e.reason.clone()).or_default() += 1;
    }
    // Most frequent wins; ties go to the alphabetically first reason so the summary is stable.
    let top_wake_reason = counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|(reason, _)| reason);
    let mut listed: Vec<PowerEvent> = events.iter().filter(|e| e.ts >= since).cloned().collect();
    listed.reverse();
    listed.truncate(50);
    Sleep {
        available: true,
        reason: None,
        events: listed,
        sleeps_24h,
        darkwakes_24h,
        asleep_24h_s,
        last_sleep: events.iter().filter(|e| e.kind == "Sleep").max_by_key(|e| e.ts).cloned(),
        last_wake: events.iter().filter(|e| e.kind == "Wake" || e.kind == "DarkWake").max_by_key(|e| e.ts).cloned(),
        top_wake_reason,
    }
}

/// The parsed power log, cached for `POWER_CACHE_TTL`. Nothing runs while `power_log` is off.
static POWER: Mutex<Option<(Instant, Vec<PowerEvent>)>> = Mutex::new(None);

pub fn power_events() -> Result<Vec<PowerEvent>, String> {
    let mut guard = POWER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, events)) = guard.as_ref() {
        if at.elapsed() < POWER_CACHE_TTL {
            return Ok(events.clone());
        }
    }
    let Some(log) = tools::run_timeout("/usr/bin/pmset", &["-g", "log"], PMS_TIMEOUT_S) else {
        return Err("pmset did not answer (sleep/wake history needs macOS)".into());
    };
    let mut events = parse_pmset(&log);
    if events.len() > POWER_EVENTS_MAX {
        events.drain(..events.len() - POWER_EVENTS_MAX);
    }
    *guard = Some((Instant::now(), events.clone()));
    Ok(events)
}

fn sleep(power_log: bool, now: u64) -> Sleep {
    if !power_log {
        return Sleep::unavailable("sleep/wake diagnostics are off (turn on the power log in Settings)");
    }
    match power_events() {
        Ok(events) => sleep_diag(&events, now),
        Err(e) => Sleep::unavailable(e),
    }
}

// ------------------------------------------------------------------ F18 overnight drain

#[derive(Serialize, Debug, PartialEq)]
pub struct Overnight {
    pub available: bool,
    pub reason: Option<String>,
    /// `night` for the 23:00-07:00 window, `stretch` for the longest gap-free one that lost charge.
    pub kind: Option<&'static str>,
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub drop_pct: Option<f32>,
    pub hours: Option<f32>,
    pub rate_pct_per_h: Option<f32>,
    pub top_drainer: Option<String>,
}

impl Overnight {
    fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            reason: Some(reason.into()),
            kind: None,
            from: None,
            to: None,
            drop_pct: None,
            hours: None,
            rate_pct_per_h: None,
            top_drainer: None,
        }
    }
}

/// The most recent completed 23:00-07:00 window, in UTC seconds, for a fixed UTC offset. A plain
/// offset (not a DST-aware zone) keeps this testable; the one night a year a transition falls in
/// the window is off by the offset shift, which the report never relies on for anything critical.
fn night_bounds_at(now: u64, offset_secs: i32) -> (u64, u64) {
    let tz = i64::from(offset_secs);
    let local = now as i64 + tz;
    let day = local.div_euclid(86_400);
    let sod = local.rem_euclid(86_400);
    let (start, end) = if sod >= 25_200 {
        ((day - 1) * 86_400 + 82_800, day * 86_400 + 25_200) // last night: 23:00 yesterday → 07:00 today
    } else {
        ((day - 2) * 86_400 + 82_800, (day - 1) * 86_400 + 25_200) // before 07:00: the night before that
    };
    ((start - tz) as u64, (end - tz) as u64)
}

fn night_bounds(now: u64) -> (u64, u64) {
    let offset = chrono::Local.timestamp_opt(now as i64, 0).single().map_or(0, |t| t.offset().local_minus_utc());
    night_bounds_at(now, offset)
}

/// `(ts, percent)` samples with numeric values, oldest first.
fn charge_samples(samples: &[Value]) -> Vec<(u64, f32)> {
    let mut out: Vec<(u64, f32)> = samples.iter().filter_map(|v| Some((v["ts"].as_u64()?, v["battery"].as_f64()? as f32))).collect();
    out.sort_by_key(|(ts, _)| *ts);
    out
}

/// The first and last sample of the night window, when it spans at least an hour and lost charge.
fn pick_night(samples: &[(u64, f32)], start: u64, end: u64) -> Option<(u64, u64, f32, f32)> {
    let win: Vec<&(u64, f32)> = samples.iter().filter(|(ts, _)| *ts >= start && *ts <= end).collect();
    let (first, last) = (win.first()?, win.last()?);
    (last.0 - first.0 >= 3600 && first.1 - last.1 >= 1.0).then_some((first.0, last.0, first.1, last.1))
}

/// The longest gap-free (≤ 20 min between samples) stretch that really lost charge.
fn best_stretch(samples: &[(u64, f32)]) -> Option<(u64, u64, f32, f32)> {
    let mut best: Option<(u64, u64, f32, f32)> = None;
    let mut i = 0;
    while i < samples.len() {
        let mut j = i;
        while j + 1 < samples.len() && samples[j + 1].0 - samples[j].0 <= 1200 {
            j += 1;
        }
        let span = samples[j].0 - samples[i].0;
        if span >= 3600 && samples[i].1 - samples[j].1 >= 1.0 && best.is_none_or(|b| span > b.1 - b.0) {
            best = Some((samples[i].0, samples[j].0, samples[i].1, samples[j].1));
        }
        i = j + 1;
    }
    best
}

/// The busiest recorded process inside `[a, b]`, from the DVR's per-bucket `top.cpu`.
fn top_drainer(samples: &[Value], a: u64, b: u64) -> Option<String> {
    samples
        .iter()
        .filter(|v| v["ts"].as_u64().is_some_and(|ts| (a..=b).contains(&ts)))
        .filter_map(|v| {
            let top = v["top"]["cpu"].as_array()?.first()?;
            let name = top["name"].as_str()?;
            Some((name.to_string(), top["cpu"].as_f64().unwrap_or(0.0)))
        })
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(name, cpu)| format!("{name} ({cpu:.0}% CPU)"))
}

pub fn overnight(samples: &[Value], now: u64, recording: bool) -> Overnight {
    if !recording {
        return Overnight::unavailable("recording is off (turn on Timeline or the DVR)");
    }
    let points = charge_samples(samples);
    if points.len() < 2 {
        return Overnight::unavailable("no recorded samples yet");
    }
    let (start, end) = night_bounds(now);
    let (kind, found) = match pick_night(&points, start, end) {
        Some(v) => ("night", v),
        None => match best_stretch(&points) {
            Some(v) => ("stretch", v),
            None => return Overnight::unavailable("no gap-free stretch that lost charge"),
        },
    };
    let (a, b, ca, cb) = found;
    let hours = (b - a) as f32 / 3600.0;
    Overnight {
        available: true,
        reason: None,
        kind: Some(kind),
        from: Some(a),
        to: Some(b),
        drop_pct: Some(ca - cb),
        hours: Some(hours),
        rate_pct_per_h: (hours > 0.0).then_some((ca - cb) / hours),
        top_drainer: top_drainer(samples, a, b),
    }
}

// ------------------------------------------------------------------ F19 battery aging forecast

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct HealthPoint {
    pub date: String,
    pub health: Option<f32>,
    pub cycles: Option<u32>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Forecast {
    pub available: bool,
    pub reason: Option<String>,
    /// Battery health (%) the forecast counts as end of life.
    pub eol_pct: u8,
    pub points: Vec<HealthPoint>,
    pub health_now: Option<f32>,
    pub cycles_now: Option<u32>,
    /// Least-squares health slope, percent per 30 days (negative while the pack is losing health).
    pub health_per_30d: Option<f32>,
    pub months_to_eol: Option<f32>,
    /// Local `YYYY-MM-DD` the pack is projected to reach `eol_pct`, at the measured slope.
    pub eol_at: Option<String>,
}

/// Extrapolates the nightly health rows to `eol_pct`. Needs at least three dated health points
/// spanning five days; below that the trend is noise, and the honest answer is "not yet".
pub fn forecast(days: &[Value], now: u64, eol_pct: u8) -> Forecast {
    let eol_pct = eol_pct.clamp(50, 95);
    let points: Vec<HealthPoint> = days
        .iter()
        .filter_map(|v| {
            let date = v["date"].as_str()?.to_string();
            Some(HealthPoint { date, health: v["health"].as_f64().map(|h| h as f32), cycles: v["cycles"].as_u64().map(|c| c as u32) })
        })
        .collect();
    let mut out = Forecast {
        available: false,
        reason: None,
        eol_pct,
        health_now: None,
        cycles_now: None,
        health_per_30d: None,
        months_to_eol: None,
        eol_at: None,
        points,
    };
    let dated: Vec<(f64, f32)> = out
        .points
        .iter()
        .filter_map(|p| {
            let days = date_days(&p.date)?;
            Some((days, p.health?))
        })
        .collect();
    out.health_now = out.points.iter().rev().find_map(|p| p.health);
    out.cycles_now = out.points.iter().rev().find_map(|p| p.cycles);
    let span = match (dated.first(), dated.last()) {
        (Some(a), Some(b)) => b.0 - a.0,
        _ => 0.0,
    };
    if dated.len() < 3 || span < 5.0 {
        out.reason = Some("needs a few days of nightly health rows (at least three samples over five days)".into());
        return out;
    }
    let (d0, h0) = dated[0];
    let slope = least_squares_slope(&dated, d0);
    out.health_per_30d = Some(slope * 30.0);
    match (slope, out.health_now.unwrap_or(h0)) {
        (s, h) if s < -1e-4 => {
            let months = (h - eol_pct as f32) / -s / 30.44;
            out.available = true;
            out.months_to_eol = Some(months.max(0.0));
            out.eol_at = Some(history::local_date(now + (months.max(0.0) * 30.44 * 86_400.0) as u64));
        }
        _ => out.reason = Some("health is not falling across these rows; no forecast to make".into()),
    }
    out
}

/// Health slope per day against the first point's day index. `dated` is oldest first.
fn least_squares_slope(dated: &[(f64, f32)], d0: f64) -> f32 {
    let n = dated.len() as f64;
    let (sx, sy): (f64, f64) = dated.iter().fold((0.0, 0.0), |(x, y), (d, h)| (x + (d - d0), y + *h as f64));
    let (sxx, sxy) = dated.iter().fold((0.0, 0.0), |(xx, xy), (d, h)| {
        let x = d - d0;
        (xx + x * x, xy + x * *h as f64)
    });
    let denom = n * sxx - sx * sx;
    if denom.abs() < f64::EPSILON {
        return 0.0;
    }
    ((n * sxy - sx * sy) / denom) as f32
}

/// Whole days since the Unix epoch for a `YYYY-MM-DD` date, `None` if it does not parse.
fn date_days(date: &str) -> Option<f64> {
    let d = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    let dt = d.and_hms_opt(0, 0, 0)?.and_utc();
    Some(dt.timestamp() as f64 / 86_400.0)
}

// ------------------------------------------------------------------ the whole pack

#[derive(Serialize, Debug)]
pub struct Report {
    pub charger: Charger,
    pub charge_graph: ChargeGraph,
    pub sleep: Sleep,
    pub overnight: Overnight,
    pub forecast: Forecast,
}

/// Builds the whole pack. `recording` is the DVR/Timeline switch, `power_log` the opt-in power
/// probe; `battery` is the sampler's last reading. Disk reads are the two tiny history files.
pub fn report(
    dir: &Path,
    battery: Option<iokit::Battery>,
    recording: bool,
    power_log: bool,
    minutes: u32,
    eol_pct: u8,
    now: u64,
) -> Report {
    let samples = if recording { dvr::timeline(dir, now, NIGHT_WINDOW_MIN, 30).unwrap_or_default() } else { vec![] };
    let days = dvr::battery(dir).unwrap_or_default();
    let days: Vec<Value> = days.into_iter().filter_map(|d| serde_json::to_value(d).ok()).collect();
    Report {
        charger: charger(battery.as_ref()),
        charge_graph: charge_graph(&samples, now, minutes, recording),
        sleep: sleep(power_log, now),
        overnight: overnight(&samples, now, recording),
        forecast: forecast(&days, now, eol_pct),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iokit::Battery;
    use serde_json::json;

    fn batt(charging: bool, plugged: bool, full: bool, on_ac: bool) -> Battery {
        Battery {
            percent: 72.0,
            charging,
            plugged,
            full,
            on_ac,
            watts: Some(30.2),
            sys_mw: Some(9_500),
            adapter_watts: Some(96),
            ..Battery::default()
        }
    }

    // F15 -------------------------------------------------------------

    #[test]
    fn charger_reports_the_adapter_and_states_the_missing_cases() {
        let c = charger(Some(&batt(true, true, false, true)));
        assert_eq!(c.state, "charging");
        assert_eq!(c.rated_watts, Some(96));
        assert_eq!(c.pack_watts, Some(30.2));
        assert_eq!(c.system_in_watts, Some(9.5));
        assert_eq!(c.note, None);

        let unplugged = charger(Some(&batt(false, false, false, false)));
        assert_eq!(unplugged.state, "on-battery");
        assert!(unplugged.note.as_deref().unwrap().contains("no adapter"));

        let limited = charger(Some(&batt(false, true, false, false)));
        assert_eq!(limited.state, "on-battery");
        assert!(limited.note.as_deref().unwrap().contains("charge limit"));

        let full = charger(Some(&batt(false, true, true, true)));
        assert_eq!(full.state, "full");

        let desktop = charger(None);
        assert_eq!(desktop.state, "unknown");
        assert!(desktop.reason_note());
    }

    impl Charger {
        fn reason_note(&self) -> bool {
            self.note.as_deref().is_some_and(|n| n.contains("no battery"))
        }
    }

    #[test]
    fn an_adapter_without_a_rating_says_so() {
        let mut b = batt(true, true, false, true);
        b.adapter_watts = None;
        assert!(charger(Some(&b)).note.as_deref().unwrap().contains("no rated wattage"));
    }

    // F16 -------------------------------------------------------------

    fn sample(ts: u64, percent: f32, watts: Option<f32>) -> Value {
        json!({ "ts": ts, "battery": percent, "charger_watts": watts })
    }

    #[test]
    fn the_charge_graph_measures_the_rising_stretch() {
        // 40 % → 52 % over one hour, then a discharge: the rate is the charging hour.
        let samples =
            vec![sample(0, 40.0, Some(30.0)), sample(1800, 46.0, Some(31.0)), sample(3600, 52.0, Some(29.0)), sample(5400, 48.0, None)];
        let g = charge_graph(&samples, 5400, 720, true);
        assert!(g.available);
        assert_eq!(g.points.len(), 4);
        assert!((g.rate_pct_per_h.unwrap() - 12.0).abs() < 1e-3, "{:?}", g.rate_pct_per_h);
        assert!((g.watts_avg.unwrap() - 30.0).abs() < 1e-3);
    }

    #[test]
    fn a_flat_window_and_a_missing_recorder_both_say_why() {
        let flat = charge_graph(&[sample(0, 50.0, None), sample(600, 50.0, None)], 600, 720, true);
        assert!(flat.available);
        assert!(flat.rate_pct_per_h.is_none());
        assert!(flat.reason.as_deref().unwrap().contains("did not rise"));

        let off = charge_graph(&[], 0, 720, false);
        assert!(!off.available);
        assert!(off.reason.as_deref().unwrap().contains("recording is off"));
    }

    // F17 -------------------------------------------------------------

    const FIXTURE: &str = "\
2026-12-11 10:23:04 -0500 DarkWake            \tDarkWake from Deep Idle [CDNP] : due to smc.sysState.Wake(0x70070000) wifibt Using BATT (Charge:78%) 5 secs    \n\
2026-12-11 10:23:27 -0500 Wake                \tWake from Deep Idle [CDNVA] : due to lid SMC.OutboxNotEmpty HID Activity Using BATT (Charge:78%)           \n\
2026-12-11 21:00:00 -0500 Sleep               \tEntering Sleep state due to 'Clamshell Sleep':TCPKeepAlive=active Using AC (Charge: 100%)   28800 secs\n\
2026-12-12 06:00:00 -0500 Wake                \tWake from Normal Sleep [CDNVA] : due to PWRB/HID Activity Using AC (Charge: 100%)           \n\
2026-12-12 08:00:00 -0500 Sleep               \tEntering Sleep state due to 'Idle Sleep': Using BATT (Charge: 90%)   600 secs\n";

    #[test]
    fn the_power_log_parses_sleeps_wakes_and_reasons() {
        let events = parse_pmset(FIXTURE);
        assert_eq!(events.len(), 5);
        assert_eq!(events[0].kind, "DarkWake");
        assert_eq!(events[1].kind, "Wake");
        assert_eq!(events[1].reason, "lid SMC.OutboxNotEmpty HID Activity");
        assert!(events[1].on_battery);
        assert_eq!(events[1].charge, Some(78));
        assert_eq!(events[2].kind, "Sleep");
        assert_eq!(events[2].reason, "Clamshell Sleep");
        assert!(!events[2].on_battery);
        assert_eq!(events[2].secs, Some(28_800));
        assert_eq!(events[3].reason, "PWRB/HID Activity");
        // The other spelling, and lines about anything else.
        let mixed =
            FIXTURE.replace("Using BATT", "Using Batt") + "2026-12-12 08:00:01 -0500 Assertions          \tPID 1 Using Batt\nnonsense\n";
        assert_eq!(parse_pmset(&mixed), events);
    }

    #[test]
    fn the_summary_counts_the_last_day_and_names_the_noisiest_waker() {
        let events = parse_pmset(FIXTURE);
        let now = chrono::DateTime::parse_from_str("2026-12-12 09:00:00 -0500", "%Y-%m-%d %H:%M:%S %z").unwrap().timestamp() as u64;
        let s = sleep_diag(&events, now);
        assert!(s.available);
        assert_eq!(s.last_sleep.as_ref().unwrap().reason, "Idle Sleep");
        assert_eq!(s.last_wake.as_ref().unwrap().reason, "PWRB/HID Activity");
        // A full 24 h back from 09:00 reaches 09:00 the day before: both sleeps (21:00, 08:00) and
        // the 10:23 dark wake are inside it.
        assert_eq!(s.sleeps_24h, 2);
        assert_eq!(s.asleep_24h_s, 28_800 + 600);
        assert_eq!(s.darkwakes_24h, 1);
        assert_eq!(s.events[0].ts, s.last_sleep.as_ref().unwrap().ts, "newest first");
        assert_eq!(s.top_wake_reason.as_deref(), Some("PWRB/HID Activity"));
    }

    // F18 -------------------------------------------------------------

    #[test]
    fn the_night_window_is_the_last_completed_23_to_7() {
        // -05:00 offset. 2026-12-17 10:00 local = 15:00 UTC.
        let now = chrono::DateTime::parse_from_str("2026-12-17 15:00:00 +0000", "%Y-%m-%d %H:%M:%S %z").unwrap().timestamp() as u64;
        let (start, end) = night_bounds_at(now, -5 * 3600);
        assert_eq!(end - start, 8 * 3600);
        assert!(end <= now);
        let fmt = |ts: u64| {
            chrono::DateTime::from_timestamp(ts as i64, 0)
                .unwrap()
                .with_timezone(&chrono::FixedOffset::west_opt(5 * 3600).unwrap())
                .format("%Y-%m-%d %H:%M")
                .to_string()
        };
        assert_eq!(fmt(start), "2026-12-16 23:00");
        assert_eq!(fmt(end), "2026-12-17 07:00");

        // Before 07:00 the last completed night is the one before.
        let early =
            chrono::DateTime::parse_from_str("2026-12-17 10:00:00 +0000", "%Y-%m-%d %H:%M:%S %z").unwrap().timestamp() as u64 - 6 * 3600;
        let (start, end) = night_bounds_at(early, -5 * 3600);
        assert_eq!(fmt(start), "2026-12-15 23:00");
        assert_eq!(fmt(end), "2026-12-16 07:00");
    }

    #[test]
    fn the_overnight_drain_falls_back_to_the_longest_stretch() {
        let a = 1_800_000_000u64;
        let night = |s: u64, p: f32| json!({ "ts": s, "battery": p, "top": null });
        // Exactly 8 h inside the night window, losing 10 points, with a top drainer.
        let samples = vec![
            night(a, 80.0),
            json!({ "ts": a + 4 * 3600, "battery": 75.0, "top": {"cpu":[{"name":"backupd","cpu":42.0}]} }),
            night(a + 8 * 3600, 70.0),
        ];
        // Place `now` so the window is [a, a+8h]: the window is computed from local time, so pass
        // the window explicitly through `pick_night`/`best_stretch` for determinism.
        let picked = pick_night(&charge_samples(&samples), a - 60, a + 8 * 3600 + 60).unwrap();
        assert_eq!(picked, (a, a + 8 * 3600, 80.0, 70.0));
        assert_eq!(top_drainer(&samples, a, a + 8 * 3600).as_deref(), Some("backupd (42% CPU)"));

        // No night coverage at all: the longest gap-free run still answers, as a `stretch`.
        let dense: Vec<Value> = (0..=24).map(|i| night(a + i * 600, 80.0 - i as f32 * 0.5)).collect();
        let o = overnight(&dense, 0, true);
        assert!(o.available, "{o:?}");
        assert_eq!(o.kind, Some("stretch"));
        assert_eq!((o.from, o.to), (Some(a), Some(a + 24 * 600)));
        assert!((o.drop_pct.unwrap() - 12.0).abs() < 1e-3, "{:?}", o.drop_pct);
        // 4 h-spaced samples are a gap, not a gap-free stretch.
        assert!(!overnight(&samples, 0, true).available);
    }

    #[test]
    fn the_overnight_report_is_honest_when_there_is_nothing() {
        assert!(overnight(&[], 0, false).reason.as_deref().unwrap().contains("recording is off"));
        assert!(overnight(&[], 1_800_000_000, true).reason.as_deref().unwrap().contains("no recorded samples"));
        let flat = vec![json!({ "ts": 10u64, "battery": 50.0 }), json!({ "ts": 4000u64, "battery": 50.0 })];
        assert!(overnight(&flat, 1_800_000_000, true).reason.as_deref().unwrap().contains("stretch"));
    }

    #[test]
    fn the_stretch_needs_a_real_gap_free_drop() {
        let s = |ts: u64, p: f32| (ts, p);
        // A one-point drop is not a stretch.
        assert!(best_stretch(&[s(0, 50.0), s(3600, 49.0)]).is_none());
        // The recorder samples every 10 s, so an hour-long gap is missing data, not a run.
        assert!(best_stretch(&[s(0, 50.0), s(3600, 45.0)]).is_none());
        // Dense samples every 10 min over 2 h, losing 5 points: that is the stretch.
        let run: Vec<(u64, f32)> = (0..=12).map(|i| (i * 600, 50.0 - i as f32 * 5.0 / 12.0)).collect();
        assert_eq!(best_stretch(&run).map(|b| (b.0, b.1)), Some((0, 7200)));
        // A gap over 20 min breaks the run: a 1 h run, a gap, then a 2 h run picks the longer.
        let mut both: Vec<(u64, f32)> = (0..=6).map(|i| (i * 600, 60.0 - i as f32 * 2.0 / 6.0)).collect();
        both.extend((0..=12).map(|i| (20_000 + i * 600, 50.0 - i as f32 * 5.0 / 12.0)));
        assert_eq!(best_stretch(&both).map(|b| (b.0, b.1)), Some((20_000, 27_200)));
        // Each side of the gap alone is a run of one sample, so neither qualifies.
        assert!(best_stretch(&[s(0, 50.0), s(2000, 45.0), s(10_000, 40.0)]).is_none());
    }

    // F19 -------------------------------------------------------------

    fn day(date: &str, health: f32, cycles: u32) -> Value {
        json!({ "date": date, "health": health, "cycles": cycles, "avoided_cycles": null, "charge_limit": null })
    }

    #[test]
    fn the_forecast_extrapolates_a_real_slope() {
        // 4 points over 90 days, health 94 → 90: -4 points / 90 days.
        let days = vec![day("2026-09-01", 94.0, 60), day("2026-10-01", 92.7, 68), day("2026-11-01", 91.3, 76), day("2026-11-30", 90.0, 84)];
        let now = chrono::DateTime::parse_from_str("2026-12-01 12:00:00 +0000", "%Y-%m-%d %H:%M:%S %z").unwrap().timestamp() as u64;
        let f = forecast(&days, now, 80);
        assert!(f.available, "{f:?}");
        assert_eq!(f.health_now, Some(90.0));
        assert_eq!(f.cycles_now, Some(84));
        // 10 points below 90 at -4/90 per day → 225 days ≈ 7.4 months.
        let months = f.months_to_eol.unwrap();
        assert!((months - 225.0 / 30.44).abs() < 0.5, "{months}");
        assert!(f.eol_at.as_deref().unwrap().starts_with("2027-"));
        assert!((f.health_per_30d.unwrap() + 1.33).abs() < 0.05, "{:?}", f.health_per_30d);
    }

    #[test]
    fn a_short_or_flat_series_makes_no_forecast() {
        let few = vec![day("2026-11-28", 90.0, 1), day("2026-11-30", 90.0, 2)];
        assert!(!forecast(&few, 0, 80).available);
        assert!(forecast(&few, 0, 80).reason.as_deref().unwrap().contains("three samples"));

        let flat = vec![day("2026-11-01", 90.0, 1), day("2026-11-10", 90.0, 1), day("2026-11-20", 90.0, 1)];
        let f = forecast(&flat, 0, 80);
        assert!(!f.available);
        assert!(f.reason.as_deref().unwrap().contains("not falling"));
    }

    #[test]
    fn the_eol_target_is_clamped_to_the_supported_range() {
        assert_eq!(forecast(&[], 0, 10).eol_pct, 50);
        assert_eq!(forecast(&[], 0, 99).eol_pct, 95);
    }

    #[test]
    fn forecast_eol_date_is_a_local_date() {
        let days = vec![day("2026-11-01", 95.0, 1), day("2026-11-10", 93.0, 2), day("2026-11-20", 91.0, 3)];
        let f = forecast(
            &days,
            chrono::DateTime::parse_from_str("2026-11-21 12:00:00 +0000", "%Y-%m-%d %H:%M:%S %z").unwrap().timestamp() as u64,
            80,
        );
        assert_eq!(f.eol_at.as_deref().map(|s| s.len()), Some(10));
    }

    // the pack ---------------------------------------------------------

    #[test]
    fn the_whole_report_degrades_without_reading_anything_hard() {
        let dir = std::env::temp_dir().join(format!("topframe-insights-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let r = report(&dir, None, false, false, 720, 80, 1_800_000_000);
        assert_eq!(r.charger.state, "unknown");
        assert!(!r.charge_graph.available && !r.sleep.available && !r.overnight.available && !r.forecast.available);
        assert!(r.sleep.reason.as_deref().unwrap().contains("off"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
