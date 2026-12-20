//! Battery calibration: a log, a manual stamp and an optional reminder.
//!
//! A charge limit keeps the pack away from 100%, so the fuel gauge can drift. An occasional full
//! cycle — discharge to the floor, then one uninterrupted charge to 100% — keeps it honest. This
//! is optional: modern Macs manage battery health themselves, so the wording here never pushes it.
//!
//! The log is one JSONL file next to the other history files (the same append-only pattern as
//! `dvr.rs`). One row per completed cycle or manual stamp.

use crate::history;
use crate::iokit::Battery;
use serde::{Deserialize, Serialize};
use std::{fs, io, io::Write, path::Path};

/// File name, beside the app's other data files.
pub const FILE: &str = "battery_calibration.jsonl";
/// A discharge counts as "down to the floor" at or below this.
const LOW_PCT: f32 = 10.0;
/// A charge counts as full at or above this (macOS briefly reports 99% at the top).
const FULL_PCT: f32 = 99.0;
const DAY: u64 = 86_400;

/// One calibration. `start_pct`/`end_pct` are 0 when unknown (a manual stamp). `secs` is the
/// charge time, 0 when unknown; `cycles` is the pack's cycle count when the entry was written.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Entry {
    /// Local calendar date, `YYYY-MM-DD`.
    pub date: String,
    /// Unix seconds.
    pub ts: u64,
    pub start_pct: u32,
    pub end_pct: u32,
    pub cycles: Option<u32>,
    pub secs: u64,
    /// Recorded by hand ("I calibrated today") rather than detected.
    pub manual: bool,
    /// The Mac left the adapter (or the charge stopped) somewhere in the cycle.
    pub interrupted: bool,
}

fn rows(path: &Path) -> io::Result<Vec<Entry>> {
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(Vec::new());
    };
    Ok(text.lines().filter_map(|line| serde_json::from_str(line.trim()).ok()).collect())
}

fn append(dir: &Path, entry: &Entry) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut bytes = serde_json::to_vec(entry).map_err(io::Error::other)?;
    bytes.push(b'\n');
    let mut f = crate::platform::proc::with_mode(fs::OpenOptions::new().append(true).create(true), 0o600).open(dir.join(FILE))?;
    f.write_all(&bytes)
}

/// The whole log, oldest first.
pub fn history(dir: &Path) -> io::Result<Vec<Entry>> {
    rows(&dir.join(FILE))
}

/// The most recent entry, whatever wrote it.
pub fn last(dir: &Path) -> io::Result<Option<Entry>> {
    Ok(history(dir)?.into_iter().max_by_key(|e| e.ts))
}

/// Records "I calibrated today". The pack's start and end charge are not known from a stamp, so
/// they are left at 0; the date and the manual flag are the point.
pub fn stamp(dir: &Path, now: u64) -> io::Result<Entry> {
    let entry = Entry { date: history::local_date(now), ts: now, manual: true, ..Default::default() };
    append(dir, &entry)?;
    Ok(entry)
}

/// Whether a calibration is due. `days == 0` is off; nothing logged yet is due once a cadence is
/// chosen, so the first reminder is not silent until the app has seen a cycle.
pub fn due(last: Option<&Entry>, days: u32, now: u64) -> bool {
    if days == 0 {
        return false;
    }
    match last {
        None => true,
        Some(e) => now.saturating_sub(e.ts) >= u64::from(days) * DAY,
    }
}

/// The log as JSON (pretty) or CSV. CSV uses empty cells for unknown values.
pub fn export(entries: &[Entry], format: &str) -> Result<String, String> {
    match format {
        "csv" => {
            let mut out = String::from("date,ts,start_pct,end_pct,cycles,secs,manual,interrupted\n");
            for e in entries {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{}\n",
                    e.date,
                    e.ts,
                    e.start_pct,
                    e.end_pct,
                    e.cycles.map_or_else(String::new, |c| c.to_string()),
                    e.secs,
                    e.manual,
                    e.interrupted
                ));
            }
            Ok(out)
        }
        "json" => serde_json::to_string_pretty(entries).map_err(|e| e.to_string()),
        _ => Err("use JSON or CSV".into()),
    }
}

/// Wording for the reminder. Calibration is optional and modern Macs manage health themselves.
pub fn due_message(days: u32) -> String {
    format!(
        "For fuel-gauge accuracy, optional: it has been about {days} days. Run the pack down to the floor, then charge to 100% without unplugging. Lift the charge limit first. Modern Macs manage battery health on their own."
    )
}

/// Wording for the notification when a cycle was logged automatically.
pub fn done_message(e: &Entry) -> String {
    format!(
        "Full cycle logged: {}% to {}%{} in {}. This keeps the gauge honest; it does not change battery health.",
        e.start_pct,
        e.end_pct,
        if e.interrupted { " (interrupted)" } else { "" },
        duration_text(e.secs)
    )
}

fn duration_text(secs: u64) -> String {
    let minutes = secs / 60;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {} min", minutes / 60, minutes % 60)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Down,
    Charging,
}

/// Watches battery samples for a discharge to the floor followed by a full uninterrupted charge.
/// State is in memory only: a cycle that spans an app restart is missed, never guessed.
pub struct Tracker {
    phase: Phase,
    start_pct: u32,
    charge_at: u64,
    interrupted: bool,
}

impl Default for Tracker {
    fn default() -> Self {
        Self { phase: Phase::Idle, start_pct: 0, charge_at: 0, interrupted: false }
    }
}

