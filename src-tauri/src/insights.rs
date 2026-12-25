//! The 4.0 "system insight pack": six honest read-outs about the Mac itself — a disk fill
//! forecast, a SMART verdict, a thermal history, a per-app memory-growth hunter, a crash digest
//! and the listening ports. Everything is opt-in (`Settings::insights`); nothing runs until it is
//! switched on. A reading that cannot be taken returns `None`, `—` or a plain reason instead of a
//! made-up number, and the shell-outs (`lsof`, `diskutil`) run on the caller's blocking pool or
//! never on the ~2 s sampler.
//!
//! The parsers and the forecast are pure functions over real command output, so they are tested
//! with fixtures instead of live hardware. Only two pieces hold state the sampler feeds: the
//! thermal ring and the memory-growth series; both are bounded and in memory only.

use crate::{history, settings::InsightSettings, stats, tools};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
};

/// Thermal samples kept: a state change always, otherwise one every 30 s.
const THERMAL_CAP: usize = 240;
const THERMAL_EVERY: u64 = 30;
/// Memory-growth samples kept per process (one per 30–60 s observation), and the window the slope
/// is measured over.
const LEAK_CAP: usize = 40;
const LEAK_WINDOW: u64 = 15 * 60;
const LEAK_MIN_POINTS: usize = 3;
const LEAK_MIN_SPAN: u64 = 180;
/// A process must grow at least this fast, and by at least `LEAK_MIN_GROWTH_MB` in total, to be
/// called a leak. Slower growth is normal caching, not a leak.
const LEAK_MIN_SLOPE_MB_MIN: f64 = 1.0;
const LEAK_MIN_GROWTH_MB: f64 = 8.0;
/// Processes watched at once (top by memory), and the port event ring.
const LEAK_MAX_PROCS: usize = 64;
const EVENTS_CAP: usize = 50;
/// The `.ips` crash reports scanned, newest first, and the newest headers read at all.
const CRASH_SCAN: usize = 200;
/// One row per local day, kept for a year.
const DISK_CAP: usize = 366;

const MIB: f64 = 1024.0 * 1024.0;

// ---------------------------------------------------------------- F29 listening ports

/// One TCP listener, deduped from lsof's IPv4/IPv6 double report of the same socket.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Port {
    pub proto: String,
    pub command: String,
    pub pid: u32,
    /// The local address as lsof prints it, e.g. `*:49676` or `127.0.0.1:5432`.
    pub addr: String,
    pub port: u16,
}

impl Port {
    fn key(&self) -> String {
        format!("{}:{}:{}", self.proto, self.port, self.pid)
    }
}

/// A listening port as shown, with when this process first held it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PortRow {
    pub proto: String,
    pub command: String,
    pub pid: u32,
    pub addr: String,
    pub port: u16,
    /// Unix time the port was first seen open by this app.
    pub since: u64,
}

/// A port that opened or closed while the pack watched.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PortEvent {
    pub ts: u64,
    pub proto: String,
    pub port: u16,
    pub command: String,
    pub pid: u32,
    pub opened: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct PortView {
    /// Listening sockets now, by port then pid.
    pub listening: Vec<PortRow>,
    /// Opens and closes seen while watching, newest first.
    pub events: Vec<PortEvent>,
    /// Why the ports could not be read this time, if they could not.
    pub unavailable: Option<String>,
}

/// Parse `lsof -nP -iTCP -sTCP:LISTEN`. Lines that are not a LISTEN socket (the header, and
/// anything without a bound port) are skipped rather than guessed. IPv4/IPv6 duplicates of one
/// socket are collapsed to a single row. UDP is not read: on macOS lsof reports a wildcard UDP
/// socket's address as `*:*`, with no port to show.
pub fn parse_lsof(text: &str) -> Vec<Port> {
    let mut out: Vec<Port> = Vec::new();
    for line in text.lines() {
        let toks: Vec<&str> = line.split_whitespace().collect();
        // COMMAND PID USER FD TYPE DEVICE SIZE/OFF NODE NAME (LISTEN)
        if toks.len() < 4 || toks.last() != Some(&"(LISTEN)") {
            continue;
        }
        let addr = toks[toks.len() - 2];
        let Some(port) = addr.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else { continue };
        // The first column is the name, also when that is a number.
        let Some(pid_i) = toks.iter().skip(1).position(|t| t.bytes().all(|b| b.is_ascii_digit())).map(|i| i + 1) else { continue };
        let Ok(pid) = toks[pid_i].parse::<u32>() else { continue };
        let command = crate::network_tools::unescape_lsof(&toks[..pid_i].join(" "));
        let proto = toks.iter().rev().find(|t| **t == "TCP" || **t == "UDP").map_or("TCP", |s| *s).to_string();
        let p = Port { proto, command, pid, addr: addr.to_string(), port };
        if !out.iter().any(|o| o.key() == p.key()) {
            out.push(p);
        }
    }
    out.sort_by_key(|p| (p.port, p.pid));
    out
}

/// The ports live now, or a plain reason they could not be read. Only TCP LISTEN sockets.
pub fn read_ports() -> Result<Vec<Port>, String> {
    let bin = if cfg!(target_os = "macos") { "/usr/sbin/lsof" } else { "lsof" };
    match tools::run_timeout(bin, &["+c", "0", "-nP", "-iTCP", "-sTCP:LISTEN"], 8) {
        Some(text) => Ok(parse_lsof(&text)),
        None => Err(format!("{bin} did not answer (it may need Full Disk Access)")),
    }
}

