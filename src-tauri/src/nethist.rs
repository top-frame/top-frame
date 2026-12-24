//! Per-app network bandwidth history (F32): where each app's traffic went over time.
//!
//! `netmon` already answers "who is using the network right now" from a rolling window of
//! `nettop` readings. This module keeps the past: every time `netmon` reports and the feature is
//! on, one compact sample is appended — the timestamp and up to `TOP_N` apps by bytes, the tail
//! collapsed into "other". Fixed resolution of one sample a minute (a faster caller is
//! downsampled) and a rolling `KEEP_DAYS` window, so the file cannot grow without bound.
//!
//! Off by default (`net_apps_history`), and tied to the live per-app monitor: a sample is only
//! written when `netmon` reports, so with the monitor off nothing is written and no file is ever
//! created. The append is one line and the periodic compaction happens at most once a day, never
//! on the hot path.

use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::sync::Mutex;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;
const MINUTE: u64 = 60;

/// Apps kept per sample before the tail is collapsed into "other".
pub const TOP_N: usize = 8;
/// Rolling retention, in days.
pub const KEEP_DAYS: u64 = 7;
/// The store's file name, in the app data dir.
pub const FILE: &str = "net_apps_history.jsonl";

/// One app's traffic in a sample. Short keys keep the on-disk line compact.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AppBytes {
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "s")]
    pub sent: u64,
    #[serde(rename = "r")]
    pub received: u64,
}

/// One persisted sample: `{"ts":…,"apps":[{"n":"Safari","s":…,"r":…}]}`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sample {
    pub ts: u64,
    pub apps: Vec<AppBytes>,
}

/// Merges duplicate names (helper processes of one app), names an unnamed row "unknown", ranks by
/// bytes and collapses everything past `n` into a single "other" row. The one place both the
/// stored sample and the hourly buckets are shaped, so they stay the same.
fn rank(mut by: BTreeMap<String, (u64, u64)>, n: usize) -> Vec<AppBytes> {
    // Stored samples carry an "other" row of their own: it joins this one instead of making a second.
    let other = by.remove("other");
    let mut v: Vec<AppBytes> = by.into_iter().map(|(name, (sent, received))| AppBytes { name, sent, received }).collect();
    v.sort_by(|a, b| (b.sent + b.received).cmp(&(a.sent + a.received)).then_with(|| a.name.cmp(&b.name)));
    if v.len() > n || other.is_some() {
        let tail = v.split_off(n.min(v.len()));
        let (sent, received) = tail.iter().fold(other.unwrap_or_default(), |(s, r), a| (s + a.sent, r + a.received));
        v.push(AppBytes { name: "other".into(), sent, received });
    }
    v
}

fn accumulate(by: &mut BTreeMap<String, (u64, u64)>, name: &str, sent: u64, received: u64) {
    let key = if name.trim().is_empty() { "unknown" } else { name };
    let e = by.entry(key.to_string()).or_default();
    (e.0, e.1) = (e.0 + sent, e.1 + received);
}

/// The sample a caller's per-app bytes become, before any disk I/O.
#[cfg(test)]
fn sample(now: u64, apps: &[(String, u64, u64)]) -> Sample {
    let mut by: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for (name, sent, received) in apps {
        accumulate(&mut by, name, *sent, *received);
    }
    Sample { ts: now, apps: rank(by, TOP_N) }
}

fn append(path: &Path, s: &Sample) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(s).map_err(io::Error::other)?;
    bytes.push(b'\n');
    let mut f = crate::platform::proc::with_mode(OpenOptions::new().append(true).create(true), 0o600).open(path)?;
    f.write_all(&bytes)
}

