//! On-demand helpers: traceroute, speed test, per-process network and energy, SMART status,
//! Wi-Fi power, update check, keep-awake. Each one shells out to a system tool (no extra
//! dependencies, no resident code) and only runs when you ask for it.

use crate::settings::normalize_host;
use serde::Serialize;
use serde_json::Value;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Mutex, MutexGuard,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// GitHub repository the update check looks at.
pub const REPO: &str = "top-frame/top-frame";

/// The system's curl: macOS' own copy by its full path, elsewhere the one on the PATH (Windows 10
/// and later ship it in System32, which no absolute unix path reaches).
pub const CURL: &str = if cfg!(target_os = "macos") { "/usr/bin/curl" } else { "curl" };

/// Where a program's output goes when nobody reads it. Windows has no `/dev/null` to write to.
pub const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Runs a command with a hard timeout and returns its stdout. A command that overruns is
/// killed and whatever it printed so far is returned.
pub fn run_timeout(cmd: &str, args: &[&str], secs: u64) -> Option<String> {
    run_child(cmd, args, secs, false).map(|r| r.stdout)
}

/// Like `run_timeout`, but only a command that finished with exit status 0 counts: for actions,
/// where a refusal or a timeout must not read as done.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn run_ok(cmd: &str, args: &[&str], secs: u64) -> Option<String> {
    run_child(cmd, args, secs, false).filter(|r| r.code == Some(0)).map(|r| r.stdout)
}

/// Like `run_ok`, but keeps the exit code and output so the caller can show why a command
/// refused. `None` only when the command could not be started at all.
#[cfg(target_os = "macos")]
pub fn run_full(cmd: &str, args: &[&str], secs: u64) -> Option<Ran> {
    run_child(cmd, args, secs, false)
}

/// `run_timeout` with the exit status and stderr, for callers that must tell a refusal from an answer.
pub fn run_ran(cmd: &str, args: &[&str], secs: u64) -> Option<Ran> {
    run_child(cmd, args, secs, false)
}

/// The last non-blank line of a command's output, for error messages.
pub fn last_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).rfind(|l| !l.is_empty())
}

/// What a command printed and how it ended.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ran {
    pub stdout: String,
    /// What the command wrote to stderr.
    pub stderr: String,
    /// Exit code; `None` when killed by a signal, at the deadline or cancelled.
    pub code: Option<i32>,
    pub timed_out: bool,
}

/// PID of the running speed test's `networkQuality`, so `speed_test_cancel` can stop it.
static SPEED_CHILD: Mutex<Option<u32>> = Mutex::new(None);
/// Set by `speed_test_cancel`; the speed test reads it after its child ends.
static SPEED_CANCEL: AtomicBool = AtomicBool::new(false);

fn speed_slot() -> MutexGuard<'static, Option<u32>> {
    SPEED_CHILD.lock().unwrap_or_else(|e| e.into_inner())
}

/// `run_timeout` plus the exit status and stderr. `speed` also records the child for cancelling.
fn run_child(cmd: &str, args: &[&str], secs: u64, speed: bool) -> Option<Ran> {
    let mut command = Command::new(cmd);
    // Its own group: at the deadline whatever the tool started goes with it. A helper left behind
    // (`system_profiler` has one) would keep the pipes, and so this call, open for as long as it runs.
    crate::platform::proc::own_group(&mut command);
    let mut child = command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    if speed {
        *speed_slot() = Some(child.id());
    }
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        // Bytes, then lossy: one byte of bad UTF-8 (a process or SSID name) must not blank it all.
        let mut b = Vec::new();
        let _ = out.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    });
    let err_reader = child.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = e.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into_owned()
        })
    });
    let (t0, mut nap) = (Instant::now(), 2);
    let (mut code, mut timed_out, mut failed) = (None, false, false);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = status.code();
                break;
            }
            Ok(None) if t0.elapsed() > Duration::from_secs(secs) => {
                crate::platform::proc::kill_group(child.id(), crate::platform::proc::SIGKILL);
                let _ = child.kill();
                let _ = child.wait();
                timed_out = true;
                break;
            }
            // Quick tools (a 10 ms `nettop` snapshot) return at once; slow ones are polled less.
            Ok(None) => {
                std::thread::sleep(Duration::from_millis(nap));
                nap = (nap * 2).min(50);
            }
            Err(_) => {
                // Reap it anyway: a live child keeps its pipes, and so the reader threads, open.
                let _ = child.kill();
                let _ = child.wait();
                failed = true;
                break;
            }
        }
    }
    if speed {
        *speed_slot() = None;
    }
    if failed {
        return None;
    }
    Some(Ran { stdout: reader.join().ok()?, stderr: err_reader.and_then(|h| h.join().ok()).unwrap_or_default(), code, timed_out })
}

/// Detaches all three standard streams (nothing to read, nothing printed).
fn quiet(c: &mut Command) -> &mut Command {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

// ---------------------------------------------------------------- traceroute

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Hop {
    pub n: u32,
    pub ip: Option<String>,
    pub ms: Option<f32>,
}

pub fn parse_traceroute(text: &str) -> Vec<Hop> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let n: u32 = it.next()?.parse().ok()?;
            let ip = it.next().filter(|s| *s != "*").map(str::to_string);
            let ms = it.next().and_then(|v| v.parse().ok());
            Some(Hop { n, ip, ms })
        })
        .collect()
}

/// Hops of the traceroute running now (or the last one), so the dashboard can poll them as they arrive.
static TRACE_HOPS: Mutex<Vec<Hop>> = Mutex::new(Vec::new());
/// Set by `traceroute_cancel`; the running traceroute is then killed.
static TRACE_CANCEL: AtomicBool = AtomicBool::new(false);

fn trace_slot() -> MutexGuard<'static, Vec<Hop>> {
    TRACE_HOPS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Hops received so far by the current (or last) traceroute.
pub fn traceroute_hops() -> Vec<Hop> {
    trace_slot().clone()
}

pub fn traceroute_cancel() {
    TRACE_CANCEL.store(true, Relaxed);
}

