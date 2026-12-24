//! Battery cycle accounting: the exact cycle count, plus an estimate of the cycles avoided by
//! running from the power adapter instead of the battery.
//!
//! The battery controller counts the energy the Mac consumes while it is on AC
//! (`PowerTelemetryData.AccumulatedSystemEnergyConsumed`, microwatt-hours). That energy never
//! passes through the pack, so dividing it by the pack's design energy gives the equivalent
//! fraction of a cycle that was avoided.
//!
//! The totals live in one small JSON file next to the settings, so they survive restarts and
//! reboots. Gaps when the app was not running are never invented: only intervals that were
//! actually observed are counted, and a controller reset (reboot) only rebaselines the counters.

use crate::iokit::Battery;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

/// Set by the dashboard's reset action; the sampler clears the totals at its next battery reading.
static RESET_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Asks for the totals to start over (a new battery pack). Takes effect on the next reading.
pub fn request_reset() {
    RESET_REQUESTED.store(true, Ordering::SeqCst);
}

/// Fallback nominal pack voltage, used only when the pack does not report `DesignVoltage`
/// (4,629 mAh × 11.58 V ≈ 53.6 Wh).
pub const DESIGN_VOLTAGE_V: f64 = 11.58;
/// Cycle wear per Wh depends on depth, which is not measured per interval, so the band is
/// ±20 % around the central cycle-wear estimate.
const CYCLE_LOW: f64 = 0.8;
const CYCLE_HIGH: f64 = 1.2;
/// Calendar wear, as (most wear, central, least wear): years to end of life at 25 °C and ≤50 % SoC,
/// and the factor by which holding 100 % SoC multiplies that rate. Constants from the 2.5.0 spec,
/// not yet checked against the pack's own history.
const CAL_LIFE_YEARS: [f64; 3] = [4.0, 5.0, 6.0];
const CAL_G100: [f64; 3] = [4.0, 3.0, 2.0];
/// Calendar aging roughly doubles per this many °C.
const CAL_DOUBLING_C: f64 = 9.0;
const SECS_PER_YEAR: f64 = 365.25 * 86_400.0;
/// Apple's rated cycle life when the pack does not report its own design count.
pub const DESIGN_CYCLES_FALLBACK: u32 = 1000;
/// A gap longer than this is not attributed to either power source.
const MAX_GAP_S: u64 = 24 * 3600;
/// Battery readings arrive every few seconds while the dashboard is open; accumulate at most
/// this often. The controller updates its counters in batches of about a minute anyway.
const MIN_INTERVAL_S: u64 = 20;
/// Write the totals at most this often (plus immediately on a power-source or day change).
const SAVE_EVERY: Duration = Duration::from_secs(120);
/// Days of per-day history kept in the file (about 40 KB at the cap).
pub const KEEP_DAYS: usize = 400;
/// A pack parked at or above this percentage on AC accrues "let it drain" time (#279).
pub const HIGH_SOC_ON: f32 = 95.0;
/// Falling below this ends the stretch: the nudge re-arms only after a real dip, so it cannot nag (#279).
pub const HIGH_SOC_RESET: f32 = 90.0;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Day {
    pub energy_wh: f64,
    pub ac_s: f64,
    pub batt_s: f64,
    pub cycles: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct State {
    pub version: u32,
    pub first_seen: u64,
    pub last_seen: u64,
    /// Last raw controller counters, for interval deltas.
    pub last_acc_e: Option<u64>,
    pub last_acc_p: Option<u64>,
    pub last_acc_n: Option<u64>,
    pub last_on_ac: bool,
    pub energy_wh: f64,
    /// Wall time and energy-covered time on AC, seconds.
    pub ac_s: f64,
    pub energy_s: f64,
    pub batt_s: f64,
    pub samples: u64,
    pub reset_gaps: u32,
    pub design_mah: u32,
    /// `DesignVoltage` in mV as last reported by the pack; 0 when the pack does not report it.
    pub design_mv: u32,
    pub design_cycles: u32,
    pub actual_cycles: u32,
    /// Σ over AC time of `2^((T−25)/9) × share of SoC above 50 %` × seconds: the calendar-wear
    /// stress the pack took beyond what a 50 % reference would have. Streamed; O(1) memory.
    pub high_soc_s: f64,
    /// Seconds of the current stretch the pack has spent at or above `HIGH_SOC_ON` on AC (#279).
    /// Reset to zero once the SoC falls below `HIGH_SOC_RESET`, so only a real stretch counts.
    pub high_ac_s: f64,
    pub days: BTreeMap<String, Day>,
    /// The pack has ever reported controller energy (`AccumulatedSystemEnergyConsumed`). False on
    /// platforms that give no such counter, so "0 saved" is not shown as a measurement.
    pub seen_acc_energy: bool,
}

/// The numbers the dashboard shows. Cheap to clone; no history is included.
/// Cycle counts are cycle-equivalents; the band is `saved_low..=saved_high`, and `saved_cycles`
/// is its midpoint (kept for existing consumers). Negative values are real: calendar wear can
/// exceed the cycle wear avoided, and nothing is clamped.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub actual_cycles: u32,
    pub design_cycles: u32,
    pub used_pct: f32,
    /// Midpoint of `saved_low..saved_high`.
    pub saved_cycles: f64,
    pub saved_low: f64,
    pub saved_high: f64,
    /// Cycle wear avoided by running on AC (central), and its band.
    pub avoided_cycles: f64,
    pub avoided_low: f64,
    pub avoided_high: f64,
    /// Calendar wear accrued while parked at high SoC on AC (central), and its band.
    pub calendar_cycles: f64,
    pub calendar_low: f64,
    pub calendar_high: f64,
    /// Design voltage used for the design energy, and whether it came from the pack.
    pub design_voltage_v: f64,
    pub voltage_source: String,
    pub energy_wh: f64,
    pub ac_hours: f64,
    /// Seconds in the current stretch at or above `HIGH_SOC_ON` on AC (#279); 0 when not parked.
    pub high_ac_s: f64,
    /// Average hours per tracked day spent on AC, measured; no 8 h/day assumption.
    pub ac_hours_per_day: f64,
    pub avg_ac_w: f64,
    /// Central net cycles per 30 days at the measured AC hours per day.
    pub per_30d: f64,
    pub today_saved: f64,
    pub tracked_days: f64,
    pub since: String,
    pub samples: u64,
    pub reset_gaps: u32,
    /// Design capacity used for the figures (mAh), and where each design value came from:
    /// "pack" when the battery reported it, "fallback" when a built-in value stands in.
    pub design_mah: u32,
    pub capacity_source: String,
    pub cycles_source: String,
    /// False when the platform gives no AC energy counter, so the avoided figures are not measured.
    pub energy_measured: bool,
}