/// Drops lines older than the retention window, rewriting the file once (atomic, owner-only).
fn prune(path: &Path, now: u64) -> io::Result<()> {
    let cutoff = now.saturating_sub(KEEP_DAYS * DAY);
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut kept = String::with_capacity(text.len());
    for line in text.lines() {
        if serde_json::from_str::<Sample>(line).is_ok_and(|s| s.ts > cutoff) {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    if kept.len() == text.len() {
        return Ok(());
    }
    crate::history::replace_file(path, path, kept.as_bytes())
}

/// Keeps the one-sample-a-minute and once-a-day-compaction state between calls.
#[cfg(test)]
#[derive(Default)]
pub struct Recorder {
    last_minute: Option<u64>,
    pruned_day: Option<u64>,
}

#[cfg(test)]
impl Recorder {
    /// Appends a sample unless this minute already has one. A report with no traffic writes
    /// nothing (and does not consume the minute, so later traffic in it is still kept).
    pub fn record(&mut self, dir: &Path, now: u64, apps: &[(String, u64, u64)]) -> io::Result<bool> {
        let minute = now / MINUTE;
        if self.last_minute == Some(minute) {
            return Ok(false);
        }
        let s = sample(now, apps);
        if s.apps.is_empty() {
            return Ok(false);
        }
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let day = now / DAY;
        if self.pruned_day != Some(day) {
            self.pruned_day = Some(day);
            prune(&path, now)?;
        }
        append(&path, &s)?;
        self.last_minute = Some(minute);
        Ok(true)
    }
}

#[cfg(test)]
static RECORDER: Mutex<Recorder> = Mutex::new(Recorder { last_minute: None, pruned_day: None });

/// The app's one recorder. `enabled` is `net_apps_history`: off means nothing is written and, on
/// a fresh install, no file is created.
#[cfg(test)]
pub fn record(dir: &Path, now: u64, apps: &[(String, u64, u64)], enabled: bool) -> io::Result<()> {
    if !enabled {
        return Ok(());
    }
    let mut r = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    r.record(dir, now, apps).map(|_| ())
}

/// Accumulates non-overlapping byte deltas into the current minute and writes one sample when
/// the minute rolls over. The live monitor reports differences between consecutive process
/// counter snapshots, so these sums are the actual traffic of that minute instead of a sampled
/// rolling-window rate (Astra A1 F12 / A2 F11).
#[derive(Default)]
pub struct MinuteAcc {
    minute: Option<u64>,
    by: BTreeMap<String, (u64, u64)>,
    pruned_day: Option<u64>,
}

impl MinuteAcc {
    /// Adds this report's per-app bytes. A finished minute is written as its own sample, stamped
    /// at the start of that minute.
    pub fn add(&mut self, dir: &Path, now: u64, apps: &[(String, u64, u64)]) -> io::Result<()> {
        let minute = now / MINUTE;
        if self.minute.is_some_and(|m| m != minute) {
            let done = self.minute.take();
            let mut by = std::mem::take(&mut self.by);
            if let Some(m) = done {
                by.retain(|_, (s, r)| *s + *r > 0);
                if !by.is_empty() {
                    self.write(dir, m * MINUTE, &mut by)?;
                }
            }
        }
        self.minute = Some(minute);
        for (name, sent, received) in apps {
            if *sent > 0 || *received > 0 {
                accumulate(&mut self.by, name, *sent, *received);
            }
        }
        Ok(())
    }

    fn write(&mut self, dir: &Path, ts: u64, by: &mut BTreeMap<String, (u64, u64)>) -> io::Result<()> {
        let apps = rank(std::mem::take(by), TOP_N);
        if apps.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let day = ts / DAY;
        if self.pruned_day != Some(day) {
            self.pruned_day = Some(day);
            prune(&path, ts)?;
        }
        append(&path, &Sample { ts, apps })
    }
}

// ---------------------------------------------------------------- query

/// One app's totals, long keys for the RPC reply (the stored sample stays short).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AppUse {
    pub name: String,
    pub sent: u64,
    pub received: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Bucket {
    /// Start of the hour, unix seconds.
    pub ts: u64,
    pub sent: u64,
    pub received: u64,
    /// Apps seen that hour, top by total, tail collapsed into "other".
    pub apps: Vec<AppUse>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct History {
    pub enabled: bool,
    /// Hours requested (clamped to the retention window).
    pub hours: u64,
    pub from: u64,
    pub to: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buckets: Vec<Bucket>,
    /// Apps over the whole window, top by total.
    pub apps: Vec<AppUse>,
    pub sent: u64,
    pub received: u64,
}

/// Hourly buckets for the last `hours`, top apps and totals. An empty store (or the feature off)
/// is an empty result, never an error.
pub fn history(dir: &Path, now: u64, hours: u64, enabled: bool) -> io::Result<History> {
    let hours = hours.clamp(1, KEEP_DAYS * 24);
    let from = now.saturating_sub(hours * HOUR);
    let mut out = History { enabled, hours, from, to: now, buckets: Vec::new(), apps: Vec::new(), sent: 0, received: 0 };
    if !enabled {
        return Ok(out);
    }
    let text = match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    let mut total: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut by_hour: BTreeMap<u64, BTreeMap<String, (u64, u64)>> = BTreeMap::new();
    for line in text.lines() {
        let Ok(s) = serde_json::from_str::<Sample>(line) else { continue };
        if s.ts < from || s.ts > now {
            continue;
        }
        let hour = s.ts / HOUR * HOUR;
        for a in &s.apps {
            accumulate(&mut total, &a.name, a.sent, a.received);
            accumulate(by_hour.entry(hour).or_default(), &a.name, a.sent, a.received);
        }
    }
    for (ts, by) in by_hour {
        let apps = rank(by, TOP_N).into_iter().map(|a| AppUse { name: a.name, sent: a.sent, received: a.received }).collect::<Vec<_>>();
        let (sent, received) = apps.iter().fold((0u64, 0u64), |(s, r), a| (s + a.sent, r + a.received));
        out.buckets.push(Bucket { ts, sent, received, apps });
    }
    out.apps = rank(total, TOP_N).into_iter().map(|a| AppUse { name: a.name, sent: a.sent, received: a.received }).collect();
    out.sent = out.apps.iter().map(|a| a.sent).sum();
    out.received = out.apps.iter().map(|a| a.received).sum();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("topframe-nethist-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn apps(rows: &[(&str, u64, u64)]) -> Vec<(String, u64, u64)> {
        rows.iter().map(|(n, s, r)| (n.to_string(), *s, *r)).collect()
    }

    #[test]
    fn a_sample_round_trips_through_the_file() {
        let dir = fixture("round-trip");
        let mut r = Recorder::default();
        assert!(r.record(&dir, 3_600, &apps(&[("Safari", 100, 900), ("curl", 5, 5)])).unwrap());
        let h = history(&dir, 3_600, 1, true).unwrap();
        assert_eq!(h.buckets.len(), 1);
        assert_eq!(
            h.buckets[0].apps,
            vec![AppUse { name: "Safari".into(), sent: 100, received: 900 }, AppUse { name: "curl".into(), sent: 5, received: 5 }]
        );
        assert_eq!((h.sent, h.received), (105, 905));
        assert_eq!(h.apps[0], AppUse { name: "Safari".into(), sent: 100, received: 900 });
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_sample_a_minute_downsamples_a_faster_caller() {
        let dir = fixture("minute");
        let mut r = Recorder::default();
        assert!(r.record(&dir, 100, &apps(&[("A", 1, 0)])).unwrap());
        assert!(!r.record(&dir, 119, &apps(&[("B", 9, 0)])).unwrap(), "same minute is dropped");
        assert!(r.record(&dir, 120, &apps(&[("C", 2, 0)])).unwrap(), "next minute writes");
        let lines = fs::read_to_string(dir.join(FILE)).unwrap().lines().count();
        assert_eq!(lines, 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn buckets_group_by_hour_and_window_out_older_samples() {
        let dir = fixture("buckets");
        let mut r = Recorder::default();
        // 10:00:00, 10:05, 11:00:00 and a sample a day earlier that a 1 h window must drop.
        for (t, app) in [(36_000u64, "A"), (36_300, "A"), (39_600, "B"), (0, "old")] {
            // Distinct minutes, so each is kept.
            let _ = r.record(&dir, t, &apps(&[(app, 10, 20)])).unwrap();
        }
        let h = history(&dir, 39_600, 2, true).unwrap();
        assert_eq!(h.buckets.len(), 2, "{:?}", h.buckets);
        assert_eq!(h.buckets[0].ts, 36_000);
        assert_eq!(h.buckets[0].apps[0].name, "A");
        assert_eq!(h.buckets[0].sent, 20, "two samples in the hour add up");
        assert_eq!(h.buckets[1].ts, 39_600);
        assert_eq!(h.buckets[1].apps[0].name, "B");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn retention_prunes_and_keeps_the_file_bounded() {
        let dir = fixture("prune");
        let mut r = Recorder::default();
        // One sample a day for ten days: only the last KEEP_DAYS survive.
        for day in 0..10u64 {
            assert!(r.record(&dir, day * DAY + 60, &apps(&[("A", day + 1, 0)])).unwrap());
        }
        let lines: Vec<Sample> = fs::read_to_string(dir.join(FILE)).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len() as u64, KEEP_DAYS, "{lines:?}");
        assert_eq!(lines[0].ts, 3 * DAY + 60, "the three oldest days were pruned");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn off_writes_nothing_and_creates_no_file() {
        let dir = fixture("off");
        record(&dir, 3_600, &apps(&[("Safari", 1, 1)]), false).unwrap();
        assert!(!dir.join(FILE).exists(), "a disabled feature must not touch the disk");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_empty_store_is_an_empty_result() {
        let dir = fixture("empty");
        let h = history(&dir, 3_600, 24, true).unwrap();
        assert!(h.buckets.is_empty() && h.apps.is_empty());
        assert_eq!((h.sent, h.received), (0, 0));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_tail_becomes_other_and_a_nameless_app_becomes_unknown() {
        let dir = fixture("shape");
        let mut r = Recorder::default();
        // A nameless app that outranks most, ten named ones: the top row is "unknown", the tail
        // that does not fit in TOP_N is "other".
        let mut rows: Vec<(String, u64, u64)> = (0..10).map(|i| (format!("app{i}"), 100 - i as u64, 0)).collect();
        rows.push(("".into(), 500, 500));
        assert!(r.record(&dir, 3_600, &rows).unwrap());
        let h = history(&dir, 3_600, 1, true).unwrap();
        let names: Vec<&str> = h.buckets[0].apps.iter().map(|a| a.name.as_str()).collect();
        assert!(names.contains(&"unknown"), "{names:?}");
        assert!(names.contains(&"other"), "{names:?}");
        assert_eq!(names.len(), TOP_N + 1, "top N plus the collapsed tail");
        fs::remove_dir_all(dir).unwrap();
    }
}