/// Runs traceroute and records each hop as its line arrives (`traceroute_hops`). Killed after 45 s
/// or when cancelled; the result is the same list as a whole-output parse.
pub fn traceroute(host: &str) -> Result<Vec<Hop>, String> {
    use std::io::BufRead;
    let host = normalize_host(host).ok_or("enter a host name or IP address")?;
    TRACE_CANCEL.store(false, Relaxed);
    trace_slot().clear();
    // Linux distributions disagree on its folder, and many do not install it at all.
    let mut child = Command::new(if cfg!(target_os = "macos") { "/usr/sbin/traceroute" } else { "traceroute" })
        .args(["-n", "-q", "1", "-w", "1", "-m", "24", &host])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "traceroute is not available")?;
    let pid = child.id();
    let out = child.stdout.take().ok_or("traceroute is not available")?;
    let done = AtomicBool::new(false);
    let hops = std::thread::scope(|s| {
        // Watchdog: kills the child at the time limit or on cancel. The pid is still unreaped here.
        s.spawn(|| {
            let t0 = Instant::now();
            while !done.load(Relaxed) {
                if TRACE_CANCEL.load(Relaxed) || t0.elapsed() > Duration::from_secs(45) {
                    crate::platform::proc::kill(pid as i32, crate::platform::proc::SIGKILL);
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let mut hops = Vec::new();
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(hop) = parse_traceroute(&line).into_iter().next() {
                trace_slot().push(hop.clone());
                hops.push(hop);
            }
        }
        done.store(true, Relaxed);
        hops
    });
    let _ = child.wait();
    if TRACE_CANCEL.swap(false, Relaxed) {
        return Err("Traceroute cancelled".into());
    }
    if route_found(&hops) {
        Ok(hops)
    } else {
        Err("no route found".into())
    }
}

/// A route needs at least one hop that answered with an address: hops that all timed out (`*`)
/// are not a route, and neither is empty output.
fn route_found(hops: &[Hop]) -> bool {
    hops.iter().any(|h| h.ip.is_some())
}

// ---------------------------------------------------------------- speed test (Apple networkQuality)

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Speed {
    pub down_mbps: f64,
    /// `None` when networkQuality did not report an upload result.
    pub up_mbps: Option<f64>,
    /// Round trip on an idle line.
    pub rtt_ms: Option<f64>,
    /// Round trip while downloading / uploading at full speed (60000 / Apple's RPM).
    pub down_lat_ms: Option<f64>,
    pub up_lat_ms: Option<f64>,
    /// Apple's responsiveness, round trips per minute, worst direction (higher is better).
    pub rpm: Option<u32>,
    /// Bufferbloat grade from the worst latency increase under load: A+, A, B, C, D or F.
    pub grade: Option<String>,
    pub iface: Option<String>,
    /// `wifi`, `wired` or `cellular`.
    pub kind: Option<String>,
    /// Data the test used, in MB; `None` unless both transfer counters were reported.
    pub data_mb: Option<f64>,
    pub server: Option<String>,
    /// Wi-Fi link speed (Mbit/s), signal (dBm) and band (GHz) during the test.
    pub wifi_link: Option<f64>,
    pub wifi_rssi: Option<i32>,
    pub wifi_band: Option<u8>,
    /// What limits the result, in plain words.
    pub verdict: String,
}

/// Waveform's bufferbloat scale: how much latency grows when the line is busy.
pub fn bloat_grade(extra_ms: f64) -> &'static str {
    match extra_ms {
        x if x < 5.0 => "A+",
        x if x < 30.0 => "A",
        x if x < 60.0 => "B",
        x if x < 200.0 => "C",
        x if x < 400.0 => "D",
        _ => "F",
    }
}

/// Parses `networkQuality -s -c` (sequential: download and upload measured one after the
/// other, so each gets the whole line). Older parallel output (`responsiveness`) works too.
pub fn parse_speed(json: &str) -> Option<Speed> {
    let v: Value = serde_json::from_str(json).ok()?;
    let num = |k: &str| v.get(k).and_then(Value::as_f64);
    let lat = |k: &str| num(k).filter(|r| *r > 0.0).map(|r| 60_000.0 / r);
    let (down_lat_ms, up_lat_ms) = (lat("dl_responsiveness").or_else(|| lat("responsiveness")), lat("ul_responsiveness"));
    let rtt_ms = num("base_rtt");
    let worst = down_lat_ms.into_iter().chain(up_lat_ms).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
    let kind = v.pointer("/other/interface-type").and_then(Value::as_object).and_then(|o| o.keys().next().cloned());
    Some(Speed {
        down_mbps: num("dl_throughput")? / 1e6,
        up_mbps: num("ul_throughput").map(|x| x / 1e6),
        rtt_ms,
        down_lat_ms,
        up_lat_ms,
        rpm: worst.map(|w| (60_000.0 / w).round() as u32),
        // An increase needs both an idle baseline and a loaded latency.
        grade: worst.zip(rtt_ms).map(|(w, idle)| bloat_grade(w - idle).to_string()),
        iface: v.get("interface_name").and_then(Value::as_str).map(str::to_string),
        kind,
        data_mb: num("dl_bytes_transferred").zip(num("ul_bytes_transferred")).map(|(down, up)| (down + up) / 1e6),
        server: v.get("test_endpoint").and_then(Value::as_str).map(str::to_string),
        ..Speed::default()
    })
}

/// Explains the result: is Wi-Fi or the internet line the limit, and does latency explode
/// when the line is busy (bufferbloat, what makes calls stutter during an upload).
pub fn verdict(s: &Speed, plan_down: f64, plan_up: f64) -> String {
    let mut out = vec![];
    match (s.kind.as_deref(), s.wifi_link) {
        (Some("wifi"), Some(link)) if link > 0.0 => {
            // The signal is blamed only for a result below the throughput threshold.
            if s.down_mbps >= link * 0.55 {
                let hint = if s.wifi_band == Some(2) { "switch to 5 or 6 GHz" } else { "move closer or use a cable" };
                out.push(format!("Wi-Fi may be limiting throughput (link {link:.0} Mbit/s): {hint} and test again."));
            } else if let Some(rssi) = s.wifi_rssi.filter(|r| *r < -70) {
                out.push(format!("Weak Wi-Fi signal ({rssi} dBm) holds this back: move closer to the router."));
            } else {
                out.push(format!("Measured throughput is below the Wi-Fi link rate ({link:.0} Mbit/s); the connection, server, VPN, or other traffic may limit it."));
            }
        }
        (Some("wired"), _) => out.push("Wired result: the connection, server, VPN, or other traffic may limit throughput.".into()),
        _ => {}
    }
    if let (Some(g), Some(rtt)) = (s.grade.as_deref(), s.rtt_ms) {
        if matches!(g, "C" | "D" | "F") {
            let (dir, ms) = match (s.down_lat_ms, s.up_lat_ms) {
                (Some(d), Some(u)) if u > d => ("uploading", u),
                (Some(d), _) => ("downloading", d),
                (None, Some(u)) => ("uploading", u),
                _ => ("busy", rtt),
            };
            out.push(format!(
                "Latency jumps from {rtt:.0} to {ms:.0} ms while {dir} (bufferbloat, grade {g}): calls and games lag when the line is busy. Turn on SQM or Smart Queue in the router."
            ));
        } else if matches!(g, "A+" | "A") {
            out.push(format!("Latency stays low under load (grade {g})."));
        } else {
            let loaded = s.down_lat_ms.into_iter().chain(s.up_lat_ms).fold(rtt, f64::max);
            out.push(format!("Latency rises by {:.0} ms under load (grade {g}): calls may stutter while the line is busy.", loaded - rtt));
        }
    }
    // Plan speeds (Mbit/s, 0 = not set) add one sentence each, when the result is known.
    out.extend(
        [plan_share("Download", s.down_mbps, plan_down), s.up_mbps.and_then(|up| plan_share("Upload", up, plan_up))].into_iter().flatten(),
    );
    out.join(" ")
}

/// Results below this share of the plan are worth a retest or a call to the provider.
pub const PLAN_RETEST_PCT: f64 = 70.0;

/// One sentence on how much of the plan speed a result reached; `None` when no plan is set.
fn plan_share(label: &str, got: f64, plan: f64) -> Option<String> {
    if plan <= 0.0 || got <= 0.0 {
        return None;
    }
    let pct = got / plan * 100.0;
    let advice = if pct < PLAN_RETEST_PCT { "; worth a retest on a cable or a call to your provider" } else { "" };
    Some(format!("{label} reached {pct:.0}% of your {plan:.0} Mbit/s plan{advice}."))
}

/// Wall-clock budget for `networkQuality -s -c`: download and upload saturation on a slow or
/// bufferbloated line can take well over a minute.
pub const SPEED_LIMIT_S: u64 = 150;

/// Why the speed test may not run now, in words the user can act on. `force` skips only the
/// metered-network check; power bank mode always blocks.
pub fn speed_refusal(metered: bool, powerbank: bool, force: bool, ssid: Option<&str>) -> Option<String> {
    if powerbank {
        return Some("Speed test is off in power bank mode.".into());
    }
    (metered && !force)
        .then(|| format!("Speed test is off on metered Wi-Fi '{}' — Settings › Network › Metered Wi-Fi", ssid.unwrap_or("this network")))
}

/// Reads networkQuality's JSON error payload (`{"error_domain": ..., "error_code": ...}`) as one
/// readable sentence. `None` when the output is not such a payload.
pub fn explain_error_payload(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let code = v.get("error_code").and_then(Value::as_i64);
    let known = match code {
        Some(-1009) => Some("no internet connection"),
        Some(-1001) => Some("the test server did not answer in time"),
        Some(-1003 | -1004) => Some("the test server could not be reached"),
        Some(-1005) => Some("the connection dropped during the test"),
        _ => None,
    };
    let suffix = code.map(|c| format!(" (error {c})")).unwrap_or_default();
    text("error_message")
        .or_else(|| text("error_description"))
        .or_else(|| text("error"))
        .or_else(|| known.map(str::to_string))
        .or_else(|| code.map(|_| "the network test failed".to_string()))
        .map(|m| format!("{m}{suffix}"))
}

/// Why `networkQuality` produced no result: its timeout, its own error payload, or its exit
/// status and last stderr line.
pub fn speed_failure(run: &Ran) -> String {
    let said =
        run.stderr.lines().rev().find(|l| !l.trim().is_empty()).map(|l| format!(" networkQuality said: {}", l.trim())).unwrap_or_default();
    if run.timed_out {
        return format!(
            "The speed test timed out after {SPEED_LIMIT_S} s: the line is very slow or the connection dropped. Check the connection and run it again.{said}"
        );
    }
    if let Some(why) = explain_error_payload(&run.stdout) {
        return format!("networkQuality reported: {why}.{said}");
    }
    let how = run.code.map_or_else(|| "was stopped".to_string(), |c| format!("exited with status {c}"));
    format!("networkQuality {how} without a result.{said}")
}

/// Runs the speed test. The Wi-Fi link is read after the run (macOS only drops it to a power-save
/// rate while idle), and a run stopped by `speed_test_cancel` reports "cancelled".
pub fn speed_test(plan_down: f64, plan_up: f64) -> Result<Speed, String> {
    SPEED_CANCEL.store(false, Relaxed);
    let run = run_child("/usr/bin/networkQuality", &["-s", "-c"], SPEED_LIMIT_S, true)
        .ok_or("networkQuality is not available (needs macOS 12+)")?;
    if SPEED_CANCEL.swap(false, Relaxed) {
        return Err("Speed test cancelled".into());
    }
    let mut s = parse_speed(&run.stdout).ok_or_else(|| speed_failure(&run))?;
    #[cfg(target_os = "macos")]
    if s.kind.as_deref() == Some("wifi") {
        if let Some(w) = crate::platform::proc::autorelease(crate::wifi::read).filter(|w| w.connected()) {
            (s.wifi_link, s.wifi_rssi, s.wifi_band) = (Some(w.tx_rate), Some(w.rssi), Some(w.band));
        }
    }
    s.verdict = verdict(&s, plan_down, plan_up);
    Ok(s)
}

/// True while a speed test runs, so a scheduled one waits for it.
pub fn speed_busy() -> bool {
    speed_slot().is_some()
}

/// Stops a running speed test by killing its `networkQuality`. `false` when none is running.
pub fn speed_test_cancel() -> bool {
    // The pid is cleared right after the child is reaped; the window between the two is a few
    // microseconds, so a recycled pid is not a practical risk here.
    let Some(pid) = *speed_slot() else { return false };
    SPEED_CANCEL.store(true, Relaxed);
    crate::platform::proc::kill(pid as i32, crate::platform::proc::SIGKILL) == 0
}

// ---------------------------------------------------------------- per-process network and energy

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NetProc {
    pub name: String,
    pub pid: u32,
    /// Bytes per second since the previous sample (in + out).
    pub bps: f64,
}

/// Two cheap `nettop` snapshots a second apart (about 20 ms of CPU; the old two-sample
/// `nettop -L 2 -s 1` burned about 1.4 s).
pub fn top_net() -> Vec<NetProc> {
    crate::netapps::Tracker::rates(1.0)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct EnergyProc {
    pub name: String,
    pub pid: u32,
    /// Apple's energy impact score (`top -o power`).
    pub power: f32,
}

pub fn parse_top_power(text: &str) -> Vec<EnergyProc> {
    // Use the last sample: the first one has no deltas yet.
    let lines: Vec<&str> = text.lines().collect();
    let Some(head) = lines.iter().rposition(|l| l.starts_with("PID ")) else { return vec![] };
    lines[head + 1..]
        .iter()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let (pid, power) = (f.first()?.parse().ok()?, f.last()?.parse().ok()?);
            (f.len() >= 3).then(|| EnergyProc { pid, name: f[1..f.len() - 1].join(" "), power })
        })
        .collect()
}

pub fn top_energy() -> Vec<EnergyProc> {
    run_timeout("/usr/bin/top", &["-l", "2", "-n", "6", "-o", "power", "-stats", "pid,command,power"], 15)
        .map(|t| parse_top_power(&t))
        .unwrap_or_default()
}

// ---------------------------------------------------------------- disk health, Wi-Fi power, updates

/// `Verified` / `Failing` / `Not Supported` from `diskutil info`.
pub fn smart_status() -> Option<String> {
    let plist = run_timeout("/usr/sbin/diskutil", &["info", "-plist", "/"], 10)?;
    let i = plist.find("<key>SMARTStatus</key>")?;
    let rest = &plist[i..];
    let (a, b) = (rest.find("<string>")? + 8, rest.find("</string>")?);
    (a < b).then(|| rest[a..b].to_string())
}

#[cfg(any(target_os = "macos", test))]
/// Device (`en0`) of the Wi-Fi hardware port.
pub fn parse_wifi_device(text: &str) -> Option<String> {
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        if l.trim() == "Hardware Port: Wi-Fi" {
            return lines.next()?.trim().strip_prefix("Device:").map(|d| d.trim().to_string());
        }
    }
    None
}

/// The timed Wi-Fi-off in progress: its generation (a newer one replaces it), the unix time it ends
/// and the failure to switch back on, if any.
struct WifiTimer {
    gen: u64,
    until: u64,
    error: Option<String>,
}

static WIFI_TIMER: Mutex<Option<WifiTimer>> = Mutex::new(None);
/// Never reused, so the thread of a cancelled timer cannot take a later timer for its own.
static WIFI_TIMER_GEN: AtomicU64 = AtomicU64::new(0);

fn wifi_timer() -> MutexGuard<'static, Option<WifiTimer>> {
    WIFI_TIMER.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Seconds left on the timed Wi-Fi-off (0 once it is switching back on) and the last failure to switch on.
pub fn wifi_timer_status() -> Option<(u64, Option<String>)> {
    wifi_timer().as_ref().map(|t| (t.until.saturating_sub(now_unix()), t.error.clone()))
}

/// Turns Wi-Fi off now and on again after `secs` (1 minute to 8 hours). A switch-on that fails is
/// retried once, then reported by `wifi_timer_status`. Turning Wi-Fi on by hand cancels the timer.
pub fn wifi_off_for(secs: u64) -> Result<(), String> {
    let secs = secs.clamp(60, 28_800);
    wifi_switch(false)?;
    let gen = WIFI_TIMER_GEN.fetch_add(1, Relaxed) + 1;
    *wifi_timer() = Some(WifiTimer { gen, until: now_unix() + secs, error: None });
    let current = move || wifi_timer().as_ref().is_some_and(|t| t.gen == gen);
    std::thread::spawn(move || {
        loop {
            let left = wifi_timer().as_ref().map_or(0, |t| t.until.saturating_sub(now_unix()));
            if left == 0 {
                break;
            }
            std::thread::sleep(Duration::from_secs(left.min(5)));
            if !current() {
                return;
            }
        }
        let result = wifi_switch(true).or_else(|e| {
            eprintln!("topframe: Wi-Fi did not come back on ({e}); retrying");
            std::thread::sleep(Duration::from_secs(5));
            wifi_switch(true)
        });
        if current() {
            *wifi_timer() = result.err().map(|error| WifiTimer { gen, until: 0, error: Some(error) });
        }
    });
    Ok(())
}

/// Switches Wi-Fi on or off by hand. Turning it on cancels a timed Wi-Fi-off.
pub fn wifi_power(on: bool) -> Result<(), String> {
    if on {
        *wifi_timer() = None;
    }
    wifi_switch(on)
}

