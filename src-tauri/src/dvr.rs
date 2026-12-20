//! Opt-in local recordings. Idle instances allocate no history buffers.
use crate::{
    history,
    stats::{Proc, Snapshot, TopProcs},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
};

const DAY: u64 = 86_400;
const MAX_FILE: u64 = 15 * 1024 * 1024;
/// Samples stop this far short of the cap, so the one pause marker of a capped day always fits.
const PAUSE_RESERVE: u64 = 4096;
const PAUSE_MARK: &str = "Recording paused: day cap reached";
/// A process's memory may fall this far below its window low before the leak window restarts.
const LEAK_DIP: u64 = 16 << 20;

#[derive(Serialize)]
pub struct Bucket<'a> {
    pub ts: u64,
    cpu: f32,
    gpu: Option<f32>,
    mem: u64,
    read: f64,
    write: f64,
    down: f64,
    up: f64,
    battery: Option<f32>,
    temp: Option<f32>,
    system_watts: Option<f32>,
    charger_watts: Option<f32>,
    marks: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top: Option<&'a TopProcs>,
}

// Disk deserialization uses the payload as a value because bookmarks are static on the writer side.
fn rows<T: DeserializeOwned>(path: &Path) -> io::Result<Vec<T>> {
    rows_where(path, |_| true)
}

/// Like `rows`, but a line is only parsed into `T` when `keep` accepts its text.
fn rows_where<T: DeserializeOwned>(path: &Path, keep: impl Fn(&str) -> bool) -> io::Result<Vec<T>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    if file.metadata()?.len() > MAX_FILE {
        return Err(io::Error::other("recording exceeded its size cap"));
    }
    let mut out = Vec::new();
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    while reader.read_line(&mut line)? > 0 {
        let text = line.trim_end();
        if keep(text) {
            if let Ok(item) = serde_json::from_str(text) {
                out.push(item);
            }
        }
        line.clear();
    }
    Ok(out)
}

fn append<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    append_within(path, value, MAX_FILE)
}

/// Appends a row unless the file would grow past `limit`.
fn append_within<T: Serialize>(path: &Path, value: &T, limit: u64) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    let mut f = crate::platform::proc::with_mode(OpenOptions::new().read(true).append(true).create(true), 0o600).open(path)?;
    let len = f.metadata()?.len();
    // A write that failed part way leaves a torn row; start a new line so this row stands alone.
    if len > 0 {
        let mut last = [0u8; 1];
        f.seek(SeekFrom::End(-1))?;
        f.read_exact(&mut last)?;
        if last[0] != b'\n' {
            bytes.insert(0, b'\n');
        }
    }
    if len.saturating_add(bytes.len() as u64) > limit {
        return Err(io::Error::other("recording reached its size cap"));
    }
    f.write_all(&bytes)
}

#[derive(Serialize, Deserialize)]
pub struct BatteryDay {
    date: String,
    health: Option<f32>,
    cycles: Option<u32>,
    avoided_cycles: Option<f64>,
    charge_limit: Option<u8>,
}

#[derive(Default)]
pub struct Recorder {
    bucket: Option<u64>,
    /// A capped segment is not retried until its UTC segment day changes.
    capped_day: Option<u64>,
    date: Option<String>,
    pruned_day: Option<u64>,
    /// Days of recordings to keep, today included (#B6). 0 means the default 2 (48 h); the sampler
    /// copies `settings.dvr_keep_days` here every tick.
    pub keep_days: u64,
    marks: u8,
    /// Rising edges seen since the last written sample. Kept across buckets so a condition that
    /// starts between two samples is still marked on the next one (#115).
    pending_marks: u8,
    pub charge_limit: Option<u8>,
    pub top: Option<TopProcs>,
    pub leak_tracker: LeakTracker,
}

impl Recorder {
    pub fn due(&self, now: u64) -> bool {
        self.bucket != Some(now / 10)
    }

    /// Whether today's battery-health row still has to be written.
    pub fn battery_day_due(&self, now: u64) -> bool {
        self.date.as_deref() != Some(history::local_date(now).as_str())
    }

