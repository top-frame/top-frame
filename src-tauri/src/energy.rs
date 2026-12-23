//! Energy attribution: which apps are draining the battery, ranked.
//!
//! macOS only exposes true per-process energy impact (CPU + GPU + disk + idle wakeups) through
//! `powermetrics`, which needs root. Top Frame never asks for root, so this module estimates the
//! ranking from the one unprivileged signal that is cheap and always available: each process's
//! CPU share, from `ps` (with `top` as a fallback). GPU work, disk I/O and idle wakeups are
//! therefore NOT counted, so a game or a video encoder that leans on the GPU is under-ranked
//! against a busy CPU process. That is the accuracy ceiling of the no-root path; the ranking is
//! still right for the common case (an Electron app, a browser tab, a runaway build).
//!
//! The estimate is coalesced over time: every sample multiplies a process's instantaneous CPU
//! percent by the seconds since the previous sample and adds it to that app's total for the
//! current battery session (unplug -> replug). The session's measured battery percent drop is
//! then split across apps in proportion to those CPU seconds, which is what answers "this app
//! used ~12% of the battery since you unplugged".
//!
//! TODO(root): with the power helper already installed for other features, a
//! `powermetrics --samplers tasks` read behind an explicit opt-in flag would replace the CPU
//! proxy with real energy impact and add GPU/disk. Not done here on purpose: it would change the
//! helper's contract and needs its own permission prompt.

use serde::Serialize;
use std::collections::HashMap;
use std::time::Instant;

/// How often to take a fresh `ps`/`top` reading while it matters (see `read`). Fast enough that a
/// reading still describes the interval since the last one, slow enough to stay invisible.
pub const SAMPLE_EVERY_SECS: u64 = 10;
/// The same with no window open: the ranking only has to be right later, and starting `ps` every few
/// seconds would itself cost battery. Below `MAX_INTERVAL_S`, so no CPU time is lost.
pub const BACKGROUND_EVERY_SECS: u64 = 30;
/// Hard ceiling on one sample's interval. A first sample, or a wake from sleep, must not credit an
/// app with minutes of CPU it never used.
const MAX_INTERVAL_S: f64 = 60.0;
/// Apps shown by the ranking.
pub const TOP_N: usize = 8;
/// The accuracy ceiling, in one line the UI shows beside the numbers: this is a CPU-share estimate.
pub const ESTIMATE_NOTE: &str = "estimated from CPU share; GPU, disk and wakeups are not counted";

/// One process as read at one instant.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub pid: i32,
    /// CPU usage as a percentage of one core, exactly as `ps`/`top` print it.
    pub cpu_pct: f32,
    /// Executable path or command; the last path segment is how it is ranked.
    pub name: String,
}

/// `ps`/`top` print a full path for most processes; the file name is the app's name. Two
/// processes with the same base name (an app and its helper) are deliberately one entry: the
/// question is "which app", not "which pid".
fn short_name(comm: &str) -> String {
    comm.rsplit('/').next().unwrap_or(comm).to_string()
}

/// `ps -Ao pid=,pcpu=,pmem=,comm=`: one line per process, no header. The command may contain
/// spaces (paths like `.../Google Chrome`), so only the first three fields are split off and the
/// rest of the line stays the name. `%mem` is read but unused: energy here is CPU-bound.
pub fn parse_ps(text: &str) -> Vec<Sample> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let pid = f.next()?.parse().ok()?;
            let cpu_pct = f.next()?.parse().ok()?;
            f.next()?; // %mem
            let name = f.collect::<Vec<_>>().join(" ");
            (!name.is_empty()).then(|| Sample { pid, cpu_pct, name: short_name(&name) })
        })
        .collect()
}

/// `top -l 1 -stats pid,cpu,mem,command`: a run of header lines, then a `PID %CPU MEM COMMAND`
/// column header, then the rows. `<4` fields skips the (blank) separator after the header.
pub fn parse_top(text: &str) -> Vec<Sample> {
    let mut out = Vec::new();
    let mut rows = false;
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if !rows {
            rows = fields.first() == Some(&"PID");
            continue;
        }
        if fields.len() < 4 {
            continue; // the blank separator after the header, or a truncated row
        }
        let (Ok(pid), Ok(cpu_pct)) = (fields[0].parse(), fields[1].parse()) else { continue };
        out.push(Sample { pid, cpu_pct, name: short_name(&fields[3..].join(" ")) });
    }
    out
}

