//! Small persisted history: today's network usage and the outage log. Both are tiny JSON
//! files next to the settings, written rarely (never on the sampling path).

use crate::ping;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Display, fs, io, path::Path, time::Duration};

pub const MAX_OUTAGES: usize = 50;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn unix_now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Local calendar date, `YYYY-MM-DD`.
pub fn local_date(unix: u64) -> String {
    use chrono::{Local, TimeZone};
    match Local.timestamp_opt(unix as i64, 0).single() {
        Some(t) => t.format("%Y-%m-%d").to_string(),
        None => String::new(),
    }
}

/// Reads a saved JSON file. A damaged one is moved aside, never overwritten by the next save.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| set_aside(path, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => T::default(),
        Err(e) => set_aside(path, e),
    }
}

/// Moves an unreadable file to `*.json.bad`, so the next save cannot overwrite the only
/// copy of its data. The app then starts from empty.
fn set_aside<T: Default>(path: &Path, why: impl Display) -> T {
    let bad = path.with_extension("json.bad");
    match fs::rename(path, &bad) {
        Ok(()) => eprintln!("history: {} could not be read ({why}); kept as {}", path.display(), bad.display()),
        Err(e) => eprintln!("history: {} could not be read ({why}) and could not be moved aside ({e})", path.display()),
    }
    T::default()
}

fn write_json<T: Serialize>(path: &Path, v: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    replace_file(&path.with_extension("json.tmp"), path, &serde_json::to_vec(v).map_err(io::Error::other)?)
}

/// Staging files older than this are left by a save that never reached its rename.
const STAGING_MAX_AGE: Duration = Duration::from_secs(300);

/// Removes staging files from saves that a crash or force quit cut short. Recent ones are kept:
/// they may belong to a save running now.
pub fn remove_stale_staging(dir: &Path) {
    let Ok(files) = fs::read_dir(dir) else { return };
    for file in files.flatten() {
        let name = file.file_name();
        let Some(name) = name.to_str() else { continue };
        if !(name.contains(".json.tmp.") && name.ends_with(".tmp")) {
            continue;
        }
        let stale =
            file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age >= STAGING_MAX_AGE);
        if stale {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Puts the file's bytes on disk before anything written after it, so a crash or a power cut leaves the old
/// file or the new one, never half of it. macOS can promise that order without emptying the drive's cache,
/// which is what `sync_all` does there: tens of milliseconds and a busy drive for every small save.
fn settle(file: &fs::File) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: a plain fcntl on an open file; a file system without barriers refuses it.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_BARRIERFSYNC) } != -1 {
            return Ok(());
        }
    }
    file.sync_all()
}

/// Writes `bytes` to a unique private staging file beside `path`, syncs it, then renames it over
/// `path`. The staging file keeps new and replaced history private and avoids stale-temp collisions.
pub fn replace_file(tmp: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let mut name = tmp.file_name().map_or_else(|| std::ffi::OsString::from("history"), |name| name.to_os_string());
    name.push(format!(".{}.{}.{}.tmp", std::process::id(), stamp, n));
    let staging = tmp.with_file_name(name);
    let mut options = fs::OpenOptions::new();
    crate::platform::proc::with_mode(&mut options, 0o600);
    let result = options
        .write(true)
        .create_new(true)
        .open(&staging)
        .and_then(|mut file| file.write_all(bytes).and_then(|_| settle(&file)))
        .and_then(|_| fs::rename(&staging, path));
    if result.is_err() {
        let _ = fs::remove_file(staging);
    }
    result
}

// ---------------------------------------------------------------- usage

/// An app's traffic: (name, down, up).
pub type AppBytes = (String, u64, u64);