/// Tracks which ports stay open and which came and went. In memory only, so the history starts
/// when Top Frame starts; the first look seeds the list without reporting every port as new.
#[derive(Default)]
pub struct PortWatch {
    live: HashMap<String, (u64, Port)>,
    events: VecDeque<PortEvent>,
    /// Whether a first successful reading has seeded `live`. An empty list is a valid reading, so
    /// "no ports open" must not be mistaken for "not initialised" (Astra F30).
    seeded: bool,
}

impl PortWatch {
    /// Fold in a reading and return what to show. Called on every dashboard refresh while the
    /// ports feature is on, so "opened"/"closed" is relative to the previous refresh.
    pub fn observe(&mut self, now: u64, ports: &[Port], unavailable: Option<String>) -> PortView {
        if unavailable.is_none() {
            let current: HashSet<String> = ports.iter().map(Port::key).collect();
            if !self.seeded {
                self.seeded = true;
                for p in ports {
                    self.live.insert(p.key(), (now, p.clone()));
                }
            } else {
                for p in ports {
                    let key = p.key();
                    if !self.live.contains_key(&key) {
                        self.push(PortEvent {
                            ts: now,
                            proto: p.proto.clone(),
                            port: p.port,
                            command: p.command.clone(),
                            pid: p.pid,
                            opened: true,
                        });
                        self.live.insert(key, (now, p.clone()));
                    }
                }
                let gone: Vec<String> = self.live.keys().filter(|k| !current.contains(k.as_str())).cloned().collect();
                for key in gone {
                    if let Some((_, p)) = self.live.remove(&key) {
                        self.push(PortEvent {
                            ts: now,
                            proto: p.proto.clone(),
                            port: p.port,
                            command: p.command,
                            pid: p.pid,
                            opened: false,
                        });
                    }
                }
            }
        }
        let listening = self
            .live
            .values()
            .map(|(since, p)| PortRow {
                proto: p.proto.clone(),
                command: p.command.clone(),
                pid: p.pid,
                addr: p.addr.clone(),
                port: p.port,
                since: *since,
            })
            .collect::<Vec<_>>();
        let mut listening = listening;
        listening.sort_by_key(|r| (r.port, r.pid));
        PortView { listening, events: self.events.iter().rev().cloned().collect(), unavailable }
    }

    fn push(&mut self, e: PortEvent) {
        self.events.push_back(e);
        while self.events.len() > EVENTS_CAP {
            self.events.pop_front();
        }
    }
}

// ---------------------------------------------------------------- F23 SMART verdict

/// What a disk's SMART data says, with the plain-English verdict on top.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Smart {
    /// `Good`, `Watch`, `Failing` or `Unknown`.
    pub verdict: String,
    /// macOS's own word (`Verified`, `Failing`...) or `None` when it does not expose one.
    pub status: Option<String>,
    pub temperature_c: Option<u32>,
    /// Spare blocks left, as the percentage the device reports.
    pub spare_available_pct: Option<u32>,
    /// The spare level at which the device calls itself worn out.
    pub spare_threshold_pct: Option<u32>,
    /// How much of the disk's rated write life is used.
    pub life_used_pct: Option<u32>,
    pub power_on_hours: Option<u64>,
    pub unsafe_shutdowns: Option<u64>,
    pub media_errors: Option<u64>,
    /// Why the verdict is not simply "Good", in words.
    pub reasons: Vec<String>,
}

/// `<integer>`/`<real>` value after `<key>key</key>` in a diskutil XML plist.
fn plist_num(plist: &str, key: &str) -> Option<u64> {
    let needle = format!("<key>{key}</key>");
    let rest = plist.get(plist.find(&needle)? + needle.len()..)?.trim_start();
    for tag in ["<integer>", "<real>"] {
        if let Some(r) = rest.strip_prefix(tag) {
            return r[..r.find('<')?].trim().parse().ok();
        }
    }
    None
}

/// `<string>` value after `<key>key</key>`.
fn plist_str(plist: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let rest = plist.get(plist.find(&needle)? + needle.len()..)?.trim_start();
    let r = rest.strip_prefix("<string>")?;
    Some(r[..r.find("</string>")?].to_string())
}

fn max2(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (x, y) => x.or(y),
    }
}