impl Tracker {
    /// Feeds one battery sample. Appends and returns a completed entry when this sample finished
    /// a cycle; returns `None` otherwise.
    pub fn observe(&mut self, dir: &Path, b: &Battery, now: u64) -> Option<Entry> {
        let pct = b.percent;
        let floor = pct <= LOW_PCT && !b.charging;
        match self.phase {
            Phase::Idle => {
                if floor {
                    self.phase = Phase::Down;
                    self.start_pct = pct.round() as u32;
                    self.interrupted = false;
                }
            }
            Phase::Down => {
                if b.charging || b.on_ac {
                    self.phase = Phase::Charging;
                    self.charge_at = now;
                    self.interrupted = false;
                } else if pct < self.start_pct as f32 {
                    self.start_pct = pct.round() as u32;
                }
            }
            Phase::Charging => {
                // Leaving the adapter mid-charge is exactly what makes a calibration invalid.
                if !b.on_ac && !b.charging {
                    self.interrupted = true;
                }
                if pct >= FULL_PCT && (b.charging || b.full || b.on_ac) {
                    let entry = Entry {
                        date: history::local_date(now),
                        ts: now,
                        start_pct: self.start_pct,
                        end_pct: pct.round() as u32,
                        cycles: b.cycles,
                        secs: now.saturating_sub(self.charge_at),
                        manual: false,
                        interrupted: self.interrupted,
                    };
                    self.phase = Phase::Idle;
                    let _ = append(dir, &entry);
                    return Some(entry);
                }
                // Fell back to the floor off the adapter: this is a new discharge, not this cycle.
                if floor {
                    self.phase = Phase::Down;
                    self.start_pct = pct.round() as u32;
                    self.interrupted = false;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("topframe-calibration-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn batt(percent: f32, charging: bool, on_ac: bool) -> Battery {
        Battery { percent, charging, plugged: on_ac, on_ac, cycles: Some(64), ..Battery::default() }
    }

    const T0: u64 = 1_800_000_000;

    #[test]
    fn due_uses_the_cadence_and_is_off_at_zero() {
        let last = Entry { ts: T0, ..Default::default() };
        assert!(!due(Some(&last), 0, T0 + 10 * DAY), "0 days is off");
        assert!(!due(Some(&last), 90, T0 + 89 * DAY), "not yet");
        assert!(due(Some(&last), 90, T0 + 90 * DAY), "exactly due");
        assert!(due(Some(&last), 90, T0 + 200 * DAY));
        assert!(due(None, 90, T0), "never logged is due once a cadence is set");
        assert!(!due(None, 0, T0), "off stays off with no history");
    }

    #[test]
    fn log_round_trips_through_jsonl() {
        let d = dir("roundtrip");
        assert!(last(&d).unwrap().is_none(), "missing file reads as empty");
        let manual = stamp(&d, T0).unwrap();
        assert!(manual.manual && manual.date.len() == 10 && manual.end_pct == 0, "an unknown end is 0, like start");
        let auto = Entry {
            date: "2026-01-02".into(),
            ts: T0 + 100,
            start_pct: 3,
            end_pct: 100,
            cycles: Some(64),
            secs: 3600,
            ..Default::default()
        };
        append(&d, &auto).unwrap();
        let all = history(&d).unwrap();
        assert_eq!(all, vec![manual.clone(), auto.clone()]);
        assert_eq!(last(&d).unwrap().unwrap(), auto, "latest by timestamp");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn full_uninterrupted_cycle_is_logged() {
        let d = dir("cycle");
        let mut t = Tracker::default();
        assert!(t.observe(&d, &batt(8.0, false, false), T0).is_none(), "discharge begins");
        assert!(t.observe(&d, &batt(20.0, true, true), T0 + 600).is_none(), "charging begins");
        assert!(t.observe(&d, &batt(60.0, true, true), T0 + 1800).is_none());
        let e = t.observe(&d, &batt(100.0, true, true), T0 + 3600).expect("completed");
        assert_eq!((e.start_pct, e.end_pct, e.secs, e.interrupted), (8, 100, 3000, false));
        assert!(!e.manual && e.cycles == Some(64));
        assert_eq!(history(&d).unwrap().len(), 1);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unplugging_mid_charge_marks_it_interrupted() {
        let d = dir("interrupted");
        let mut t = Tracker::default();
        t.observe(&d, &batt(5.0, false, false), T0);
        t.observe(&d, &batt(30.0, true, true), T0 + 600);
        t.observe(&d, &batt(40.0, false, false), T0 + 900); // unplugged
        let e = t.observe(&d, &batt(100.0, true, true), T0 + 7200).expect("completed");
        assert!(e.interrupted);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn reaching_full_without_a_discharge_logs_nothing() {
        let d = dir("noop");
        let mut t = Tracker::default();
        t.observe(&d, &batt(80.0, true, true), T0);
        assert!(t.observe(&d, &batt(100.0, true, true), T0 + 600).is_none());
        assert!(history(&d).unwrap().is_empty());
        let _ = fs::remove_dir_all(&d); // the dir is never created when nothing was logged
    }

    #[test]
    fn export_writes_csv_and_json() {
        let e = Entry {
            date: "2026-01-02".into(),
            ts: T0,
            start_pct: 3,
            end_pct: 100,
            cycles: None,
            secs: 3600,
            manual: false,
            interrupted: true,
        };
        let csv = export(std::slice::from_ref(&e), "csv").unwrap();
        assert_eq!(csv.lines().count(), 2);
        assert_eq!(csv.lines().nth(1).unwrap(), "2026-01-02,1800000000,3,100,,3600,false,true");
        assert!(export(&[e], "json").unwrap().contains("\"end_pct\": 100"));
        assert!(export(&[], "xml").is_err());
    }
}