/// Network bytes since local midnight, plus the totals of up to 30 earlier days.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Usage {
    pub date: String,
    pub down: u64,
    pub up: u64,
    /// Earlier days, oldest first: (date, down, up).
    pub days: Vec<(String, u64, u64)>,
    /// Today's traffic per app: name -> (down, up).
    pub apps: BTreeMap<String, (u64, u64)>,
    /// Earlier days' top apps, oldest first: (date, [(app, down, up)]).
    pub app_days: Vec<(String, Vec<AppBytes>)>,
    /// Every day of the last two months, today included, for the data plan.
    pub plan_days: crate::plan::DayBytes,
    /// First day a plan for metered networks only was set. Before it nobody looked which network it was.
    pub metered_since: String,
}

/// Days of history kept.
pub const USAGE_DAYS: usize = 30;
/// Apps kept per earlier day.
pub const APPS_PER_DAY: usize = 20;

/// Stands for the apps dropped by a trim, so the rows still add up to the day's totals.
pub const OTHER: &str = "Other";

/// Apps by traffic, largest first. `Other` is not ranked: it is listed last.
pub fn top_apps(apps: &BTreeMap<String, (u64, u64)>, n: usize) -> Vec<(String, u64, u64)> {
    let mut v: Vec<(&String, u64, u64)> = apps.iter().filter(|(k, _)| k.as_str() != OTHER).map(|(k, (d, u))| (k, *d, *u)).collect();
    let cmp = |a: &(&String, u64, u64), b: &(&String, u64, u64)| (b.1 + b.2).cmp(&(a.1 + a.2)).then_with(|| a.0.cmp(b.0));
    if n == 0 {
        v.clear();
    } else if v.len() > n {
        v.select_nth_unstable_by(n - 1, cmp);
        v.truncate(n);
    }
    v.sort_unstable_by(cmp);
    let mut out: Vec<(String, u64, u64)> = v.into_iter().map(|(k, d, u)| (k.clone(), d, u)).collect();
    if let Some((d, u)) = apps.get(OTHER) {
        out.push((OTHER.into(), *d, *u));
    }
    out
}

/// Keeps the `n` largest apps and folds the rest into one `Other` row.
fn fold_apps(apps: &BTreeMap<String, (u64, u64)>, n: usize) -> BTreeMap<String, (u64, u64)> {
    let mut out: BTreeMap<String, (u64, u64)> =
        top_apps(apps, n).into_iter().filter(|(k, _, _)| k != OTHER).map(|(k, d, u)| (k, (d, u))).collect();
    if apps.len() > out.len() {
        let (mut d, mut u) = apps.get(OTHER).copied().unwrap_or_default();
        for (ad, au) in apps.iter().filter(|(k, _)| k.as_str() != OTHER && !out.contains_key(*k)).map(|(_, v)| *v) {
            d += ad;
            u += au;
        }
        out.insert(OTHER.into(), (d, u));
    }
    out
}

/// How many days the date `a` is after `b`; 0 when either is not a date.
fn days_ahead(a: &str, b: &str) -> i64 {
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    day(a).zip(day(b)).map_or(0, |(a, b)| (a - b).num_days())
}