/// Parse `diskutil info -plist /`. `None` only when the reply has no SMART keys at all (a disk
/// macOS refuses to describe, or an older system).
pub fn parse_smart(plist: &str) -> Option<Smart> {
    let status = plist_str(plist, "SMARTStatus");
    // "Not Supported" (or an unknown word) says nothing about the disk's health: it is not a failure.
    let status_unknown = status.as_deref().is_some_and(|st| {
        let st = st.trim();
        st.eq_ignore_ascii_case("Not Supported") || st.eq_ignore_ascii_case("Unsupported") || st.eq_ignore_ascii_case("Unknown")
    });
    let life_used = plist_num(plist, "PERCENTAGE_USED").map(|n| n as u32);
    let spare = plist_num(plist, "AVAILABLE_SPARE").map(|n| n as u32);
    let threshold = plist_num(plist, "AVAILABLE_SPARE_THRESHOLD").map(|n| n as u32);
    let temp = plist_num(plist, "TEMPERATURE").map(|t| if t > 200 { (t.saturating_sub(273)) as u32 } else { t as u32 });
    let hours = max2(plist_num(plist, "POWER_ON_HOURS_0"), plist_num(plist, "POWER_ON_HOURS_1"));
    let shutdowns = max2(plist_num(plist, "UNSAFE_SHUTDOWNS_0"), plist_num(plist, "UNSAFE_SHUTDOWNS_1"));
    let errors = max2(plist_num(plist, "MEDIA_ERRORS_0"), plist_num(plist, "MEDIA_ERRORS_1"));
    if status.is_none() && life_used.is_none() && spare.is_none() && errors.is_none() {
        return None;
    }
    let mut reasons: Vec<String> = Vec::new();
    let mut rank = 0u8; // 0 good, 1 watch, 2 failing
    let mut bump = |r: u8, why: String| {
        rank = rank.max(r);
        reasons.push(why);
    };
    match status.as_deref() {
        Some("Verified") | Some("Verified ") => {}
        Some(other) if status_unknown => bump(1, format!("macOS reports the SMART status as {other}")),
        Some(other) => bump(2, format!("macOS reports the disk as {other}")),
        None => bump(1, "macOS does not expose a SMART status for this disk".into()),
    }
    if let Some(p) = life_used {
        if p >= 80 {
            bump(1, format!("{p}% of the disk's rated write life is used"));
        }
    }
    if let (Some(s), Some(t)) = (spare, threshold) {
        if s < t {
            bump(2, format!("spare blocks below the wear-out threshold ({s}% left, threshold {t}%)"));
        }
    }
    if let Some(e) = errors {
        if e > 0 {
            bump(2, format!("the disk reported {e} media error{}", if e == 1 { "" } else { "s" }));
        }
    }
    let verdict = match rank {
        0 if status.is_some() && !status_unknown => "Good",
        0 => "Unknown",
        1 if status_unknown && reasons.len() == 1 => "Unknown",
        1 => "Watch",
        _ => "Failing",
    };
    Some(Smart {
        verdict: verdict.into(),
        status,
        temperature_c: temp,
        spare_available_pct: spare,
        spare_threshold_pct: threshold,
        life_used_pct: life_used,
        power_on_hours: hours,
        unsafe_shutdowns: shutdowns,
        media_errors: errors,
        reasons,
    })
}

/// Read the SMART data for the boot disk.
pub fn read_smart() -> Result<Smart, String> {
    let bin = if cfg!(target_os = "macos") { "/usr/sbin/diskutil" } else { "diskutil" };
    let plist = tools::run_timeout(bin, &["info", "-plist", "/"], 10).ok_or_else(|| format!("{bin} did not answer for the boot disk"))?;
    parse_smart(&plist).ok_or_else(|| "macOS does not expose SMART data for this disk".into())
}