/// Calendar-stress weight of one AC interval: time × 2^((T−25)/9) × the share of the SoC range
/// above 50 %. Zero at or below 50 %, where the reference pack would age the same.
fn calendar_stress(percent: f32, temp_c: Option<f32>, dt: f64) -> f64 {
    let above = ((percent as f64 - 50.0) / 50.0).clamp(0.0, 1.0);
    let t = temp_c.map_or(25.0, |t| (t as f64).clamp(0.0, 60.0));
    dt * above * 2f64.powf((t - 25.0) / CAL_DOUBLING_C)
}

/// Calendar wear in cycle-equivalents for one assumption set `i` (0 = most wear, 2 = least):
/// fraction of life used, `(G100 − 1) × stress / (life years)`, times the rated cycle life.
fn calendar_cycles(high_soc_s: f64, i: usize, rated_cycles: f64) -> f64 {
    (CAL_G100[i] - 1.0) * high_soc_s / (CAL_LIFE_YEARS[i] * SECS_PER_YEAR) * rated_cycles
}

/// Design voltage in volts from `DesignVoltage` (mV), if the value is plausible for a Li-ion pack.
pub fn design_voltage_v(mv: u32) -> Option<f64> {
    (5_000..=25_000).contains(&mv).then_some(mv as f64 / 1000.0)
}

/// The band as pure math: `(avoided, calendar)`, each `[low, central, high]`. Calendar is ordered
/// `[most wear, central, least wear]`, so `saved_low = avoided[0] − calendar[0]` and
/// `saved_high = avoided[2] − calendar[2]`.
fn band(energy_wh: f64, design_wh: f64, high_soc_s: f64, rated_cycles: f64) -> ([f64; 3], [f64; 3]) {
    let avoided = if design_wh > 0.0 { energy_wh / design_wh } else { 0.0 };
    ([avoided * CYCLE_LOW, avoided, avoided * CYCLE_HIGH], [0, 1, 2].map(|i| calendar_cycles(high_soc_s, i, rated_cycles)))
}

pub struct Tracker {
    path: PathBuf,
    state: State,
    saved: Instant,
    dirty: bool,
    /// The first reading after a launch only rebaselines: time the app was not running is not
    /// attributed to either power source.
    fresh: bool,
    /// The existing file could not be read or moved aside: keep it untouched.
    keep_file: bool,
}

impl Drop for Tracker {
    fn drop(&mut self) {
        let _ = self.save();
    }
}

/// The tracker the sampler feeds. The process ends without dropping it, so quitting asks for `flush`.
#[derive(Clone)]
pub struct Shared(Arc<Mutex<Tracker>>);

static LIVE: Mutex<Option<Shared>> = Mutex::new(None);

impl Shared {
    pub fn new(dir: &Path) -> Self {
        let shared = Self(Arc::new(Mutex::new(Tracker::new(dir))));
        *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(shared.clone());
        shared
    }

    pub fn lock(&self) -> MutexGuard<'_, Tracker> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Saves the last minutes of totals. Called on quit.
pub fn flush() {
    if let Some(live) = LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = live.lock().save();
    }
}