impl Usage {
    pub fn load(path: &Path) -> Self {
        let mut usage: Self = load_json(path);
        if usage.plan_days.is_empty() {
            // Written before there was a data plan: the days are known, on which network is not.
            let today = (usage.date.clone(), usage.down, usage.up);
            let known = usage.days.iter().cloned().chain([today]).filter(|(date, _, _)| !date.is_empty());
            usage.plan_days = known.map(|(date, down, up)| (date, (down + up, 0))).collect();
        }
        usage
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_json(path, self)
    }
    /// Counts traffic for the data plan (call after `add`, which handles the day change).
    pub fn add_plan(&mut self, plan: crate::plan::DataPlan, bytes: u64, metered: bool) {
        // A first day later than today is from a clock that was ahead.
        if plan.gb > 0 && plan.only_metered && (self.metered_since.is_empty() || self.metered_since > self.date) {
            self.metered_since.clone_from(&self.date);
        }
        if !self.plan_days.contains_key(&self.date) {
            crate::plan::prune(&mut self.plan_days, &self.date);
        }
        let day = self.plan_days.entry(self.date.clone()).or_default();
        day.0 += bytes;
        day.1 += if metered { bytes } else { 0 };
    }
    /// Adds traffic; a new local day files the old one away and starts from zero. Returns
    /// whether a new day began (the caller saves then).
    pub fn add(&mut self, today: &str, down: u64, up: u64) -> bool {
        // Dates are `YYYY-MM-DD`: a clock or time zone going back a day stays on the current day
        // instead of filing it twice or out of order.
        // A date further ahead was a wrong clock: left alone, every day until then would count as one.
        // A clock before 2026 is the wrong one itself (it was reset), and must not clear the days.
        if today >= "2026" && days_ahead(&self.date, today) > 1 {
            self.days.retain(|d| d.0.as_str() < today);
            self.app_days.retain(|d| d.0.as_str() < today);
            self.plan_days.retain(|d, _| d.as_str() <= today);
            self.apps.clear();
            self.date.clear();
        }
        let new_day = today > self.date.as_str();
        if new_day {
            let apps = std::mem::take(&mut self.apps);
            if !self.date.is_empty() && !apps.is_empty() {
                self.app_days.push((self.date.clone(), top_apps(&fold_apps(&apps, APPS_PER_DAY), APPS_PER_DAY)));
                let extra = self.app_days.len().saturating_sub(USAGE_DAYS);
                self.app_days.drain(..extra);
            }
            if !self.date.is_empty() {
                let last = std::mem::take(&mut self.date);
                self.days.push((last.clone(), self.down, self.up));
                // Calendar days in between get zero rows, so the chart keeps a true time axis.
                if let (Ok(from), Ok(to)) =
                    (chrono::NaiveDate::parse_from_str(&last, "%Y-%m-%d"), chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d"))
                {
                    let skipped = (to - from).num_days() - 1;
                    let mut day = from;
                    for k in 1..=skipped {
                        let Some(next) = day.succ_opt() else { break };
                        day = next;
                        if skipped - k < USAGE_DAYS as i64 {
                            self.days.push((day.to_string(), 0, 0));
                        }
                    }
                }
                let extra = self.days.len().saturating_sub(USAGE_DAYS);
                self.days.drain(..extra);
            }
            self.date = today.to_string();
            (self.down, self.up) = (0, 0);
        }
        self.down += down;
        self.up += up;
        new_day
    }

    /// Adds per-app traffic to today (call after `add`, which handles the day change).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn add_apps(&mut self, apps: &[(String, u64, u64)]) {
        for (name, d, u) in apps {
            let e = self.apps.entry(name.clone()).or_default();
            (e.0, e.1) = (e.0 + d, e.1 + u);
        }
        // A long day of short-lived tools could grow this without end.
        if self.apps.len() > 200 {
            self.apps = fold_apps(&self.apps, 100);
        }
    }
}

// ---------------------------------------------------------------- outages

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Outage {
    pub start: u64,
    /// `None` while the outage is still going on.
    pub end: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    Started,
    Ended { secs: u64 },
}

/// Detects "every host stopped answering" and "something answers again".
#[derive(Default)]
pub struct Outages {
    pub log: Vec<Outage>,
}

/// All targets have at least 3 probes and the latest 3 all failed.
fn all_down(v: &ping::View) -> bool {
    !v.targets.is_empty() && v.targets.iter().all(|t| t.samples >= 3 && t.hist.iter().rev().take(3).all(|h| h.is_none()))
}

/// Some target answered its latest 3 probes. One reply among failures does not end an outage;
/// a run of replies does (and one dead host cannot hold the outage open).
fn recovered(v: &ping::View) -> bool {
    v.targets.iter().any(|t| t.samples >= 3 && t.hist.iter().rev().take(3).all(|h| h.is_some()))
}