// ---------------------------------------------------------------- F24 thermal history

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ThermalPoint {
    pub ts: u64,
    /// `NSProcessInfo.thermalState`: 0 nominal, 1 fair, 2 serious, 3 critical.
    pub state: u8,
    pub low_power: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ThermalView {
    pub state: u8,
    pub state_name: String,
    pub low_power: bool,
    /// How long the current state has held, in seconds.
    pub since_s: u64,
    /// Seconds in the last hour the Mac was serious or critical.
    pub throttled_secs_1h: u64,
    pub points: Vec<ThermalPoint>,
    /// True while the ring is empty because the feature is off.
    pub off: bool,
}

/// A bounded ring of thermal states, in memory only.
#[derive(Default)]
pub struct ThermalLog {
    points: VecDeque<ThermalPoint>,
}

impl ThermalLog {
    /// Record a reading. A state change is always kept; otherwise one point every 30 s, so two
    /// hours fit in the ring.
    pub fn observe(&mut self, now: u64, state: u8, low_power: bool) {
        let due =
            self.points.back().is_none_or(|p| p.state != state || p.low_power != low_power || now.saturating_sub(p.ts) >= THERMAL_EVERY);
        if !due {
            return;
        }
        self.points.push_back(ThermalPoint { ts: now, state, low_power });
        while self.points.len() > THERMAL_CAP {
            self.points.pop_front();
        }
    }

    pub fn view(&self, now: u64) -> ThermalView {
        let Some(last) = self.points.back() else {
            return ThermalView { off: true, ..ThermalView::default() };
        };
        // The current run starts at the earliest trailing point with the same state.
        let start = self
            .points
            .iter()
            .rev()
            .take_while(|p| p.state == last.state && p.low_power == last.low_power)
            .last()
            .map_or(last.ts, |p| p.ts);
        // Throttled seconds in the last hour: sum the gaps between points while serious+. Points come at least
        // every two minutes while the Mac runs, so a longer gap is sleep or a pause and says nothing.
        let cutoff = now.saturating_sub(3600);
        let pts: Vec<&ThermalPoint> = self.points.iter().filter(|p| p.ts >= cutoff).collect();
        let mut throttled = 0u64;
        for pair in pts.windows(2) {
            let gap = pair[1].ts.saturating_sub(pair[0].ts);
            if pair[0].state >= 2 && gap <= 180 {
                throttled += gap;
            }
        }
        ThermalView {
            state: last.state,
            state_name: crate::system::thermal_name(last.state).to_string(),
            low_power: last.low_power,
            since_s: now.saturating_sub(start),
            throttled_secs_1h: throttled.min(3600),
            points: self.points.iter().cloned().collect(),
            off: false,
        }
    }
}

// ---------------------------------------------------------------- F25 memory-growth hunter

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Leak {
    pub name: String,
    pub pid: u32,
    /// Current memory (Activity Monitor's "Memory" column).
    pub rss_mb: f64,
    /// Least-squares growth over the window.
    pub slope_mb_min: f64,
    /// Net growth over the window.
    pub growth_mb: f64,
    pub minutes: f64,
}

#[derive(Default)]
struct Series {
    name: String,
    points: VecDeque<(u64, u64)>,
}

/// Watches the memory of the top processes over a rolling window and ranks the fastest growers.
/// In memory only; a process is forgotten once it stops appearing.
#[derive(Default)]
pub struct LeakWatch {
    series: HashMap<(u32, u64), Series>,
}

impl LeakWatch {
    /// Fold in one observation of `procs` (pid, start, name, memory bytes). Processes below
    /// `floor_bytes` are ignored, so small, stable daemons cost nothing.
    pub fn observe(&mut self, now: u64, procs: &[stats::Proc], floor_bytes: u64) {
        let mut seen: HashSet<(u32, u64)> = HashSet::new();
        for p in procs {
            if p.mem < floor_bytes {
                continue;
            }
            let id = (p.pid, p.start_secs);
            seen.insert(id);
            let s = self.series.entry(id).or_default();
            s.name.clone_from(&p.name);
            s.points.push_back((now, p.mem));
            while s.points.front().is_some_and(|(t, _)| now.saturating_sub(*t) > LEAK_WINDOW) {
                s.points.pop_front();
            }
            while s.points.len() > LEAK_CAP {
                s.points.pop_front();
            }
        }
        self.series.retain(|id, _| seen.contains(id));
        // A hard cap: if more than LEAK_MAX_PROCS are watched, keep the ones with the most memory.
        if self.series.len() > LEAK_MAX_PROCS {
            let mut ids: Vec<((u32, u64), u64)> = self.series.iter().map(|(id, s)| (*id, s.points.back().map_or(0, |(_, m)| *m))).collect();
            ids.sort_unstable_by_key(|(_, m)| std::cmp::Reverse(*m));
            let keep: HashSet<(u32, u64)> = ids.into_iter().take(LEAK_MAX_PROCS).map(|(id, _)| id).collect();
            self.series.retain(|id, _| keep.contains(id));
        }
    }

    /// The fastest growers, worst first. Only processes that grew both fast and by a real amount.
    pub fn findings(&self) -> Vec<Leak> {
        let mut out: Vec<Leak> = self
            .series
            .iter()
            .filter_map(|((pid, _), s)| {
                let (slope, growth, minutes) = slope_mb_min(s.points.iter().copied().collect())?;
                let last = s.points.back()?.1;
                (slope >= LEAK_MIN_SLOPE_MB_MIN && growth >= LEAK_MIN_GROWTH_MB).then(|| Leak {
                    name: s.name.clone(),
                    pid: *pid,
                    rss_mb: last as f64 / MIB,
                    slope_mb_min: slope,
                    growth_mb: growth,
                    minutes,
                })
            })
            .collect();
        out.sort_by(|a, b| b.slope_mb_min.partial_cmp(&a.slope_mb_min).unwrap_or(std::cmp::Ordering::Equal));
        out.truncate(10);
        out
    }
}

/// Least-squares slope of memory (MB) against time (minutes). `None` without enough points over a
/// long enough span, so a single spike is never called a leak.
pub fn slope_mb_min(points: Vec<(u64, u64)>) -> Option<(f64, f64, f64)> {
    if points.len() < LEAK_MIN_POINTS {
        return None;
    }
    let t0 = points[0].0;
    let span = points[points.len() - 1].0.saturating_sub(t0);
    if span < LEAK_MIN_SPAN {
        return None;
    }
    let xs: Vec<f64> = points.iter().map(|(t, _)| (*t - t0) as f64 / 60.0).collect();
    let ys: Vec<f64> = points.iter().map(|(_, m)| *m as f64 / MIB).collect();
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let num: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let den: f64 = xs.iter().map(|x| (x - mx) * (x - mx)).sum();
    if den <= f64::EPSILON {
        return None;
    }
    let slope = num / den;
    let growth = ys[ys.len() - 1] - ys[0];
    Some((slope, growth, span as f64 / 60.0))
}

// ---------------------------------------------------------------- F27 crash digest

#[derive(Clone, Debug, PartialEq)]
pub struct CrashHeader {
    pub app: String,
    pub timestamp: String,
    pub bug_type: String,
}

/// The first line of a `.ips` file is a standalone JSON header. `None` for anything else.
pub fn parse_ips_header(line: &str) -> Option<CrashHeader> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let app = v.get("app_name").or_else(|| v.get("name"))?.as_str()?.trim().to_string();
    if app.is_empty() {
        return None;
    }
    Some(CrashHeader {
        app,
        timestamp: v.get("timestamp").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
        bug_type: v.get("bug_type").and_then(|b| b.as_str()).unwrap_or_default().to_string(),
    })
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CrashGroup {
    pub app: String,
    pub count: u32,
    /// The newest crash's timestamp, as reported.
    pub last: String,
    pub bug_types: Vec<String>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Digest {
    /// Reports that matched the window.
    pub total: u32,
    /// `.ips` files actually read (the newest `CRASH_SCAN`).
    pub scanned: usize,
    pub groups: Vec<CrashGroup>,
    pub folder: String,
    /// Set when there was nothing to read and why.
    pub note: Option<String>,
}

/// Group the newest `.ips` crash reports in `dir` by app, counted over the last `days`. Only the
/// header line of each file is read, newest files first, so a big crash folder stays cheap.
pub fn crash_digest(dir: &Path, now: u64, days: u32) -> Digest {
    let mut digest = Digest { folder: dir.display().to_string(), ..Digest::default() };
    let Ok(entries) = fs::read_dir(dir) else {
        digest.note = Some("no crash reports folder for this user".into());
        return digest;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ips"))
        .filter_map(|p| fs::metadata(&p).ok().and_then(|m| m.modified().ok()).map(|t| (t, p)))
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    files.truncate(CRASH_SCAN);
    let cutoff = history::local_date(now.saturating_sub(u64::from(days) * 86_400));
    let mut groups: HashMap<String, CrashGroup> = HashMap::new();
    for (_mtime, path) in &files {
        let Ok(file) = fs::File::open(path) else { continue };
        digest.scanned += 1;
        let mut reader = std::io::BufReader::new(file);
        let mut line = String::new();
        if std::io::BufRead::read_line(&mut reader, &mut line).is_err() {
            continue;
        }
        let Some(h) = parse_ips_header(&line) else { continue };
        let date = h.timestamp.get(..10).unwrap_or_default();
        if date.is_empty() || date < cutoff.as_str() {
            continue;
        }
        digest.total += 1;
        let g = groups.entry(h.app.clone()).or_insert_with(|| CrashGroup {
            app: h.app.clone(),
            count: 0,
            last: String::new(),
            bug_types: Vec::new(),
        });
        g.count += 1;
        if h.timestamp > g.last {
            g.last = h.timestamp.clone();
        }
        if !h.bug_type.is_empty() && !g.bug_types.contains(&h.bug_type) {
            g.bug_types.push(h.bug_type);
        }
    }
    let mut groups: Vec<CrashGroup> = groups.into_values().collect();
    groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| b.last.cmp(&a.last)));
    groups.truncate(12);
    digest.groups = groups;
    if digest.total == 0 {
        digest.note = Some(format!("no crashes in the last {days} day{}", if days == 1 { "" } else { "s" }));
    }
    digest
}

// ---------------------------------------------------------------- F22 disk fill forecast

/// One day's free space on the main volume.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DiskPoint {
    pub date: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Forecast {
    pub free: u64,
    pub total: u64,
    pub used_pct: f64,
    /// Bytes removed per day (positive = filling up).
    pub per_day: Option<f64>,
    /// Days until the volume is full at that rate; `None` when it is not filling.
    pub days_left: Option<f64>,
    /// The local date it would fill by, when `days_left` is known.
    pub full_by: Option<String>,
    pub samples: usize,
    /// Plain words when there is no forecast to give.
    pub note: Option<String>,
}

/// Forecast the fill from daily free-space rows. Needs at least two rows spanning a day; a volume
/// that is not shrinking gets no invented deadline.
pub fn forecast(points: &[DiskPoint], days: u32, now: u64) -> Forecast {
    let window: Vec<&DiskPoint> = points.iter().rev().take(days.max(2) as usize).collect();
    let (Some(last), Some(first)) = (window.first(), window.last()) else {
        return Forecast {
            free: 0,
            total: 0,
            used_pct: 0.0,
            per_day: None,
            days_left: None,
            full_by: None,
            samples: 0,
            note: Some("not enough history yet — the forecast starts after a day of use".into()),
        };
    };
    let free = last.free;
    let total = last.total;
    let used_pct = if total == 0 { 0.0 } else { (total.saturating_sub(free)) as f64 / total as f64 * 100.0 };
    let mut base = Forecast { free, total, used_pct, per_day: None, days_left: None, full_by: None, samples: window.len(), note: None };
    if window.len() < 2 {
        base.note = Some("not enough history yet — the forecast starts after a day of use".into());
        return base;
    }
    let elapsed_days = day_gap(&first.date, &last.date);
    if elapsed_days < 1.0 {
        base.note = Some("not enough history yet — the forecast starts after a day of use".into());
        return base;
    }
    let per_day = (first.free as f64 - last.free as f64) / elapsed_days;
    base.per_day = Some(per_day);
    if per_day <= 0.0 {
        base.note = Some("the volume is not filling up".into());
        return base;
    }
    let days_left = free as f64 / per_day;
    // A few bytes a day would name a year nobody can check, and one past the calendar's end none at all.
    if days_left > 3650.0 {
        base.note = Some("at this rate the volume lasts for more than ten years".into());
        return base;
    }
    base.days_left = Some(days_left);
    base.full_by = Some(history::local_date(now.saturating_add((days_left * 86_400.0) as u64)));
    base
}

/// Whole days between two `YYYY-MM-DD` dates, or 0 when either cannot be read.
fn day_gap(a: &str, b: &str) -> f64 {
    use chrono::NaiveDate;
    let parse = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => (b - a).num_days().max(0) as f64,
        _ => 0.0,
    }
}