#[cfg(target_os = "linux")]
fn wifi_switch(on: bool) -> Result<(), String> {
    crate::platform::wifi::switch(on)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn wifi_switch(_on: bool) -> Result<(), String> {
    Err(crate::platform::unsupported("switching Wi-Fi"))
}

#[cfg(target_os = "macos")]
fn wifi_switch(on: bool) -> Result<(), String> {
    let ports = run_timeout("/usr/sbin/networksetup", &["-listallhardwareports"], 5).ok_or("networksetup is not available")?;
    let dev = parse_wifi_device(&ports).ok_or("no Wi-Fi interface found")?;
    let run = run_ran("/usr/sbin/networksetup", &["-setairportpower", &dev, if on { "on" } else { "off" }], 5)
        .ok_or("could not switch Wi-Fi: networksetup is not available")?;
    if run.code == Some(0) && !run.timed_out {
        return Ok(());
    }
    if run.timed_out {
        return Err("could not switch Wi-Fi: networksetup timed out".into());
    }
    Err(match last_line(&run.stderr) {
        Some(why) => format!("could not switch Wi-Fi: {why}"),
        None => "could not switch Wi-Fi".into(),
    })
}

/// SemVer core and pre-release ordering; build metadata does not affect precedence.
pub fn is_newer(latest: &str, current: &str) -> bool {
    fn key(s: &str) -> Option<(Vec<u64>, Option<Vec<String>>)> {
        let s = s.trim().trim_start_matches('v').split('+').next()?;
        let (core, pre) = s.split_once('-').map_or((s, None), |(c, p)| (c, Some(p)));
        let nums: Vec<u64> = core.split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
        if nums.is_empty() {
            return None;
        }
        Some((nums, pre.map(|p| p.split('.').map(str::to_string).collect())))
    }
    let (Some((a, ap)), Some((b, bp))) = (key(latest), key(current)) else { return false };
    use std::cmp::Ordering;
    let core_cmp = {
        let len = a.len().max(b.len());
        let mut ca = a.iter().copied().chain(std::iter::repeat(0)).take(len);
        let mut cb = b.iter().copied().chain(std::iter::repeat(0)).take(len);
        loop {
            match (ca.next(), cb.next()) {
                (Some(x), Some(y)) if x != y => break x.cmp(&y),
                (Some(_), Some(_)) => {}
                _ => break Ordering::Equal,
            }
        }
    };
    match core_cmp {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match (ap, bp) {
            (None, Some(_)) => true,
            (Some(_), None) | (None, None) => false,
            (Some(a), Some(b)) => {
                for (x, y) in a.iter().zip(&b) {
                    let c = match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(x), Ok(y)) => x.cmp(&y),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        _ => x.cmp(y),
                    };
                    if c != Ordering::Equal {
                        return c == Ordering::Greater;
                    }
                }
                a.len() > b.len()
            }
        },
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Update {
    pub latest: String,
    pub url: String,
    pub newer: bool,
}

/// A release download from this project's repository, under its current or its old name.
fn trusted_download(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
}

/// Updates include beta releases (GitHub pre-releases); set from the settings.
pub static BETA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Message for a failed update check that is truthful about *why* (the API can 403 after 60
/// requests an hour per IP, which shared IPs hit).
const CHECK_FAILED: &str = "could not reach GitHub: you may be offline, or GitHub is temporarily refusing update checks; try again later";

/// The tag in a `…/releases/tag/<tag>` URL (the target of the `releases/latest` redirect).
fn tag_from_tag_url(url: &str) -> Option<String> {
    let tag = url.trim().rsplit("/releases/tag/").next()?;
    (!tag.is_empty() && !tag.contains('/') && !tag.contains('?') && !tag.contains('#')).then(|| tag.to_string())
}

/// A release asset's download URL from the known naming, without going through the GitHub API.
fn release_asset_url(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{name}")
}

/// The newest release tag through `releases/latest`, which redirects to `…/releases/tag/<tag>`.
/// The API allows 60 requests an hour per IP and returns 403 when that is spent (shared IPs hit
/// it), so the redirect is the reliable way to answer "is there a newer release?".
fn latest_tag_via_redirect() -> Option<String> {
    let url = format!("https://github.com/{REPO}/releases/latest");
    let args = ["-q", "-s", "-o", NULL_DEVICE, "-w", "%{url_effective}", "-L", "-m", "8", &url];
    tag_from_tag_url(&run_timeout(CURL, &args, 12)?)
}

/// The public IP's approximate location as "City, CC", for the VPN stat. One HTTPS request,
/// made only while a tunnel is up and the stat or the dashboard can be seen.
/// The exit location ("City, CC") and the public IP, from the same `ipinfo.io` answer.
pub fn vpn_location() -> Option<(String, Option<String>)> {
    let body = run_timeout(CURL, &["-q", "-fsS", "-m", "8", "-H", "User-Agent: TopFrame", "https://ipinfo.io/json"], 10)?;
    let j: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
    let country = j.get("country")?.as_str()?.trim();
    if country.len() != 2 {
        return None;
    }
    let city = j.get("city").and_then(|c| c.as_str()).unwrap_or("").trim();
    let place = if city.is_empty() { country.to_string() } else { format!("{city}, {country}") };
    let ip = j.get("ip").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    Some((place, ip))
}

/// Latest release's tag and JSON from GitHub. `args` are the curl options before the URL. On the
/// beta channel that is the newest release of any kind (pre-releases included, drafts never).
fn latest_release(args: &[&str], secs: u64, unreachable: &str) -> Result<(String, Value), String> {
    let beta = BETA.load(std::sync::atomic::Ordering::Relaxed);
    let ask = |repo: &str| {
        let url = if beta {
            format!("https://api.github.com/repos/{repo}/releases?per_page=10")
        } else {
            format!("https://api.github.com/repos/{repo}/releases/latest")
        };
        let mut a = args.to_vec();
        a.extend(["-H", "Accept: application/vnd.github+json", &url]);
        run_timeout(CURL, &a, secs).filter(|b| !b.is_empty())
    };
    let body = ask(REPO).ok_or(unreachable)?;
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let v = if beta { newest_published(&v).ok_or(unreachable)? } else { v };
    let tag = v["tag_name"].as_str().ok_or("unexpected reply from GitHub")?.to_string();
    Ok((tag, v))
}

/// The highest version in a GitHub release list, drafts left out. GitHub sorts by date, so a fix for
/// an older version can come first.
fn newest_published(list: &Value) -> Option<Value> {
    let tag = |r: &Value| r["tag_name"].as_str().map(str::to_string);
    list.as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false) && r["tag_name"].is_string())
        .reduce(|best, r| if tag(r).zip(tag(best)).is_some_and(|(a, b)| is_newer(&a, &b)) { r } else { best })
        .cloned()
}

pub fn check_update(current: &str) -> Result<Update, String> {
    // Prefer the redirect: it is not subject to the API's 60/hour rate limit. The beta channel
    // needs the API list (pre-releases), so it keeps using the API.
    if !BETA.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some(tag) = latest_tag_via_redirect() {
            let url = format!("https://github.com/{REPO}/releases/tag/{tag}");
            return Ok(Update { newer: is_newer(&tag, current), url, latest: tag });
        }
    }
    let (tag, v) = latest_release(&["-q", "-fsSL", "-m", "8"], 12, CHECK_FAILED)?;
    Ok(Update { newer: is_newer(&tag, current), url: v["html_url"].as_str().unwrap_or("").to_string(), latest: tag })
}

// ---------------------------------------------------------------- self-update

/// The `.app` bundle this binary runs from, if it runs from one.
pub fn own_bundle() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(std::path::Path::to_path_buf)
}

