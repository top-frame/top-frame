//! Timeline replay (#288): a read-only window over the samples the sampler already records, so
//! the dashboard can scrub to "what happened at 14:32" and see every gauge as it was.
//!
//! Off by default. While the setting (or the full DVR) is off, the sampler writes nothing and
//! this returns `enabled: false`. Reading is on demand and streaming: a query holds only the
//! requested window, never the whole history, and the recorder's own two-day retention is left
//! untouched.

use crate::{dvr, history};
use serde::Serialize;
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

const DAY: u64 = 86_400;
/// The recorder writes one bucket every 10 s and keeps two days, so a wide window is under 18 000
/// rows. The cap only stops a clock-skewed range from allocating without bound.
const MAX_SAMPLES: usize = 30_000;
/// Day files looked for in one query, however far back it asks.
const MAX_DAYS: u64 = 31;

#[derive(Serialize, Debug, Default)]
pub struct Window {
    pub enabled: bool,
    pub from: u64,
    pub to: u64,
    /// The DVR buckets as written: `ts`, cpu, gpu, mem, read/write, down/up, battery percent,
    /// temp and the anomaly `marks` — every gauge on each sample.
    pub samples: Vec<serde_json::Value>,
    /// Battery health and cycles beside the gauges. One row per local day (the DVR's own `battery`
    /// percent is already on each sample), so this is the slower health series.
    pub battery: Vec<serde_json::Value>,
}

/// The same file name the recorder writes. There is no shared helper to reuse, and keeping the
/// query independent of the writer's internals is worth the one line.
fn segment(dir: &Path, day: u64) -> PathBuf {
    dir.join(format!("dvr-{day}.jsonl"))
}

/// Samples whose `ts` is inside `[from, to]`, read line by line so a day file is never held whole.
fn samples(dir: &Path, from: u64, to: u64) -> std::io::Result<Vec<serde_json::Value>> {
    let mut out = Vec::new();
    // Only the newest days of an endless range: the recorder keeps two, so older ones are never there.
    let last = (to / DAY).min(history::unix_now() / DAY + 1);
    for day in (from / DAY).max(last.saturating_sub(MAX_DAYS))..=last {
        let file = match std::fs::File::open(segment(dir, day)) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for line in BufReader::new(file).lines() {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(line?.trim_end()) else { continue };
            if value["ts"].as_u64().is_some_and(|ts| (from..=to).contains(&ts)) {
                out.push(value);
                if out.len() >= MAX_SAMPLES {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

/// Battery-health rows whose local date is inside `[from, to]`. Dates are `YYYY-MM-DD`, so a plain
/// string comparison orders them; filtering through the value avoids reaching into `BatteryDay`.
fn battery(dir: &Path, from: u64, to: u64) -> std::io::Result<Vec<serde_json::Value>> {
    let (first, last) = (history::local_date(from), history::local_date(to));
    Ok(dvr::battery(dir)?
        .into_iter()
        .filter_map(|row| serde_json::to_value(row).ok())
        .filter(|row| row["date"].as_str().is_some_and(|date| first.as_str() <= date && date <= last.as_str()))
        .collect())
}

/// The requested window from explicit `from`/`to` seconds or a `minutes` lookback (default 60).
/// Ordered low to high, so a reversed range still answers.
pub fn range(from: Option<u64>, to: Option<u64>, minutes: Option<u64>, now: u64) -> (u64, u64) {
    let to = to.unwrap_or(now);
    let from = from.unwrap_or_else(|| to.saturating_sub(minutes.unwrap_or(60).clamp(1, 2880) * 60));
    (from.min(to), from.max(to))
}

/// The whole reply. When the feature is off nothing is read from disk: the caller gets an empty,
/// explicitly disabled window.
pub fn window(dir: &Path, from: u64, to: u64, enabled: bool) -> std::io::Result<Window> {
    if !enabled {
        return Ok(Window { from, to, ..Window::default() });
    }
    let (from, to) = (from.min(to), from.max(to));
    Ok(Window { enabled: true, from, to, samples: samples(dir, from, to)?, battery: battery(dir, from, to)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A per-test directory: the tests run in parallel, so a shared name would race.
    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("topframe-timeline-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn range_defaults_to_the_last_hour_and_is_ordered() {
        assert_eq!(range(None, None, None, 10_000), (6_400, 10_000));
        assert_eq!(range(Some(500), Some(100), None, 10_000), (100, 500), "a reversed range still answers");
        assert_eq!(range(None, None, Some(5), 1_000), (700, 1_000));
    }

    #[test]
    fn a_disabled_window_reads_nothing() {
        let dir = fixture("disabled");
        std::fs::write(segment(&dir, 0), b"{\"ts\":900,\"cpu\":10.0}\n").unwrap();
        let w = window(&dir, 800, 1_000, false).unwrap();
        assert!(!w.enabled);
        assert!(w.samples.is_empty() && w.battery.is_empty(), "off means no disk read and no data");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_range_query_returns_the_samples_and_battery_days_inside_it() {
        let dir = fixture("range");
        std::fs::write(segment(&dir, 0), b"{\"ts\":900,\"cpu\":10.0}\n{\"ts\":1000,\"cpu\":95.0}\n{\"ts\":200000,\"cpu\":1.0}\n").unwrap();
        let date = history::local_date(900);
        std::fs::write(dir.join("battery_history.jsonl"), format!("{{\"date\":\"{date}\",\"health\":91.0,\"cycles\":12}}\n")).unwrap();
        let w = window(&dir, 800, 1_000, true).unwrap();
        assert!(w.enabled);
        assert_eq!(w.samples.len(), 2, "the 200000 sample is outside the range");
        assert_eq!(w.samples[1]["cpu"], serde_json::json!(95.0));
        assert_eq!(w.battery.len(), 1);
        assert_eq!(w.battery[0]["health"], serde_json::json!(91.0));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