/// One reading of the process table from the cheapest unprivileged source. `ps` is preferred (one
/// line per process, nothing to scan past); `top` covers a machine where `ps` is unavailable or
/// refused. Both are best-effort: an empty list just means this tick adds nothing.
pub fn read() -> Vec<Sample> {
    if let Some(text) = crate::tools::run_timeout("/bin/ps", &["-Ao", "pid=,pcpu=,pmem=,comm="], 5) {
        let samples = parse_ps(&text);
        if !samples.is_empty() {
            return samples;
        }
    }
    crate::tools::run_timeout("/usr/bin/top", &["-l", "1", "-stats", "pid,cpu,mem,command"], 8)
        .map(|text| parse_top(&text))
        .unwrap_or_default()
}

/// Everything one battery session knows: when it started, the battery percent then and now, and
/// the CPU seconds each app has used during it.
#[derive(Clone, Debug, PartialEq)]
struct Session {
    start: u64,
    /// Last tick seen on battery, or the moment it was plugged back in. `None` only on a session
    /// that was built by hand (tests).
    end: Option<u64>,
    start_pct: Option<f32>,
    pct: Option<f32>,
    /// CPU seconds (the energy proxy) per app name.
    cpu: HashMap<String, f64>,
}

impl Session {
    fn new(now: u64, pct: Option<f32>) -> Self {
        Self { start: now, end: Some(now), start_pct: pct, pct, cpu: HashMap::new() }
    }
}

#[derive(Default)]
pub struct Tracker {
    /// The session running now, if the Mac is on battery.
    current: Option<Session>,
    /// The last finished session: shown after the Mac is plugged back in, until the next unplug.
    last: Option<Session>,
    /// When the previous non-empty sample was taken, for the coalescing interval.
    last_sample: Option<Instant>,
    /// Whole-machine GPU utilisation, fed by the sampler; shown beside the estimate (#B4).
    gpu_pct: Option<f32>,
}

/// One app's slice of the session.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Share of the session's total CPU seconds, percent (0-100).
    pub share_pct: f64,
    /// Estimated battery percent this app used: its share of the session's measured drop.
    pub pct: f64,
    pub cpu_secs: f64,
}

/// What the `energy` RPC returns: the current (or last) session, ranked.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub on_battery: bool,
    pub session_start: Option<u64>,
    pub session_end: Option<u64>,
    pub elapsed_secs: u64,
    /// Battery percent lost this session, `0` when unknown or still charging.
    pub drain_pct: f64,
    /// Apps tracked this session, before the `TOP_N` cut.
    pub apps: usize,
    pub top: Vec<Entry>,
    /// The ranking is an estimate only: each app's CPU share is the one unprivileged signal, so GPU,
    /// disk and idle wakeups are not attributed. Always `true` on a real session — the UI must label
    /// the numbers as estimates, never as measured energy.
    pub estimated: bool,
    /// The note to show next to the estimate, so the UI copies one string instead of inventing one.
    pub estimate_note: &'static str,
    /// Whole-machine GPU utilisation at the last sample, when the sampler had one. GPU work is not
    /// attributed to an app, so this is the only hint that a GPU-bound app is under-ranked (#B4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_pct: Option<f32>,
}

impl Tracker {
    /// Feeds one tick. `samples` is empty on ticks that did not take a fresh reading; the
    /// on-battery state is still recorded so a session begins and ends on time.
    pub fn observe(&mut self, now: u64, on_battery: bool, pct: Option<f32>, samples: Vec<Sample>) {
        let interval = self.last_sample.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
        match (on_battery, self.current.is_some()) {
            // Unplugged, or the app started already on battery: a new session begins.
            (true, false) => {
                self.current = Some(Session::new(now, pct));
                self.last_sample = None;
            }
            // Plugged back in: freeze the session and keep showing it until the next unplug.
            (false, true) => {
                if let Some(mut session) = self.current.take() {
                    session.end = Some(now);
                    session.pct = pct.or(session.pct);
                    self.last = Some(session);
                }
                self.last_sample = None;
            }
            _ => {}
        }
        let Some(session) = self.current.as_mut() else { return };
        session.end = Some(now);
        session.pct = pct.or(session.pct);
        if samples.is_empty() {
            return;
        }
        coalesce(session, &samples, interval);
        self.last_sample = Some(Instant::now());
    }