impl Outages {
    pub fn load(path: &Path) -> Self {
        let mut log: Vec<Outage> = load_json(path);
        let excess = log.len().saturating_sub(MAX_OUTAGES);
        if excess > 0 {
            log.drain(..excess);
        }
        // An outage that was open when the app stopped has no known end: close it at its start.
        log.iter_mut().for_each(|o| o.end = o.end.or(Some(o.start)));
        Self { log }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_json(path, &self.log)
    }

    /// Share (0-100) of the last `window` seconds the network was up, from the outage log.
    pub fn up_pct(&self, now: u64, window: u64) -> f64 {
        let from = now.saturating_sub(window);
        let down: u64 = self.log.iter().map(|o| o.end.unwrap_or(now).min(now).saturating_sub(o.start.max(from))).sum();
        100.0 * (1.0 - down.min(window) as f64 / window.max(1) as f64)
    }

    pub fn ongoing(&self) -> bool {
        self.log.last().is_some_and(|o| o.end.is_none())
    }

    pub fn observe(&mut self, now: u64, v: &ping::View) -> Option<Event> {
        if !self.ongoing() && all_down(v) {
            while self.log.len() >= MAX_OUTAGES {
                self.log.remove(0);
            }
            self.log.push(Outage { start: now, end: None });
            return Some(Event::Started);
        }
        if self.ongoing() && recovered(v) {
            let o = self.log.last_mut()?;
            o.end = Some(now);
            let secs = now.saturating_sub(o.start);
            if self.log.len() > MAX_OUTAGES {
                self.log.remove(0);
            }
            return Some(Event::Ended { secs });
        }
        None
    }
}

/// Keep-awake sessions kept in the log.
pub const MAX_AWAKE_SESSIONS: usize = 200;

/// A finished keep-awake session, kept on this Mac only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AwakeSession {
    /// Unix seconds when the session started and when it ended.
    pub start: u64,
    pub end: u64,
    pub secs: u64,
    /// The trigger that held the Mac awake ("Claude Code is working"), or "Manual".
    pub reason: String,
    /// How it ended ("You stopped it.", "The time is up.").
    pub ended: String,
}

/// The keep-awake sessions that finished, oldest first, capped at `MAX_AWAKE_SESSIONS`.
#[derive(Default)]
pub struct AwakeLog {
    sessions: Vec<AwakeSession>,
}

impl AwakeLog {
    pub fn load(path: &Path) -> Self {
        let mut sessions: Vec<AwakeSession> = load_json(path);
        let excess = sessions.len().saturating_sub(MAX_AWAKE_SESSIONS);
        sessions.drain(..excess);
        Self { sessions }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_json(path, &self.sessions)
    }

    pub fn add(&mut self, session: AwakeSession) {
        self.sessions.push(session);
        let excess = self.sessions.len().saturating_sub(MAX_AWAKE_SESSIONS);
        self.sessions.drain(..excess);
    }

    /// The newest `n` sessions, newest first.
    pub fn recent(&self, n: usize) -> Vec<AwakeSession> {
        self.sessions.iter().rev().take(n).cloned().collect()
    }
}

/// Outages that started at or after `from`: how many, and the longest in seconds (one still going counts up to `now`).
pub fn outages_since(log: &[Outage], from: u64, now: u64) -> (usize, u64) {
    let lengths: Vec<u64> = log.iter().filter(|o| o.start >= from).map(|o| o.end.unwrap_or(now).min(now).saturating_sub(o.start)).collect();
    (lengths.len(), lengths.iter().copied().max().unwrap_or(0))
}

