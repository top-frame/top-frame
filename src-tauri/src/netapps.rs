//! Network traffic per app, from `nettop`'s per-connection byte counters.
//!
//! The system's own per-socket statistics (NetworkStatistics) need an Apple-private
//! entitlement, and the kernel's socket list hides other processes' counters from non-root
//! users, so `nettop` (which holds that entitlement) is the only unprivileged source. One
//! snapshot (`-L 1`, no waiting) costs about 10 ms; Top Frame takes one every 5 s while traffic flows, else once a minute.
//!
//! Counters are diffed per connection, not per process: `nettop` forgets a connection once it
//! closes, so per-process totals drop and would hide new traffic. Traffic of connections that
//! open and close between two snapshots is not seen; the dashboard shows it as "Other".

use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaAlert {
    pub app: String,
    pub used: u64,
    pub limit: u64,
}

/// Per-day alert latch for configured per-app quotas. Totals come from persisted daily history.
/// The latch is saved to `path` too, so a relaunch on the same day does not alert again.
#[derive(Default)]
pub struct QuotaMonitor {
    path: Option<std::path::PathBuf>,
    date: String,
    fired: HashSet<String>,
}

impl QuotaMonitor {
    /// A monitor whose latch is read from and saved to `path`.
    pub fn at(path: std::path::PathBuf) -> Self {
        let (date, fired): (String, HashSet<String>) =
            std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self { path: Some(path), date, fired }
    }