    /// One battery-health row per local day. Split out of `record` so the months-long trend
    /// accrues even when the full DVR recorder is off — battery health is a battery feature (#266).
    pub fn record_battery_day(&mut self, dir: &Path, now: u64, s: &Snapshot) -> io::Result<()> {
        let Some(b) = s.battery.as_ref() else { return Ok(()) };
        let date = history::local_date(now);
        if self.date.as_deref() == Some(date.as_str()) {
            return Ok(());
        }
        fs::create_dir_all(dir)?;
        let path = dir.join("battery_history.jsonl");
        if rows::<BatteryDay>(&path)?.last().is_none_or(|last| last.date != date) {
            append(
                &path,
                &BatteryDay {
                    date: date.clone(),
                    health: b.health,
                    cycles: b.cycles,
                    avoided_cycles: s.cycles.as_ref().map(|c| c.saved_cycles),
                    charge_limit: self.charge_limit,
                },
            )?;
        }
        self.date = Some(date);
        Ok(())
    }

    pub fn record(&mut self, dir: &Path, now: u64, s: &Snapshot, outage: bool) -> io::Result<()> {
        let bucket = now / 10;
        let day = now / DAY;
        let marks =
            u8::from(s.cpu > 90.0) | (u8::from(s.thermal >= 2) << 1) | (u8::from(s.mem_pressure >= 3) << 2) | (u8::from(outage) << 3);
        self.pending_marks |= marks & !self.marks;
        self.marks = marks;
        if self.bucket == Some(bucket) {
            return Ok(());
        }
        fs::create_dir_all(dir)?;
        if self.capped_day != Some(day) {
            self.capped_day = None;
        }
        let battery = s.battery.as_ref();
        let mut sample_error = None;
        if self.capped_day == Some(day) {
            // The file cannot accept more data today. Keep the bucket and daily housekeeping up
            // to date without rebuilding/serializing a row on every sampler tick.
            self.bucket = Some(bucket);
            self.top = None;
            self.pending_marks = 0;
        } else {
            let new_marks = self.pending_marks;
            let label = ["High CPU", "Thermal pressure", "Critical memory pressure", "Network outage"];
            // Past 80 % of the cap the process lists (the largest part of a row) are no longer stored.
            let size = fs::metadata(segment(dir, now)).map_or(0, |m| m.len());
            let top = self.top.take().filter(|_| size < MAX_FILE / 10 * 8);
            let sample = Bucket {
                ts: bucket * 10,
                cpu: s.cpu,
                gpu: s.gpu,
                mem: s.mem_used,
                read: s.disk_read,
                write: s.disk_write,
                down: s.net_down,
                up: s.net_up,
                battery: battery.map(|b| b.percent),
                temp: s.cpu_temp,
                system_watts: s.sensors.as_ref().and_then(|sensor| sensor.system_w),
                charger_watts: battery.and_then(|b| b.sys_mw).map(|mw| mw as f32 / 1000.0),
                top: top.as_ref(),
                marks: label.into_iter().enumerate().filter_map(|(i, name)| (new_marks & (1 << i) != 0).then_some(name)).collect(),
            };
            match append_within(&segment(dir, now), &sample, MAX_FILE - PAUSE_RESERVE) {
                Ok(()) => {
                    self.bucket = Some(bucket);
                    self.pending_marks = 0;
                }
                Err(e) => {
                    if e.to_string() == "recording reached its size cap" {
                        self.capped_day = Some(day);
                        self.bucket = Some(bucket);
                        self.pending_marks = 0;
                        let _ = mark_pause(dir, now);
                    }
                    // Other I/O errors leave the bucket unset so the next tick retries it.
                    sample_error = Some(e);
                }
            }
        }
        self.record_battery_day(dir, now, s)?;
        if self.pruned_day != Some(day) {
            self.pruned_day = Some(day);
            history::remove_stale_staging(dir);
            // Keep `keep_days` days including today: with the default 2 that drops anything
            // older than yesterday, the same 48 h as before.
            let keep = if self.keep_days == 0 { 2 } else { self.keep_days.clamp(1, 30) };
            if let Ok(files) = fs::read_dir(dir) {
                for file in files.flatten() {
                    if let Some(file_day) = file
                        .file_name()
                        .to_str()
                        .and_then(|name| name.strip_prefix("dvr-"))
                        .and_then(|name| name.strip_suffix(".jsonl"))
                        .and_then(|n| n.parse::<u64>().ok())
                    {
                        if file_day.saturating_add(keep) <= day {
                            let _ = fs::remove_file(file.path());
                        }
                    }
                }
            }
        }
        sample_error.map_or(Ok(()), Err)
    }
}