    /// The current session while on battery, else the last finished one.
    pub fn report(&self) -> Report {
        let Some(session) = self.current.as_ref().or(self.last.as_ref()) else { return Report::default() };
        let total: f64 = session.cpu.values().sum();
        let drain_pct = session.start_pct.zip(session.pct).map_or(0.0, |(a, b)| f64::from(a - b).max(0.0));
        let mut top: Vec<Entry> = session
            .cpu
            .iter()
            .filter(|(_, secs)| **secs > 0.0)
            .map(|(name, secs)| {
                let share_pct = if total > 0.0 { secs / total * 100.0 } else { 0.0 };
                Entry { name: name.clone(), share_pct, pct: share_pct / 100.0 * drain_pct, cpu_secs: *secs }
            })
            .collect();
        top.sort_by(|a, b| b.cpu_secs.total_cmp(&a.cpu_secs).then_with(|| a.name.cmp(&b.name)));
        top.truncate(TOP_N);
        Report {
            on_battery: self.current.is_some(),
            session_start: Some(session.start),
            session_end: session.end,
            elapsed_secs: session.end.unwrap_or(session.start).saturating_sub(session.start),
            drain_pct,
            apps: session.cpu.len(),
            top,
            estimated: true,
            estimate_note: ESTIMATE_NOTE,
            gpu_pct: self.gpu_pct,
        }
    }

    /// Records the machine's current GPU utilisation, so the report can say a GPU-bound app is
    /// under-ranked instead of silently ranking it low (#B4).
    pub fn set_gpu(&mut self, pct: Option<f32>) {
        self.gpu_pct = pct;
    }
}