impl Tracker {
    pub fn new(dir: &Path) -> Self {
        let path = dir.join("battery_cycles.json");
        let mut keep_file = false;
        let state = match fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|e| {
                // Keep the bad bytes for inspection; if that fails, never write over them.
                eprintln!("topframe: battery cycles: {} is unreadable ({e}), moved aside", path.display());
                keep_file = fs::rename(&path, path.with_extension("json.bad")).is_err();
                State::default()
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => State::default(),
            Err(e) => {
                eprintln!("topframe: battery cycles: cannot read {} ({e}), not saving over it", path.display());
                keep_file = true;
                State::default()
            }
        };
        Self { path, state, saved: Instant::now(), dirty: false, fresh: true, keep_file }
    }

    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Feeds one fresh battery reading. `now` is Unix seconds.
    pub fn observe(&mut self, b: &Battery, now: u64) {
        if RESET_REQUESTED.swap(false, Ordering::SeqCst) {
            self.reset(now);
        }
        self.state.version = 1;
        if b.acc_energy.is_some() {
            self.state.seen_acc_energy = true;
        }
        if let Some(c) = b.cycles {
            self.state.actual_cycles = c;
        }
        if let Some(d) = b.design_mah.filter(|d| *d > 0) {
            self.state.design_mah = d;
        }
        if let Some(mv) = b.design_mv.filter(|d| *d > 0) {
            self.state.design_mv = mv;
        }
        if let Some(d) = b.design_cycles.filter(|d| *d > 0) {
            self.state.design_cycles = d;
        }
        if self.state.first_seen == 0 {
            self.state.first_seen = now;
        }
        let on_ac = b.on_ac;
        let day = crate::history::local_date(now);
        // A real dip below the reset level ends the "let it drain" stretch (#279). Done even on a
        // fresh baseline, so a restart cannot keep a stretch the pack has already left.
        if b.percent < HIGH_SOC_RESET {
            self.state.high_ac_s = 0.0;
        }

        if self.state.last_seen == 0 || self.fresh {
            self.fresh = false;
            self.baseline(b, now, day, on_ac);
            return;
        }

        if now < self.state.last_seen {
            // The clock stepped back: start over from here instead of skipping until it catches up.
            self.baseline(b, now, day, on_ac);
            return;
        }
        let dt = now.saturating_sub(self.state.last_seen) as f64;
        if dt < MIN_INTERVAL_S as f64 {
            return;
        }

        let mut energy: Option<f64> = None;
        let mut covered = 0.0;
        let reset = counter_reset(self.state.last_acc_e, b.acc_energy)
            || counter_reset(self.state.last_acc_n, b.acc_count)
            || counter_reset(self.state.last_acc_p, b.acc_power);
        if reset {
            self.state.reset_gaps += 1;
        } else if dt <= MAX_GAP_S as f64 && on_ac {
            (energy, covered) = self.interval_energy(b, dt);
        }

        if dt <= MAX_GAP_S as f64 && !reset {
            let bucket = self.state.days.entry(day.clone()).or_default();
            if on_ac {
                self.state.ac_s += dt;
                bucket.ac_s += dt;
                self.state.high_soc_s += calendar_stress(b.percent, b.temp_c, dt);
                if b.percent >= HIGH_SOC_ON {
                    self.state.high_ac_s += dt;
                }
            } else {
                self.state.batt_s += dt;
                bucket.batt_s += dt;
            }
            if let Some(e) = energy.filter(|e| *e > 0.0 && plausible(*e, covered)) {
                self.state.energy_wh += e;
                self.state.energy_s += covered;
                bucket.energy_wh += e;
            }
            bucket.cycles = b.cycles.or(bucket.cycles);
        }

        let changed_source = self.state.last_on_ac != on_ac;
        let changed_day = day != crate::history::local_date(self.state.last_seen);
        self.state.last_seen = now;
        self.state.last_acc_e = b.acc_energy;
        self.state.last_acc_p = b.acc_power;
        self.state.last_acc_n = b.acc_count;
        self.state.last_on_ac = on_ac;
        self.state.samples += 1;
        self.dirty = true;
        if changed_source || changed_day {
            let _ = self.save();
        } else {
            self.maybe_save();
        }
    }

    /// Starts the totals over for a new pack: energy, time, stress and day history go, and the
    /// start date becomes `now`. Design values stay until the new pack reports its own.
    pub fn reset(&mut self, now: u64) {
        let old = std::mem::take(&mut self.state);
        self.state = State {
            version: old.version,
            first_seen: now,
            design_mah: old.design_mah,
            design_mv: old.design_mv,
            design_cycles: old.design_cycles,
            seen_acc_energy: old.seen_acc_energy,
            ..State::default()
        };
        self.dirty = true;
        let _ = self.save();
    }

    fn baseline(&mut self, b: &Battery, now: u64, day: String, on_ac: bool) {
        self.state.last_seen = now;
        self.state.last_acc_e = b.acc_energy;
        self.state.last_acc_p = b.acc_power;
        self.state.last_acc_n = b.acc_count;
        self.state.last_on_ac = on_ac;
        self.state.samples += 1;
        self.state.days.entry(day).or_default().cycles = b.cycles;
        self.dirty = true;
        let _ = self.save();
    }