#[derive(Default)]
pub struct LeakTracker {
    tracked: HashMap<(u32, u64), (u64, u64, u64, bool)>,
}

impl LeakTracker {
    pub fn observe(&mut self, now: u64, hours: u32, procs: &[Proc]) -> Vec<String> {
        let mut leaks = Vec::new();
        if hours == 0 {
            self.tracked.clear();
            return leaks;
        }
        let mut next = HashMap::with_capacity(procs.len());
        for p in procs {
            let id = (p.pid, p.start_secs);
            let mut trend = self.tracked.remove(&id).unwrap_or((now, p.mem, p.mem, false));
            if p.start_secs == 0 || p.mem.saturating_add(LEAK_DIP) < trend.2 {
                trend = (now, p.mem, p.mem, false);
            }
            trend.2 = trend.2.min(p.mem);
            if !trend.3 && now.saturating_sub(trend.0) >= u64::from(hours) * 3600 && p.mem.saturating_sub(trend.1) >= 32 << 20 {
                trend.3 = true;
                leaks.push(p.name.clone());
            }
            next.insert(id, trend);
        }
        self.tracked = next;
        leaks
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct DiskDay {
    date: String,
    device: String,
    status: Option<String>,
    written: Option<u64>,
    written_delta: Option<u64>,
    wear_used_pct: Option<u64>,
    /// Missing in rows written by older versions, which read as `None`.
    spare_pct: Option<u64>,
    critical_warning: Option<u64>,
    media_errors: Option<u64>,
}

/// Fills a disk row from the NVMe health log of a `smartctl -a -j` document.
fn nvme_health(value: &serde_json::Value, stat: &mut DiskDay) {
    let nvme = &value["nvme_smart_health_information_log"];
    stat.written = nvme["data_units_written"].as_u64().map(|n| n.saturating_mul(512_000));
    stat.wear_used_pct = nvme["percentage_used"].as_u64();
    stat.spare_pct = nvme["available_spare"].as_u64();
    stat.critical_warning = nvme["critical_warning"].as_u64();
    stat.media_errors = nvme["media_errors"].as_u64();
}

pub fn disk_history(dir: &Path) -> io::Result<Vec<DiskDay>> {
    rows(&dir.join("disk_history.jsonl"))
}

fn disk_health_recorded_today(history: &[DiskDay], today: &str) -> bool {
    history.iter().any(|v| v.date == today)
}

/// The device's row from the day before `today`. An older row is no baseline: a delta from it
/// would cover every day in between.
fn prior_row<'a>(history: &'a [DiskDay], device: &str, today: &str) -> Option<&'a DiskDay> {
    let yesterday = chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d").ok()?.pred_opt()?.to_string();
    history.iter().rev().find(|v| v.device == device && v.date == yesterday)
}

/// Sets `written_delta` from `prior` and returns whether wear rose since then.
fn compare_with_prior(stat: &mut DiskDay, prior: Option<&DiskDay>) -> bool {
    stat.written_delta = stat.written.zip(prior.and_then(|x| x.written)).and_then(|(n, p)| n.checked_sub(p));
    stat.wear_used_pct.zip(prior.and_then(|x| x.wear_used_pct)).is_some_and(|(n, p)| n > p)
}

pub fn record_disk_health(dir: &Path) -> io::Result<bool> {
    let today = history::local_date(history::unix_now());
    let history = disk_history(dir)?;
    // Only the first internal physical disk is recorded. If today's row already exists, avoid
    // spawning diskutil just to rediscover the same device and reject a duplicate.
    if disk_health_recorded_today(&history, &today) {
        return Ok(false);
    }
    let list = crate::tools::run_timeout("/usr/sbin/diskutil", &["list", "-plist", "internal", "physical"], 5).unwrap_or_default();
    let Some(device) = crate::system::parse_whole_disks(&list).into_iter().next() else { return Ok(false) };
    let old = prior_row(&history, &device, &today);
    let path = format!("/dev/{device}");
    let status = crate::tools::smart_status();
    let mut stat = DiskDay {
        date: today,
        device,
        status,
        written: None,
        written_delta: None,
        wear_used_pct: None,
        spare_pct: None,
        critical_warning: None,
        media_errors: None,
    };
    if let Some(bin) = ["/opt/homebrew/sbin/smartctl", "/opt/homebrew/bin/smartctl", "/usr/local/sbin/smartctl"]
        .into_iter()
        .find(|b| Path::new(b).is_file())
    {
        if let Some(value) =
            crate::tools::run_timeout(bin, &["-a", "-j", &path], 5).and_then(|out| serde_json::from_str::<serde_json::Value>(&out).ok())
        {
            nvme_health(&value, &mut stat);
        }
    }
    let degraded = compare_with_prior(&mut stat, old);
    fs::create_dir_all(dir)?;
    append(&dir.join("disk_history.jsonl"), &stat)?;
    Ok(degraded)
}