/// The SHA-256 the release lists for `name` (`shasum` format: hash, two spaces, file name).
pub fn sum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn plist_value(plist: &std::path::Path, key: &str) -> Option<String> {
    let p = plist.to_str()?;
    run_timeout("/usr/bin/plutil", &["-extract", key, "raw", "-o", "-", p], 10).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Zips the app about to be replaced into Application Support/…/rollback as `TopFrame-<version>.zip`,
/// keeping only that newest copy. Best effort: any failure is ignored so the update still goes on.
fn keep_rollback(bundle: &std::path::Path, version: &str) {
    use std::fs;
    let Some(home) = std::env::var_os("HOME") else { return };
    let dir = std::path::PathBuf::from(home).join("Library/Application Support/io.github.ollama123.barwatch/rollback");
    let name = format!("TopFrame-{version}.zip");
    let zip = dir.join(&name);
    let (Some(src), Some(dst)) = (bundle.to_str(), zip.to_str()) else { return };
    let zipped = fs::create_dir_all(&dir).is_ok()
        && quiet(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent", src, dst])).status().is_ok_and(|s| s.success());
    if !zipped {
        let _ = fs::remove_file(&zip);
        return;
    }
    for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
        if e.file_name() != name.as_str() && e.path().extension().is_some_and(|x| x == "zip") {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// One update at a time: a manual install while the automatic updater is mid-download used to share
/// the same staging and rollback paths (Astra F52).
static UPDATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct UpdateGuard;
impl Drop for UpdateGuard {
    fn drop(&mut self) {
        UPDATING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The newest tag: from the API when it answered, else from the redirect, which only sees stable
/// releases, so the beta channel gets an error instead.
fn update_tag(api: Option<String>, beta: bool, redirect: impl FnOnce() -> Option<String>) -> Result<String, String> {
    match api {
        Some(tag) => Ok(tag),
        None if beta => Err(CHECK_FAILED.into()),
        None => redirect().ok_or_else(|| CHECK_FAILED.into()),
    }
}

/// Installs the latest release over `bundle` when it is newer than `current`. `Ok(None)`: up to
/// date. Nothing is touched unless the download matches the release's SHA-256, passes
/// `codesign --verify`, and matches the app ID and promised version; the old app is put back if the
/// swap fails half way.
pub fn update_bundle(bundle: &std::path::Path, current: &str, cfg_path: &std::path::Path) -> Result<Option<String>, String> {
    use std::fs;
    if UPDATING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err("an update is already in progress".into());
    }
    let _guard = UpdateGuard;
    // If the API is rate-limited (403), the redirect still gives the tag and the known release
    // naming gives the download URLs, so updating never depends on the rate-limited API.
    let api = latest_release(&["-q", "-fsSL", "-m", "15"], 20, "").ok();
    let beta = BETA.load(std::sync::atomic::Ordering::Relaxed);
    let tag = update_tag(api.as_ref().map(|(t, _)| t.clone()), beta, latest_tag_via_redirect)?;
    if !is_newer(&tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v');
    let asset = |suffix: &str| -> Option<(String, String)> {
        if let Some((_, v)) = &api {
            if let Some(list) = v["assets"].as_array() {
                if let Some(found) = list.iter().find_map(|a| {
                    let name = a["name"].as_str()?;
                    let url = a["browser_download_url"].as_str()?;
                    (name.ends_with(suffix) && trusted_download(url)).then(|| (name.to_string(), url.to_string()))
                }) {
                    return Some(found);
                }
            }
        }
        let name = match suffix {
            "-macOS.zip" => format!("Top-Frame-{version}-macOS.zip"),
            "SHA256SUMS.txt" => "SHA256SUMS.txt".to_string(),
            _ => return None,
        };
        Some((name.clone(), release_asset_url(&tag, &name)))
    };
    let (zip_name, zip_url) = asset("-macOS.zip").ok_or("the release has no app download")?;
    let (_, sums_url) = asset("SHA256SUMS.txt").ok_or("the release has no checksums")?;
    if !zip_name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return Err("unexpected download name".into());
    }
    let parent = bundle.parent().ok_or("unexpected app location")?;
    let staged = parent.join(".TopFrame-update.app");
    let dir = std::env::temp_dir().join(format!("topframe-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let zip = dir.join(&zip_name);
        let zip_s = zip.to_str().ok_or("unsupported temporary folder path")?;
        let ok = |cmd: &str, args: &[&str]| quiet(Command::new(cmd).args(args)).status().is_ok_and(|s| s.success());
        if !ok(CURL, &["-q", "-fsSL", "--proto", "=https", "-m", "600", "-o", zip_s, &zip_url]) {
            return Err("the download failed".to_string());
        }
        let sums = run_timeout(CURL, &["-q", "-fsSL", "--proto", "=https", "-m", "30", &sums_url], 40).unwrap_or_default();
        let want = sum_for(&sums, &zip_name).ok_or("the release lists no checksum for the download")?;
        let got = run_timeout("/usr/bin/shasum", &["-a", "256", zip_s], 120)
            .and_then(|o| o.split_whitespace().next().map(str::to_ascii_lowercase));
        if got.as_deref() != Some(want.as_str()) {
            return Err("the download does not match the release checksum".into());
        }
        let x = dir.join("x");
        let x_s = x.to_str().ok_or("unsupported temporary folder path")?;
        if !ok("/usr/bin/ditto", &["-x", "-k", zip_s, x_s]) {
            return Err("could not unpack the download".into());
        }
        // The release ZIP holds the app under this entry name. Installed copies match on it, on the
        // bundle id and on the executable, so it stays `Barwatch.app` even though the app is Top Frame.
        let new_app = x.join("Barwatch.app");
        let new_s = new_app.to_str().ok_or("unexpected archive layout")?;
        if !new_app.is_dir() {
            return Err("the download has no app inside it".into());
        }
        if !ok("/usr/bin/codesign", &["--verify", "--deep", "--strict", new_s]) {
            return Err("the downloaded app failed its signature check".into());
        }
        let plist = new_app.join("Contents/Info.plist");
        let id = plist_value(&plist, "CFBundleIdentifier");
        let ver = plist_value(&plist, "CFBundleShortVersionString");
        let own_id = plist_value(&bundle.join("Contents/Info.plist"), "CFBundleIdentifier");
        if id.is_none() {
            return Err("the download is missing its app information".into());
        }
        if id != own_id {
            return Err("the download is a different app; install Top Frame from the release page once".into());
        }
        if ver.as_deref() != Some(tag.trim_start_matches('v')) {
            return Err("the download is not the expected Top Frame version".into());
        }
        // Swap in place, next to the old app (same volume, so the renames are atomic).
        let old = parent.join(".TopFrame-previous.app");
        let _ = fs::remove_dir_all(&staged);
        let _ = fs::remove_dir_all(&old);
        if !ok("/usr/bin/ditto", &[new_s, staged.to_str().ok_or("unsupported app location")?]) {
            return Err(format!("cannot write to {} (install Top Frame somewhere you can write, like Applications)", parent.display()));
        }
        crate::settings::Settings::backup(cfg_path).map_err(|e| format!("settings backup failed: {e}"))?;
        keep_rollback(bundle, current);
        fs::rename(bundle, &old).map_err(|e| e.to_string())?;
        if let Err(e) = fs::rename(&staged, bundle) {
            let _ = fs::rename(&old, bundle);
            return Err(e.to_string());
        }
        let _ = fs::remove_dir_all(&old);
        Ok(Some(tag.clone()))
    })();
    // A failed swap leaves the staged copy behind; drop it while the installed app is still in place.
    if result.is_err() && bundle.exists() {
        let _ = fs::remove_dir_all(&staged);
    }
    let _ = fs::remove_dir_all(&dir);
    result
}

/// A crash between the two renames of `update_bundle` leaves no app at `bundle`: put the previous
/// one back from `.TopFrame-previous.app`. Returns whether it did.
///
/// It also handles the only launch that is possible after such a crash — the surviving copy is
/// `.TopFrame-previous.app` itself: launched from there, its own path is `bundle`, so the missing
/// destination is rebuilt from the bundle's CFBundleName (`Top Frame.app`) and the old copy is
/// renamed back to it (Astra F20/F8).
pub fn restore_interrupted_update(bundle: &std::path::Path) -> bool {
    let Some(parent) = bundle.parent() else { return false };
    let old = parent.join(".TopFrame-previous.app");
    if !old.exists() {
        return false;
    }
    if !bundle.exists() {
        return std::fs::rename(&old, bundle).is_ok();
    }
    let from_previous = bundle.file_name().is_some_and(|n| n == ".TopFrame-previous.app");
    if !from_previous {
        return false;
    }
    let name = plist_value(&bundle.join("Contents/Info.plist"), "CFBundleName").filter(|n| !n.is_empty() && !n.contains('/') && n != "..");
    let Some(name) = name else { return false };
    let dest = parent.join(format!("{name}.app"));
    if dest.exists() {
        return false;
    }
    std::fs::rename(&old, &dest).is_ok()
}

/// Copies the app at `bundle` into `folder` as `Top Frame.app` and returns its new place. macOS treats an app that runs
/// from elsewhere differently (see `hide::own_goes`). An older copy of Top Frame there is replaced, a newer one is used
/// as it is, and another app is left alone. The copy it was made from stays: see `trash`.
#[cfg(target_os = "macos")]
pub fn copy_to_applications(bundle: &std::path::Path, folder: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use std::fs;
    if UPDATING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err("an update is in progress, try again in a minute".into());
    }
    let _guard = UpdateGuard;
    let ok = |cmd: &str, args: &[&std::ffi::OsStr]| quiet(Command::new(cmd).args(args)).status().is_ok_and(|s| s.success());
    let info = |app: &std::path::Path, key: &str| plist_value(&app.join("Contents/Info.plist"), key);
    let (target, staged, old) = (folder.join("Top Frame.app"), folder.join(".TopFrame-move.app"), folder.join(".TopFrame-previous.app"));
    let there = target.symlink_metadata().is_ok();
    if there {
        if info(&target, "CFBundleIdentifier") != info(bundle, "CFBundleIdentifier") {
            return Err(format!("{} is another app", target.display()));
        }
        let version = |app| info(app, "CFBundleShortVersionString").unwrap_or_default();
        if is_newer(&version(&target), &version(bundle)) {
            return Ok(target);
        }
    }
    let _ = fs::remove_dir_all(&staged);
    let copied = ok("/usr/bin/ditto", &["--noqtn".as_ref(), bundle.as_os_str(), staged.as_os_str()])
        && ok("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), staged.as_os_str()]);
    if !copied {
        let _ = fs::remove_dir_all(&staged);
        return Err(format!("could not copy Top Frame to {}. Drag it there in the Finder", folder.display()));
    }
    if there {
        let _ = fs::remove_dir_all(&old);
        fs::rename(&target, &old).map_err(|e| e.to_string())?;
    }
    if let Err(e) = fs::rename(&staged, &target) {
        let _ = fs::rename(&old, &target);
        let _ = fs::remove_dir_all(&staged);
        return Err(e.to_string());
    }
    if there {
        let _ = fs::remove_dir_all(&old);
    }
    Ok(target)
}

/// Puts a file or folder into the Trash. False when macOS does not let it, as on a disk image.
#[cfg(target_os = "macos")]
pub fn trash(path: &std::path::Path) -> bool {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    crate::platform::proc::autorelease(|| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).is_ok()
    })
}

/// Opens `bundle` again once this process has exited (after an update).
pub fn relaunch_after_exit(bundle: &std::path::Path) {
    let _ = quiet(
        Command::new("/bin/sh")
            .args(["-c", "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.2; done; /usr/bin/open \"$2\"", "relaunch"])
            .arg(std::process::id().to_string())
            .arg(bundle),
    )
    .spawn();
}

// ---------------------------------------------------------------- keep awake

#[cfg(not(target_os = "macos"))]
pub fn keep_awake(display: bool, secs: Option<u64>) -> std::io::Result<Child> {
    crate::platform::power::keep_awake_child(display, secs)
}

/// Prevents idle sleep on macOS; also prevents display sleep when `display` is `true`.
/// `caffeinate` watches this process via `-w`; when `secs` is supplied, also
/// pass it as the `-t` timeout.
#[cfg(target_os = "macos")]
pub fn keep_awake(display: bool, secs: Option<u64>) -> std::io::Result<Child> {
    let mut c = Command::new("/usr/bin/caffeinate");
    c.arg(if display { "-di" } else { "-i" }).args(["-w", &std::process::id().to_string()]);
    if let Some(s) = secs {
        c.args(["-t", &s.to_string()]);
    }
    quiet(&mut c).spawn()
}

/// Uses macOS's built-in clamshell-mode assertion without changing global sleep settings.
/// `-s` is honored on AC power; macOS still decides whether the hardware supports clamshell mode.
#[cfg(target_os = "macos")]
pub fn keep_awake_with_lid_closed(awake_pid: u32) -> std::io::Result<Child> {
    let mut c = Command::new("/usr/bin/caffeinate");
    quiet(c.args(["-s", "-w", &awake_pid.to_string()])).spawn()
}

// ---------------------------------------------------------------- power helper (SMAppService / LaunchDaemon)

/// launchd label of the power helper; also names its files.
pub const HELPER_LABEL: &str = "io.github.ollama123.barwatch.power";

/// The daemon property list's file name. SMAppService addresses a bundled daemon by exactly this
/// name inside `Contents/Library/LaunchDaemons`, and the LaunchDaemon install uses it too.
const HELPER_PLIST_NAME: &str = "io.github.ollama123.barwatch.power.plist";

/// Which install path the power helper uses. Both end in the same root daemon listening on the
/// same `/var/run` pipe, so `helper_send` does not care which one installed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// A daemon shipped inside a signed app bundle and registered with SMAppService (macOS 13+):
    /// no administrator password.
    SmAppService,
    /// The root LaunchDaemon and shell script written by an osascript password prompt: works for
    /// any build, so an unsigned or dev copy always uses this.
    LaunchDaemon,
}

/// The whole choice in one pure place: SMAppService only where it can actually work (a signed
/// bundle that ships the daemon plist, on macOS 13+); everything else — an unsigned dev build, an
/// older macOS, a bundle without the plist — keeps the LaunchDaemon path. Pure, so it is testable
/// without touching the system.
pub fn helper_backend(bundled: bool, signed: bool, macos13plus: bool) -> Backend {
    if bundled && signed && macos13plus {
        Backend::SmAppService
    } else {
        Backend::LaunchDaemon
    }
}

/// Where SMAppService looks for the daemon property list inside an app bundle.
fn bundled_daemon_in(bundle: &std::path::Path) -> std::path::PathBuf {
    bundle.join("Contents/Library/LaunchDaemons").join(HELPER_PLIST_NAME)
}

/// The bundled daemon plist, when the running app bundle ships one. A dev build runs no bundle (or
/// one without it), which is what keeps it on the LaunchDaemon path.
fn bundled_daemon_plist() -> Option<std::path::PathBuf> {
    let path = bundled_daemon_in(&own_bundle()?);
    path.is_file().then_some(path)
}

/// Whether the running app carries the signature SMAppService insists on. `codesign -dv` writes its
/// report to stderr and exits 0 for a valid signature: only a Developer ID signature can register a
/// daemon, so an ad-hoc-signed or unsigned build is refused here and stays on LaunchDaemon.
fn app_signed() -> bool {
    let Some(bundle) = own_bundle() else { return false };
    let path = bundle.to_string_lossy();
    let Ok(out) = Command::new("/usr/bin/codesign").args(["-dv", "--verbose=2", &path]).output() else { return false };
    out.status.success() && String::from_utf8_lossy(&out.stderr).contains("Authority=Developer ID Application")
}

/// macOS 13 (Ventura) introduced SMAppService. Anything older (or another OS) keeps LaunchDaemon.
fn macos13plus() -> bool {
    run_timeout("/usr/bin/sw_vers", &["-productVersion"], 5)
        .and_then(|v| v.trim().split('.').next().and_then(|m| m.parse::<u32>().ok()))
        .is_some_and(|major| major >= 13)
}

/// Which backend this copy must use right now, from its own capabilities. Without a bundled daemon
/// there is nothing to register, so the `codesign` and `sw_vers` probes are skipped entirely.
fn helper_backend_now() -> Backend {
    let bundled = bundled_daemon_plist().is_some();
    helper_backend(bundled, bundled && app_signed(), bundled && macos13plus())
}

fn helper_plist() -> String {
    format!("/Library/LaunchDaemons/{HELPER_LABEL}.plist")
}

fn helper_script() -> String {
    format!("/Library/PrivilegedHelperTools/{HELPER_LABEL}.sh")
}

/// Pipe the helper reads commands from. Root's `/var/run`, recreated by the helper at every
/// start and owned by the user who installed it (mode 0600), so only that user can talk to it.
pub fn helper_fifo() -> String {
    format!("/var/run/{HELPER_LABEL}.fifo")
}

pub use crate::platform::proc::copy_text;

/// Whether the helper is installed and comes back at boot, on either backend. SMAppService answers
/// from its own registry (the daemon lives inside the bundle); the LaunchDaemon asks its files.
pub fn helper_installed() -> bool {
    match helper_backend_now() {
        Backend::SmAppService => smapp_registered(),
        Backend::LaunchDaemon => std::path::Path::new(&helper_plist()).exists() && std::path::Path::new(&helper_script()).exists(),
    }
}

/// Whether the installed helper is this version's (an older one lacks newer lid actions, so
/// arming installs it again). The bundled daemon is always current — it shipped inside this app —
/// while a LaunchDaemon's script is compared byte for byte.
pub fn helper_current() -> bool {
    match helper_backend_now() {
        Backend::SmAppService => true,
        Backend::LaunchDaemon => std::fs::read_to_string(helper_script()).is_ok_and(|s| s == HELPER),
    }
}

/// Which power-helper backend is live, as the dashboard and doctor report it (#B5). The backend is
/// chosen by the build and macOS, not by the user, so this is the only honest answer to "SMAppService
/// or LaunchDaemon?"; `installed`/`current` say how far along that path the machine actually is.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct HelperStatus {
    /// `smappservice` or `launchdaemon`: the install path this copy would use.
    pub backend: &'static str,
    /// Nothing is installed on that path yet (`backend` is a plan, not a running helper).
    pub installed: bool,
    /// Installed and this build's version; an older LaunchDaemon lacks newer lid actions.
    pub current: bool,
}

/// One probe, one answer: the backend is computed once and reused, so a doctor run does not repeat
/// the `codesign`/`sw_vers` probes for the installed and current checks.
pub fn helper_status() -> HelperStatus {
    if let Some((at, st)) = helper_cache().as_ref() {
        if at.elapsed() < Duration::from_secs(10) {
            return st.clone();
        }
    }
    let st = helper_status_uncached();
    *helper_cache() = Some((Instant::now(), st.clone()));
    st
}

/// The last `helper_status`, reused for 10 s because the dashboard asks every second: the backend is
/// a fixed property of the build (its `codesign`/`sw_vers` probes would otherwise run every time),
/// and the SMAppService status is an XPC round trip. Installing or removing the helper empties it.
fn helper_cache() -> MutexGuard<'static, Option<(Instant, HelperStatus)>> {
    static CACHED: Mutex<Option<(Instant, HelperStatus)>> = Mutex::new(None);
    CACHED.lock().unwrap_or_else(|e| e.into_inner())
}

