//! Battery calibration detected from the battery's own readings: the pack runs down to 2% on
//! battery, then charges to 100% on the adapter without a break. Top Frame never discharges on
//! purpose; a run that happens to do this is logged, with the start charge, the cycle count and how
//! long it took. The log is a JSON line per run, next to the battery history.

use crate::{history, iokit::Battery};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

/// A run counts as bottomed once the pack reaches this charge on battery.
pub const BOTTOM_PCT: f32 = 2.0;
/// Readings further apart than this (asleep, app closed) break the run: time not seen is not counted.
const MAX_GAP_S: u64 = 600;
const FILE: &str = "battery_calibrations.jsonl";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    /// On battery since `since`, from `start` %. `bottomed` once it has reached `BOTTOM_PCT`.
    Draining { start: f32, since: u64, bottomed: bool },
    /// Charging on the adapter after a bottomed discharge that began at `start` % at `since`.
    Charging { start: f32, since: u64 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Watch {
    pub stage: Stage,
    /// Unix seconds of the last reading, for the gap rule.
    pub last: u64,
}

/// One logged calibration: when it finished, the charge it started from, the cycle count then, and
/// the minutes from the start of the discharge to the full charge.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub ts: u64,
    pub start_pct: f32,
    pub cycles: Option<u32>,
    pub minutes: u64,
}

/// One reading of the state machine. Returns the next state and, when this reading completes a run,
/// the entry to log. Any break (back on battery while charging, plugged in before the bottom,
/// a gap in readings) restarts the watch rather than counting the run.
pub fn step(w: Watch, now: u64, b: &Battery) -> (Watch, Option<Entry>) {
    let gap = w.last != 0 && (now < w.last || now - w.last > MAX_GAP_S);
    let stage = if gap { Stage::Idle } else { w.stage };
    let keep = |stage| (Watch { stage, last: now }, None);
    let unplugged = |now: u64| Stage::Draining { start: b.percent, since: now, bottomed: false };
    match stage {
        Stage::Idle => keep(if b.on_ac { Stage::Idle } else { unplugged(now) }),
        Stage::Draining { start, since, bottomed } if b.on_ac => {
            keep(if bottomed { Stage::Charging { start, since } } else { Stage::Idle })
        }
        Stage::Draining { start, since, bottomed } => keep(Stage::Draining { start, since, bottomed: bottomed || b.percent <= BOTTOM_PCT }),
        Stage::Charging { .. } if !b.on_ac => keep(unplugged(now)),
        Stage::Charging { start, since } if b.percent >= 100.0 || b.full => (
            Watch { stage: Stage::Idle, last: now },
            Some(Entry { ts: now, start_pct: start, cycles: b.cycles, minutes: now.saturating_sub(since) / 60 }),
        ),
        Stage::Charging { start, since } => keep(Stage::Charging { start, since }),
    }
}

/// Appends one run to the log in `dir`.
pub fn append(dir: &Path, e: &Entry) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut line = serde_json::to_vec(e)?;
    line.push(b'\n');
    let mut f = crate::platform::proc::with_mode(OpenOptions::new().append(true).create(true), 0o600).open(dir.join(FILE))?;
    f.write_all(&line)
}

/// Every logged run, oldest first. A missing file is an empty log; a bad line is skipped.
pub fn log(dir: &Path) -> Vec<Entry> {
    let text = fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The log as CSV, for a spreadsheet or the record.
pub fn csv(entries: &[Entry]) -> String {
    use std::fmt::Write as _;
    let mut out = String::from("date,start_percent,cycles,minutes\n");
    for e in entries {
        let cycles = e.cycles.map_or(String::new(), |c| c.to_string());
        let _ = writeln!(out, "{},{},{},{}", history::local_date(e.ts), e.start_pct, cycles, e.minutes);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pct: f32, on_ac: bool) -> Battery {
        Battery { percent: pct, on_ac, cycles: Some(120), ..Battery::default() }
    }

    /// Feeds readings one minute apart from `t0`; returns the watch and every entry logged.
    fn run(w: &mut Watch, t0: u64, readings: &[Battery]) -> Vec<Entry> {
        let mut done = Vec::new();
        for (i, b) in readings.iter().enumerate() {
            let (next, e) = step(*w, t0 + 60 * i as u64, b);
            *w = next;
            done.extend(e);
        }
        done
    }

    #[test]
    fn a_full_run_is_logged_with_start_cycles_and_duration() {
        let mut w = Watch::default();
        // Plugged in at 100, unplugged, down to 2 %, plugged in, up to 100 over the next readings.
        let mut seq = vec![at(100.0, true), at(99.0, false), at(50.0, false), at(2.0, false)];
        seq.extend([at(3.0, true), at(40.0, true), at(100.0, true)]);
        let done = run(&mut w, 1_000_000, &seq);
        assert_eq!(done.len(), 1);
        let e = &done[0];
        // The discharge began at the second reading (minute 1) and the charge completed at minute 6.
        assert_eq!((e.start_pct, e.cycles, e.minutes), (99.0, Some(120), 5), "{e:?}");
        assert_eq!(w.stage, Stage::Idle, "after logging the watch waits for the next run");
    }

    #[test]
    fn a_plug_in_before_the_bottom_is_not_a_calibration() {
        let mut w = Watch::default();
        let done = run(&mut w, 1_000_000, &[at(100.0, true), at(60.0, false), at(30.0, true), at(100.0, true)]);
        assert!(done.is_empty());
        assert_eq!(w.stage, Stage::Idle);
    }

    #[test]
    fn unplugging_while_charging_breaks_the_run_and_starts_a_new_discharge() {
        let mut w = Watch::default();
        let done = run(&mut w, 1_000_000, &[at(50.0, false), at(2.0, false), at(20.0, true), at(40.0, false)]);
        assert!(done.is_empty());
        assert_eq!(w.stage, Stage::Draining { start: 40.0, since: 1_000_000 + 180, bottomed: false });
    }

    #[test]
    fn a_gap_in_readings_restarts_the_watch() {
        let mut w = Watch::default();
        run(&mut w, 1_000_000, &[at(50.0, false), at(2.0, false)]);
        // Asleep or quit for an hour: the time between is not counted, so the run does not complete.
        let (next, e) = step(w, 1_000_000 + 3600, &at(100.0, true));
        assert!(e.is_none());
        assert_eq!(next.stage, Stage::Idle);
    }

    #[test]
    fn the_log_round_trips_and_exports_csv() {
        let dir = std::env::temp_dir().join(format!("topframe-calibration-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert!(log(&dir).is_empty());
        let e = Entry { ts: 1_800_000_000, start_pct: 98.0, cycles: None, minutes: 355 };
        append(&dir, &e).unwrap();
        append(&dir, &e).unwrap();
        assert_eq!(log(&dir), vec![e.clone(), e.clone()]);
        let text = csv(&[e]);
        assert!(text.starts_with("date,start_percent,cycles,minutes\n"));
        assert!(text.trim_end().ends_with(",98,,355"), "{text}");
        let _ = fs::remove_dir_all(&dir);
    }
}
