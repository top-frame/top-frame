//! Opt-in local recordings. Idle instances allocate no history buffers.
use crate::{
    history,
    stats::{Proc, Snapshot, TopProcs},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::Path,
};

const DAY: u64 = 86_400;
const MAX_FILE: u64 = 15 * 1024 * 1024;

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
        if let Ok(item) = serde_json::from_str(line.trim_end()) {
            out.push(item);
        }
        line.clear();
    }
    Ok(out)
}

fn append<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    let mut f = crate::platform::proc::with_mode(OpenOptions::new().append(true).create(true), 0o600).open(path)?;
    if f.metadata()?.len().saturating_add(bytes.len() as u64) > MAX_FILE {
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
            let top = self.top.take();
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
            match append(&segment(dir, now), &sample) {
                Ok(()) => {
                    self.bucket = Some(bucket);
                    self.pending_marks = 0;
                }
                Err(e) => {
                    if e.to_string() == "recording reached its size cap" {
                        self.capped_day = Some(day);
                        self.bucket = Some(bucket);
                        self.pending_marks = 0;
                    }
                    // Other I/O errors leave the bucket unset so the next tick retries it.
                    sample_error = Some(e);
                }
            }
        }
        self.record_battery_day(dir, now, s)?;
        if self.pruned_day != Some(day) {
            self.pruned_day = Some(day);
            if let Ok(files) = fs::read_dir(dir) {
                for file in files.flatten() {
                    if let Some(file_day) = file
                        .file_name()
                        .to_str()
                        .and_then(|name| name.strip_prefix("dvr-"))
                        .and_then(|name| name.strip_suffix(".jsonl"))
                        .and_then(|n| n.parse::<u64>().ok())
                    {
                        // Keep `keep_days` days including today: with the default 2 that drops
                        // anything older than yesterday, the same 48 h as before.
                        let keep = if self.keep_days == 0 { 2 } else { self.keep_days.clamp(1, 30) };
                        if file_day + keep <= day {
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
            if p.mem < trend.2 || p.start_secs == 0 {
                trend = (now, p.mem, p.mem, false);
            }
            trend.2 = p.mem;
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
}

pub fn disk_history(dir: &Path) -> io::Result<Vec<DiskDay>> {
    rows(&dir.join("disk_history.jsonl"))
}

fn disk_health_recorded_today(history: &[DiskDay], today: &str) -> bool {
    history.iter().any(|v| v.date == today)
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
    let old = history.iter().rev().find(|v| v.device == device);
    let path = format!("/dev/{device}");
    let status = crate::tools::smart_status();
    let mut stat = DiskDay { date: today, device, status, written: None, written_delta: None, wear_used_pct: None };
    if let Some(bin) = ["/opt/homebrew/sbin/smartctl", "/opt/homebrew/bin/smartctl", "/usr/local/sbin/smartctl"]
        .into_iter()
        .find(|b| Path::new(b).is_file())
    {
        if let Some(value) =
            crate::tools::run_timeout(bin, &["-a", "-j", &path], 5).and_then(|out| serde_json::from_str::<serde_json::Value>(&out).ok())
        {
            let nvme = &value["nvme_smart_health_information_log"];
            stat.written = nvme["data_units_written"].as_u64().map(|n| n.saturating_mul(512_000));
            stat.wear_used_pct = nvme["percentage_used"].as_u64();
        }
    }
    stat.written_delta = stat.written.zip(old.and_then(|x| x.written)).and_then(|(n, prior)| n.checked_sub(prior));
    let degraded = stat.wear_used_pct.zip(old.and_then(|x| x.wear_used_pct)).is_some_and(|(n, prior)| n > prior);
    fs::create_dir_all(dir)?;
    append(&dir.join("disk_history.jsonl"), &stat)?;
    Ok(degraded)
}

fn segment(dir: &Path, now: u64) -> std::path::PathBuf {
    dir.join(format!("dvr-{}.jsonl", now / DAY))
}

pub fn timeline(dir: &Path, now: u64, minutes: u64) -> io::Result<Vec<serde_json::Value>> {
    let since = now.saturating_sub(minutes.clamp(1, 1440) * 60);
    let mut points = Vec::new();
    for day in since / DAY..=now / DAY {
        points.extend(
            rows::<serde_json::Value>(&segment(dir, day * DAY))?
                .into_iter()
                .filter(|v| v["ts"].as_u64().is_some_and(|ts| (since..=now).contains(&ts))),
        );
    }
    Ok(points)
}

pub fn incident(dir: &Path, now: u64, ts: u64, span: u64, kind: &str) -> Result<String, String> {
    if !(now.saturating_sub(DAY)..=now).contains(&ts) {
        return Err("incident is outside the last 24 hours".into());
    }
    let span = span.min(3600);
    let start = ts.saturating_sub(span);
    let end = ts.saturating_add(span).min(now);
    let mut points = timeline(dir, now, 1440).map_err(|e| e.to_string())?;
    points.retain(|point| point["ts"].as_u64().is_some_and(|time| (start..=end).contains(&time)));
    if points.is_empty() {
        return Err("no samples in the selected window".into());
    }
    if kind == "json" {
        return serde_json::to_string_pretty(&serde_json::json!({"from":start,"to":end,"samples":points})).map_err(|e| e.to_string());
    }
    if kind != "md" {
        return Err("use Markdown or JSON".into());
    }
    use std::fmt::Write;
    let stamp = |ts: u64| chrono::DateTime::from_timestamp(ts as i64, 0).map_or("—".to_string(), |t| t.to_rfc3339());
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
        let rows = timeline(&dir, 20, 1440).unwrap();
        assert_eq!(rows[1]["marks"], serde_json::json!(["High CPU", "Network outage"]));
        assert_eq!(rows[2]["marks"], serde_json::json!([]));
        fs::remove_dir_all(dir).unwrap();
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
        let rows = timeline(&dir, DAY + 1, 1440).unwrap();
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
}