fn helper_status_uncached() -> HelperStatus {
    let backend = helper_backend_now();
    let (installed, current) = match backend {
        Backend::SmAppService => {
            let registered = smapp_registered();
            (registered, registered)
        }
        Backend::LaunchDaemon => {
            let installed = std::path::Path::new(&helper_plist()).exists() && std::path::Path::new(&helper_script()).exists();
            (installed, installed && std::fs::read_to_string(helper_script()).is_ok_and(|s| s == HELPER))
        }
    };
    HelperStatus {
        backend: match backend {
            Backend::SmAppService => "smappservice",
            Backend::LaunchDaemon => "launchdaemon",
        },
        installed,
        current,
    }
}

/// Whether the installed helper can run `action`. Only a helper that cannot is replaced, so the
/// password is asked once, not again after every Top Frame update that touches the script.
pub fn helper_supports(action: &str) -> bool {
    match helper_backend_now() {
        // The bundled daemon runs the same script this build ships.
        Backend::SmAppService => script_supports(HELPER, action),
        Backend::LaunchDaemon => std::fs::read_to_string(helper_script()).is_ok_and(|s| script_supports(&s, action)),
    }
}

fn script_supports(script: &str, action: &str) -> bool {
    script.contains(&format!(" {action}) "))
}

/// Sends one command line to the helper; `false` when it is not listening.
pub fn helper_send(cmd: &str) -> bool {
    helper_send_to(&helper_fifo(), cmd)
}

/// Low Power Mode is on because Top Frame last set it to on (a timer, a mode or profile, or the state
/// from before power bank mode).
static LOW_POWER_HELD: AtomicBool = AtomicBool::new(false);

/// Enables or disables macOS Low Power Mode through the power helper (it needs root). Returns false
/// when the helper is missing, so an older helper simply ignores the feature, and when the new state
/// does not show up: the helper sends no reply, so the state is read back.
pub fn set_low_power(on: bool) -> bool {
    let done = helper_send(&format!("lowpowermode {}", u8::from(on))) && applied(on, low_power_state);
    if done {
        LOW_POWER_HELD.store(on, Relaxed);
    }
    done
}

/// Lets the Mac sleep again; `false` when the helper is not listening.
pub fn helper_allow_sleep() -> bool {
    helper_send(allow_sleep_command(LOW_POWER_HELD.load(Relaxed) && low_power_state() == Some(true)))
}

/// The helper ends its own Low Power Mode with every `sleep`. When something still wants the mode (a
/// timer that is running, the Battery profile), the same write asks for it again.
fn allow_sleep_command(keep_low_power: bool) -> &'static str {
    if keep_low_power {
        "sleep\nlowpowermode 1"
    } else {
        "sleep"
    }
}

/// What a Low Power Mode timer does on a tick: keep waiting, restore the previous state when its time
/// is up, or stop because the user turned the mode off by hand.
#[derive(Debug, PartialEq)]
enum LowPowerStep {
    Wait,
    Restore,
    Cancel,
}

fn low_power_step(now: u64, until: u64, state: Option<bool>) -> LowPowerStep {
    if state == Some(false) {
        LowPowerStep::Cancel
    } else if now < until {
        LowPowerStep::Wait
    } else {
        LowPowerStep::Restore
    }
}

/// Timer generation: a new timer or a cancel makes the running watcher stop.
static LOW_POWER_GEN: AtomicU64 = AtomicU64::new(0);

/// Turns Low Power Mode on for `secs` (1 minute to 8 hours), then restores the state it had. The end
/// time and that state are kept in `file`, so a sleep or a restart picks the timer up again.
pub fn low_power_for(secs: u64, file: &std::path::Path) -> Result<(), String> {
    let previous = low_power_before(low_power_state(), saved_low_power(file));
    if !set_low_power(true) {
        return Err("could not turn on Low Power Mode (the power helper is not installed)".into());
    }
    let until = now_unix() + secs.clamp(60, 28_800);
    std::fs::write(file, serde_json::json!({ "until": until, "previous": previous }).to_string()).map_err(|e| e.to_string())?;
    watch_low_power(file, until, previous);
    Ok(())
}

/// The state a new timer puts back: the one now, except that a timer still running is the reason the
/// mode is on. Then what that one found counts, or extending it would leave the mode on for good.
fn low_power_before(now: Option<bool>, running: Option<(u64, bool)>) -> bool {
    match (now, running) {
        (Some(false), _) => false,
        (_, Some((_, previous))) => previous,
        (now, None) => now.unwrap_or(false),
    }
}

/// The end time and the earlier state a timer left in `file`. A file only exists while one runs.
fn saved_low_power(file: &std::path::Path) -> Option<(u64, bool)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    Some((v["until"].as_u64()?, v["previous"].as_bool()?))
}

/// Ends a Low Power Mode timer early: the mode stays as it is, the timer does not restore anything.
pub fn low_power_cancel(file: &std::path::Path) {
    LOW_POWER_GEN.fetch_add(1, Relaxed);
    let _ = std::fs::remove_file(file);
}

/// Picks up a timer `file` left by an earlier run or by sleep. A broken file is dropped.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn resume_low_power_timer(file: &std::path::Path) {
    match saved_low_power(file) {
        Some((until, previous)) => {
            LOW_POWER_HELD.store(true, Relaxed);
            watch_low_power(file, until, previous);
        }
        None => {
            let _ = std::fs::remove_file(file);
        }
    }
}

fn watch_low_power(file: &std::path::Path, until: u64, previous: bool) {
    let gen = LOW_POWER_GEN.fetch_add(1, Relaxed) + 1;
    let file = file.to_path_buf();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        if LOW_POWER_GEN.load(Relaxed) != gen {
            return;
        }
        match low_power_step(now_unix(), until, low_power_state()) {
            LowPowerStep::Wait => {}
            LowPowerStep::Cancel => {
                let _ = std::fs::remove_file(&file);
                return;
            }
            LowPowerStep::Restore => {
                if !set_low_power(previous) {
                    eprintln!("topframe: could not restore Low Power Mode to {previous}");
                }
                let _ = std::fs::remove_file(&file);
                return;
            }
        }
    });
}

/// Polls `state` for up to 2 s until it reads `on`: the helper applies a change asynchronously.
fn applied(on: bool, mut state: impl FnMut() -> Option<bool>) -> bool {
    (0..10).any(|_| {
        std::thread::sleep(Duration::from_millis(200));
        state() == Some(on)
    })
}

/// Low Power Mode as macOS reports it (`pmset -g` needs no root to read). `None` = could not tell.
/// Macs that also have a High Power Mode list a `powermode` instead: there the system's own property
/// has the answer.
pub fn low_power_state() -> Option<bool> {
    let out = Command::new("/usr/bin/pmset").arg("-g").output().ok()?;
    let listed = low_power_listed(&String::from_utf8_lossy(&out.stdout));
    #[cfg(target_os = "macos")]
    let listed = listed.or_else(|| Some(crate::system::thermal().1));
    listed
}

fn low_power_listed(pmset: &str) -> Option<bool> {
    pmset.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        (it.next()? == "lowpowermode").then(|| it.next() == Some("1"))
    })
}

#[cfg(not(unix))]
fn helper_send_to(_path: &str, _cmd: &str) -> bool {
    // The power helper is a LaunchDaemon pipe: macOS only.
    false
}

#[cfg(unix)]
fn helper_send_to(path: &str, cmd: &str) -> bool {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    // Non-blocking: opening a pipe nobody reads fails at once instead of hanging.
    std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .and_then(|mut f| f.write_all(format!("{cmd}\n").as_bytes()))
        .is_ok()
}

/// The helper, a LaunchDaemon run by root. It understands a small allow-list of commands and nothing
/// else: `nosleep <pid>` switches sleep off while that process (Top Frame) lives, `sleep` switches it
/// back on, `lowpowermode <0|1>` sets macOS Low Power Mode (used by power bank mode), `quit`, and the
/// five lid actions. Sleep is switched back on at every start (boot, crash restart) and as soon as the
/// owning process is gone; Low Power Mode is switched back off only if the helper turned it on. An idle
/// helper only runs shell builtins (`read`, `kill`, `case`), so it costs nothing while it waits.
/// `$1` = uid allowed to send commands, `$2` = pipe path.
const HELPER: &str = r#"#!/bin/bash
# Top Frame power helper. Installed and removed from Top Frame's Lid action settings.
U=$1; F=${2:-/var/run/io.github.ollama123.barwatch.power.fifo}
case $U in ''|*[!0-9]*) exit 1;; esac
restore() { /usr/bin/pmset -a disablesleep 0 >/dev/null 2>&1; }
lpm_restore() { [ "$lpm" = 1 ] && /usr/bin/pmset -a lowpowermode 0 >/dev/null 2>&1; lpm=; }
/bin/rm -f "$F"; /usr/bin/mkfifo -m 600 "$F" && /usr/sbin/chown "$U" "$F" || exit 1
exec 3<>"$F"
restore; owner=; lpm=
while :; do
  if read -t 5 -u 3 c; then
    case $c in
      "nosleep "*) p=${c#nosleep }
        case $p in ''|*[!0-9]*) ;; *) if [ "$owner" != "$p" ]; then owner=$p; /usr/bin/pmset -a disablesleep 1 >/dev/null 2>&1; fi;; esac;;
      "lowpowermode "*) p=${c#lowpowermode }
        case $p in 0|1) lpm=$p; /usr/bin/pmset -a lowpowermode "$p" >/dev/null 2>&1;; esac;;
      sleep) owner=; restore; lpm_restore;;
      poweroff) restore; /sbin/shutdown -h now;;
      reboot) restore; /sbin/shutdown -r now;;
      hard) restore; /bin/sync; /sbin/halt -q;;
      hard-restart) restore; /bin/sync; /sbin/reboot -q;;
      nuke) restore; /sbin/halt -nq;;
      quit) restore; lpm_restore; exit 0;;
    esac
  fi
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then owner=; restore; lpm_restore; fi
done
"#;

fn helper_plist_xml(uid: u32) -> String {
    let (label, script, fifo) = (HELPER_LABEL, helper_script(), helper_fifo());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key><array><string>/bin/bash</string><string>{script}</string><string>{uid}</string><string>{fifo}</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ProcessType</key><string>Background</string>
</dict></plist>
"#
    )
}

/// Shell words that write `content` to `path` as root with `mode`. The content travels inside the
/// command (base64: no quotes or shell characters), never through a file in the user's temporary
/// folder that another process of the user could swap while the password dialog waits.
fn root_write(content: &str, path: &str, mode: &str) -> String {
    let b64 = crate::hide::base64(content.as_bytes());
    // macOS ships the BSD decoder (`-D`); Linux and other Unix builds use `-d`.
    format!(
        "/bin/echo {b64} | (/usr/bin/base64 -d 2>/dev/null || /usr/bin/base64 -D) > {path} && /usr/sbin/chown root:wheel {path} && /bin/chmod {mode} {path}"
    )
}