fn segment(dir: &Path, now: u64) -> std::path::PathBuf {
    dir.join(format!("dvr-{}.jsonl", now / DAY))
}

/// Only a row's `ts` is read before the window test, so rows outside it are never built as values.
#[derive(Deserialize)]
struct Stamp {
    ts: u64,
}

/// Writes the pause marker for a capped day, at most once per segment. A restart forgets the
/// in-memory guard, so the file is checked for an earlier marker first.
fn mark_pause(dir: &Path, now: u64) -> io::Result<()> {
    let path = segment(dir, now);
    if !rows_where::<serde_json::Value>(&path, |line| line.contains(PAUSE_MARK))?.is_empty() {
        return Ok(());
    }
    append(&path, &serde_json::json!({"ts": now / 10 * 10, "marks": [PAUSE_MARK], "paused": true}))
}

/// Rows of the last `minutes`, limited to the `days` of segments kept.
pub fn timeline(dir: &Path, now: u64, minutes: u64, days: u64) -> io::Result<Vec<serde_json::Value>> {
    let since = now.saturating_sub(minutes.clamp(1, days.max(1) * 1440) * 60);
    let mut points = Vec::new();
    for day in since / DAY..=now / DAY {
        points.extend(rows_where::<serde_json::Value>(&segment(dir, day * DAY), |line| {
            serde_json::from_str::<Stamp>(line).is_ok_and(|s| (since..=now).contains(&s.ts))
        })?);
    }
    Ok(points)
}

pub fn incident(dir: &Path, now: u64, ts: u64, span: u64, kind: &str, days: u64) -> Result<String, String> {
    if kind != "md" && kind != "json" {
        return Err("use Markdown or JSON".into());
    }
    let window = days.max(1) * DAY;
    if !(now.saturating_sub(window)..=now).contains(&ts) {
        return Err("incident is outside the recorded window".into());
    }
    let span = span.min(3600);
    // Samples only cover the retained window, so the report cannot start earlier than that.
    let start = ts.saturating_sub(span).max(now.saturating_sub(window));
    let end = ts.saturating_add(span).min(now);
    let mut points = timeline(dir, now, window / 60, days).map_err(|e| e.to_string())?;
    let pause = points.iter().filter(|p| p["paused"] == true).filter_map(|p| p["ts"].as_u64()).filter(|&at| at <= end).max();
    points.retain(|point| point["ts"].as_u64().is_some_and(|time| (start..=end).contains(&time)));
    use std::fmt::Write;
    let stamp = |ts: u64| chrono::DateTime::from_timestamp(ts as i64, 0).map_or("—".to_string(), |t| t.to_rfc3339());
    if points.is_empty() {
        return Err(match pause {
            Some(at) => format!("recording paused at {} (day cap reached); no samples in the selected window", stamp(at)),
            None => "no samples in the selected window".into(),
        });
    }
    if kind == "json" {
        return serde_json::to_string_pretty(&serde_json::json!({"from":start,"to":end,"samples":points})).map_err(|e| e.to_string());
    }
    let mut report = format!(
        "# Top Frame incident\n\n{} to {}\n\n| Time (UTC) | CPU | RAM | Down / up | Events |\n| --- | --- | --- | --- | --- |\n",
        stamp(start),
        stamp(end)
    );
    for point in &points {
        let events = point["marks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str())
            .map(|m| m.replace(['|', '\r', '\n'], " "))
            .collect::<Vec<_>>()
            .join(", ");
        if point["paused"] == true {
            let _ = writeln!(report, "| {} | — | — | — | {} |", stamp(point["ts"].as_u64().unwrap_or(0)), events);
            continue;
        }
        let _ = writeln!(
            report,
            "| {} | {:.0}% | {} | {} / {} | {} |",
            stamp(point["ts"].as_u64().unwrap_or(0)),
            point["cpu"].as_f64().unwrap_or(0.0),
            crate::fmt::gb(point["mem"].as_u64().unwrap_or(0)),
            crate::fmt::rate(point["down"].as_f64().unwrap_or(0.0)),
            crate::fmt::rate(point["up"].as_f64().unwrap_or(0.0)),
            events
        );
    }
    Ok(report)
}

/// Bytes the DVR segments hold in `dir` (#B6), so Settings can show "using 3.1 MB".
pub fn usage_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("dvr-") && n.ends_with(".jsonl")))
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