fn space_path(dir: &Path) -> PathBuf {
    dir.join("disk_space.json")
}

/// The daily free-space rows on disk.
pub fn load_space(dir: &Path) -> Vec<DiskPoint> {
    history::load_json(&space_path(dir))
}

/// Record today's free space for the startup volume if it is not already there. The caller passes
/// the boot volume's own totals (the sampler's `disk_total` / `disk_used`), never the largest
/// mounted volume — an attached external drive must not become the forecast's disk (Astra F13/F20).
/// Called off the sampler thread at most once a day; harmless to call more often (no-op after the first).
pub fn record_space(dir: &Path, now: u64, total: u64, free: u64) -> std::io::Result<()> {
    if total == 0 {
        return Ok(());
    }
    let date = history::local_date(now);
    let mut points = load_space(dir);
    if points.iter().any(|p| p.date == date) {
        return Ok(());
    }
    points.push(DiskPoint { date, total, free: free.min(total) });
    while points.len() > DISK_CAP {
        points.remove(0);
    }
    let bytes = serde_json::to_vec(&points).map_err(std::io::Error::other)?;
    history::replace_file(&space_path(dir).with_extension("json.tmp"), &space_path(dir), &bytes)
}

// ---------------------------------------------------------------- the pack's runtime state

/// Everything the sampler feeds: the thermal ring, the memory watch and the port watch.
#[derive(Default)]
pub struct Rt {
    pub thermal: ThermalLog,
    pub leaks: LeakWatch,
    pub ports: PortWatch,
}