    fn save(&self) {
        if let (Some(path), Ok(text)) = (&self.path, serde_json::to_string(&(&self.date, &self.fired))) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn evaluate_totals(
        &mut self,
        date: &str,
        totals: &std::collections::BTreeMap<String, (u64, u64)>,
        quotas: &HashMap<String, u64>,
    ) -> Vec<QuotaAlert> {
        if self.date != date {
            self.date = date.to_string();
            self.fired.clear();
            self.save();
        }
        let mut alerts = Vec::new();
        let used = |app: &String| totals.get(app).map_or(0, |(down, up)| down.saturating_add(*up));
        // A quota raised above what the app has used so far counts again.
        let fired = self.fired.len();
        self.fired.retain(|app| quotas.get(app).is_none_or(|limit| used(app) >= *limit));
        let rearmed = self.fired.len() != fired;
        for (app, limit) in quotas {
            if *limit == 0 || self.fired.contains(app) {
                continue;
            }
            let used = used(app);
            if used >= *limit {
                self.fired.insert(app.clone());
                alerts.push(QuotaAlert { app: app.clone(), used, limit: *limit });
            }
        }
        if rearmed || !alerts.is_empty() {
            self.save();
        }
        alerts
    }
}

/// One connection line: (pid, key, bytes in, bytes out). `socks` counts the wildcard sockets merged
/// into the key (1 for a real connection).
#[derive(Debug, Clone, PartialEq)]
pub struct Conn {
    pub pid: u32,
    pub name: String,
    pub key: String,
    pub rx: u64,
    pub tx: u64,
    pub socks: u32,
}

/// Counters per key from one reading: (bytes in, bytes out, sockets merged into the key).
type Counters = HashMap<String, (u64, u64, u32)>;

/// A connection line (`tcp4`, `udp6`, `quic4`...) rather than a process line. Told by its shape, not by
/// protocol: an unknown one read as a process would drop its bytes and every later line of that process.
fn is_conn(line: &str) -> bool {
    line.contains("<->")
}

/// Remote end on this Mac: local traffic never touches the network.
fn loopback(conn: &str) -> bool {
    conn.split("<->").nth(1).is_some_and(|r| r.starts_with("127.") || r.starts_with("::1."))
}

/// Parses `nettop -x -n -L 1 -J bytes_in,bytes_out`: a process line (`name.pid,in,out,`)
/// followed by one line per connection (`tcp4 a:1<->b:2,in,out,`, or `quic4` for HTTP/3). Connections without a
/// remote end (`*:*`) share one key per process, since several look alike.
pub fn parse(text: &str) -> Vec<Conn> {
    let mut out: Vec<Conn> = vec![];
    // Where each key is in `out`: a busy Mac has over a thousand connections in one reading.
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut cur: Option<(u32, String)> = None;
    for line in text.lines().skip_while(|l| !l.starts_with(",bytes_in")).skip(1) {
        let mut f = line.rsplitn(4, ',');
        let (_, tx, rx, head) = (f.next(), f.next(), f.next(), f.next());
        let (Some(tx), Some(rx), Some(head)) = (tx, rx, head) else { continue };
        if !is_conn(head) {
            cur = head.rsplit_once('.').and_then(|(n, p)| Some((p.parse().ok()?, n.to_string())));
            continue;
        }
        let Some((pid, name)) = &cur else { continue };
        if loopback(head) {
            continue;
        }
        let (rx, tx) = (rx.parse().unwrap_or(0u64), tx.parse().unwrap_or(0u64));
        if rx + tx == 0 {
            continue;
        }
        let wild = head.ends_with("<->*:*") || head.ends_with("<->*.*");
        let key = if wild { format!("{pid} {}", &head[..4]) } else { format!("{pid} {head}") };
        match at.get(&key) {
            Some(&i) => {
                let c = &mut out[i];
                (c.rx, c.tx) = (c.rx + rx, c.tx + tx);
                c.socks += u32::from(wild);
            }
            None => {
                at.insert(key.clone(), out.len());
                out.push(Conn { pid: *pid, name: name.clone(), key, rx, tx, socks: 1 });
            }
        }
    }
    out
}

/// Bytes each connection moved since the previous reading. A new connection counts in full; a
/// counter that went down is a new connection reusing the key. A wildcard group whose socket count
/// changed lost or gained a socket, and its sum moved by that socket's bytes; the survivors' share
/// of the move cannot be told apart, so that reading only re-primes the group (shortcut: the
/// survivors' bytes in that one window are not counted).
pub fn deltas(prev: &Counters, cur: &[Conn]) -> Vec<(u32, String, u64, u64)> {
    cur.iter()
        .filter_map(|c| {
            let (pr, pt, socks) = prev.get(&c.key).copied().unwrap_or((0, 0, c.socks));
            let (rx, tx) = if socks != c.socks {
                (0, 0)
            } else {
                (if c.rx >= pr { c.rx - pr } else { c.rx }, if c.tx >= pt { c.tx - pt } else { c.tx })
            };
            (rx + tx > 0).then(|| (c.pid, c.name.clone(), rx, tx))
        })
        .collect()
}

fn counters(conns: &[Conn]) -> Counters {
    conns.iter().map(|c| (c.key.clone(), (c.rx, c.tx, c.socks))).collect()
}

pub fn snapshot() -> Option<Vec<Conn>> {
    // A killed or failed run prints nothing (or half a table): no header, no snapshot, so the
    // previous counters stay and the next run is not booked as one huge burst.
    crate::tools::run_timeout("/usr/bin/nettop", &["-x", "-n", "-L", "1", "-J", "bytes_in,bytes_out"], 5)
        .filter(|t| t.contains("bytes_in"))
        .map(|t| parse(&t))
}

extern "C" {
    fn proc_pidpath(pid: i32, buf: *mut libc::c_void, size: u32) -> i32;
}

/// The executable `pid` runs, with links resolved.
pub fn path_of(pid: i32) -> Option<String> {
    let mut buf = vec![0u8; 4096];
    // SAFETY: buffer of the size passed.
    let n = unsafe { proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The process macOS holds responsible for `pid` (the app behind an XPC helper), if any.
fn responsible(pid: i32) -> Option<i32> {
    type F = unsafe extern "C" fn(i32) -> i32;
    static FN: std::sync::OnceLock<Option<F>> = std::sync::OnceLock::new();
    let f = (*FN.get_or_init(|| {
        // SAFETY: looked up by name in the already loaded libSystem; null when absent.
        let p = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid".as_ptr()) };
        // SAFETY: the symbol has this signature in every macOS that exports it.
        (!p.is_null()).then(|| unsafe { std::mem::transmute::<*mut libc::c_void, F>(p) })
    }))?;
    // SAFETY: plain call by pid.
    let r = unsafe { f(pid) };
    (r > 0 && r != pid).then_some(r)
}

/// Outermost `.app` bundle in a path: `/Applications/Google Chrome.app/.../Helper.app/...` is
/// "Google Chrome".
pub fn app_in_path(path: &str) -> Option<String> {
    path.split('/').find(|c| c.len() > 4 && c.ends_with(".app")).map(|c| c.trim_end_matches(".app").to_string())
}

/// The app a process belongs to: its bundle, the app behind an XPC or system helper (Safari
/// behind WebKit's networking process), or else its own name (`curl`, `softwareupdated`).
pub fn app_name(pid: u32, fallback: &str) -> String {
    let pid = pid as i32;
    let own = path_of(pid);
    if let Some(app) = own.as_deref().and_then(app_in_path) {
        return app;
    }
    let helper = own.as_deref().is_some_and(|p| p.contains(".xpc/") || p.contains(".framework/"));
    if helper {
        if let Some(app) = responsible(pid).and_then(path_of).as_deref().and_then(app_in_path) {
            return app;
        }
    }
    fallback.to_string()
}

/// Running per-app counter: diff of consecutive snapshots, names cached per pid.
#[derive(Default)]
pub struct Tracker {
    prev: Option<Counters>,
    names: HashMap<u32, String>,
}

impl Tracker {
    /// Takes a snapshot and returns the bytes per app since the last one. The first call only
    /// primes the counters: their totals include traffic from before Top Frame was watching.
    pub fn sample(&mut self) -> Vec<(String, u64, u64)> {
        let Some(cur) = snapshot() else { return vec![] };
        let d = self.prev.as_ref().map(|p| deltas(p, &cur)).unwrap_or_default();
        self.prev = Some(counters(&cur));
        // Forget names of processes that are gone (pids get reused).
        let alive: HashSet<u32> = cur.iter().map(|c| c.pid).collect();
        self.names.retain(|pid, _| alive.contains(pid));
        let mut per_app: HashMap<String, (u64, u64)> = HashMap::new();
        for (pid, name, rx, tx) in d {
            let app = self.names.entry(pid).or_insert_with(|| app_name(pid, &name)).clone();
            let e = per_app.entry(app).or_default();
            (e.0, e.1) = (e.0 + rx, e.1 + tx);
        }
        per_app.into_iter().map(|(k, (a, b))| (k, a, b)).collect()
    }

    /// Bytes per second per app over `secs`, top 6: the dashboard's "Top network" button.
    pub fn rates(secs: f64) -> Vec<crate::tools::NetProc> {
        let Some(a) = snapshot() else { return vec![] };
        std::thread::sleep(std::time::Duration::from_secs_f64(secs));
        let Some(b) = snapshot() else { return vec![] };
        rates_between(&a, &b, secs, app_name)
    }
}

/// Per-app bytes per second between two readings. Only connections present in both count: a
/// socket first seen in `b` carries its lifetime total, which is not traffic of this window.
/// Processes are named with `name_of` (their bundle, not nettop's 15-character name) and rows
/// are per app, so several helper processes of one app make one row.
pub fn rates_between(a: &[Conn], b: &[Conn], secs: f64, name_of: impl Fn(u32, &str) -> String) -> Vec<crate::tools::NetProc> {
    let prev = counters(a);
    let known: Vec<Conn> = b.iter().filter(|c| prev.contains_key(&c.key)).cloned().collect();
    let mut names: HashMap<u32, String> = HashMap::new();
    let mut by_app: HashMap<String, (u32, u64)> = HashMap::new();
    for (pid, name, rx, tx) in deltas(&prev, &known) {
        let app = names.entry(pid).or_insert_with(|| name_of(pid, &name)).clone();
        by_app.entry(app).or_insert((pid, 0)).1 += rx + tx;
    }
    let mut out: Vec<crate::tools::NetProc> =
        by_app.into_iter().map(|(name, (pid, n))| crate::tools::NetProc { name, pid, bps: n as f64 / secs }).collect();
    out.sort_by(|a, b| b.bps.total_cmp(&a.bps));
    out.truncate(6);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = ",bytes_in,bytes_out,
launchd.1,1149193,0,
tcp4 127.0.0.1:8021<->*:*,,,
udp4 *:67<->*:*,1149193,0,
Google Chrome H.812,900,100,
tcp4 192.168.1.14:58955<->17.57.144.102:443,500,60,
tcp4 192.168.1.14:58956<->17.57.144.103:443,400,40,
udp4 *:*<->*:*,7,0,
udp4 *:*<->*:*,3,0,
node.77,10,10,
tcp4 127.0.0.1:5000<->127.0.0.1:3000,10,10,
";

    #[test]
    fn parses_connections_skips_loopback_and_merges_wildcards() {
        let c = parse(SAMPLE);
        assert_eq!(c.len(), 4, "{c:?}");
        assert_eq!(c[0].key, "1 udp4");
        assert_eq!((c[1].pid, c[1].name.as_str(), c[1].rx, c[1].tx), (812, "Google Chrome H", 500, 60));
        let wild = c.iter().find(|x| x.key == "812 udp4").unwrap();
        assert_eq!(wild.rx, 10, "two look-alike sockets merged");
        assert!(c.iter().all(|x| x.pid != 77), "loopback traffic is not network traffic");
    }

    #[test]
    fn http3_traffic_counts_and_does_not_hide_the_lines_after_it() {
        let c = parse(
            ",bytes_in,bytes_out,\nSafari Networki.812,900,100,\nquic4 192.168.1.14:58955<->17.57.144.102:443,500,60,\ntcp4 192.168.1.14:58956<->17.57.144.103:443,400,40,\n",
        );
        assert_eq!(c.iter().map(|c| (c.pid, c.rx, c.tx)).collect::<Vec<_>>(), [(812, 500, 60), (812, 400, 40)]);
    }

    #[test]
    fn quotas_are_once_per_app_per_local_day_from_absolute_totals() {
        let mut q = QuotaMonitor::default();
        let limits = HashMap::from([("Cloud Backup".to_string(), 100)]);
        let mut totals = std::collections::BTreeMap::from([("Cloud Backup".into(), (60, 0))]);
        assert!(q.evaluate_totals("2026-12-09", &totals, &limits).is_empty());
        totals.insert("Cloud Backup".into(), (90, 10));
        assert_eq!(q.evaluate_totals("2026-12-09", &totals, &limits)[0].used, 100);
        assert!(q.evaluate_totals("2026-12-09", &totals, &limits).is_empty());
        assert_eq!(
            q.evaluate_totals("2026-12-10", &std::collections::BTreeMap::from([("Cloud Backup".into(), (100, 0))]), &limits).len(),
            1
        );
    }

    #[test]
    fn a_raised_quota_alerts_again_when_it_is_reached() {
        let mut q = QuotaMonitor::default();
        let limit = |n: u64| HashMap::from([("Cloud Backup".to_string(), n)]);
        let used = |n: u64| std::collections::BTreeMap::from([("Cloud Backup".to_string(), (n, 0))]);
        assert_eq!(q.evaluate_totals("2026-12-09", &used(100), &limit(100)).len(), 1);
        assert!(q.evaluate_totals("2026-12-09", &used(120), &limit(500)).is_empty());
        assert_eq!(q.evaluate_totals("2026-12-09", &used(500), &limit(500)).len(), 1);
        assert!(q.evaluate_totals("2026-12-09", &used(510), &limit(500)).is_empty(), "once");
    }

    #[test]
    fn deltas_count_new_and_reused_connections() {
        let first = parse(SAMPLE);
        let prev = counters(&first);
        let next = SAMPLE.replace(",500,60,", ",800,60,").replace(",400,40,", ",5,1,");
        let d = deltas(&prev, &parse(&next));
        assert_eq!(d, vec![(812, "Google Chrome H".to_string(), 300, 0), (812, "Google Chrome H".to_string(), 5, 1)]);
    }

    #[test]
    fn wildcard_groups_count_only_while_their_membership_holds() {
        let two = ",bytes_in,bytes_out,\nGoogle Chrome H.812,2000,0,\nudp4 *:*<->*:*,1000,0,\nudp4 *:*<->*:*,1000,0,\n";
        let one = ",bytes_in,bytes_out,\nGoogle Chrome H.812,1000,0,\nudp4 *:*<->*:*,1000,0,\n";
        // One of the two sockets closed: the sum dropped by its bytes, which are not new traffic.
        assert!(deltas(&counters(&parse(two)), &parse(one)).is_empty());
        // The surviving group then counts its own growth.
        let grown = one.replace("1000,0,\n", "1100,0,\n");
        assert_eq!(deltas(&counters(&parse(one)), &parse(&grown)), vec![(812, "Google Chrome H".to_string(), 100, 0)]);
        // A socket joining the group carries its lifetime total: not counted.
        assert!(deltas(&counters(&parse(one)), &parse(two)).is_empty());
    }

    #[test]
    fn quota_latch_survives_a_relaunch() {
        let path = std::env::temp_dir().join(format!("topframe-quota-latch-{}.json", std::process::id()));
        let limits = HashMap::from([("Cloud Backup".to_string(), 100)]);
        let totals = std::collections::BTreeMap::from([("Cloud Backup".to_string(), (100, 0))]);
        assert_eq!(QuotaMonitor::at(path.clone()).evaluate_totals("2026-12-09", &totals, &limits).len(), 1);
        assert!(QuotaMonitor::at(path.clone()).evaluate_totals("2026-12-09", &totals, &limits).is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn top_network_names_apps_and_ignores_sockets_missing_from_the_first_reading() {
        let before = ",bytes_in,bytes_out,\nGoogle Chrome H.812,900,100,\ntcp4 192.168.1.14:58955<->17.57.144.102:443,500,60,\n";
        let after = ",bytes_in,bytes_out,\nGoogle Chrome H.812,1500,1100,\ntcp4 192.168.1.14:58955<->17.57.144.102:443,800,60,\n\
tcp4 192.168.1.14:60000<->9.9.9.9:443,5000,1000,\n";
        // Stands in for `app_name`: the 15-character nettop name becomes the bundle name.
        let name_of = |_: u32, n: &str| if n == "Google Chrome H" { "Google Chrome".to_string() } else { n.to_string() };
        let rows = rates_between(&parse(before), &parse(after), 1.5, name_of);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0].name.as_str(), rows[0].pid), ("Google Chrome", 812));
        // 300 bytes in the window on the known socket; the new socket's 6000 lifetime bytes are not counted.
        assert_eq!(rows[0].bps, 200.0);
    }

    #[test]
    fn app_names_come_from_the_outer_bundle() {
        assert_eq!(app_in_path("/Applications/Google Chrome.app/Contents/Frameworks/X.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper").as_deref(), Some("Google Chrome"));
        assert_eq!(app_in_path("/usr/bin/curl"), None);
        // This test binary is not in a bundle: it keeps its own name.
        assert_eq!(app_name(std::process::id(), "me"), "me");
    }

    /// Live: one real snapshot parses (`cargo test -- --ignored live_nettop`).
    #[test]
    #[ignore]
    fn live_nettop() {
        let mut t = Tracker::default();
        let _ = t.sample();
        std::thread::sleep(std::time::Duration::from_secs(3));
        eprintln!("{:?}", t.sample());
        eprintln!("{:?}", Tracker::rates(1.0));
    }
}