/// The outage log as CSV, one row per outage. Times are local ISO 8601 with the UTC offset. An
/// open outage has an empty `end`, and its duration runs up to `now`.
pub fn outages_csv(log: &[Outage], now: u64) -> String {
    use chrono::{Local, TimeZone};
    use std::fmt::Write;
    let stamp = |ts: u64| Local.timestamp_opt(ts as i64, 0).single().map_or(String::new(), |t| t.to_rfc3339());
    let mut out = String::from("start,end,duration_s,ongoing\n");
    for o in log {
        let end = o.end.map_or(String::new(), stamp);
        let secs = o.end.unwrap_or(now).saturating_sub(o.start);
        let _ = writeln!(out, "{},{},{},{}", stamp(o.start), end, secs, o.end.is_none());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outage_csv_has_one_closed_and_one_open_row() {
        let log = [Outage { start: 100, end: Some(160) }, Outage { start: 1000, end: None }];
        let csv = outages_csv(&log, 1090);
        let mut lines = csv.lines();
        assert_eq!(lines.next(), Some("start,end,duration_s,ongoing"));
        let closed: Vec<&str> = lines.next().unwrap().split(',').collect();
        assert_eq!(closed[2..], ["60", "false"]);
        assert_eq!(chrono::DateTime::parse_from_rfc3339(closed[0]).unwrap().timestamp(), 100);
        assert_eq!(chrono::DateTime::parse_from_rfc3339(closed[1]).unwrap().timestamp(), 160);
        let open: Vec<&str> = lines.next().unwrap().split(',').collect();
        assert_eq!(open[1..], ["", "90", "true"]);
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn usage_keeps_thirty_days() {
        let mut u = Usage::default();
        assert!(u.add("2026-01-01", 5, 1));
        assert!(!u.add("2026-01-01", 5, 1));
        assert_eq!((u.down, u.up), (10, 2));
        for d in 2..=40 {
            u.add(&format!("2026-01-{d:02}"), 1, 1);
        }
        assert_eq!(u.days.len(), USAGE_DAYS);
        assert_eq!(u.days.last().unwrap().0, "2026-01-39");
        assert_eq!(u.date, "2026-01-40");
        assert!(!u.add("2026-01-39", 1, 1), "a day back is not a new day");
        assert_eq!(u.date, "2026-01-40");
        let old: Usage = serde_json::from_str(r#"{"date":"2026-01-01","down":1,"up":2}"#).unwrap();
        assert!(old.days.is_empty(), "files from older versions still load");
    }

    #[test]
    fn a_wrong_clock_does_not_break_the_data_plan() {
        let plan = crate::plan::DataPlan { gb: 10, only_metered: true, ..Default::default() };
        let mut u = Usage::default();
        let mut on = |day: &str, bytes: u64| {
            u.add(day, bytes, 0);
            u.add_plan(plan, bytes, true);
            crate::plan::report(plan, &u).unwrap()
        };
        assert_eq!(on("2027-05-01", 5).since.as_deref(), None);
        let right = on("2026-12-25", 7);
        assert_eq!((right.used, right.since.as_deref()), (7, Some("2026-12-25")), "the days of the wrong clock are gone");
        assert_eq!(u.plan_days.len(), 1);
    }

    #[test]
    fn the_data_plan_starts_with_the_days_already_known() {
        let path = std::env::temp_dir().join(format!("topframe-usage-plan-{}.json", std::process::id()));
        fs::write(&path, r#"{"date":"2026-12-25","down":4,"up":1,"days":[["2026-12-24",20,2]]}"#).unwrap();
        let mut u = Usage::load(&path);
        let plan = crate::plan::DataPlan { gb: 10, only_metered: true, ..Default::default() };
        u.add("2026-12-25", 6, 0);
        u.add_plan(plan, 6, true);
        u.add("2026-12-26", 3, 0);
        u.add_plan(plan, 3, false);
        u.save(&path).unwrap();
        let Usage { plan_days: days, metered_since, .. } = Usage::load(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(metered_since, "2026-12-25", "the days before are not known to be metered or not");
        let is = |d: &str, all, metered| (d.to_string(), (all, metered));
        assert_eq!(days.into_iter().collect::<Vec<_>>(), [is("2026-12-24", 22, 0), is("2026-12-25", 11, 6), is("2026-12-26", 3, 0)]);
    }

    fn view(hist: &[Option<f32>]) -> ping::View {
        ping::View {
            targets: vec![ping::Summary {
                host: "h".into(),
                last: hist.last().copied().flatten(),
                samples: hist.len(),
                hist: hist.to_vec(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn app_usage_rolls_over_with_the_day() {
        let mut u = Usage::default();
        u.add("2026-03-01", 10, 1);
        u.add_apps(&[("Safari".into(), 5, 1), ("curl".into(), 1, 0)]);
        u.add_apps(&[("Safari".into(), 5, 0)]);
        assert_eq!(top_apps(&u.apps, 1), vec![("Safari".to_string(), 10, 1)]);
        assert!(u.add("2026-03-02", 1, 1));
        assert!(u.apps.is_empty());
        assert_eq!(u.app_days, vec![("2026-03-01".to_string(), vec![("Safari".to_string(), 10, 1), ("curl".to_string(), 1, 0)])]);
        // Files written before per-app counts existed still load.
        let old: Usage = serde_json::from_str(r#"{"date":"2026-01-01","down":1,"up":2,"days":[]}"#).unwrap();
        assert!(old.apps.is_empty() && old.app_days.is_empty());
    }

    #[test]
    fn per_app_archive_is_independent_of_overall_day_history_length() {
        let mut usage = Usage {
            date: "2026-04-01".into(),
            down: 10,
            up: 2,
            days: vec![("2026-03-31".into(), 8, 1)],
            apps: [("Safari".into(), (6, 1))].into_iter().collect(),
            app_days: Vec::new(),
            plan_days: Default::default(),
            metered_since: String::new(),
        };
        assert!(usage.add("2026-04-02", 1, 1));
        assert_eq!(usage.app_days, vec![("2026-04-01".into(), vec![("Safari".into(), 6, 1)])]);
        assert_eq!(usage.days.last().unwrap(), &("2026-04-01".into(), 10, 2));
    }

    #[test]
    fn usage_rolls_over_at_midnight() {
        let mut u = Usage::default();
        u.add("2026-11-28", 10, 5);
        u.add("2026-11-28", 1, 1);
        assert_eq!((u.down, u.up), (11, 6));
        u.add("2026-11-29", 3, 2);
        assert_eq!((u.date.as_str(), u.down, u.up), ("2026-11-29", 3, 2));
    }

    #[test]
    fn outage_lifecycle() {
        let mut o = Outages::default();
        assert_eq!(o.observe(100, &view(&[Some(1.0), None, None])), None); // only two failures
        assert_eq!(o.observe(110, &view(&[Some(1.0), None, None, None])), Some(Event::Started));
        assert!(o.ongoing());
        assert_eq!(o.observe(120, &view(&[None, None, None, None])), None); // still down, no duplicate
        assert_eq!(o.observe(160, &view(&[None, None, None, Some(9.0)])), None); // one reply: still down
        assert!(o.ongoing());
        assert_eq!(o.observe(170, &view(&[None, None, Some(9.0), Some(9.0), Some(9.0)])), Some(Event::Ended { secs: 60 }));
        assert!(!o.ongoing());
        assert_eq!(o.log.len(), 1);
        // 60 s down in the last 1000 s; nothing before the window counts.
        assert!((o.up_pct(1100, 1000) - 94.0).abs() < 1e-9);
        assert_eq!(o.up_pct(100_000, 1000), 100.0);
        o.log.push(Outage { start: 1000, end: None }); // still down
        assert!((o.up_pct(1100, 1000) - 84.0).abs() < 1e-9);
    }

    fn views(hists: &[&[Option<f32>]]) -> ping::View {
        ping::View {
            targets: hists
                .iter()
                .map(|hist| ping::Summary {
                    host: "h".into(),
                    last: hist.last().copied().flatten(),
                    samples: hist.len(),
                    hist: hist.to_vec(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn one_reply_among_failures_does_not_split_an_outage() {
        let mut o = Outages::default();
        let down = [None, None, None];
        assert_eq!(o.observe(100, &views(&[&down, &down, &down])), Some(Event::Started));
        // The third host answers once; the outage stays open and keeps one entry.
        assert_eq!(o.observe(110, &views(&[&[None, None, None, None], &[None, None, None, None], &[None, None, None, Some(5.0)]])), None);
        assert_eq!(o.observe(120, &views(&[&[None; 5], &[None; 5], &[None, None, None, Some(5.0), None]])), None);
        assert!(o.ongoing());
        assert_eq!(o.log.len(), 1);
        // Three clean rounds in a row end it.
        let answering = [None, None, Some(5.0), Some(5.0), Some(5.0)];
        assert_eq!(o.observe(130, &views(&[&[None; 5], &[None; 5], &answering])), Some(Event::Ended { secs: 30 }));
        assert_eq!(o.log, vec![Outage { start: 100, end: Some(130) }]);
    }

    #[test]
    fn unreadable_history_is_set_aside_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("topframe-history-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("usage.json");
        fs::write(&path, b"{\"date\":\"2026-1").unwrap();
        assert_eq!(Usage::load(&path), Usage::default());
        assert!(!path.exists());
        assert_eq!(fs::read(dir.join("usage.json.bad")).unwrap(), b"{\"date\":\"2026-1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stale_staging_files_are_removed_and_saved_files_kept() {
        let dir = std::env::temp_dir().join(format!("topframe-history-stage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let stray = dir.join("usage.json.tmp.4242.99.0.tmp");
        fs::write(&stray, b"{}").unwrap();
        fs::File::options()
            .write(true)
            .open(&stray)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(3600))
            .unwrap();
        // A recent staging file may belong to a save that is running now.
        let recent = dir.join("usage.json.tmp.4243.99.0.tmp");
        fs::write(&recent, b"{}").unwrap();
        fs::write(dir.join("usage.json"), b"{}").unwrap();
        remove_stale_staging(&dir);
        assert!(!stray.exists());
        assert!(recent.exists());
        assert!(dir.join("usage.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn outage_log_never_exceeds_limit_on_insert() {
        let mut o = Outages { log: (0..MAX_OUTAGES).map(|i| Outage { start: i as u64, end: Some(i as u64 + 1) }).collect() };
        assert_eq!(o.observe(100, &view(&[None, None, None])), Some(Event::Started));
        assert_eq!(o.log.len(), MAX_OUTAGES);
        assert_eq!(o.log.first().unwrap().start, 1);
    }

    #[test]
    fn awake_log_keeps_the_newest_sessions_only() {
        let mut log = AwakeLog::default();
        for i in 0..(MAX_AWAKE_SESSIONS as u64 + 5) {
            log.add(AwakeSession { start: i, end: i + 1, secs: 1, reason: "Manual".into(), ended: "You stopped it.".into() });
        }
        assert_eq!(log.sessions.len(), MAX_AWAKE_SESSIONS);
        assert_eq!(log.sessions.first().unwrap().start, 5);
        assert_eq!(
            log.recent(2).iter().map(|s| s.start).collect::<Vec<_>>(),
            vec![MAX_AWAKE_SESSIONS as u64 + 4, MAX_AWAKE_SESSIONS as u64 + 3]
        );
    }

    #[cfg(unix)]
    #[test]
    fn atomic_persistent_files_are_owner_only_even_when_replacing_a_loose_file() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("topframe-private-history-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("usage.json");
        let tmp = dir.join("usage.json.tmp");
        fs::write(&path, b"old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        replace_file(&tmp, &path, b"private").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"private");
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        assert!(!tmp.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_clock_that_was_wrong_in_the_future_does_not_stop_the_days() {
        let mut u = Usage::default();
        u.add("2026-12-20", 10, 1);
        u.add("2026-12-21", 20, 2);
        u.add("2030-01-01", 5, 0); // the clock was wrong for a moment
        u.apps.insert("Safari".into(), (5, 0));
        assert!(u.add("2026-12-22", 7, 1), "the corrected clock starts a day of its own");
        assert_eq!((u.date.as_str(), u.down, u.up), ("2026-12-22", 7, 1));
        assert!(u.apps.is_empty());
        assert!(u.days.iter().all(|d| d.0.as_str() < "2026-12-22"), "no rows from the future: {:?}", u.days);
        assert!(u.add("2026-12-23", 3, 0));
        assert_eq!(u.days.last(), Some(&("2026-12-22".to_string(), 7, 1)));
        // A clock reset to the past is the wrong one: the current day goes on.
        assert!(!u.add("2001-01-01", 0, 0));
        assert_eq!(u.days.last(), Some(&("2026-12-22".to_string(), 7, 1)));
        // A time zone that goes back a day is not that: the current day goes on.
        assert!(!u.add("2026-12-22", 1, 0));
        assert_eq!((u.date.as_str(), u.down), ("2026-12-23", 4));
    }

    #[test]
    fn skipped_calendar_days_get_zero_rows() {
        let mut u = Usage::default();
        u.add("2026-03-01", 10, 1);
        assert!(u.add("2026-03-04", 2, 2));
        assert_eq!(u.days, vec![("2026-03-01".to_string(), 10, 1), ("2026-03-02".to_string(), 0, 0), ("2026-03-03".to_string(), 0, 0)]);
        assert_eq!((u.down, u.up), (2, 2));
        // A long gap still leaves at most USAGE_DAYS rows, the newest being the day before today.
        u.add("2027-06-01", 1, 1);
        assert_eq!(u.days.len(), USAGE_DAYS);
        assert_eq!(u.days.last().unwrap().0, "2027-05-31");
    }

    #[test]
    fn trimmed_apps_fold_into_other_and_still_add_up() {
        let sum = |m: &BTreeMap<String, (u64, u64)>| m.values().fold((0u64, 0u64), |(d, u), &(x, y)| (d + x, u + y));
        let mut u = Usage::default();
        let apps: Vec<AppBytes> = (0..250u64).map(|i| (format!("app{i}"), i + 1, 1)).collect();
        let (down, up) = apps.iter().fold((0, 0), |(d, u), (_, x, y)| (d + x, u + y));
        u.add("2026-05-01", down, up);
        u.add_apps(&apps);
        assert_eq!(u.apps.len(), 101, "100 apps and Other");
        assert_eq!(sum(&u.apps), (down, up));
        let rows = top_apps(&u.apps, 200);
        assert_eq!(rows.len(), 101);
        assert_eq!(rows.last().unwrap().0, OTHER);
        // Archived days follow the same rule.
        u.add("2026-05-02", 1, 1);
        let archived = &u.app_days[0].1;
        assert_eq!(archived.len(), APPS_PER_DAY + 1);
        assert_eq!(archived.last().unwrap().0, OTHER);
        let (ad, au) = archived.iter().fold((0, 0), |(d, u), (_, x, y)| (d + x, u + y));
        assert_eq!((ad, au), (down, up));
    }

    #[test]
    fn weekly_outage_count_and_longest() {
        let log = [
            Outage { start: 100, end: Some(160) },   // before the window
            Outage { start: 500, end: Some(530) },   // 30 s
            Outage { start: 900, end: Some(1_100) }, // 200 s, the longest
            Outage { start: 1_200, end: None },      // still going: 1 200 .. now
        ];
        assert_eq!(outages_since(&log, 400, 1_300), (3, 200));
        assert_eq!(outages_since(&log, 2_000, 1_300), (0, 0));
    }

    #[test]
    fn date_has_iso_shape() {
        let d = local_date(unix_now());
        assert_eq!(d.len(), 10);
        assert_eq!(&d[4..5], "-");
    }
}