    /// Energy for the interval, using the controller's batch count to decide how much time the
    /// counter delta actually covers (the same rule as the standalone tracker).
    fn interval_energy(&self, b: &Battery, dt: f64) -> (Option<f64>, f64) {
        let (Some(ae), Some(be)) = (self.state.last_acc_e, b.acc_energy) else {
            return fallback(b, dt);
        };
        let de = be.saturating_sub(ae) as f64;
        let dn = match (self.state.last_acc_n, b.acc_count) {
            (Some(an), Some(bn)) => bn.saturating_sub(an) as f64,
            _ => 0.0,
        };
        let dp = match (self.state.last_acc_p, b.acc_power) {
            (Some(ap), Some(bp)) => bp.saturating_sub(ap) as f64,
            _ => 0.0,
        };
        if de <= 0.0 || dn <= 0.0 {
            return fallback(b, dt);
        }
        if dn > dt * 1.2 && dp > 0.0 {
            // The counter also covers older time: use the average power over its batch instead.
            // Assumes acc_power accumulates milliwatts per batch sample (not confirmed on hardware).
            (Some(dp / dn / 1000.0 * (dt / 3600.0)), dt)
        } else if dn < dt * 0.8 {
            // The Mac slept: count only the energy the controller actually accumulated.
            (Some(de / 1_000_000.0), dn.min(dt))
        } else {
            (Some(de / 1_000_000.0), dt)
        }
    }

    fn maybe_save(&mut self) {
        if self.dirty && self.saved.elapsed() >= SAVE_EVERY {
            let _ = self.save();
        }
    }

    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty || self.keep_file {
            return Ok(());
        }
        self.trim();
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        crate::history::replace_file(
            &self.path.with_extension("json.tmp"),
            &self.path,
            &serde_json::to_vec(&self.state).map_err(io::Error::other)?,
        )?;
        self.saved = Instant::now();
        self.dirty = false;
        Ok(())
    }

    fn trim(&mut self) {
        while self.state.days.len() > KEEP_DAYS {
            let first = self.state.days.keys().next().cloned();
            match first {
                Some(k) => {
                    self.state.days.remove(&k);
                }
                None => break,
            }
        }
    }

    pub fn report(&self, now: u64) -> Option<Report> {
        if self.state.samples == 0 {
            return None;
        }
        let design_mah = if self.state.design_mah > 0 { self.state.design_mah } else { 4629 };
        let capacity_source = if self.state.design_mah > 0 { "pack" } else { "fallback" };
        let cycles_source = if self.state.design_cycles > 0 { "pack" } else { "fallback" };
        let voltage = design_voltage_v(self.state.design_mv);
        let design_v = voltage.unwrap_or(DESIGN_VOLTAGE_V);
        let design_wh = design_mah as f64 / 1000.0 * design_v;
        let design_cycles = if self.state.design_cycles > 0 { self.state.design_cycles } else { DESIGN_CYCLES_FALLBACK };
        let (avoided, calendar) = band(self.state.energy_wh, design_wh, self.state.high_soc_s, design_cycles as f64);
        let saved_low = avoided[0] - calendar[0];
        let saved_high = avoided[2] - calendar[2];
        let net_central = avoided[1] - calendar[1];
        let ac_hours = self.state.ac_s / 3600.0;
        // Average AC hours per day over the days observed, so the 30-day figure follows real use.
        let (observed, ac_s) =
            self.state.days.values().filter(|d| d.ac_s + d.batt_s > 0.0).fold((0usize, 0.0), |(n, s), d| (n + 1, s + d.ac_s));
        let ac_hours_per_day = if observed > 0 { ac_s / 3600.0 / observed as f64 } else { 0.0 };
        let per_30d = if ac_hours > 0.0 { net_central / ac_hours * ac_hours_per_day * 30.0 } else { 0.0 };
        let energy_hours = self.state.energy_s / 3600.0;
        let avg_ac_w = if energy_hours > 0.0 { self.state.energy_wh / energy_hours } else { 0.0 };
        let today = self.state.days.get(&crate::history::local_date(now));
        let today_saved = today.map_or(0.0, |d| if design_wh > 0.0 { d.energy_wh / design_wh } else { 0.0 });
        Some(Report {
            actual_cycles: self.state.actual_cycles,
            design_cycles,
            used_pct: 100.0 * self.state.actual_cycles as f32 / design_cycles.max(1) as f32,
            saved_cycles: (saved_low + saved_high) / 2.0,
            saved_low,
            saved_high,
            avoided_cycles: avoided[1],
            avoided_low: avoided[0],
            avoided_high: avoided[2],
            calendar_cycles: calendar[1],
            calendar_low: calendar[2],
            calendar_high: calendar[0],
            design_voltage_v: design_v,
            voltage_source: if voltage.is_some() { "pack" } else { "fallback" }.into(),
            energy_wh: self.state.energy_wh,
            ac_hours,
            high_ac_s: self.state.high_ac_s,
            ac_hours_per_day,
            avg_ac_w,
            per_30d,
            today_saved,
            tracked_days: now.saturating_sub(self.state.first_seen) as f64 / 86400.0,
            since: crate::history::local_date(self.state.first_seen),
            samples: self.state.samples,
            reset_gaps: self.state.reset_gaps,
            design_mah,
            capacity_source: capacity_source.into(),
            cycles_source: cycles_source.into(),
            energy_measured: self.state.seen_acc_energy,
        })
    }
}