pub fn battery(dir: &Path) -> io::Result<Vec<BatteryDay>> {
    rows(&dir.join("battery_history.jsonl"))
}

/// Health on the first and the last day with a reading in `from..=to` (`YYYY-MM-DD`); `None` when there is none.
pub fn health_between(days: &[BatteryDay], from: &str, to: &str) -> Option<(f32, f32)> {
    let known: Vec<f32> = days.iter().filter(|d| d.date.as_str() >= from && d.date.as_str() <= to).filter_map(|d| d.health).collect();
    Some((*known.first()?, *known.last()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_between_buckets_are_retained_once() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-marks-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut r = Recorder::default();
        let mut s = Snapshot::default();
        r.record(&dir, 1, &s, false).unwrap();
        s.cpu = 95.0;
        r.record(&dir, 2, &s, false).unwrap();
        s.cpu = 0.0;
        r.record(&dir, 3, &s, true).unwrap();
        r.record(&dir, 10, &s, false).unwrap();
        r.record(&dir, 20, &s, false).unwrap();
        let rows = timeline(&dir, 20, 1440, 2).unwrap();
        assert_eq!(rows[1]["marks"], serde_json::json!(["High CPU", "Network outage"]));
        assert_eq!(rows[2]["marks"], serde_json::json!([]));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn battery_health_between_two_days_of_the_week() {
        let day = |date: &str, health: Option<f32>| BatteryDay {
            date: date.into(),
            health,
            cycles: None,
            avoided_cycles: None,
            charge_limit: None,
        };
        let days = [day("2026-12-12", Some(95.0)), day("2026-12-13", Some(94.0)), day("2026-12-14", None), day("2026-12-19", Some(93.0))];
        assert_eq!(health_between(&days, "2026-12-13", "2026-12-20"), Some((94.0, 93.0)));
        assert_eq!(health_between(&days, "2026-12-15", "2026-12-20"), Some((93.0, 93.0)));
        assert_eq!(health_between(&days, "2026-12-15", "2026-12-18"), None);
    }

    #[test]
    fn disk_health_day_guard_skips_existing_rows_before_system_probes() {
        let row = DiskDay {
            date: "2026-12-13".into(),
            device: "disk0".into(),
            status: None,
            written: None,
            written_delta: None,
            wear_used_pct: None,
            spare_pct: None,
            critical_warning: None,
            media_errors: None,
        };
        assert!(disk_health_recorded_today(&[row], "2026-12-13"));
        assert!(!disk_health_recorded_today(&[], "2026-12-13"));
    }

    #[test]
    fn a_full_day_segment_is_not_retried_and_pruning_still_runs() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-cap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = 2 * DAY + 1;
        let current = segment(&dir, now);
        OpenOptions::new().write(true).create(true).truncate(false).open(&current).unwrap().set_len(MAX_FILE).unwrap();
        let old = dir.join("dvr-0.jsonl");
        fs::write(&old, b"old").unwrap();
        let mut recorder = Recorder::default();
        let error = recorder.record(&dir, now, &Snapshot::default(), false).unwrap_err();
        assert_eq!(error.to_string(), "recording reached its size cap");
        assert_eq!(recorder.capped_day, Some(now / DAY));
        assert_eq!(recorder.pruned_day, Some(now / DAY));
        assert!(!old.exists(), "pruning must not wait for a successful append");
        assert!(recorder.record(&dir, now + 5, &Snapshot::default(), false).is_ok());
        assert!(recorder.record(&dir, now + 10, &Snapshot::default(), false).is_ok());
        assert_eq!(fs::metadata(current).unwrap().len(), MAX_FILE);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn battery_day_accrues_without_the_dvr() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-battery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let s = Snapshot {
            battery: Some(crate::iokit::Battery { health: Some(91.0), cycles: Some(123), ..Default::default() }),
            ..Snapshot::default()
        };
        let mut r = Recorder::default();
        assert!(r.battery_day_due(0));
        // The daily row is written by its own call; `record` (the heavy DVR sampler) is never used.
        r.record_battery_day(&dir, 0, &s).unwrap();
        let days = battery(&dir).unwrap();
        assert_eq!(days.len(), 1);
        assert_eq!(days[0].health, Some(91.0));
        assert_eq!(days[0].cycles, Some(123));
        // A second call the same day adds nothing; the next day does.
        r.record_battery_day(&dir, 60, &s).unwrap();
        assert_eq!(battery(&dir).unwrap().len(), 1);
        r.record_battery_day(&dir, DAY, &s).unwrap();
        assert_eq!(battery(&dir).unwrap().len(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_sample_per_bucket_and_rolling_query() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut r = Recorder::default();
        let s = Snapshot { cpu: 95.0, ..Snapshot::default() };
        for time in [1, DAY - 10, DAY, DAY + 1] {
            r.record(&dir, time, &s, time == DAY).unwrap();
        }
        let rows = timeline(&dir, DAY + 1, 1440, 2).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["marks"][0], "Network outage");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_keep_days_setting_decides_which_segments_survive() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-keepdays-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = 10 * DAY + 5;
        // Segments for day 3 (7 days old), day 8 (2 days old) and today.
        for d in [3u64, 8, 10] {
            fs::write(dir.join(format!("dvr-{d}.jsonl")), b"").unwrap();
        }
        // Default 2 days keeps today and yesterday: day 8 is 2 days old (8 + 2 <= 10), so it goes.
        let mut recorder = Recorder::default();
        recorder.record(&dir, now, &Snapshot::default(), false).unwrap();
        assert!(!dir.join("dvr-3.jsonl").exists());
        assert!(!dir.join("dvr-8.jsonl").exists(), "10 - 8 = 2 days back is dropped with keep_days 2");
        assert!(dir.join("dvr-10.jsonl").exists());

        // keep_days 7 keeps day 8 (only 2 days old) while day 3 (7 days old) is at the edge: 3 + 7 = 10.
        let dir2 = std::env::temp_dir().join(format!("topframe-dvr-keepdays7-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir2);
        fs::create_dir_all(&dir2).unwrap();
        for d in [2u64, 4, 8, 10] {
            fs::write(dir2.join(format!("dvr-{d}.jsonl")), b"").unwrap();
        }
        let mut r7 = Recorder { keep_days: 7, ..Recorder::default() };
        r7.record(&dir2, now, &Snapshot::default(), false).unwrap();
        assert!(!dir2.join("dvr-2.jsonl").exists(), "8 days old is past a 7-day keep");
        assert!(dir2.join("dvr-4.jsonl").exists(), "6 days old is inside a 7-day keep");
        assert!(dir2.join("dvr-8.jsonl").exists());
        // The usage figure is the size of the dvr-*.jsonl segments only.
        let base = usage_bytes(&dir2);
        assert!(base > 0, "today's segment has a sample in it");
        fs::write(dir2.join("dvr-9.jsonl"), b"12345").unwrap();
        fs::write(dir2.join("battery_history.jsonl"), b"xx").unwrap();
        assert_eq!(usage_bytes(&dir2), base + 5, "other files are not counted");
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(dir2);
    }

    fn proc(pid: u32, mem: u64) -> Proc {
        Proc { pid, name: "app".into(), parent_pid: None, group_pid: pid, group_name: "app".into(), start_secs: 1, cpu: 0.0, mem, io: 0.0 }
    }

    #[test]
    fn leak_tracker_reports_growth_of_32_mb_in_an_hour_once() {
        let mb = 1u64 << 20;
        let mut t = LeakTracker::default();
        assert!(t.observe(0, 1, &[proc(7, 100 * mb)]).is_empty());
        assert!(t.observe(1800, 1, &[proc(7, 120 * mb)]).is_empty(), "half an hour is too soon");
        assert_eq!(t.observe(3600, 1, &[proc(7, 133 * mb)]), vec!["app".to_string()]);
        assert!(t.observe(7200, 1, &[proc(7, 300 * mb)]).is_empty(), "reported once");
    }

    #[test]
    fn leak_tracker_drop_restarts_the_window() {
        let mb = 1u64 << 20;
        let mut t = LeakTracker::default();
        t.observe(0, 1, &[proc(7, 100 * mb)]);
        t.observe(1800, 1, &[proc(7, 150 * mb)]);
        assert!(t.observe(1900, 1, &[proc(7, 60 * mb)]).is_empty(), "a drop starts a new window");
        assert!(t.observe(3700, 1, &[proc(7, 120 * mb)]).is_empty(), "only 1800 s since the drop");
        assert_eq!(t.observe(5500, 1, &[proc(7, 130 * mb)]), vec!["app".to_string()]);
    }

    #[test]
    fn leak_tracker_never_reports_a_process_without_a_start_time() {
        let mb = 1u64 << 20;
        let mut t = LeakTracker::default();
        let unknown = |mem| Proc { start_secs: 0, ..proc(7, mem) };
        t.observe(0, 1, &[unknown(100 * mb)]);
        assert!(t.observe(3600, 1, &[unknown(300 * mb)]).is_empty());
        assert!(t.observe(7200, 0, &[unknown(300 * mb)]).is_empty(), "hours of 0 turns the check off");
    }

    #[test]
    fn incident_checks_format_and_window_before_reading() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-incident-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = 2 * DAY;
        assert_eq!(incident(&dir, now, now - 100, 300, "csv", 2), Err("use Markdown or JSON".into()));
        assert_eq!(incident(&dir, now, now - DAY - 1, 300, "md", 1), Err("incident is outside the recorded window".into()));
        assert_eq!(incident(&dir, now, now - 100, 300, "md", 2), Err("no samples in the selected window".into()));
        assert!(
            incident(&dir, now, now - DAY - 1, 300, "md", 7).is_err_and(|e| e.contains("no samples")),
            "a 7-day window reaches further back"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn incident_window_starts_no_earlier_than_the_samples() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-clamp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let now = 2 * DAY;
        let ts = now - 86_000;
        Recorder::default().record(&dir, ts, &Snapshot::default(), false).unwrap();
        let report: serde_json::Value = serde_json::from_str(&incident(&dir, now, ts, 3600, "json", 1).unwrap()).unwrap();
        assert_eq!(report["from"], serde_json::json!(now - DAY));
        assert_eq!(report["to"], serde_json::json!(ts + 3600));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn timeline_window_keeps_only_rows_inside_it() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-window-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut r = Recorder::default();
        for t in [0, 100, 200, 300] {
            r.record(&dir, t, &Snapshot::default(), false).unwrap();
        }
        let stamps = |rows: Vec<serde_json::Value>| rows.iter().map(|v| v["ts"].as_u64().unwrap()).collect::<Vec<_>>();
        assert_eq!(stamps(timeline(&dir, 300, 1, 2).unwrap()), vec![300]);
        assert_eq!(stamps(timeline(&dir, 300, 2, 2).unwrap()), vec![200, 300]);
        assert_eq!(stamps(timeline(&dir, 300, 1440, 2).unwrap()), vec![0, 100, 200, 300]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_torn_row_does_not_swallow_the_next_one() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-torn-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("torn.jsonl");
        fs::write(&path, b"{\"ts\":").unwrap();
        append(&path, &serde_json::json!({"ts": 5})).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"ts\":\n{\"ts\":5}\n");
        let kept: Vec<serde_json::Value> = rows(&path).unwrap();
        assert_eq!(kept, vec![serde_json::json!({"ts": 5})]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn disk_delta_is_only_taken_from_yesterdays_row() {
        let row = |date: &str, written, wear| DiskDay {
            date: date.into(),
            device: "disk0".into(),
            status: None,
            written: Some(written),
            written_delta: None,
            wear_used_pct: Some(wear),
            spare_pct: None,
            critical_warning: None,
            media_errors: None,
        };
        let today = |written, wear| DiskDay { written_delta: None, ..row("2026-12-21", written, wear) };
        // Last recorded three weeks ago: no delta and no wear flag.
        let old = [row("2026-12-01", 100, 3)];
        let mut stat = today(300, 4);
        assert!(!compare_with_prior(&mut stat, prior_row(&old, "disk0", "2026-12-21")));
        assert_eq!(stat.written_delta, None);
        // Yesterday's row gives both.
        let yesterday = [row("2026-12-20", 100, 3)];
        let mut stat = today(300, 4);
        assert!(compare_with_prior(&mut stat, prior_row(&yesterday, "disk0", "2026-12-21")));
        assert_eq!(stat.written_delta, Some(200));
    }

    #[test]
    fn leak_window_rides_out_a_small_dip() {
        let mb = 1u64 << 20;
        let mut t = LeakTracker::default();
        t.observe(0, 1, &[proc(7, 100 * mb)]);
        t.observe(1800, 1, &[proc(7, 150 * mb)]);
        assert!(t.observe(1900, 1, &[proc(7, 148 * mb)]).is_empty());
        assert_eq!(t.observe(3600, 1, &[proc(7, 150 * mb)]), vec!["app".to_string()], "the window kept its start at 0 s");
        // A new start time is a new process, even with the same pid.
        let mut t = LeakTracker::default();
        t.observe(0, 1, &[proc(7, 100 * mb)]);
        t.observe(1800, 1, &[Proc { start_secs: 2, ..proc(7, 200 * mb) }]);
        assert!(t.observe(3600, 1, &[Proc { start_secs: 2, ..proc(7, 300 * mb) }]).is_empty(), "only 1800 s in the new window");
    }

    #[test]
    fn nvme_health_fields_are_read_and_old_rows_still_load() {
        let value: serde_json::Value = serde_json::from_str(
            r#"{"nvme_smart_health_information_log":{"data_units_written":1000,"percentage_used":3,"available_spare":100,"critical_warning":0,"media_errors":2}}"#,
        )
        .unwrap();
        let mut stat = DiskDay {
            date: "2026-12-21".into(),
            device: "disk0".into(),
            status: None,
            written: None,
            written_delta: None,
            wear_used_pct: None,
            spare_pct: None,
            critical_warning: None,
            media_errors: None,
        };
        nvme_health(&value, &mut stat);
        assert_eq!((stat.written, stat.wear_used_pct, stat.spare_pct), (Some(512_000_000), Some(3), Some(100)));
        assert_eq!((stat.critical_warning, stat.media_errors), (Some(0), Some(2)));
        let old: DiskDay = serde_json::from_str(
            r#"{"date":"2026-12-01","device":"disk0","status":null,"written":1,"written_delta":null,"wear_used_pct":2}"#,
        )
        .unwrap();
        assert_eq!((old.spare_pct, old.media_errors), (None, None));
    }

    #[test]
    fn a_capped_day_ends_with_one_pause_marker() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-pause-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = DAY + 100;
        let current = segment(&dir, now);
        OpenOptions::new().write(true).create(true).truncate(false).open(&current).unwrap().set_len(MAX_FILE - PAUSE_RESERVE).unwrap();
        let mut recorder = Recorder { keep_days: 2, ..Recorder::default() };
        assert!(recorder.record(&dir, now, &Snapshot::default(), false).is_err());
        assert!(recorder.record(&dir, now + 10, &Snapshot::default(), false).is_ok());
        // A restart forgets the in-memory guard; the file already holds the marker.
        let mut restarted = Recorder { keep_days: 2, ..Recorder::default() };
        let _ = restarted.record(&dir, now + 20, &Snapshot::default(), false);
        let rows = timeline(&dir, now + 20, 1440, 2).unwrap();
        let markers: Vec<_> = rows.iter().filter(|r| r["paused"] == true).collect();
        assert_eq!(markers.len(), 1);
        assert_eq!(rows.last().unwrap()["paused"], true, "the marker is the last row");
        assert_eq!(markers[0]["marks"][0], PAUSE_MARK);
        let report = incident(&dir, now + 20, now + 10, 60, "md", 2).unwrap();
        assert!(report.contains(PAUSE_MARK));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn retention_keeps_the_chosen_number_of_days() {
        let dir = std::env::temp_dir().join(format!("topframe-dvr-retain-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = 10 * DAY;
        for d in [2, 3, 4, 9, 10] {
            fs::write(dir.join(format!("dvr-{d}.jsonl")), b"").unwrap();
        }
        let mut recorder = Recorder { keep_days: 7, ..Recorder::default() };
        recorder.record(&dir, now, &Snapshot::default(), false).unwrap();
        let kept: Vec<u64> = (0..=10).filter(|d| dir.join(format!("dvr-{d}.jsonl")).exists()).collect();
        assert_eq!(kept, vec![4, 9, 10], "seven days back from day 10 is day 4");
        fs::remove_dir_all(dir).unwrap();
    }
}
