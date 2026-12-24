//! Live "who is using the network", per process, from `nettop -P -l 1 -x`.
//!
//! Unprivileged: `nettop` holds Apple's network-statistics entitlement, so a plain user can read
//! its per-process byte counters (the kernel's own socket list hides other users' counters). A
//! sample costs about 10 ms. The counters are process-lifetime totals, so one reading has no rate;
//! we keep a short rolling window and diff each process's oldest against its newest reading.
//!
//! `netapps` also reads nettop, but per connection and for the daily per-app totals. This module
//! is the live view: per process, with a rate, ranked, plus the current top talker.
//!
//! TODO(blocking is a separate, larger piece for #290): an app network *blocker* needs a Network
//! Extension (`NEFilterDataProvider`) plus its entitlement, and the signing/notarization work in
//! #262 before it can ship. This module only measures; nothing here stops traffic.

use serde::Serialize;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One process reading: lifetime bytes in and out.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub rx: u64,
    pub tx: u64,
}

/// One row the UI shows: bytes moved across the window, as a rate.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct AppNet {
    pub name: String,
    pub pid: u32,
    /// Bytes in / out over the window (the delta, not the lifetime total).
    pub rx: u64,
    pub tx: u64,
    pub rx_bps: f64,
    pub tx_bps: f64,
    /// Bytes per second, in + out: the ranking key.
    pub bps: f64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Report {
    /// Ranked fastest first.
    pub apps: Vec<AppNet>,
    /// The top row again, so a caller need not guess whether `apps` is empty.
    pub top: Option<AppNet>,
    /// Seconds the window spans.
    pub span_s: f64,
    /// This module only measures. A real per-app network *blocker* needs a Network Extension and its
    /// entitlement (#290), so blocking is not implemented and the UI must not offer it (#B3).
    pub monitor_only: bool,
    /// False for the same reason, spelled out so the UI can bind its copy to a field, not a guess.
    pub blocking: bool,
}

/// Parses `nettop -P -l 1 -x`. Each process line is `<time> <name>.<pid> <bytes_in> <bytes_out> …`
/// after one header line. The name may contain spaces and is not padded for short names, so the
/// name and pid are found by the two integer columns that follow them, never by a column offset.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse(text: &str) -> Vec<Proc> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        // The first pair of integer tokens is bytes_in/bytes_out; the tokens before them are
        // `name.pid` (the name may itself contain spaces).
        let Some(i) = (1..t.len().saturating_sub(2)).find(|&i| t[i + 1].parse::<u64>().is_ok() && t[i + 2].parse::<u64>().is_ok()) else {
            continue;
        };
        let namepid = t[1..=i].join(" ");
        let Some((name, pid)) = namepid.rsplit_once('.') else { continue };
        let Ok(pid) = pid.parse::<u32>() else { continue };
        // nettop pads a name truncated to 15 characters with a trailing space; it is not part of it.
        out.push(Proc { pid, name: name.trim_end().to_string(), rx: t[i + 1].parse().unwrap_or(0), tx: t[i + 2].parse().unwrap_or(0) });
    }
    out
}