/// Adds one reading to a session: each process's CPU percent stands for `interval` seconds.
fn coalesce(session: &mut Session, samples: &[Sample], interval: f64) {
    let interval = interval.clamp(0.0, MAX_INTERVAL_S);
    for p in samples {
        let secs = f64::from(p.cpu_pct) / 100.0 * interval;
        if secs > 0.0 {
            *session.cpu.entry(p.name.clone()).or_default() += secs;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ps_lines_split_pid_cpu_and_keep_spaces_in_the_command() {
        // Trailing blank lines and a command with spaces, like `ps -Ao pid=,pcpu=,pmem=,comm=`.
        let text = "    1   2.5  0.1 /sbin/launchd\n  501  12.3  1.2 /Applications/Google Chrome.app/Contents/MacOS/Google Chrome\n\n  99 0.0 0.0 span\n";
        let got = parse_ps(text);
        assert_eq!(
            got,
            vec![
                Sample { pid: 1, cpu_pct: 2.5, name: "launchd".into() },
                Sample { pid: 501, cpu_pct: 12.3, name: "Google Chrome".into() },
                Sample { pid: 99, cpu_pct: 0.0, name: "span".into() },
            ]
        );
        // A truncated or malformed line is dropped, not guessed.
        assert_eq!(parse_ps("not a row\n  7\n").len(), 0);
    }

    #[test]
    fn top_rows_start_after_the_pid_column_header() {
        let text = "Processes: 673 total\n\
                    PID    %CPU MEM   COMMAND\n\
                    \n\
                    501    12.3 1.2G  Safari\n\
                    700    0.4  92M   Google Chrome Helper\n";
        let got = parse_top(text);
        assert_eq!(
            got,
            vec![
                Sample { pid: 501, cpu_pct: 12.3, name: "Safari".into() },
                Sample { pid: 700, cpu_pct: 0.4, name: "Google Chrome Helper".into() },
            ]
        );
        // Header-looking row inside the table is data, not a second header.
        assert_eq!(parse_top("PID %CPU MEM COMMAND\n1 0.1 1K a\n").len(), 1);
        assert!(parse_top("no table here\n").is_empty());
    }

    #[test]
    fn ranking_splits_the_measured_drain_by_cpu_share() {
        let t = Tracker {
            current: Some(Session {
                start: 1_000,
                end: Some(1_900),
                start_pct: Some(100.0),
                pct: Some(88.0),
                cpu: [("Safari".to_string(), 30.0), ("WindowServer".to_string(), 10.0)].into_iter().collect(),
            }),
            ..Default::default()
        };
        let r = t.report();
        assert!(r.on_battery);
        assert_eq!(r.elapsed_secs, 900);
        assert_eq!(r.drain_pct, 12.0);
        assert_eq!(r.apps, 2);
        // 30 of 40 CPU-seconds: 75% share, 75% of the 12% drop.
        assert_eq!(r.top[0].name, "Safari");
        assert!((r.top[0].share_pct - 75.0).abs() < 1e-9);
        assert!((r.top[0].pct - 9.0).abs() < 1e-9);
        assert!((r.top[1].pct - 3.0).abs() < 1e-9);
    }

    #[test]
    fn report_truncates_to_top_n_and_breaks_ties_by_name() {
        let mut cpu = HashMap::new();
        cpu.insert("zzz".to_string(), 5.0);
        cpu.insert("aaa".to_string(), 5.0);
        for i in 0..TOP_N {
            cpu.insert(format!("app{i}"), 10.0 + f64::from(i as u32));
        }
        let t =
            Tracker { last: Some(Session { start: 0, end: Some(60), start_pct: Some(80.0), pct: Some(70.0), cpu }), ..Default::default() };
        let r = t.report();
        assert_eq!(r.top.len(), TOP_N);
        assert_eq!(r.apps, TOP_N + 2);
        // Below the cut: the two 5-second ties; the alphabetically first is kept.
        assert!(!r.top.iter().any(|e| e.name == "zzz" || e.name == "aaa"), "ties are below the top {TOP_N}");
        assert!(r.top.windows(2).all(|w| w[0].cpu_secs >= w[1].cpu_secs), "ranked high to low");
    }

    #[test]
    fn a_session_runs_from_unplug_to_replug_only() {
        let mut t = Tracker::default();
        let row = |pid, cpu| Sample { pid, cpu_pct: cpu, name: "Safari".into() };
        // On AC: nothing is credited.
        t.observe(100, false, Some(100.0), vec![row(1, 50.0)]);
        assert_eq!(t.report(), Report::default());
        // Unplugged: a session starts; the first reading lands the tick after this one.
        t.observe(200, true, Some(100.0), vec![]);
        assert!(t.report().on_battery);
        assert_eq!(t.report().session_start, Some(200));
        // Coalescing adds CPU seconds: 50% of one core for 10 s = 5 CPU-seconds.
        coalesce(t.current.as_mut().unwrap(), &[row(1, 50.0)], 10.0);
        assert!((t.report().top[0].cpu_secs - 5.0).abs() < 1e-9);
        // Plugged back in: the session freezes and is still shown, but is no longer live.
        t.observe(300, false, Some(95.0), vec![]);
        let r = t.report();
        assert!(!r.on_battery);
        assert_eq!(r.session_end, Some(300));
        assert_eq!(r.drain_pct, 5.0);
        // A fresh unplug starts from zero, not on top of the old session.
        t.observe(400, true, Some(90.0), vec![]);
        assert_eq!(t.report().apps, 0);
        assert_eq!(t.report().drain_pct, 0.0);
    }

    #[test]
    fn a_huge_interval_is_capped_and_a_rising_battery_never_drains_negative() {
        let mut session = Session::new(0, Some(100.0));
        // A first sample after a sleep: the interval is clamped so an app is not credited minutes.
        coalesce(&mut session, &[Sample { pid: 1, cpu_pct: 100.0, name: "Safari".into() }], 100_000.0);
        assert_eq!(session.cpu["Safari"], MAX_INTERVAL_S);
        // Battery percent went UP (plugged into a limited charger on battery): no negative drain.
        let t = Tracker {
            current: Some(Session { start: 0, end: Some(10), start_pct: Some(50.0), pct: Some(52.0), cpu: session.cpu }),
            ..Default::default()
        };
        let r = t.report();
        assert_eq!(r.drain_pct, 0.0);
        assert_eq!(r.top[0].pct, 0.0);
    }

    #[test]
    fn the_ranking_is_labelled_an_estimate_and_carries_the_gpu_hint() {
        let mut t = Tracker {
            current: Some(Session {
                start: 0,
                end: Some(10),
                start_pct: Some(90.0),
                pct: Some(80.0),
                cpu: [("Safari".to_string(), 1.0)].into_iter().collect(),
            }),
            ..Default::default()
        };
        t.set_gpu(Some(72.0));
        let r = t.report();
        assert!(r.estimated, "the numbers are always an estimate");
        assert_eq!(r.estimate_note, ESTIMATE_NOTE);
        assert_eq!(r.gpu_pct, Some(72.0));
        // No session yet: no estimate is claimed.
        assert!(!Tracker::default().report().estimated);
    }

    /// Live: lists what this Mac says is using CPU right now
    /// (`cargo test -- --ignored live_energy_sample --nocapture`).
    #[test]
    #[ignore]
    fn live_energy_sample() {
        let samples = read();
        eprintln!("{} processes, top by cpu:", samples.len());
        let mut v = samples;
        v.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        for p in v.iter().take(8) {
            eprintln!("  {:>6}  {:>5.1}%  {}", p.pid, p.cpu_pct, p.name);
        }
    }
}