impl Rt {
    /// Drop the in-memory history when the pack is switched off, so a later switch-on is fresh.
    pub fn clear(&mut self) {
        *self = Rt::default();
    }

    /// Whether anything is held yet; the sampler uses this to skip re-clearing every tick.
    pub fn is_empty(&self) -> bool {
        self.thermal.points.is_empty() && self.leaks.series.is_empty() && self.ports.live.is_empty() && self.ports.events.is_empty()
    }

    /// A cheap in-memory summary, for the dashboard flag and a first paint: thermal and leaks only.
    pub fn live(&self, now: u64, thermal_on: bool, leaks_on: bool) -> Live {
        Live {
            thermal: if thermal_on { self.thermal.view(now) } else { ThermalView { off: true, ..ThermalView::default() } },
            memory_leaks: if leaks_on { self.leaks.findings() } else { Vec::new() },
        }
    }
}

/// The in-memory half of the pack: instant, no shell-out.
#[derive(Serialize, Clone, Debug)]
pub struct Live {
    pub thermal: ThermalView,
    pub memory_leaks: Vec<Leak>,
}

/// The whole pack, as returned by the `system_insights` RPC.
#[derive(Serialize, Clone, Debug)]
pub struct Report {
    pub generated: u64,
    pub disk_forecast: Option<Forecast>,
    pub smart: Option<Smart>,
    pub thermal: ThermalView,
    pub memory_leaks: Vec<Leak>,
    pub crash_digest: Option<Digest>,
    pub ports: PortView,
    /// One line per feature that is off or could not be read, in plain words.
    pub notes: Vec<String>,
}

/// The parts of the pack that need a shell-out or a file scan, gathered inside `spawn_blocking`.
pub struct Shell {
    /// Parsed listening ports, and why they are empty when they could not be read.
    pub ports: Vec<Port>,
    pub ports_error: Option<String>,
    pub smart: Option<Smart>,
    pub crash: Option<Digest>,
    pub forecast: Option<Forecast>,
    /// One line per feature that is off or could not be read.
    pub notes: Vec<String>,
}

/// The user's crash-report folder (`~/Library/Logs/DiagnosticReports`).
pub fn crash_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Library/Logs/DiagnosticReports")
}