/// `nettop -P -l 1 -x`: `-x` keeps the counts as plain integers, `-P` aggregates per process, and
/// `-l 1` exits after one sample. A failed or killed run prints no usable row, and an empty result
/// must not be pushed, or every process would look like it vanished.
fn snapshot() -> Option<Vec<Proc>> {
    #[cfg(target_os = "macos")]
    {
        let text = crate::tools::run_timeout("/usr/bin/nettop", &["-P", "-l", "1", "-x"], 5)?;
        let procs = parse(&text);
        (!procs.is_empty()).then_some(procs)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// A short rolling window of samples. A rate is a process's byte delta between its first and last
/// appearance in the window, over the seconds between them.
struct Window {
    samples: VecDeque<(Instant, Vec<Proc>)>,
    capacity: usize,
}

impl Window {
    fn new(capacity: usize) -> Self {
        Self { samples: VecDeque::new(), capacity: capacity.max(2) }
    }

    fn push(&mut self, at: Instant, procs: Vec<Proc>) {
        self.samples.push_back((at, procs));
        // A sample from before the dashboard was closed would spread that whole gap over the rate.
        while self.samples.len() > self.capacity || self.samples.front().is_some_and(|(t, _)| at.duration_since(*t) > MAX_AGE) {
            self.samples.pop_front();
        }
    }

    fn len(&self) -> usize {
        self.samples.len()
    }

    /// Processes seen in only one sample are left out: without an earlier reading their counters
    /// are lifetime totals, which would read as one huge burst.
    fn report(&self) -> Report {
        struct Acc {
            name: String,
            first: (Instant, u64, u64),
            last: (Instant, u64, u64),
        }
        let mut seen: HashMap<u32, Acc> = HashMap::new();
        for (at, procs) in &self.samples {
            for p in procs {
                seen.entry(p.pid)
                    .and_modify(|a| {
                        a.name.clone_from(&p.name);
                        a.last = (*at, p.rx, p.tx);
                    })
                    .or_insert_with(|| Acc { name: p.name.clone(), first: (*at, p.rx, p.tx), last: (*at, p.rx, p.tx) });
            }
        }
        let mut apps: Vec<AppNet> = seen
            .into_iter()
            .filter_map(|(pid, a)| {
                let secs = a.last.0.duration_since(a.first.0).as_secs_f64();
                if secs <= 0.0 {
                    return None;
                }
                // A counter that went down means the process restarted under the same pid: the drop
                // itself is not traffic, so clamp instead of wrapping.
                let rx = a.last.1.saturating_sub(a.first.1);
                let tx = a.last.2.saturating_sub(a.first.2);
                if rx + tx == 0 {
                    return None;
                }
                let per_s = |b: u64| b as f64 / secs;
                Some(AppNet { name: a.name, pid, rx, tx, rx_bps: per_s(rx), tx_bps: per_s(tx), bps: per_s(rx + tx) })
            })
            .collect();
        apps.sort_by(|a, b| b.bps.total_cmp(&a.bps));
        let span_s = match (self.samples.front(), self.samples.back()) {
            (Some((a, _)), Some((b, _))) => b.duration_since(*a).as_secs_f64(),
            _ => 0.0,
        };
        let top = apps.first().cloned();
        Report { apps, top, span_s, monitor_only: true, blocking: false }
    }
}

/// Samples the window keeps. Eight readings at the dashboard's couple-of-seconds cadence is a
/// window of a dozen-odd seconds: long enough to smooth a rate, short enough to feel live.
const WINDOW: usize = 8;
/// The oldest sample a rate may use. Nobody polls while the dashboard is closed, so without a limit
/// the first readings after opening it again would average over the hours in between.
const MAX_AGE: Duration = Duration::from_secs(60);
/// A first call has nothing to diff; take a second reading this much later so the very first reply
/// still carries a rate instead of a lifetime total.
const FIRST_RATE_GAP: Duration = Duration::from_millis(400);

static MON: Mutex<Option<Window>> = Mutex::new(None);

/// Distinct byte totals for the per-app history: consecutive snapshots of the process-lifetime
/// counters give non-overlapping interval traffic, which `nethist::MinuteAcc` sums per minute.
struct HistState {
    /// When `prev` was read. Nobody reads while the Network tab is closed, and hours of traffic must not
    /// land in the minute it is opened again.
    at: Instant,
    prev: HashMap<u32, (String, u64, u64)>,
    acc: crate::nethist::MinuteAcc,
}

static HIST: Mutex<Option<HistState>> = Mutex::new(None);

fn feed_history(dir: &Path, newest: &[Proc]) {
    let mut hg = HIST.lock().unwrap_or_else(|e| e.into_inner());
    let st = hg.get_or_insert_with(|| HistState { at: Instant::now(), prev: HashMap::new(), acc: crate::nethist::MinuteAcc::default() });
    let mut by: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    if st.at.elapsed() > MAX_AGE {
        st.prev.clear();
    }
    st.at = Instant::now();
    for p in newest {
        if let Some((_, prx, ptx)) = st.prev.get(&p.pid) {
            let rx = p.rx.saturating_sub(*prx);
            let tx = p.tx.saturating_sub(*ptx);
            if rx + tx > 0 {
                let e = by.entry(p.name.clone()).or_default();
                e.0 += tx;
                e.1 += rx;
            }
        }
    }
    st.prev = newest.iter().map(|p| (p.pid, (p.name.clone(), p.rx, p.tx))).collect();
    let apps: Vec<(String, u64, u64)> = by.into_iter().map(|(n, (s, r))| (n, s, r)).collect();
    if let Err(e) = st.acc.add(dir, crate::history::unix_now(), &apps) {
        eprintln!("topframe: per-app history: {e}");
    }
}

/// Takes a reading, refreshes the window and returns the ranked per-process list. Blocking: the
/// first call sleeps `FIRST_RATE_GAP`; later calls only pay one nettop run.
pub fn report() -> Report {
    report_inner(None)
}

/// As `report`, and also feeds the per-app history in `dir` with the actual bytes transferred
/// between this reading and the previous one (Astra A1 F12 / A2 F11).
pub fn report_with_history(dir: &Path) -> Report {
    report_inner(Some(dir))
}

fn report_inner(history_dir: Option<&Path>) -> Report {
    let (report, newest) = {
        let mut mon = MON.lock().unwrap_or_else(|e| e.into_inner());
        let w = mon.get_or_insert_with(|| Window::new(WINDOW));
        let mut newest: Option<Vec<Proc>> = None;
        if let Some(procs) = snapshot() {
            newest = Some(procs.clone());
            w.push(Instant::now(), procs);
        }
        if w.len() < 2 {
            std::thread::sleep(FIRST_RATE_GAP);
            if let Some(procs) = snapshot() {
                newest = Some(procs.clone());
                w.push(Instant::now(), procs);
            }
        }
        (w.report(), newest)
    };
    if let (Some(dir), Some(procs)) = (history_dir, newest.as_deref()) {
        feed_history(dir, procs);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
time                                                                          interface         state        bytes_in       bytes_out   rx_dupe    rx_ooo     re-tx   rtt_avg   rcvsize    tx_win  tc_class    tc_mgt   cc_algo P C R W arch
13:39:18.073566 mDNSResponder.516                                                                             2601077          746891         0         0         0
13:39:18.073581 Google Chrome H.1008                                                                           152680          559705      1708      4445      8461
13:39:18.073593 T3 Code (Beta) .2187                                                                           526252           64122         0         0         0
13:39:18.073598 opencode.4678                                                                                   30482             407         0         0         0
";

    /// A sample body with the given lifetime counters, under the real header line.
    fn sample(rows: &[(&str, u32, u64, u64)]) -> String {
        let head = "time        interface  state  bytes_in  bytes_out  rx_dupe  rx_ooo  re-tx  rtt_avg  rcvsize  tx_win  tc_class  tc_mgt  cc_algo P C R W arch\n";
        let body: String = rows.iter().map(|(n, pid, rx, tx)| format!("13:39:18.000000 {n}.{pid} {rx} {tx} 0 0 0\n")).collect();
        head.to_string() + &body
    }

    #[test]
    fn parses_process_rows_with_spaces_and_skips_the_header() {
        let p = parse(SAMPLE);
        assert_eq!(p.len(), 4, "{p:?}");
        assert_eq!(p[0], Proc { pid: 516, name: "mDNSResponder".into(), rx: 2601077, tx: 746891 });
        // A name with spaces keeps them; only the last dot splits the pid off.
        assert_eq!(p[1], Proc { pid: 1008, name: "Google Chrome H".into(), rx: 152680, tx: 559705 });
        // nettop leaves a trailing space on a name truncated to 15 characters; it is not part of it.
        assert_eq!(p[2], Proc { pid: 2187, name: "T3 Code (Beta)".into(), rx: 526252, tx: 64122 });
        assert_eq!(p[3].name, "opencode");
    }

    #[test]
    fn rate_is_the_delta_between_two_windowed_samples() {
        let mut w = Window::new(8);
        let t0 = Instant::now();
        w.push(t0, parse(&sample(&[("node", 77, 1000, 200)])));
        w.push(t0 + Duration::from_secs(2), parse(&sample(&[("node", 77, 3000, 1400)])));
        let r = w.report();
        assert_eq!(r.span_s, 2.0);
        let a = &r.apps[0];
        assert_eq!((a.rx, a.tx), (2000, 1200));
        assert_eq!((a.rx_bps, a.tx_bps), (1000.0, 600.0));
        assert_eq!(a.bps, 1600.0);
    }

    #[test]
    fn samples_from_before_a_pause_are_dropped() {
        let mut w = Window::new(8);
        let t0 = Instant::now();
        w.push(t0, parse(&sample(&[("node", 77, 0, 0)])));
        // The dashboard was closed for an hour in which the process moved a gigabyte.
        let later = t0 + Duration::from_secs(3600);
        w.push(later, parse(&sample(&[("node", 77, 1_000_000_000, 0)])));
        assert_eq!(w.len(), 1, "a lone sample: the caller takes a second one");
        w.push(later + Duration::from_secs(2), parse(&sample(&[("node", 77, 1_000_004_000, 0)])));
        assert_eq!(w.report().apps[0].bps, 2000.0);
    }

    #[test]
    fn list_is_ranked_by_rate_and_exposes_the_top_talker() {
        let mut w = Window::new(8);
        let t0 = Instant::now();
        w.push(t0, parse(&sample(&[("slow", 10, 0, 0), ("fast", 20, 0, 0)])));
        w.push(t0 + Duration::from_secs(1), parse(&sample(&[("slow", 10, 1000, 0), ("fast", 20, 9000, 0), ("mid", 40, 0, 0)])));
        // "fast" moved its 9000 over the whole 3 s window; "mid" only joined at 1 s, so its rate is
        // over its own 2 s; "new" appears in this sample only and would read as a lifetime burst.
        w.push(
            t0 + Duration::from_secs(3),
            parse(&sample(&[("slow", 10, 1500, 0), ("fast", 20, 9000, 0), ("mid", 40, 2000, 0), ("new", 30, 500000, 0)])),
        );
        let r = w.report();
        assert_eq!(r.apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["fast", "mid", "slow"]);
        assert_eq!(r.top.as_ref().map(|a| a.name.as_str()), Some("fast"));
        assert_eq!(r.apps.iter().map(|a| a.bps).collect::<Vec<_>>(), [3000.0, 1000.0, 500.0]);
        assert!(r.apps.iter().all(|a| a.name != "new"), "{:?}", r.apps);
    }

    #[test]
    fn the_report_says_it_only_monitors_and_cannot_block() {
        let r = Window::new(8).report();
        assert!(r.monitor_only, "this module only measures");
        assert!(!r.blocking, "a per-app blocker is not implemented (#290); the UI must not offer it");
    }

    /// Live: one real reading parses and reports (`cargo test -- --ignored live_netmon`).
    #[test]
    #[ignore]
    fn live_netmon() {
        let r = report();
        eprintln!("span {:.1}s, {} apps, top {:?}", r.span_s, r.apps.len(), r.top);
    }
}