/// A one-page, self-contained HTML record of the battery figures: no scripts, fonts, images or
/// links, so it prints the same anywhere. `health` is the pack's full-charge capacity against its
/// design capacity (not macOS's smoothed Maximum Capacity).
pub fn report_html(r: &Report, health: Option<f32>, today: &str) -> String {
    let full_mah = health.map(|h| f64::from(r.design_mah) * f64::from(h) / 100.0);
    let row = |k: &str, v: String| format!("<tr><th>{k}</th><td>{v}</td></tr>");
    let cycles_note = if r.capacity_source == "fallback" || r.cycles_source == "fallback" { " (estimated)" } else { "" };
    let mut rows = vec![
        row("Health", health.map_or("not reported".into(), |h| format!("{h:.0}%"))),
        row("Cycles used", format!("{} of {}{cycles_note}", r.actual_cycles, r.design_cycles)),
        row("Rated life used", format!("{:.1}%", r.used_pct)),
        row("Design capacity", format!("{} mAh ({})", r.design_mah, r.capacity_source)),
        row("Full charge capacity", full_mah.map_or("not reported".into(), |m| format!("{m:.0} mAh"))),
        row("Calendar wear at high charge", format!("{:.0} to {:.0} cycles", r.calendar_low, r.calendar_high)),
    ];
    rows.push(if r.energy_measured {
        row(
            "Cycles avoided on AC",
            format!("{:.0} to {:.0} (net of calendar wear: {:.0} to {:.0})", r.avoided_low, r.avoided_high, r.saved_low, r.saved_high),
        )
    } else {
        row("Cycles avoided on AC", "not measured on this platform".into())
    });
    rows.push(row("First record", r.since.clone()));
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>Battery report {today}</title>\
<style>@page{{size:A4;margin:18mm}}body{{font:14px -apple-system,Helvetica,Arial,sans-serif;color:#111;max-width:720px;margin:24px auto}}\
h1{{font-size:22px;margin:0 0 4px}}p{{color:#555;margin:4px 0 16px}}table{{width:100%;border-collapse:collapse}}\
th,td{{text-align:left;padding:8px 6px;border-bottom:1px solid #ddd;vertical-align:top}}th{{width:40%;font-weight:600}}\
.note{{font-size:12px;color:#555;margin-top:16px}}</style></head><body>\
<h1>Battery report</h1><p>Generated {today} by Top Frame. Estimates use this Mac's own counters since {since}.</p>\
<table>{rows}</table>\
<p class=\"note\">Cycle and wear estimates are models: the band is the spread the model supports, and a negative saving is a real result, \
not a bug. Values marked estimated use a built-in fallback because the battery did not report them.</p></body></html>\n",
        since = r.since,
        rows = rows.concat(),
    )
}

fn counter_reset(prev: Option<u64>, now: Option<u64>) -> bool {
    matches!((prev, now), (Some(a), Some(b)) if b < a)
}

fn fallback(b: &Battery, dt: f64) -> (Option<f64>, f64) {
    // Only trust an instantaneous reading across a short gap.
    if dt <= 900.0 {
        if let Some(mw) = b.sys_mw {
            return (Some(mw as f64 / 1000.0 * (dt / 3600.0)), dt);
        }
    }
    (None, 0.0)
}

fn plausible(wh: f64, covered_s: f64) -> bool {
    covered_s > 0.0 && wh * 3600.0 / covered_s <= 250.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000;

    fn batt(acc_e: Option<u64>, acc_p: Option<u64>, acc_n: Option<u64>, on_ac: bool) -> Battery {
        Battery {
            percent: 80.0,
            plugged: on_ac,
            amperage_ma: Some(if on_ac { 0 } else { -2000 }),
            on_ac,
            design_mah: Some(4629),
            design_cycles: Some(1000),
            cycles: Some(64),
            acc_energy: acc_e,
            acc_power: acc_p,
            acc_count: acc_n,
            sys_mw: Some(15_000),
            ..Battery::default()
        }
    }

    fn tracker(tag: &str) -> Tracker {
        let dir = std::env::temp_dir().join(format!("topframe-cycles-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Tracker::new(&dir)
    }

    #[test]
    fn ac_energy_is_converted_to_saved_cycles() {
        let mut t = tracker("ac");
        // 15 W for 300 s = 1.25 Wh per interval, two intervals = 2.5 Wh.
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(11_250_000), Some(154_500_000), Some(1300), true), T0 + 300);
        t.observe(&batt(Some(12_500_000), Some(159_000_000), Some(1600), true), T0 + 600);
        let r = t.report(T0 + 600).unwrap();
        assert!((r.energy_wh - 2.5).abs() < 1e-6, "{}", r.energy_wh);
        assert!((r.avoided_cycles - 2.5 / 53.6).abs() < 1e-4);
        // At 80 % SoC for 600 s the calendar term is small but real; the midpoint sits below avoided.
        assert!(r.saved_cycles < r.avoided_cycles && r.saved_cycles > r.avoided_cycles - 0.01);
        assert!((r.avg_ac_w - 15.0).abs() < 0.01);
        assert!((r.ac_hours - 600.0 / 3600.0).abs() < 0.01);
    }

    #[test]
    fn reset_gap_is_not_invented() {
        let mut t = tracker("reset");
        t.observe(&batt(Some(38_000_000), Some(1_000_000), Some(10_000), true), T0);
        t.observe(&batt(Some(100_000), Some(10_000), Some(100), true), T0 + 6 * 3600);
        let r = t.report(T0 + 6 * 3600).unwrap();
        assert_eq!(r.energy_wh, 0.0);
        assert_eq!(r.ac_hours, 0.0);
        assert_eq!(r.reset_gaps, 1);
    }

    #[test]
    fn plugged_but_discharging_is_battery_time() {
        let mut t = tracker("discharge");
        t.observe(&batt(Some(10_000_000), Some(1_000_000), Some(100), false), T0);
        t.observe(&batt(Some(10_000_000), Some(1_000_000), Some(200), false), T0 + 300);
        let r = t.report(T0 + 300).unwrap();
        assert_eq!(r.energy_wh, 0.0);
        assert_eq!(r.ac_hours, 0.0);
    }

    #[test]
    fn totals_survive_a_restart() {
        let mut t = tracker("persist");
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(11_250_000), Some(154_500_000), Some(1300), true), T0 + 300);
        t.save().unwrap();
        let path = t.path().to_path_buf();
        drop(t);
        let dir = path.parent().unwrap();
        let again = Tracker::new(dir);
        let r = again.report(T0 + 300).unwrap();
        assert!((r.energy_wh - 1.25).abs() < 1e-6);
        assert_eq!(r.samples, 2);
    }

    #[test]
    fn a_launch_does_not_credit_the_gap() {
        let mut t = tracker("gap");
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(11_250_000), Some(154_500_000), Some(1300), true), T0 + 300);
        t.save().unwrap();
        let dir = t.path().parent().unwrap().to_path_buf();
        drop(t);
        let mut again = Tracker::new(&dir);
        again.observe(&batt(Some(20_000_000), Some(300_000_000), Some(3000), true), T0 + 3600);
        let r = again.report(T0 + 3600).unwrap();
        assert!((r.energy_wh - 1.25).abs() < 1e-6, "{}", r.energy_wh);
    }

    #[test]
    fn calendar_stress_is_zero_at_or_below_half_and_doubles_every_9c() {
        assert_eq!(calendar_stress(50.0, None, 3600.0), 0.0);
        assert_eq!(calendar_stress(20.0, Some(40.0), 3600.0), 0.0);
        assert!((calendar_stress(100.0, None, 1000.0) - 1000.0).abs() < 1e-9);
        assert!((calendar_stress(100.0, Some(34.0), 1000.0) - 2000.0).abs() < 1e-9);
        assert!(calendar_stress(100.0, None, 1.0) > calendar_stress(75.0, None, 1.0));
    }

    #[test]
    fn one_year_at_full_charge_costs_the_stated_calendar_life() {
        // Central: 5 y to end of life at 50 %, 3x at 100 % → 2/5 of life → 400 cycle-equivalents
        // of a 1000-cycle pack. The least and most wear cases bracket it.
        let year = SECS_PER_YEAR;
        let c = calendar_cycles(year, 1, 1000.0);
        assert!((c - 400.0).abs() < 1e-6, "{c}");
        assert!((calendar_cycles(year, 0, 1000.0) - 750.0).abs() < 1e-6);
        assert!((calendar_cycles(year, 2, 1000.0) - 1000.0 / 6.0).abs() < 1e-6);
    }

    #[test]
    fn band_brackets_the_central_estimate() {
        // One full 53.6 Wh cycle avoided, no calendar stress: the band is exactly ±20 %.
        let (avoided, calendar) = band(53.6, 53.6, 0.0, 1000.0);
        assert_eq!(calendar, [0.0, 0.0, 0.0]);
        assert!((avoided[0] - 0.8).abs() < 1e-12 && (avoided[2] - 1.2).abs() < 1e-12);
    }

    #[test]
    fn calendar_wear_can_exceed_avoided_wear_and_the_band_goes_negative() {
        // 1 Wh avoided, but a whole year at 100 % on AC: net is far below zero and is not clamped.
        let (avoided, calendar) = band(1.0, 53.6, SECS_PER_YEAR, 1000.0);
        let saved_low = avoided[0] - calendar[0];
        let saved_high = avoided[2] - calendar[2];
        assert!(saved_low < saved_high && saved_high < 0.0, "{saved_low} {saved_high}");
        assert!((saved_low - (0.8 / 53.6 - 750.0)).abs() < 1e-6, "{saved_low}");
        assert!((saved_high - (1.2 / 53.6 - 1000.0 / 6.0)).abs() < 1e-6, "{saved_high}");
    }

    #[test]
    fn design_voltage_comes_from_the_pack_or_falls_back() {
        assert_eq!(design_voltage_v(0), None);
        assert_eq!(design_voltage_v(999_999), None);
        assert!((design_voltage_v(11_400).unwrap() - 11.4).abs() < 1e-12);
        let mut t = tracker("voltage");
        t.observe(&batt(Some(10_000_000), Some(1_000_000), Some(100), true), T0);
        assert_eq!(t.report(T0).unwrap().voltage_source, "fallback");
        let mut b = batt(Some(10_000_000), Some(1_000_000), Some(100), true);
        b.design_mv = Some(11_400);
        t.observe(&b, T0 + 1);
        let r = t.report(T0 + 1).unwrap();
        assert_eq!(r.voltage_source, "pack");
        assert!((r.design_voltage_v - 11.4).abs() < 1e-12);
    }

    #[test]
    fn calendar_stress_accrues_only_on_ac_above_half_charge() {
        let mut t = tracker("stress");
        let mut hi = batt(Some(10_000_000), Some(150_000_000), Some(1000), true);
        hi.percent = 100.0;
        t.observe(&hi, T0);
        let mut hi2 = batt(Some(11_250_000), Some(154_500_000), Some(1300), true);
        hi2.percent = 100.0;
        t.observe(&hi2, T0 + 300);
        assert!((t.state.high_soc_s - 300.0).abs() < 1e-9, "{}", t.state.high_soc_s);
        let mut bat = batt(Some(11_250_000), Some(154_500_000), Some(1300), false);
        bat.percent = 100.0;
        t.observe(&bat, T0 + 600);
        assert!((t.state.high_soc_s - 300.0).abs() < 1e-9);
    }

    #[test]
    fn per_30d_scales_the_central_net_by_measured_ac_hours() {
        let mut t = tracker("per30");
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(11_250_000), Some(154_500_000), Some(1300), true), T0 + 300);
        t.observe(&batt(Some(12_500_000), Some(159_000_000), Some(1600), true), T0 + 600);
        let r = t.report(T0 + 600).unwrap();
        // Single day of 600 s AC, so measured AC hours/day = 1/6 h and the 30-day figure is 30x net.
        assert!((r.ac_hours_per_day - 600.0 / 3600.0).abs() < 1e-9, "{}", r.ac_hours_per_day);
        assert!((r.per_30d - 30.0 * (r.avoided_cycles - r.calendar_cycles)).abs() < 1e-9);
    }

    #[test]
    fn interval_energy_picks_the_right_counter_for_each_case() {
        let mut t = tracker("interval");
        t.observe(&batt(Some(10_000_000), Some(0), Some(1000), true), T0);
        // (energy delta µWh, power delta, count delta, wall seconds) -> (expected Wh, covered seconds)
        let cases = [
            // Counts match the wall time: the energy counter is used as is.
            ((1_000_000, 0, 300, 300.0), (1.0, 300.0)),
            // The counter covers 600 s of a 300 s interval at 15 W: average power is used.
            ((0, 9_000_000, 600, 300.0), (1.25, 300.0)),
            // The Mac slept for most of the interval: only the 100 accumulated seconds count.
            ((2_000_000, 0, 100, 300.0), (2.0, 100.0)),
            // No energy progress: falls back to the instantaneous system power.
            ((0, 0, 300, 300.0), (1.25, 300.0)),
        ];
        for ((de, dp, dn, dt), (wh, covered)) in cases {
            let b = Battery {
                acc_energy: Some(10_000_000 + de),
                acc_power: Some(dp),
                acc_count: Some(1000 + dn),
                ..batt(None, None, None, true)
            };
            let (e, c) = t.interval_energy(&b, dt);
            assert!(e.is_some_and(|e| (e - wh).abs() < 1e-9) && (c - covered).abs() < 1e-9, "{e:?} {c}");
        }
    }

    #[test]
    fn unreadable_totals_are_moved_aside_not_overwritten() {
        let t = tracker("garbage");
        let path = t.path().to_path_buf();
        let garbage = b"{\"energy_wh\": \"not a number\"";
        fs::write(&path, garbage).unwrap();
        let dir = path.parent().unwrap().to_path_buf();
        drop(t);
        let mut t = Tracker::new(&dir);
        t.observe(&batt(Some(10_000_000), Some(1_000_000), Some(100), true), T0);
        assert_eq!(fs::read(path.with_extension("json.bad")).unwrap(), garbage);
        assert!(!t.keep_file);
    }

    #[test]
    fn reset_clears_totals_and_keeps_design_values() {
        let mut t = tracker("reset-pack");
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(11_250_000), Some(154_500_000), Some(1300), true), T0 + 300);
        assert!(t.report(T0 + 300).unwrap().energy_wh > 0.0);
        t.reset(T0 + 1000);
        assert_eq!(t.state.energy_wh, 0.0);
        assert_eq!(t.state.ac_s, 0.0);
        assert!(t.state.days.is_empty());
        assert_eq!(t.state.design_mah, 4629);
        assert_eq!(t.state.design_cycles, 1000);
        assert_eq!(t.state.first_seen, T0 + 1000);
        // The next reading rebaselines instead of crediting the time since the old pack.
        t.observe(&batt(Some(20_000_000), Some(300_000_000), Some(2000), true), T0 + 1100);
        let r = t.report(T0 + 1100).unwrap();
        assert_eq!(r.energy_wh, 0.0);
        assert_eq!(r.since, crate::history::local_date(T0 + 1000));
        assert_eq!(r.samples, 1);
    }

    #[test]
    fn missing_design_values_are_marked_as_fallbacks() {
        let mut t = tracker("fallback-labels");
        let mut b = batt(Some(10_000_000), Some(1_000_000), Some(100), true);
        b.design_mah = None;
        b.design_cycles = None;
        b.design_mv = None;
        t.observe(&b, T0);
        let r = t.report(T0).unwrap();
        assert_eq!((r.capacity_source.as_str(), r.cycles_source.as_str()), ("fallback", "fallback"));
        assert_eq!(r.design_mah, 4629);
        assert_eq!(r.voltage_source, "fallback");
        let mut b = batt(Some(10_000_000), Some(1_000_000), Some(100), true);
        b.design_mah = Some(5000);
        t.observe(&b, T0 + 1);
        let r = t.report(T0 + 1).unwrap();
        assert_eq!((r.capacity_source.as_str(), r.cycles_source.as_str()), ("pack", "pack"));
        assert_eq!(r.design_mah, 5000);
    }

    #[test]
    fn energy_is_marked_unmeasured_without_an_ac_counter() {
        let mut t = tracker("unmeasured");
        let mut b = batt(None, None, None, true);
        b.acc_energy = None;
        t.observe(&b, T0);
        t.observe(&batt(None, None, None, true), T0 + 300);
        assert!(!t.report(T0 + 300).unwrap().energy_measured);
        t.observe(&batt(Some(10_000_000), Some(1_000_000), Some(100), true), T0 + 600);
        assert!(t.report(T0 + 600).unwrap().energy_measured);
    }

    #[test]
    fn report_html_is_one_self_contained_page() {
        let mut t = tracker("html");
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(11_250_000), Some(154_500_000), Some(1300), true), T0 + 300);
        let r = t.report(T0 + 300).unwrap();
        let html = report_html(&r, Some(91.0), "2026-12-18");
        for bad in ["http", "<script", "<link", "<img", "src=", "@import", "url("] {
            assert!(!html.contains(bad), "contains {bad}");
        }
        assert!(html.contains("91%") && html.contains("Cycles used"));
        assert!(html.contains("@page") && html.contains(&r.since));
    }

    #[test]
    fn fast_readings_are_ignored() {
        let mut t = tracker("throttle");
        t.observe(&batt(Some(10_000_000), Some(150_000_000), Some(1000), true), T0);
        t.observe(&batt(Some(10_100_000), Some(150_100_000), Some(1010), true), T0 + 5);
        let r = t.report(T0 + 5).unwrap();
        assert_eq!(r.samples, 1);
        assert_eq!(r.energy_wh, 0.0);
    }

    #[test]
    fn high_soc_stretch_persists_and_ends_below_the_reset_level() {
        let mut t = tracker("highac");
        let mut hi = batt(Some(10_000_000), Some(150_000_000), Some(1000), true);
        hi.percent = 98.0;
        t.observe(&hi, T0); // baseline: no time counted yet
        let mut hi2 = batt(Some(11_250_000), Some(154_500_000), Some(1300), true);
        hi2.percent = 98.0;
        t.observe(&hi2, T0 + 300);
        assert!((t.report(T0 + 300).unwrap().high_ac_s - 300.0).abs() < 1e-9);
        // On AC but below 95%: it is not a "parked at full" stretch.
        let mut mid = batt(Some(12_500_000), Some(159_000_000), Some(1600), true);
        mid.percent = 92.0;
        t.observe(&mid, T0 + 600);
        assert!((t.report(T0 + 600).unwrap().high_ac_s - 300.0).abs() < 1e-9);
        // The count is persisted, so a restart cannot hide an existing stretch.
        t.save().unwrap();
        let dir = t.path().parent().unwrap().to_path_buf();
        drop(t);
        let mut again = Tracker::new(&dir);
        let mut hi3 = batt(Some(13_750_000), Some(163_500_000), Some(1900), true);
        hi3.percent = 97.0;
        again.observe(&hi3, T0 + 3600);
        assert!((again.report(T0 + 3600).unwrap().high_ac_s - 300.0).abs() < 1e-9);
        // Only a real dip below ~90% clears it.
        let mut low = batt(Some(14_000_000), Some(164_000_000), Some(1950), true);
        low.percent = 88.0;
        again.observe(&low, T0 + 3900);
        assert_eq!(again.report(T0 + 3900).unwrap().high_ac_s, 0.0);
    }
}