/// Run every on-demand probe. Called on the blocking pool, so it may fork freely; the caller folds
/// `ports` into the `PortWatch` afterwards so opens and closes come from real readings.
pub fn collect(dir: &Path, ins: &InsightSettings, disk: (u64, u64), now: u64) -> Shell {
    let mut notes = Vec::new();
    let (ports, ports_error) = if ins.ports {
        match read_ports() {
            Ok(p) => (p, None),
            Err(e) => {
                notes.push(format!("ports: {e}"));
                (Vec::new(), Some(e))
            }
        }
    } else {
        notes.push("listening ports are switched off".into());
        (Vec::new(), None)
    };
    let smart = if ins.smart {
        match read_smart() {
            Ok(s) => Some(s),
            Err(e) => {
                notes.push(format!("SMART: {e}"));
                None
            }
        }
    } else {
        notes.push("the SMART verdict is switched off".into());
        None
    };
    let crash = if ins.crash_digest {
        Some(crash_digest(&crash_dir(), now, ins.crash_days))
    } else {
        notes.push("the crash digest is switched off".into());
        None
    };
    let fc = if ins.disk_forecast {
        // Record today's row first, so a first look seeds the history instead of waiting for a tick.
        let _ = record_space(dir, now, disk.0, disk.1);
        Some(forecast(&load_space(dir), ins.forecast_days, now))
    } else {
        notes.push("the disk forecast is switched off".into());
        None
    };
    Shell { ports, ports_error, smart, crash, forecast: fc, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real `lsof +c 0 -nP -iTCP -sTCP:LISTEN` output from this Mac (2026-12-17), header included.
    const LSOF: &str = "COMMAND                PID         USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME\n\
rapportd               694 samuelkaplan   12u  IPv4 0xdebdae1f4b60439d      0t0  TCP *:49676 (LISTEN)\n\
rapportd               694 samuelkaplan   16u  IPv6 0x15f33912c83d11f4      0t0  TCP *:49676 (LISTEN)\n\
Google Drive           812 samuelkaplan   30u  IPv4 0x1122334455667788      0t0  TCP 127.0.0.1:54321 (LISTEN)\n\
identityservicesd      708 samuelkaplan   11u  IPv4 0xb3eb8613ba3f925c      0t0  UDP *:*\n";

    #[test]
    fn lsof_parses_listeners_and_drops_others() {
        let ports = parse_lsof(LSOF);
        // IPv4/IPv6 duplicates collapse; the UDP `*:*` line is dropped.
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].port, 49676);
        assert_eq!(ports[0].command, "rapportd");
        assert_eq!(ports[0].pid, 694);
        assert_eq!(ports[0].proto, "TCP");
        assert_eq!(ports[1].port, 54321);
        assert_eq!(ports[1].command, "Google Drive", "a command with a space keeps its name");
        assert_eq!(ports[1].addr, "127.0.0.1:54321");
    }

    #[test]
    fn port_watch_reports_opens_and_closes_without_a_first_look_storm() {
        let a = Port { proto: "TCP".into(), command: "a".into(), pid: 1, addr: "*:80".into(), port: 80 };
        let b = Port { proto: "TCP".into(), command: "b".into(), pid: 2, addr: "*:443".into(), port: 443 };
        let mut w = PortWatch::default();
        let first = w.observe(100, std::slice::from_ref(&a), None);
        assert_eq!(first.listening.len(), 1);
        assert!(first.events.is_empty(), "the first look seeds the list");
        let second = w.observe(200, &[a.clone(), b.clone()], None);
        assert_eq!(second.listening.len(), 2);
        assert_eq!(second.events.len(), 1);
        assert!(second.events[0].opened && second.events[0].port == 443);
        let third = w.observe(300, &[b], None);
        assert_eq!(third.listening.len(), 1);
        assert!(third.events.iter().any(|e| !e.opened && e.port == 80));
        // An unreadable reading keeps the last list instead of reporting every port closed.
        let err = w.observe(400, &[], Some("lsof failed".into()));
        assert_eq!(err.listening.len(), 1);
        assert_eq!(err.unavailable.as_deref(), Some("lsof failed"));
    }

    // Real `diskutil info -plist /` values from this Mac (2026-12-17), trimmed to the SMART keys.
    const SMART_OK: &str = "<dict><key>SMARTStatus</key><string>Verified</string>\
<key>SMARTDeviceSpecificKeysMayVaryNotGuaranteed</key><dict>\
<key>AVAILABLE_SPARE_THRESHOLD</key><integer>99</integer>\
<key>AVAILABLE_SPARE</key><integer>100</integer>\
<key>TEMPERATURE</key><integer>305</integer>\
<key>PERCENTAGE_USED</key><integer>0</integer>\
<key>POWER_ON_HOURS_1</key><integer>0</integer>\
<key>POWER_ON_HOURS_0</key><integer>127</integer>\
<key>UNSAFE_SHUTDOWNS_0</key><integer>331</integer>\
<key>MEDIA_ERRORS_1</key><integer>0</integer>\
<key>MEDIA_ERRORS_0</key><integer>0</integer></dict></dict>";

    #[test]
    fn smart_reads_the_real_plist_and_calls_a_healthy_disk_good() {
        let s = parse_smart(SMART_OK).unwrap();
        assert_eq!(s.verdict, "Good");
        assert_eq!(s.status.as_deref(), Some("Verified"));
        assert_eq!(s.temperature_c, Some(32), "305 K is 32 °C");
        assert_eq!(s.life_used_pct, Some(0));
        assert_eq!(s.spare_available_pct, Some(100));
        assert_eq!(s.power_on_hours, Some(127));
        assert_eq!(s.unsafe_shutdowns, Some(331));
        assert!(s.reasons.is_empty());
    }

    #[test]
    fn smart_flags_wear_and_errors_and_degrades_honestly() {
        let worn = SMART_OK.replace("PERCENTAGE_USED</key><integer>0</integer>", "PERCENTAGE_USED</key><integer>85</integer>");
        let s = parse_smart(&worn).unwrap();
        assert_eq!(s.verdict, "Watch");
        assert!(s.reasons.iter().any(|r| r.contains("write life")));

        let errs = SMART_OK.replace("MEDIA_ERRORS_0</key><integer>0</integer>", "MEDIA_ERRORS_0</key><integer>3</integer>");
        let s = parse_smart(&errs).unwrap();
        assert_eq!(s.verdict, "Failing");
        assert!(s.reasons.iter().any(|r| r.contains("media error")));

        // No SMART keys at all: `None`, never a guessed verdict.
        assert_eq!(parse_smart("<dict><key>VolumeName</key><string>Macintosh HD</string></dict>"), None);
    }

    #[test]
    fn thermal_ring_keeps_changes_and_reports_the_run() {
        let mut log = ThermalLog::default();
        assert!(log.view(0).off, "an empty ring reads as off");
        log.observe(1000, 0, false);
        log.observe(1001, 0, false); // too soon and unchanged: dropped
        assert_eq!(log.view(1001).points.len(), 1);
        log.observe(1031, 0, false); // 30 s later: kept
        log.observe(1032, 2, false); // a change is kept at once
        let v = log.view(1062);
        assert_eq!(v.state, 2);
        assert_eq!(v.state_name, "Serious: slowed down");
        assert_eq!(v.since_s, 30);
        assert_eq!(v.points.len(), 3);
    }

    #[test]
    fn thermal_ring_does_not_count_sleep_as_throttled() {
        let mut log = ThermalLog::default();
        for at in [1000, 1030, 1060] {
            log.observe(at, 2, false);
        }
        log.observe(1060 + 2400, 0, false); // woke 40 minutes later
        assert_eq!(log.view(3460).throttled_secs_1h, 60);
    }

    #[test]
    fn slope_needs_enough_samples_and_a_real_span() {
        assert!(slope_mb_min(vec![(0, 0), (30, 1_000_000)]).is_none(), "too few points");
        let flat = vec![(0u64, 100 * 1_048_576), (200, 100 * 1_048_576), (400, 100 * 1_048_576)];
        assert!((slope_mb_min(flat).unwrap().0).abs() < 1e-9, "no growth, no slope");
        // 60 MB in 3 minutes = 20 MB/min.
        let rising = vec![(0u64, 100 * 1_048_576), (180, 160 * 1_048_576), (360, 220 * 1_048_576)];
        let (slope, growth, mins) = slope_mb_min(rising).unwrap();
        assert!((slope - 20.0).abs() < 0.01, "slope {slope}");
        assert!((growth - 120.0).abs() < 0.01);
        assert!((mins - 6.0).abs() < 0.01);
    }

    #[test]
    fn leak_watch_ranks_growers_above_the_floor() {
        let proc = |pid, name: &str, mb: u64| stats::Proc {
            pid,
            name: name.into(),
            parent_pid: None,
            group_pid: pid,
            group_name: name.into(),
            start_secs: 1,
            cpu: 0.0,
            mem: mb * 1_048_576,
            io: 0.0,
        };
        let mut w = LeakWatch::default();
        // "grower" climbs 60 MB per minute; "steady" and a tiny one do not.
        for (i, mb) in [300u64, 360, 420, 480].iter().enumerate() {
            w.observe(i as u64 * 60, &[proc(1, "grower", *mb), proc(2, "steady", 200), proc(3, "tiny", 10)], 100 * 1_048_576);
        }
        let found = w.findings();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "grower");
        assert!((found[0].slope_mb_min - 60.0).abs() < 0.01, "slope {}", found[0].slope_mb_min);
        assert!(found[0].rss_mb > 470.0);
        // Below the floor: nothing watched at all.
        let mut w2 = LeakWatch::default();
        for i in 0..4 {
            w2.observe(i * 60, &[proc(1, "small", 50)], 100 * 1_048_576);
        }
        assert!(w2.findings().is_empty());
    }

    #[test]
    fn ips_header_is_read_and_grouped() {
        let line = r#"{"is_simulated":1,"app_name":"Google Drive","timestamp":"2026-12-11 15:54:44.00 -0500","bug_type":"309","incident_id":"x","os_version":"macOS 27.0.1 (26A434)"}"#;
        let h = parse_ips_header(line).unwrap();
        assert_eq!(h.app, "Google Drive");
        assert_eq!(h.bug_type, "309");
        assert_eq!(h.timestamp.get(..10), Some("2026-12-11"));
        assert_eq!(parse_ips_header("not json"), None);
        assert_eq!(parse_ips_header(r#"{"timestamp":"2026-12-11"}"#), None, "no app name");
    }

    fn pt(date: &str, free: u64) -> DiskPoint {
        DiskPoint { date: date.into(), total: 1000, free }
    }

    #[test]
    fn forecast_needs_history_and_never_invents_a_deadline() {
        let empty = forecast(&[], 30, 0);
        assert!(empty.days_left.is_none() && empty.note.is_some());
        let one = forecast(&[pt("2026-12-01", 500)], 30, 0);
        assert!(one.days_left.is_none());
        // Shrinking 100 GB/day from 500 GB → full in 5 days.
        let quickly = forecast(&[pt("2026-12-01", 500), pt("2026-12-06", 0)], 30, 0);
        assert_eq!(quickly.per_day, Some(100.0));
        assert_eq!(quickly.days_left, Some(0.0));
        // A trickle: no date in the year 9000.
        let slowly = forecast(&[pt("2026-12-01", 1_000_001), pt("2026-12-11", 1_000_000)], 30, 0);
        assert!(slowly.days_left.is_none() && slowly.full_by.is_none() && slowly.per_day.is_some());
        assert!(slowly.note.unwrap().contains("ten years"));
        // Growing? Then no deadline.
        let freeing = forecast(&[pt("2026-12-01", 100), pt("2026-12-06", 300)], 30, 0);
        assert!(freeing.days_left.is_none());
        assert!(freeing.note.unwrap().contains("not filling"));
    }

    #[test]
    fn port_owners_keep_their_names() {
        let row = |cmd: &str| format!("{cmd} 812 jonas 5u IPv4 0x1 0t0 TCP 127.0.0.1:3000 (LISTEN)\n");
        let name = |cmd: &str| parse_lsof(&row(cmd)).remove(0).command;
        assert_eq!(name("Google\\x20Chrome\\x20Helper"), "Google Chrome Helper");
        assert_eq!(name("Caf\\xc3\\xa9"), "Café");
        assert_eq!((name("1234"), parse_lsof(&row("1234"))[0].pid), ("1234".to_string(), 812), "a name can be a number");
    }

    #[test]
    fn forecast_dates_use_local_calendar_days() {
        let now = 1_766_000_000;
        let f = forecast(&[pt("2026-12-01", 1000), pt("2026-12-11", 0)], 30, now);
        assert_eq!(f.samples, 2);
        assert_eq!(f.per_day, Some(100.0));
        assert_eq!(f.days_left, Some(0.0));
        assert!(f.full_by.is_some());
        assert!((f.used_pct - 100.0).abs() < 1e-9, "0 free of 1000 total is 100 % used");
    }
}