/// osascript reports a dismissed password dialog as error -128.
fn cancelled(e: String) -> String {
    if e.contains("-128") {
        "you cancelled the password dialog".into()
    } else {
        e
    }
}

/// Installs the helper by whichever backend fits this copy (see `helper_backend`). Both leave a
/// helper that starts at boot and needs no further password.
pub fn helper_install() -> Result<(), String> {
    let done = match helper_backend_now() {
        Backend::SmAppService => smapp_register(),
        Backend::LaunchDaemon => launchdaemon_install(),
    };
    *helper_cache() = None;
    done
}

/// Removes the helper again, by the same backend that installed it, and switches sleep back on.
pub fn helper_uninstall() -> Result<(), String> {
    let done = match helper_backend_now() {
        Backend::SmAppService => smapp_unregister(),
        Backend::LaunchDaemon => launchdaemon_uninstall(),
    };
    *helper_cache() = None;
    done
}

/// The LaunchDaemon install: writes the script and its plist as root behind one password prompt.
fn launchdaemon_install() -> Result<(), String> {
    let uid = crate::platform::proc::current_uid();
    let (script, plist) = (helper_script(), helper_plist());
    crate::dns::admin(&format!(
        "/bin/mkdir -p /Library/PrivilegedHelperTools && {} && {} && \
         (/bin/launchctl bootout system/{HELPER_LABEL} 2>/dev/null; true) && \
         /bin/launchctl bootstrap system {plist}",
        root_write(HELPER, &script, "755"),
        root_write(&helper_plist_xml(uid), &plist, "644"),
    ))
    .map_err(cancelled)?;
    // launchd starts it at once; wait for its pipe.
    for _ in 0..40 {
        if helper_send("ping") {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("the helper was installed but did not start".into())
}

/// The LaunchDaemon removal (one administrator password) and switch sleep back on.
fn launchdaemon_uninstall() -> Result<(), String> {
    crate::dns::admin(&format!(
        "/bin/launchctl bootout system/{HELPER_LABEL} 2>/dev/null; /bin/rm -f {} {} {}; /usr/bin/pmset -a disablesleep 0",
        helper_plist(),
        helper_script(),
        helper_fifo()
    ))
    .map_err(cancelled)
}

/// Registers the daemon bundled at `Contents/Library/LaunchDaemons/{HELPER_PLIST_NAME}` with
/// SMAppService. The daemon still listens on the same pipe; a daemon needs the user's approval in
/// System Settings before it runs, so a registered-but-not-yet-approved service is success here.
#[cfg(target_os = "macos")]
fn smapp_register() -> Result<(), String> {
    use smappservice_rs::{AppService, ServiceType};
    AppService::new(ServiceType::Daemon { plist_name: HELPER_PLIST_NAME })
        .register()
        .map_err(|e| format!("SMAppService would not register the power helper: {e}"))?;
    for _ in 0..40 {
        if helper_send("ping") {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn smapp_unregister() -> Result<(), String> {
    use smappservice_rs::{AppService, ServiceType};
    AppService::new(ServiceType::Daemon { plist_name: HELPER_PLIST_NAME })
        .unregister()
        .map_err(|e| format!("SMAppService would not unregister the power helper: {e}"))
}

/// Registered with SMAppService: Enabled, or RequiresApproval (registered, awaiting the user's
/// nod in System Settings) both count as installed.
#[cfg(target_os = "macos")]
fn smapp_registered() -> bool {
    use smappservice_rs::{AppService, ServiceStatus, ServiceType};
    matches!(
        AppService::new(ServiceType::Daemon { plist_name: HELPER_PLIST_NAME }).status(),
        ServiceStatus::Enabled | ServiceStatus::RequiresApproval
    )
}

#[cfg(not(target_os = "macos"))]
fn smapp_register() -> Result<(), String> {
    Err("SMAppService is macOS only".into())
}

#[cfg(not(target_os = "macos"))]
fn smapp_unregister() -> Result<(), String> {
    Err("SMAppService is macOS only".into())
}

#[cfg(not(target_os = "macos"))]
fn smapp_registered() -> bool {
    false
}

// ---------------------------------------------------------------- lid hook

/// Checks a lid hook before every run: an absolute path to an executable regular file that
/// belongs to you, that other users cannot change, in a folder they cannot swap it in.
pub fn check_hook(raw: &str) -> Result<std::path::PathBuf, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("no script chosen".into());
    }
    if !std::path::Path::new(raw).is_absolute() {
        return Err("use a full path, like /Users/you/bin/before-lid.sh".into());
    }
    let path = std::fs::canonicalize(raw).map_err(|_| "the script does not exist".to_string())?;
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    let mode = crate::platform::proc::mode_bits(&meta);
    if !meta.is_file() {
        return Err("that is not a file".into());
    }
    if !crate::platform::proc::owned_by_me(&meta) {
        return Err("the script must belong to you".into());
    }
    if mode & 0o022 != 0 {
        return Err("other users can change the script (fix: chmod go-w)".into());
    }
    if mode & 0o100 == 0 {
        return Err("the script is not executable (fix: chmod u+x)".into());
    }
    if let Some(dir) = path.parent().and_then(|d| std::fs::metadata(d).ok()) {
        let dm = crate::platform::proc::mode_bits(&dir);
        // A sticky folder (like /tmp) stops others from replacing files they do not own.
        if dm & 0o022 != 0 && dm & 0o1000 == 0 {
            return Err("other users can replace files in the script's folder".into());
        }
    }
    Ok(path)
}

/// Runs the lid hook as you, never as root, with no shell and no arguments, under a hard time
/// limit. It gets its own process group so a timeout also stops anything it started. Output is
/// discarded. `test` sets `TOPFRAME_LID_TEST=1` so a script can tell a trial run apart.
pub fn run_hook(raw: &str, action: &str, secs: u32, test: bool) -> Result<String, String> {
    let path = check_hook(raw)?;
    let t0 = Instant::now();
    let mut cmd = Command::new(&path);
    cmd.env("TOPFRAME_LID_ACTION", action).env("LIDKILL_MODE", action).env("TOPFRAME_LID_TEST", if test { "1" } else { "0" });
    crate::platform::proc::own_group(&mut cmd);
    let mut child = quiet(&mut cmd).spawn().map_err(|e| format!("could not start it ({e})"))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return match status.code() {
                Some(0) => Ok(format!("finished in {:.1} s", t0.elapsed().as_secs_f32())),
                Some(c) => Err(format!("exited with status {c}")),
                None => Err("was stopped by a signal".into()),
            };
        }
        if t0.elapsed() >= Duration::from_secs(secs.clamp(1, 30).into()) {
            crate::platform::proc::kill_group(child.id(), crate::platform::proc::SIGKILL);
            let _ = child.wait();
            return Err(format!("timed out after {} s and was stopped", secs.clamp(1, 30)));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Sleeps the display (`display`) or the Mac (`sleep`); anything else does nothing.
pub fn power_now(action: &str) -> Result<&'static str, String> {
    if cfg!(not(target_os = "macos")) && matches!(action, "display" | "sleep") {
        return Err(crate::platform::unsupported("sleeping from here"));
    }
    let arg = match action {
        "display" => "displaysleepnow",
        "sleep" => "sleepnow",
        #[cfg(target_os = "macos")]
        "lock" => {
            crate::extras::lock_screen();
            return Ok("lock");
        }
        #[cfg(windows)]
        "lock" => return lock_with("rundll32", &["user32.dll,LockWorkStation"]),
        #[cfg(not(any(target_os = "macos", windows)))]
        "lock" => return lock_with("loginctl", &["lock-session"]),
        other => return Err(format!("unknown power action `{other}`")),
    };
    pmset_action("/usr/bin/pmset", arg)
}

/// Runs the program that locks the session. A refusal is an error: nothing may read as locked that is not.
#[cfg(any(not(target_os = "macos"), test))]
fn lock_with(program: &str, args: &[&str]) -> Result<&'static str, String> {
    run_ok(program, args, 5).map(|_| "lock").ok_or_else(|| "could not lock the screen".into())
}

/// Runs `pmset <arg>` and reports its exit status. `status`, not `spawn`: a spawned child nobody
/// waits for stays a zombie.
fn pmset_action(pmset: &str, arg: &'static str) -> Result<&'static str, String> {
    let status = Command::new(pmset).arg(arg).stdin(Stdio::null()).stdout(Stdio::null()).status().map_err(|e| e.to_string())?;
    if status.success() {
        return Ok(arg);
    }
    Err(match status.code() {
        Some(code) => format!("macOS refused `{arg}` (exit status {code})"),
        None => format!("`{arg}` was stopped before it finished"),
    })
}

#[cfg(test)]
mod tests {
    /// The speed-test child slot is process-wide: tests that use it run one at a time.
    #[cfg(unix)]
    static SPEED_TESTS: Mutex<()> = Mutex::new(());
    #[test]
    fn beta_channel_skips_drafts() {
        let list: serde_json::Value = serde_json::from_str(
            r#"[{"tag_name":"v0.17.0","draft":true},{"tag_name":"v0.16.1-beta.1","prerelease":true},{"tag_name":"v0.16.0"}]"#,
        )
        .unwrap();
        assert_eq!(super::newest_published(&list).unwrap()["tag_name"], "v0.16.1-beta.1");
        let hotfix: serde_json::Value =
            serde_json::from_str(r#"[{"tag_name":"v4.9.1"},{"tag_name":"v5.0.0-beta.12"},{"tag_name":"v5.0.0-beta.9"}]"#).unwrap();
        assert_eq!(super::newest_published(&hotfix).unwrap()["tag_name"], "v5.0.0-beta.12", "a later fix for 4.x does not hide the beta");
        assert!(super::newest_published(&serde_json::Value::Null).is_none());
    }

    #[test]
    fn helper_script_runs_every_lid_action() {
        for a in crate::settings::LID_ACTIONS {
            assert!(super::script_supports(super::HELPER, a), "{a}");
        }
        assert!(!super::script_supports(super::HELPER, "hard-reset"));
    }

    /// The backend choice is the whole safety of the change: SMAppService only when a signed bundle
    /// ships the daemon plist on macOS 13+, and the LaunchDaemon path for anything else (never a
    /// dead end, and never a fake success).
    #[test]
    fn backend_uses_smappservice_only_when_it_can_work() {
        use super::{helper_backend, Backend};
        assert_eq!(helper_backend(true, true, true), Backend::SmAppService);
        assert_eq!(helper_backend(false, true, true), Backend::LaunchDaemon, "no bundled plist");
        assert_eq!(helper_backend(true, false, true), Backend::LaunchDaemon, "unsigned");
        assert_eq!(helper_backend(true, true, false), Backend::LaunchDaemon, "macOS too old");
        assert_eq!(helper_backend(false, false, false), Backend::LaunchDaemon);
    }

    /// SMAppService only finds a daemon plist in this exact place inside the bundle.
    #[cfg(unix)]
    #[test]
    fn bundled_daemon_sits_where_smappservice_looks() {
        let p = super::bundled_daemon_in(std::path::Path::new("/Applications/Top Frame.app"));
        assert_eq!(
            p.to_str().unwrap(),
            "/Applications/Top Frame.app/Contents/Library/LaunchDaemons/io.github.ollama123.barwatch.power.plist"
        );
    }

    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn moving_to_applications_replaces_an_older_copy_and_no_other_app() {
        use std::path::Path;
        let dir = std::env::temp_dir().join(format!("topframe-move-{}", std::process::id()));
        let app = |place: &Path, id: &str, version: &str| {
            std::fs::create_dir_all(place.join("Contents/MacOS")).unwrap();
            std::fs::copy("/usr/bin/true", place.join("Contents/MacOS/x")).unwrap();
            let info = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleExecutable</key><string>x</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>");
            std::fs::write(place.join("Contents/Info.plist"), info).unwrap();
            assert!(quiet(Command::new("/usr/bin/codesign").args(["-f", "-s", "-"]).arg(place)).status().unwrap().success());
        };
        let (from, folder) = (dir.join("from.app"), dir.join("Applications"));
        let there = folder.join("Top Frame.app");
        let version = || plist_value(&there.join("Contents/Info.plist"), "CFBundleShortVersionString").unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        app(&from, "test.topframe", "2.0.0");
        assert_eq!(copy_to_applications(&from, &folder).unwrap(), there);
        assert_eq!(version(), "2.0.0");
        app(&from, "test.topframe", "2.0.1");
        copy_to_applications(&from, &folder).unwrap();
        assert_eq!(version(), "2.0.1", "an older copy is replaced");
        app(&from, "test.topframe", "1.9.0");
        copy_to_applications(&from, &folder).unwrap();
        assert_eq!(version(), "2.0.1", "a newer copy is used as it is");
        app(&from, "test.other", "3.0.0");
        assert!(copy_to_applications(&from, &folder).unwrap_err().contains("another app"));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "nothing half done stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn release_checksums_are_matched_by_name() {
        let h = "a".repeat(64);
        let sums = format!("{h}  TopFrame-0.6.0-macOS.dmg\n{}  TopFrame-0.6.0-macOS.zip\n", "B".repeat(64));
        assert_eq!(sum_for(&sums, "TopFrame-0.6.0-macOS.zip"), Some("b".repeat(64)));
        assert_eq!(sum_for(&sums, "TopFrame-0.6.0-macOS.dmg"), Some(h));
        assert_eq!(sum_for(&sums, "other.zip"), None);
        assert_eq!(sum_for("xyz  TopFrame.zip", "TopFrame.zip"), None, "not a SHA-256");
        assert!(trusted_download("https://github.com/top-frame/top-frame/releases/download/v1/a-macOS.zip"));
        assert!(!trusted_download("https://github.com/someone/top-frame/releases/download/v1/a-macOS.zip"));
    }

    #[test]
    fn interrupted_update_is_rolled_back() {
        let dir = std::env::temp_dir().join(format!("bw-restore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("Top Frame.app");
        let old = dir.join(".TopFrame-previous.app");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("marker"), "old").unwrap();
        assert!(restore_interrupted_update(&app));
        assert_eq!(std::fs::read_to_string(app.join("marker")).unwrap(), "old");
        assert!(!old.exists());
        // A healthy install is never touched.
        std::fs::create_dir_all(&old).unwrap();
        assert!(!restore_interrupted_update(&app));
        assert!(old.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live end-to-end run against the real latest release, into a throwaway copy of an "old"
    /// bundle: `cargo test -- --ignored --nocapture update_live`.
    #[test]
    #[ignore]
    fn update_live() {
        let dir = std::env::temp_dir().join(format!("bw-update-live-{}", std::process::id()));
        let app = dir.join("Top Frame.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>io.github.ollama123.barwatch</string></dict></plist>"#,
        )
        .unwrap();
        let r = update_bundle(&app, "0.0.1", &dir.join("settings.json"));
        println!("{r:?}");
        let tag = r.unwrap().expect("a newer release");
        let ver = plist_value(&app.join("Contents/Info.plist"), "CFBundleShortVersionString").unwrap();
        assert_eq!(ver, tag.trim_start_matches('v'));
        assert!(app.join("Contents/MacOS/barwatch").exists());
        assert!(!dir.join(".TopFrame-previous.app").exists() && !dir.join(".TopFrame-update.app").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    // Runs `/bin/sh` scripts and checks unix modes: macOS and Linux only.
    #[cfg(unix)]
    #[test]
    fn lid_hooks_are_checked_and_time_limited() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("bw-hook-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        crate::platform::proc::set_mode(&dir, 0o700).unwrap();
        let script = |name: &str, body: &str, mode: u32| {
            let p = dir.join(name);
            fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
            crate::platform::proc::set_mode(&p, mode).unwrap();
            p.to_string_lossy().into_owned()
        };
        assert!(check_hook("").is_err());
        assert!(check_hook("bin/hook.sh").is_err(), "relative paths are refused");
        assert!(check_hook(&dir.join("missing.sh").to_string_lossy()).is_err());
        assert!(check_hook(&script("plain.sh", "true", 0o644)).is_err(), "not executable");
        assert!(check_hook(&script("open.sh", "true", 0o777)).is_err(), "world-writable");

        let out = dir.join("out.txt");
        let ok = script("ok.sh", &format!("echo \"$TOPFRAME_LID_ACTION $LIDKILL_MODE $TOPFRAME_LID_TEST\" > '{}'", out.display()), 0o700);
        assert!(run_hook(&ok, "reboot", 5, true).is_ok());
        assert_eq!(fs::read_to_string(&out).unwrap().trim(), "reboot reboot 1");
        assert!(run_hook(&script("fail.sh", "exit 3", 0o700), "poweroff", 5, false).unwrap_err().contains('3'));

        let t0 = Instant::now();
        let slow = script("slow.sh", "sleep 20", 0o700);
        assert!(run_hook(&slow, "poweroff", 1, false).unwrap_err().contains("timed out"));
        assert!(t0.elapsed() < Duration::from_secs(5));
        let _ = fs::remove_dir_all(dir);
    }

    /// Runs the helper script unprivileged (its `pmset` calls just fail) with a private pipe and
    /// only ever sends harmless commands: it must ignore junk, then end on `quit`.
    // The helper is the macOS LaunchDaemon's shell script (pmset and its pipe).
    #[cfg(target_os = "macos")]
    #[test]
    fn power_helper_ignores_junk_and_quits() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("bw-helper-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("p.fifo").to_string_lossy().into_owned();
        let uid = crate::platform::proc::current_uid();
        let mut h = quiet(Command::new("/bin/bash").args(["-c", HELPER, "helper", &uid.to_string(), &fifo])).spawn().unwrap();
        let mut sent = false;
        for _ in 0..60 {
            if helper_send_to(&fifo, "ping\nnosleep abc\nnosleep 12x\n$(id)\nquit") {
                sent = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(sent, "helper never opened its pipe");
        let t0 = Instant::now();
        while h.try_wait().unwrap().is_none() {
            assert!(t0.elapsed() < Duration::from_secs(8), "helper ignored quit");
            std::thread::sleep(Duration::from_millis(50));
        }
        let plist = helper_plist_xml(501);
        assert!(plist.contains("<string>501</string>") && plist.contains(HELPER_LABEL));
        let _ = fs::remove_dir_all(dir);
    }

    /// The install command carries the files itself; run its write step unprivileged into a
    /// private folder (chown to root fails, so stop before it) and compare byte for byte.
    #[cfg(unix)]
    #[test]
    fn helper_files_travel_inside_the_install_command() {
        let dir = std::env::temp_dir().join(format!("bw-rootwrite-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (i, content) in [HELPER.to_string(), helper_plist_xml(501), "x".into(), "xy".into()].iter().enumerate() {
            let path = dir.join(format!("f{i}")).to_string_lossy().into_owned();
            let cmd = root_write(content, &path, "644");
            let write = cmd.split(" && ").next().unwrap();
            assert!(!write.contains(['\'', '"', '\\', '$', '`', ';']), "{write}");
            assert!(Command::new("/bin/sh").args(["-c", write]).status().unwrap().success());
            assert_eq!(&std::fs::read_to_string(&path).unwrap(), content);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hops_parse_line_by_line_like_the_whole_output() {
        let text = " 1  10.0.0.1  3.1 ms\n 2  *\n 3  1.1.1.1  9.9 ms\n";
        let per_line: Vec<Hop> = text.lines().flat_map(parse_traceroute).collect();
        assert_eq!(per_line, parse_traceroute(text));
    }

    #[test]
    fn plan_share_is_added_only_when_a_plan_is_set() {
        let s = Speed { down_mbps: 300.0, up_mbps: Some(20.0), kind: Some("wired".into()), ..Speed::default() };
        assert!(!verdict(&s, 0.0, 0.0).contains("plan"), "no plan, no sentence");
        let v = verdict(&s, 1000.0, 100.0);
        assert!(v.contains("Download reached 30% of your 1000 Mbit/s plan; worth a retest"), "{v}");
        assert!(v.contains("Upload reached 20% of your 100 Mbit/s plan; worth a retest"), "{v}");
        let close = Speed { down_mbps: 950.0, ..Speed::default() };
        let v = verdict(&close, 1000.0, 0.0);
        assert!(v.contains("Download reached 95% of your 1000 Mbit/s plan."), "{v}");
        assert!(!v.contains("retest"), "{v}");
    }

    #[cfg(unix)] // /usr/bin/true and /usr/bin/false
    #[test]
    fn lock_fails_as_an_error() {
        assert_eq!(lock_with("/usr/bin/true", &[]), Ok("lock"));
        assert!(lock_with("/usr/bin/false", &[]).is_err());
        assert!(lock_with("/no/such/locker", &[]).is_err());
    }

    #[test]
    fn extending_a_low_power_timer_keeps_the_state_it_found_first() {
        assert!(!low_power_before(Some(false), None), "off, no timer: ends off");
        assert!(low_power_before(Some(true), None), "on by the user: stays on");
        // A timer that found the mode off is why it is on now: a second one must still end with it off.
        assert!(!low_power_before(Some(true), Some((200, false))));
        assert!(low_power_before(Some(true), Some((200, true))));
        assert!(!low_power_before(Some(false), Some((200, true))), "switched off by hand meanwhile");
        assert!(!low_power_before(None, None), "unreadable: off is the default");
        let file = std::env::temp_dir().join(format!("topframe-lpm-{}.json", std::process::id()));
        std::fs::write(&file, r#"{"until":200,"previous":true}"#).unwrap();
        assert_eq!(saved_low_power(&file), Some((200, true)));
        std::fs::write(&file, "{").unwrap();
        assert_eq!(saved_low_power(&file), None);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(saved_low_power(&file), None);
    }

    #[test]
    fn low_power_mode_is_read_from_the_power_settings() {
        let listed = |row: &str| low_power_listed(&format!("System-wide power settings:\nCurrently in use:\n standby 1\n{row}\n womp 0\n"));
        assert_eq!(listed(" lowpowermode         1"), Some(true));
        assert_eq!(listed(" lowpowermode         0"), Some(false));
        assert_eq!(listed(" powermode            0"), None, "a Mac with a High Power Mode: ask macOS");
    }

    /// The helper's `sleep` ends its own Low Power Mode, so a timer that is still running asks again.
    #[test]
    fn letting_the_mac_sleep_keeps_low_power_mode_for_a_running_timer() {
        assert_eq!(allow_sleep_command(false), "sleep");
        let both = allow_sleep_command(true);
        assert_eq!(both.lines().collect::<Vec<_>>(), ["sleep", "lowpowermode 1"]);
        assert!(HELPER.contains("sleep) owner=; restore; lpm_restore;;") && HELPER.contains("lpm=$p;"));
    }

    #[test]
    fn low_power_timer_waits_restores_or_cancels() {
        assert_eq!(low_power_step(100, 200, Some(true)), LowPowerStep::Wait);
        assert_eq!(low_power_step(200, 200, Some(true)), LowPowerStep::Restore);
        assert_eq!(low_power_step(100, 200, Some(false)), LowPowerStep::Cancel, "turned off by hand");
        assert_eq!(low_power_step(300, 200, None), LowPowerStep::Restore, "due even if the state is unknown");
    }

    #[test]
    fn traceroute_lines() {
        assert!(!route_found(&parse_traceroute(" 1  *\n 2  *\n")));
        assert!(route_found(&parse_traceroute(" 1  *\n 2  10.0.0.1  3.1 ms\n")));
        let t = "traceroute to 1.1.1.1 (1.1.1.1), 24 hops max, 40 byte packets\n 1  192.168.1.1  2.345 ms\n 2  *\n 3  10.0.0.1  15.5 ms\n";
        assert_eq!(
            parse_traceroute(t),
            vec![
                Hop { n: 1, ip: Some("192.168.1.1".into()), ms: Some(2.345) },
                Hop { n: 2, ip: None, ms: None },
                Hop { n: 3, ip: Some("10.0.0.1".into()), ms: Some(15.5) },
            ]
        );
    }

    #[test]
    fn speed_json() {
        let j = r#"{"dl_throughput": 250000000, "ul_throughput": 20000000.5, "responsiveness": 1200, "base_rtt": 18.5}"#;
        let s = parse_speed(j).unwrap();
        assert_eq!((s.down_mbps, s.rpm, s.rtt_ms), (250.0, Some(1200), Some(18.5)));
        assert!(parse_speed("{}").is_none());
        assert!(parse_speed("not json").is_none());
    }

    #[test]
    fn sequential_speed_test_explains_wifi_and_bufferbloat() {
        // Real `networkQuality -s -c` numbers (trimmed): 582/45 Mbit/s, upload RPM 91.
        let j = r#"{"base_rtt":39.26,"dl_responsiveness":424.95,"dl_throughput":582249280,"ul_responsiveness":91.41,
            "ul_throughput":45076880,"dl_bytes_transferred":1166526790,"ul_bytes_transferred":78577665,
            "interface_name":"en0","test_endpoint":"x.aaplimg.com","other":{"interface-type":{"wifi":692}}}"#;
        let mut s = parse_speed(j).unwrap();
        assert_eq!((s.down_mbps.round(), s.up_mbps.map(f64::round), s.kind.as_deref()), (582.0, Some(45.0), Some("wifi")));
        assert_eq!((s.up_lat_ms.unwrap().round(), s.grade.as_deref(), s.rpm), (656.0, Some("F"), Some(91)));
        assert_eq!(s.data_mb.map(f64::round), Some(1245.0));
        (s.wifi_link, s.wifi_rssi, s.wifi_band) = (Some(1441.0), Some(-50), Some(5));
        let v = verdict(&s, 0.0, 0.0);
        assert!(v.contains("below the Wi-Fi link rate") && v.contains("while uploading") && v.contains("grade F"), "{v}");
        (s.wifi_link, s.wifi_band) = (Some(866.0), Some(2));
        assert!(verdict(&s, 0.0, 0.0).contains("5 or 6 GHz"));
        s.wifi_rssi = Some(-78);
        s.down_mbps = 100.0;
        assert!(verdict(&s, 0.0, 0.0).starts_with("Weak Wi-Fi"));
        // A fast result on a weak signal is not held back by the signal.
        let fast = Speed { down_mbps: 900.0, kind: Some("wifi".into()), wifi_link: Some(1200.0), wifi_rssi: Some(-72), ..Speed::default() };
        assert!(!verdict(&fast, 0.0, 0.0).contains("holds this back"), "{}", verdict(&fast, 0.0, 0.0));
        assert_eq!((bloat_grade(3.0), bloat_grade(45.0), bloat_grade(500.0)), ("A+", "B", "F"));
    }

    #[test]
    fn partial_speed_output_is_not_reported_as_zero() {
        // Download only: upload and transferred data are unknown, not 0 Mbit/s or 0 MB.
        let s = parse_speed(r#"{"dl_throughput":1000000}"#).unwrap();
        assert_eq!((s.down_mbps, s.up_mbps, s.data_mb), (1.0, None, None));
        // Only the upload: there is no download result, so there is no test to show.
        assert!(parse_speed(r#"{"ul_throughput":1000000}"#).is_none());
        // Loaded latency without an idle baseline is not a bufferbloat grade.
        let s = parse_speed(r#"{"dl_throughput":1000000,"ul_throughput":1000000,"dl_responsiveness":600}"#).unwrap();
        assert_eq!((s.grade, s.rtt_ms), (None, None));
        // 1500 RPM is a 40 ms loaded latency: 20 ms over the 20 ms idle baseline, grade A.
        let s = parse_speed(r#"{"dl_throughput":1000000,"base_rtt":20,"dl_responsiveness":1500}"#).unwrap();
        assert_eq!(s.grade.as_deref(), Some("A"));
        // Counters only count when both are present.
        assert_eq!(parse_speed(r#"{"dl_throughput":1,"dl_bytes_transferred":5}"#).unwrap().data_mb, None);
    }

    #[test]
    fn verdict_qualifies_ambiguous_results() {
        let mut s = Speed {
            down_mbps: 300.0,
            kind: Some("wifi".into()),
            wifi_link: Some(400.0),
            wifi_rssi: Some(-50),
            wifi_band: Some(5),
            ..Speed::default()
        };
        // Above the Wi-Fi threshold: a possible Wi-Fi limit, never a verdict on the line.
        let v = verdict(&s, 0.0, 0.0);
        assert!(v.contains("may be limiting") && !v.contains("internet line"), "{v}");
        // Well below the link rate: the cause is not decided here.
        s.down_mbps = 100.0;
        let v = verdict(&s, 0.0, 0.0);
        assert!(v.contains("may limit it") && !v.contains("internet line delivers"), "{v}");
        // Latency that rises under load is stated as a number, and only A+ and A say it stays low.
        let loaded = Speed { grade: Some("B".into()), rtt_ms: Some(20.0), down_lat_ms: Some(65.0), ..Speed::default() };
        let v = verdict(&loaded, 0.0, 0.0);
        assert!(v.contains("rises by 45 ms") && !v.contains("stays low"), "{v}");
        let a = Speed { grade: Some("A".into()), rtt_ms: Some(20.0), down_lat_ms: Some(30.0), ..Speed::default() };
        assert!(verdict(&a, 0.0, 0.0).contains("stays low"));
        // Wired and unknown link rate: no Wi-Fi claim at all.
        let wired = Speed { down_mbps: 100.0, kind: Some("wired".into()), ..Speed::default() };
        assert!(verdict(&wired, 0.0, 0.0).starts_with("Wired result") && !verdict(&wired, 0.0, 0.0).contains("Wi-Fi"));
        let no_link = Speed { down_mbps: 100.0, kind: Some("wifi".into()), ..Speed::default() };
        assert!(!verdict(&no_link, 0.0, 0.0).contains("Wi-Fi"));
    }

    #[test]
    fn networkquality_error_payloads_become_sentences() {
        assert_eq!(
            explain_error_payload(r#"{"error_domain":"NSURLErrorDomain","error_code":-1009}"#).as_deref(),
            Some("no internet connection (error -1009)")
        );
        assert_eq!(explain_error_payload(r#"{"error_message":"captive portal"}"#).as_deref(), Some("captive portal"));
        assert_eq!(
            explain_error_payload(r#"{"error_domain":"X","error_code":-9999}"#).as_deref(),
            Some("the network test failed (error -9999)")
        );
        assert_eq!(explain_error_payload(r#"{"dl_throughput":1}"#), None);
        assert_eq!(explain_error_payload("not json"), None);
    }

    #[test]
    fn speed_failures_name_their_cause() {
        let timed = Ran { timed_out: true, stdout: "{\"dl_thr".into(), stderr: "waiting for server\n".into(), ..Ran::default() };
        let msg = speed_failure(&timed);
        assert!(msg.contains("timed out after 150 s") && msg.contains("waiting for server"), "{msg}");
        let payload = Ran { stdout: r#"{"error_code":-1001}"#.into(), code: Some(0), ..Ran::default() };
        assert!(speed_failure(&payload).contains("did not answer in time"));
        let exited = Ran { code: Some(1), stderr: "warning\nboom: no route\n\n".into(), ..Ran::default() };
        let msg = speed_failure(&exited);
        assert!(msg.contains("status 1") && msg.contains("boom: no route"), "{msg}");
        let killed = Ran { code: None, ..Ran::default() };
        assert!(speed_failure(&killed).contains("was stopped"));
    }

    #[test]
    fn speed_refusal_names_the_setting_and_force_skips_only_metered() {
        let metered = speed_refusal(true, false, false, Some("Office")).unwrap();
        assert!(metered.contains("'Office'") && metered.contains("Metered Wi-Fi"), "{metered}");
        assert_eq!(speed_refusal(true, false, true, Some("Office")), None);
        assert!(speed_refusal(false, true, false, None).unwrap().contains("power bank mode"));
        assert!(speed_refusal(true, true, true, None).unwrap().contains("power bank mode"));
        assert_eq!(speed_refusal(false, false, false, None), None);
    }

    #[test]
    #[cfg(unix)] // runs sh
    fn child_reports_stderr_and_exit_status() {
        let _one_at_a_time = SPEED_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let r = run_child("/bin/sh", &["-c", "echo out; echo err >&2; exit 3"], 5, true).unwrap();
        assert_eq!((r.stdout.as_str(), r.stderr.as_str(), r.code, r.timed_out), ("out\n", "err\n", Some(3), false));
        assert!(speed_slot().is_none(), "the child is forgotten once it ends");
        let slow = run_child("/bin/sleep", &["5"], 1, true).unwrap();
        assert!(slow.timed_out && slow.code.is_none());
    }

    #[test]
    #[cfg(unix)] // runs sh
    fn cancel_stops_the_running_speed_child() {
        let _one_at_a_time = SPEED_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let runner = std::thread::spawn(|| run_child("/bin/sleep", &["30"], 60, true));
        let t0 = Instant::now();
        while speed_slot().is_none() && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(speed_test_cancel());
        let r = runner.join().unwrap().unwrap();
        assert!(!r.timed_out && r.code.is_none(), "{r:?}");
        assert!(t0.elapsed() < Duration::from_secs(20));
        SPEED_CANCEL.store(false, Relaxed);
        assert!(!speed_test_cancel(), "nothing is running any more");
    }

    #[test]
    fn top_power_table() {
        let t = "PID    COMMAND        POWER\n1  old  1.0 \nVM: x\n\nPID    COMMAND        POWER\n87971  Roblox Player   79.3 \n618    WindowServer   31.7 \n";
        let p = parse_top_power(t);
        assert_eq!(p[0], EnergyProc { pid: 87971, name: "Roblox Player".into(), power: 79.3 });
        assert_eq!(p.len(), 2);
        // A command name containing "PID" must not be taken for the header.
        let t = "PID COMMAND POWER\n5  a  1.0\n6  RAPID PIDGEON  2.0\n7  b  3.0\n";
        assert_eq!(parse_top_power(t).len(), 3);
    }

    #[test]
    fn wifi_device_and_versions() {
        let ports = "Hardware Port: Ethernet\nDevice: en5\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: aa\n";
        assert_eq!(parse_wifi_device(ports).as_deref(), Some("en0"));
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.10.0", "1.9.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("v0.1.0-beta", "0.1.0"));
        assert!(is_newer("0.20.0", "0.20.0-beta.2"));
        assert!(is_newer("0.20.0-beta.2", "0.20.0-beta.1"));
        assert!(!is_newer("1.2", "1.2.0"));
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_slow_commands() {
        let t0 = Instant::now();
        let out = run_timeout("/bin/sleep", &["5"], 1);
        assert!(out.is_some());
        assert!(t0.elapsed() < Duration::from_secs(3));
        assert_eq!(run_timeout("/bin/echo", &["hi"], 2).as_deref().map(str::trim), Some("hi"));
    }
    #[test]
    fn update_urls_do_not_need_the_rate_limited_api() {
        assert_eq!(tag_from_tag_url("https://github.com/top-frame/top-frame/releases/tag/v0.19.1").as_deref(), Some("v0.19.1"));
        assert_eq!(tag_from_tag_url("https://github.com/top-frame/top-frame/releases/latest"), None);
        assert_eq!(tag_from_tag_url("https://github.com/x/releases/tag/"), None);
        assert_eq!(
            release_asset_url("v0.19.1", "Top-Frame-0.19.1-macOS.zip"),
            "https://github.com/top-frame/top-frame/releases/download/v0.19.1/Top-Frame-0.19.1-macOS.zip"
        );
    }

    #[test]
    fn beta_channel_never_takes_the_stable_redirect() {
        let stable = || Some("v0.19.1".to_string());
        assert_eq!(update_tag(None, false, stable), Ok("v0.19.1".to_string()));
        assert_eq!(update_tag(None, true, stable), Err(CHECK_FAILED.to_string()));
        assert_eq!(update_tag(Some("v0.20.0-beta.2".into()), true, stable), Ok("v0.20.0-beta.2".to_string()));
    }

    #[cfg(unix)] // /usr/bin/true and /usr/bin/false
    #[test]
    fn failing_power_actions_are_errors() {
        assert_eq!(pmset_action("/usr/bin/true", "sleepnow"), Ok("sleepnow"));
        assert!(pmset_action("/usr/bin/false", "sleepnow").unwrap_err().contains("exit status 1"));
    }

    #[test]
    fn low_power_is_confirmed_by_reading_it_back() {
        assert!(applied(true, || Some(true)));
        assert!(!applied(true, || Some(false)));
        assert_eq!(last_line(" first \n\n second\n  \n"), Some("second"));
    }
}
