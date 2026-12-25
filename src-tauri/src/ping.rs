//! PingBar part: ICMP latency + loss per host, DNS resolver latency, captive portal and
//! public IP checks. Everything runs as light async tasks; no extra threads.

use crate::settings::Settings;
use serde::Serialize;
use std::{
    collections::VecDeque,
    net::{IpAddr, SocketAddr, SocketAddrV6},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc, Mutex, MutexGuard, OnceLock,
    },
    time::{Duration, Instant},
};
use surge_ping::{Client, Config, PingIdentifier, PingSequence, ICMP};
use tauri::async_runtime::{spawn, JoinHandle};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{lookup_host, TcpStream, UdpSocket},
    sync::Notify,
    time::{sleep, timeout},
};

const PAYLOAD: [u8; 32] = [0x42; 32];
/// Samples sent to the UI sparkline.
const SPARK: usize = 60;

/// A web target (`https://...`), not a host named like `httpbin.org`.
fn is_web(spec: &str) -> bool {
    spec.starts_with("http://") || spec.starts_with("https://")
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Target {
    pub host: String,
    /// `None` = lost probe. Capped at the configured loss window.
    pub window: VecDeque<Option<f32>>,
    times: VecDeque<u64>,
    /// Results of the extra probe bursts (`true` = answered) when loss is measured actively.
    pub burst: VecDeque<bool>,
    /// ICMP is blocked (some VPNs, ProtonVPN) and the probes fell back to TCP port 443.
    pub via_tcp: bool,
    /// Why the latest probe got no reply; `None` after a reply.
    pub last_fail: Option<Fail>,
    cap: usize,
}

fn push_capped<T>(q: &mut VecDeque<T>, cap: usize, v: T) {
    if q.len() == cap {
        q.pop_front();
    }
    q.push_back(v);
}

impl Target {
    fn new(host: String, cap: usize) -> Self {
        Self {
            host,
            window: VecDeque::with_capacity(cap),
            times: VecDeque::with_capacity(cap),
            burst: VecDeque::new(),
            via_tcp: false,
            last_fail: None,
            cap,
        }
    }
    fn push(&mut self, v: Option<f32>) {
        push_capped(&mut self.window, self.cap, v);
        push_capped(&mut self.times, self.cap, crate::history::unix_now_ms());
    }
    fn push_burst(&mut self, ok: bool) {
        push_capped(&mut self.burst, self.cap, ok);
    }
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct DnsResult {
    pub server: String,
    pub ms: Option<f32>,
    pub system: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Captive {
    /// `unknown` | `ok` | `portal` | `offline`
    pub state: String,
    pub url: Option<String>,
}

#[derive(Default)]
pub struct Shared {
    pub targets: Vec<Target>,
    /// Loss comes from probe bursts instead of the regular probe stream.
    pub loss_active: bool,
    pub dns: Vec<DnsResult>,
    pub captive: Captive,
    pub public_ip: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub host: String,
    pub last: Option<f32>,
    pub min: f32,
    pub avg: f32,
    pub max: f32,
    pub jitter: f32,
    /// Percent of probes in the window that got no reply.
    pub loss: f32,
    pub samples: usize,
    pub hist: Vec<Option<f32>>,
    pub hist_times: Vec<u64>,
    /// Measured over TCP port 443 because ICMP gets no answer.
    pub via_tcp: bool,
    /// Reason for the latest lost probe, e.g. "connection refused".
    pub fail: Option<&'static str>,
}

#[derive(Serialize, Clone, Default)]
pub struct View {
    pub targets: Vec<Summary>,
    pub dns: Vec<DnsResult>,
    pub captive: Captive,
    pub public_ip: Option<String>,
}

pub fn summarize(host: &str, window: &VecDeque<Option<f32>>) -> Summary {
    let ok: Vec<f32> = window.iter().flatten().copied().collect();
    let n = window.len();
    let mut s = Summary {
        host: host.to_string(),
        last: window.back().copied().flatten(),
        samples: n,
        hist: window.iter().rev().take(SPARK).rev().copied().collect(),
        ..Summary::default()
    };
    if n > 0 {
        s.loss = 100.0 * (n - ok.len()) as f32 / n as f32;
    }
    if !ok.is_empty() {
        s.min = ok.iter().copied().fold(f32::MAX, f32::min);
        s.max = ok.iter().copied().fold(0.0, f32::max);
        s.avg = ok.iter().sum::<f32>() / ok.len() as f32;
        if ok.len() > 1 {
            // Adjacent successful samples only; a lost probe breaks the sequence.
            let deltas: Vec<f32> =
                window.iter().zip(window.iter().skip(1)).filter_map(|(a, b)| Some((b.as_ref()? - a.as_ref()?).abs())).collect();
            if !deltas.is_empty() {
                s.jitter = deltas.iter().sum::<f32>() / deltas.len() as f32;
            }
        }
    }
    s
}

/// Like `summarize`, but the loss comes from the burst window when there is one.
pub fn summarize_with(host: &str, window: &VecDeque<Option<f32>>, burst: Option<&VecDeque<bool>>) -> Summary {
    let mut s = summarize(host, window);
    if let Some(b) = burst.filter(|b| !b.is_empty()) {
        s.loss = 100.0 * b.iter().filter(|ok| !**ok).count() as f32 / b.len() as f32;
    }
    s
}

impl Shared {
    pub fn view(&self) -> View {
        View {
            targets: self
                .targets
                .iter()
                .map(|t| Summary {
                    via_tcp: t.via_tcp,
                    fail: t.last_fail.map(Fail::label),
                    hist_times: t.times.iter().rev().take(SPARK).rev().copied().collect(),
                    ..summarize_with(&t.host, &t.window, self.loss_active.then_some(&t.burst))
                })
                .collect(),
            dns: self.dns.clone(),
            captive: self.captive.clone(),
            public_ip: self.public_ip.clone(),
        }
    }
}

// ---------------------------------------------------------------- probes (ICMP and TCP)

fn client_for(addr: IpAddr) -> Option<&'static Client> {
    static V4: OnceLock<Option<Client>> = OnceLock::new();
    static V6: OnceLock<Option<Client>> = OnceLock::new();
    let (cell, kind) = if addr.is_ipv4() { (&V4, ICMP::V4) } else { (&V6, ICMP::V6) };
    cell.get_or_init(|| Client::new(&Config::builder().kind(kind).build()).ok()).as_ref()
}

async fn make_pinger(host: &str, ident: u16, family: Option<u8>) -> Result<surge_ping::Pinger, Fail> {
    let list: Vec<SocketAddr> =
        timeout(Duration::from_secs(3), lookup_host((host, 0))).await.map_err(|_| Fail::Dns)?.map_err(|_| Fail::Dns)?.collect();
    let addr = pick_addr(&list, family).ok_or_else(|| no_address(&list))?.ip();
    let mut p = client_for(addr).ok_or(Fail::Timeout)?.pinger(addr, PingIdentifier(ident)).await;
    p.timeout(Duration::from_millis(1500));
    Ok(p)
}

/// Port an ICMP target falls back to when ICMP is blocked.
const FALLBACK_PORT: u16 = 443;

/// Why a probe got no reply.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    /// The name does not resolve, or has no address of the chosen family.
    Dns,
    /// The TCP port actively refused the connection.
    Refused,
    /// No answer in time (or ICMP silent with no fallback).
    Timeout,
    /// The HTTP probe failed or answered with an error status.
    Http,
    /// The host has no address of the family chosen with `@v4` or `@v6`.
    Family,
}

impl Fail {
    pub fn label(self) -> &'static str {
        match self {
            Fail::Dns => "name does not resolve",
            Fail::Refused => "connection refused",
            Fail::Timeout => "no reply",
            Fail::Http => "HTTP error",
            Fail::Family => "no address of the chosen IP version",
        }
    }
}

/// The first address of `family` (4 or 6; `None` = any) in the order the resolver gave them.
pub fn pick_addr(addrs: &[SocketAddr], family: Option<u8>) -> Option<SocketAddr> {
    addrs.iter().copied().find(|a| family.is_none_or(|f| a.is_ipv4() == (f == 4)))
}

/// Why a lookup that yielded `addrs` has no usable address: no name at all, or none of the chosen family.
fn no_address(addrs: &[SocketAddr]) -> Fail {
    if addrs.is_empty() {
        Fail::Dns
    } else {
        Fail::Family
    }
}

/// `host@v4`, `host@v6` or `host@port`: the address family or the TCP fallback port of an ICMP target.
fn split_icmp(spec: &str) -> (String, Option<u8>, u16) {
    match spec.split_once('@') {
        Some((h, "v4")) => (h.into(), Some(4), FALLBACK_PORT),
        Some((h, "v6")) => (h.into(), Some(6), FALLBACK_PORT),
        Some((h, p)) => (h.into(), None, p.parse().unwrap_or(FALLBACK_PORT)),
        None => (spec.into(), None, FALLBACK_PORT),
    }
}

/// Probe interval: twice as long on battery or in Low Power Mode, when `stretch` is on.
pub fn probe_every(base: Duration, stretch: bool, on_battery: bool, low_power: bool) -> Duration {
    if stretch && (on_battery || low_power) {
        base * 2
    } else {
        base
    }
}
/// ICMP failures in a row before the TCP fallback is tried.
const FALLBACK_AFTER: u32 = 3;
/// While on the fallback, ICMP is tried again every this many probes.
const ICMP_RETRY_EVERY: u32 = 30;

/// Milliseconds to open a TCP connection to `addr`, `None` when it does not open within 1.5 s.
async fn tcp_rtt(addr: SocketAddr) -> Result<f32, Fail> {
    let t0 = Instant::now();
    let stream = timeout(Duration::from_millis(1500), TcpStream::connect(addr)).await.map_err(|_| Fail::Timeout)?.map_err(|e| {
        if e.kind() == std::io::ErrorKind::ConnectionRefused {
            Fail::Refused
        } else {
            Fail::Timeout
        }
    })?;
    drop(stream);
    Ok(t0.elapsed().as_secs_f32() * 1000.0)
}

/// Connect time to `host:port`. The name is resolved once and the address kept, so the timer covers
/// only the handshake. A failed connect drops the address, so the next probe looks the name up again.
async fn tcp_target(host: &str, port: u16, addr: &mut Option<SocketAddr>, family: Option<u8>) -> Result<f32, Fail> {
    if addr.is_none() {
        let list: Vec<SocketAddr> =
            timeout(Duration::from_secs(3), lookup_host((host, port))).await.map_err(|_| Fail::Dns)?.map_err(|_| Fail::Dns)?.collect();
        *addr = Some(pick_addr(&list, family).ok_or_else(|| no_address(&list))?);
    }
    let rtt = tcp_rtt((*addr).ok_or(Fail::Dns)?).await;
    if rtt.is_err() {
        *addr = None;
    }
    rtt
}

/// One missed connect on the fallback. The fallback ends only after `FALLBACK_AFTER` misses in a row.
fn fallback_missed(tcp: &mut bool, miss: &mut u32, fails: &mut u32) {
    *miss += 1;
    if *miss >= FALLBACK_AFTER {
        (*tcp, *miss, *fails) = (false, 0, 0);
    }
}

/// One reachability probe: an ICMP echo, or the time to open a TCP connection for
/// `tcp:host:port` targets. An ICMP target whose echoes go unanswered while TCP port 443 opens
/// (VPNs and networks that block ICMP) is measured over TCP instead of showing as offline.
enum Prober {
    Icmp {
        host: String,
        ident: u16,
        pinger: Option<surge_ping::Pinger>,
        seq: u16,
        fails: u32,
        tcp: bool,
        since: u32,
        port: u16,
        addr: Option<SocketAddr>,
        /// Missed connects in a row while on the fallback.
        miss: u32,
        /// `Some(4)` or `Some(6)` when the target is pinned to one address family.
        family: Option<u8>,
    },
    Tcp {
        host: String,
        port: u16,
        addr: Option<SocketAddr>,
    },
    Http {
        url: String,
    },
}

/// `curl -w '%{http_code} %{time_starttransfer}'`: milliseconds to the first byte of the reply,
/// or `None` when nothing answered or the server failed (5xx).
pub fn parse_http(out: &str) -> Option<f32> {
    let mut it = out.split_whitespace();
    let code: u16 = it.next()?.parse().ok()?;
    let secs: f32 = it.next()?.parse().ok()?;
    ((100..500).contains(&code) && secs.is_finite()).then_some(secs * 1000.0)
}

/// HTTP targets are probed at most every 5 s: each probe is a full connection (and TLS) to
/// somebody else's server.
fn interval_for(spec: &str, every: Duration) -> Duration {
    if is_web(spec) {
        every.max(Duration::from_secs(5))
    } else {
        every
    }
}

impl Prober {
    fn new(spec: &str, ident: u16) -> Self {
        if spec.starts_with("http://") || spec.starts_with("https://") {
            return Prober::Http { url: spec.to_string() };
        }
        match spec.strip_prefix("tcp:").and_then(|r| r.rsplit_once(':')) {
            // `tcp:[2606:4700::1111]:443`: the brackets are URL syntax, not part of the address.
            Some((h, p)) => Prober::Tcp {
                host: h.trim_start_matches('[').trim_end_matches(']').to_string(),
                port: p.parse().unwrap_or(443),
                addr: None,
            },
            None => {
                let (host, family, port) = split_icmp(spec);
                Prober::Icmp { host, ident, pinger: None, seq: 0, fails: 0, tcp: false, since: 0, port, addr: None, miss: 0, family }
            }
        }
    }

    /// The probes run over TCP because ICMP is blocked.
    fn via_tcp(&self) -> bool {
        matches!(self, Prober::Icmp { tcp: true, .. })
    }

    /// Round-trip time in milliseconds, or why nothing came back.
    async fn probe(&mut self) -> Result<f32, Fail> {
        match self {
            Prober::Tcp { host, port, addr } => tcp_target(host, *port, addr, None).await,
            Prober::Http { url } => {
                // curl does TLS the way the system does; `-q` ignores any ~/.curlrc, `--proto`
                // refuses anything but HTTP(S), and no shell is involved.
                let out = timeout(
                    Duration::from_secs(7),
                    curl()
                        .args([
                            "-q",
                            "-s",
                            "-I",
                            "-o",
                            crate::tools::NULL_DEVICE,
                            "--proto",
                            "=http,https",
                            "--max-time",
                            "6",
                            "-A",
                            "TopFrame",
                        ])
                        .args(["-w", "%{http_code} %{time_starttransfer}", "--", url.as_str()])
                        .stdin(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .kill_on_drop(true)
                        .output(),
                )
                .await
                .map_err(|_| Fail::Timeout)?
                .map_err(|_| Fail::Http)?;
                parse_http(&String::from_utf8_lossy(&out.stdout)).ok_or(Fail::Http)
            }
            Prober::Icmp { host, ident, pinger, seq, fails, tcp, since, port, addr, miss, family } => {
                // On the fallback, stay on TCP and only now and then see whether ICMP is back.
                if *tcp {
                    *since += 1;
                    if *since % ICMP_RETRY_EVERY != 0 {
                        return match tcp_target(host, *port, addr, *family).await {
                            Ok(r) => {
                                *miss = 0;
                                Ok(r)
                            }
                            // No ICMP wait after a missed connect: the sample is lost and that is all.
                            Err(e) => {
                                fallback_missed(tcp, miss, fails);
                                Err(e)
                            }
                        };
                    }
                }
                let mut why = Fail::Timeout;
                if pinger.is_none() {
                    match make_pinger(host, *ident, *family).await {
                        Ok(p) => *pinger = Some(p),
                        Err(e) => why = e,
                    }
                }
                let rtt = match pinger.as_mut() {
                    Some(p) => {
                        *seq = seq.wrapping_add(1);
                        p.ping(PingSequence(*seq), &PAYLOAD).await.ok().map(|(_, d)| d.as_secs_f32() * 1000.0)
                    }
                    None => None,
                };
                if let Some(r) = rtt {
                    (*fails, *tcp, *miss) = (0, false, 0);
                    return Ok(r);
                }
                *fails += 1;
                // ICMP silent: if TCP 443 answers, the host is up and only ICMP is blocked.
                if *tcp || *fails >= FALLBACK_AFTER {
                    // Not a second 1.5 s connect in one probe: it slowed sampling (and outage
                    // detection) by half while a host on the fallback was down.
                    match tcp_target(host, *port, addr, *family).await {
                        Ok(r) => {
                            if !*tcp {
                                (*tcp, *since) = (true, 0);
                            }
                            *miss = 0;
                            return Ok(r);
                        }
                        Err(e) => {
                            if *tcp {
                                fallback_missed(tcp, miss, fails);
                            }
                            why = e;
                        }
                    }
                }
                // Re-resolve after a run of failures: covers network changes and VPN switches.
                if *fails >= 5 {
                    *pinger = None;
                    *fails = 0;
                }
                Err(why)
            }
        }
    }
}

fn ident(idx: usize) -> u16 {
    (std::process::id() as u16).wrapping_add(idx as u16)
}

async fn ping_loop(shared: Arc<Mutex<Shared>>, idx: usize, spec: String, every: Duration, stretch: bool) {
    let every = interval_for(&spec, every);
    let mut prober = Prober::new(&spec, ident(idx));
    loop {
        let t0 = Instant::now();
        let rtt = prober.probe().await;
        if let Some(t) = lock(&shared).targets.get_mut(idx) {
            t.push(rtt.as_ref().ok().copied());
            t.last_fail = rtt.err();
            t.via_tcp = prober.via_tcp();
        }
        sleep(pace(every, stretch).saturating_sub(t0.elapsed())).await;
    }
}

/// Not on AC power and not charging (the same test the battery alerts use). Every probe asks, so one
/// reading serves them all for a while.
fn on_battery() -> bool {
    const KEEP: Duration = Duration::from_secs(10);
    static READ: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    match *read {
        Some((at, on)) if at.elapsed() < KEEP => on,
        _ => {
            let on = crate::iokit::battery().is_some_and(|b| !b.on_ac && !b.charging);
            *read = Some((Instant::now(), on));
            on
        }
    }
}

/// How long to wait between two probes right now.
fn pace(every: Duration, stretch: bool) -> Duration {
    probe_every(every, stretch, stretch && on_battery(), stretch && crate::system::thermal().1)
}

/// PingBar's "active" loss mode: every `every` a quick burst of `n` probes.
async fn burst_loop(shared: Arc<Mutex<Shared>>, idx: usize, spec: String, every: Duration, n: u32, stretch: bool) {
    let mut prober = Prober::new(&spec, ident(idx).wrapping_add(100));
    loop {
        sleep(pace(every, stretch)).await;
        for _ in 0..n {
            let ok = prober.probe().await.is_ok();
            if let Some(t) = lock(&shared).targets.get_mut(idx) {
                t.push_burst(ok);
            }
            sleep(Duration::from_millis(150)).await;
        }
    }
}

// ---------------------------------------------------------------- DNS

pub fn dns_query(id: u16, name: &str) -> Vec<u8> {
    let mut q = Vec::with_capacity(32);
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]); // RD, QDCOUNT=1
    for label in name.split('.') {
        q.push(label.len().min(63) as u8);
        q.extend_from_slice(&label.as_bytes()[..label.len().min(63)]);
    }
    q.push(0);
    q.extend_from_slice(&[0, 1, 0, 1]); // A, IN
    q
}

/// A response to our query with RCODE NOERROR or NXDOMAIN: the resolver answered.
pub fn dns_reply_ok(id: u16, buf: &[u8]) -> bool {
    buf.len() >= 12 && buf[..2] == id.to_be_bytes() && buf[2] & 0x80 != 0 && matches!(buf[3] & 0x0f, 0 | 3)
}

/// A resolver address and its IPv6 scope id (0 when it has none).
pub type Resolver = (IpAddr, u32);

/// `fe80::1%en0` keeps its zone as a scope id: a link-local server cannot be reached without it.
fn parse_scoped(token: &str) -> Option<Resolver> {
    let (ip, zone) = match token.split_once('%') {
        Some((ip, zone)) => (ip, Some(zone)),
        None => (token, None),
    };
    Some((ip.parse().ok()?, zone.map_or(0, scope_id)))
}

/// Numeric zones are taken as they are, names go through the system (0 when unknown).
#[cfg(unix)]
fn scope_id(zone: &str) -> u32 {
    zone.parse().unwrap_or_else(|_| std::ffi::CString::new(zone).map_or(0, |name| unsafe { libc::if_nametoindex(name.as_ptr()) }))
}

#[cfg(not(unix))]
fn scope_id(zone: &str) -> u32 {
    zone.parse().unwrap_or(0)
}

pub fn parse_resolv(text: &str) -> Vec<Resolver> {
    let mut out: Vec<Resolver> = vec![];
    for line in text.lines() {
        let mut it = line.split_whitespace();
        if it.next() == Some("nameserver") {
            if let Some(r) = it.next().and_then(parse_scoped) {
                if !out.contains(&r) {
                    out.push(r);
                }
            }
        }
    }
    out
}

/// Nameservers of the first default-scope resolver that names a non-loopback server, from
/// `scutil --dns`. The "for scoped queries" section is skipped: it is per interface.
pub fn parse_scutil_dns(text: &str) -> Vec<Resolver> {
    let mut block: Vec<Resolver> = vec![];
    for line in text.lines().map(str::trim) {
        if line.starts_with("DNS configuration (for scoped") {
            break;
        }
        if line.starts_with("resolver #") {
            if !block.is_empty() {
                return block;
            }
            continue;
        }
        // `nameserver[0] : 192.168.1.1`, possibly with a `%en0` scope on IPv6.
        let Some((_, value)) = line.strip_prefix("nameserver[").and_then(|r| r.split_once("] : ")) else { continue };
        if let Some(r) = parse_scoped(value.trim()) {
            if !r.0.is_loopback() && !block.contains(&r) {
                block.push(r);
            }
        }
    }
    block
}

/// The real upstream resolvers. On macOS `/etc/resolv.conf` only names the local stub
/// (127.0.0.1), so `scutil --dns` is asked first.
pub fn system_resolvers() -> Vec<Resolver> {
    if let Some(text) = crate::tools::run_timeout("/usr/sbin/scutil", &["--dns"], 3) {
        let found = parse_scutil_dns(&text);
        if !found.is_empty() {
            return found;
        }
    }
    std::fs::read_to_string("/etc/resolv.conf").map(|t| parse_resolv(&t)).unwrap_or_default()
}

/// The socket address to query. An IPv6 link-local server needs its scope id to route at all.
pub fn resolver_dest((ip, scope): Resolver) -> SocketAddr {
    match ip {
        IpAddr::V6(v6) => SocketAddrV6::new(v6, 53, 0, scope).into(),
        IpAddr::V4(_) => SocketAddr::new(ip, 53),
    }
}

async fn dns_probe(server: Resolver) -> Option<f32> {
    let bind: SocketAddr = if server.0.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }.parse().ok()?;
    let sock = UdpSocket::bind(bind).await.ok()?;
    sock.connect(resolver_dest(server)).await.ok()?;
    let id = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0)
        ^ std::process::id()) as u16;
    let t0 = Instant::now();
    sock.send(&dns_query(id, "example.com")).await.ok()?;
    let mut buf = [0u8; 512];
    let n = timeout(Duration::from_secs(2), sock.recv(&mut buf)).await.ok()?.ok()?;
    dns_reply_ok(id, &buf[..n]).then(|| t0.elapsed().as_secs_f32() * 1000.0)
}

/// DNS latencies are only ever looked at, so they are measured while somebody looks.
const DNS_WANTED_S: u64 = 30;
static DNS_ASKED: AtomicU64 = AtomicU64::new(0);
static DNS_WAKE: Notify = Notify::const_new();

fn dns_wanted(asked: u64, now: u64) -> bool {
    now.abs_diff(asked) <= DNS_WANTED_S
}

/// The DNS results are on screen (or about to be read). True when they were not measured lately.
pub fn want_dns() -> bool {
    let now = crate::history::unix_now();
    let stale = !dns_wanted(DNS_ASKED.swap(now, Relaxed), now);
    DNS_WAKE.notify_one();
    stale
}

async fn dns_loop(shared: Arc<Mutex<Shared>>) {
    loop {
        // The loopback stub answers in under 1 ms: never show it as a latency to the resolver.
        // On a thread of its own: it waits for a helper program.
        let system = tokio::task::spawn_blocking(system_resolvers).await.unwrap_or_default();
        let system: Vec<Resolver> = system.into_iter().filter(|r| !r.0.is_loopback()).collect();
        let mut servers: Vec<(Resolver, bool)> = system.iter().map(|r| (*r, true)).collect();
        for p in ["1.1.1.1", "8.8.8.8", "9.9.9.9"] {
            let ip: IpAddr = p.parse().expect("static ip");
            if !servers.iter().any(|((s, _), _)| *s == ip) {
                servers.push(((ip, 0), false));
            }
        }
        servers.truncate(6);
        let mut out = vec![];
        for (r, sys) in servers {
            out.push(DnsResult { server: r.0.to_string(), ms: dns_probe(r).await, system: sys });
        }
        lock(&shared).dns = out;
        sleep(Duration::from_secs(20)).await;
        while !dns_wanted(DNS_ASKED.load(Relaxed), crate::history::unix_now()) {
            DNS_WAKE.notified().await;
        }
    }
}

// ---------------------------------------------------------------- HTTP helpers

async fn http_get(host: &str, path: &str) -> Option<String> {
    let mut s = timeout(Duration::from_secs(5), TcpStream::connect((host, 80))).await.ok()?.ok()?;
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: TopFrame\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.ok()?;
    let mut buf = Vec::with_capacity(2048);
    timeout(Duration::from_secs(5), s.take(4096).read_to_end(&mut buf)).await.ok()?.ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Apple's captive-portal probe page, without its headers.
const PROBE_BODY: &str = "<HTML><HEAD><TITLE>Success</TITLE></HEAD><BODY>Success</BODY></HTML>";

/// Apple's captive-portal probe answers `Success`. A redirect or any other page is a portal; a server
/// error on the probe host says nothing about the network, so it is `unknown`.
pub fn classify_captive(resp: Option<&str>) -> Captive {
    let Some(r) = resp.filter(|r| r.starts_with("HTTP/")) else {
        return Captive { state: "offline".into(), url: None };
    };
    let (head, body) = r.split_once("\r\n\r\n").unwrap_or((r, ""));
    let code: u16 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    if code == 200 && body.trim() == PROBE_BODY {
        return Captive { state: "ok".into(), url: None };
    }
    let state = match code {
        // 511 is "network authentication required": the answer made for these networks.
        200 | 300..=399 | 511 => "portal",
        _ => "unknown",
    };
    let url = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("location"))
        .map(|(_, u)| u.trim().to_string())
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
    Captive { state: state.into(), url: url.filter(|_| state == "portal") }
}

async fn captive_loop(shared: Arc<Mutex<Shared>>, net: Arc<Notify>) {
    loop {
        let c = classify_captive(http_get("captive.apple.com", "/hotspot-detect.html").await.as_deref());
        // Offline is usually a Wi-Fi that is still joining (after a wake): look again soon.
        let wait = if c.state == "offline" { 10 } else { 60 };
        lock(&shared).captive = c;
        tokio::select! {
            _ = sleep(Duration::from_secs(wait)) => {}
            _ = net.notified() => {}
        }
    }
}

/// Tracks the address of the default route. `observe` is true once for each move to another one;
/// a failed read says nothing, so it never counts as a change.
#[derive(Default)]
pub struct NetWatch {
    last: Option<IpAddr>,
}

impl NetWatch {
    pub fn observe(&mut self, addr: Option<IpAddr>) -> bool {
        match addr {
            None => false,
            Some(d) if self.last.as_ref() == Some(&d) => false,
            Some(d) => self.last.replace(d).is_some(),
        }
    }
}

/// Polls the default route every five seconds and wakes each network check when it moves.
async fn route_watch(checks: Vec<Arc<Notify>>) {
    let mut watch = NetWatch::default();
    loop {
        if watch.observe(local_addr()) {
            checks.iter().for_each(|c| c.notify_one());
        }
        sleep(Duration::from_secs(5)).await;
    }
}

/// The system's curl, started without a console window on Windows.
fn curl() -> tokio::process::Command {
    let mut c = std::process::Command::new(crate::tools::CURL);
    crate::platform::proc::no_window(&mut c);
    c.into()
}

/// The public address over HTTPS (curl, as the web probes use), so a network on the path cannot fake it.
async fn public_ip() -> Option<String> {
    let out = timeout(
        Duration::from_secs(7),
        curl()
            .args(["-q", "-s", "--proto", "=https", "--max-time", "6", "-A", "TopFrame", "--", "https://api.ipify.org/"])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let body = String::from_utf8_lossy(&out.stdout).trim().to_string();
    body.parse::<IpAddr>().is_ok().then_some(body)
}

/// Keeps the last good public address when a lookup fails (`None`).
fn apply_ip(slot: &mut Option<String>, ip: Option<String>) {
    if ip.is_some() {
        *slot = ip;
    }
}

/// This computer's own address on the default route: it moves with the network, a VPN or a cable.
/// Connecting a UDP socket only asks the system's route table; nothing is sent.
fn local_addr() -> Option<IpAddr> {
    let via = |bind: &str, to: &str| {
        let sock = std::net::UdpSocket::bind(bind).ok()?;
        sock.connect(to).ok()?;
        Some(sock.local_addr().ok()?.ip())
    };
    via("0.0.0.0:0", "1.1.1.1:53").or_else(|| via("[::]:0", "[2606:4700:4700::1111]:53"))
}

/// Looked up every ten minutes. A change of default route clears the address and looks again at once,
/// so a stale address does not stay on screen after switching networks.
async fn ip_loop(shared: Arc<Mutex<Shared>>, wake: Arc<Notify>) {
    let (mut net, mut due) = (None, Instant::now());
    loop {
        let now_net = local_addr();
        if now_net != net {
            net = now_net;
            lock(&shared).public_ip = None;
            due = Instant::now();
        }
        // Without a route there is nobody to ask; one that appears asks at once.
        if net.is_some() && Instant::now() >= due {
            let ip = public_ip().await;
            due = Instant::now() + Duration::from_secs(if ip.is_some() { 600 } else { 30 });
            apply_ip(&mut lock(&shared).public_ip, ip);
        }
        tokio::select! {
            _ = sleep(Duration::from_secs(30)) => {}
            _ = wake.notified() => {}
        }
    }
}

/// Forgets every result, so nothing measured earlier passes for current. The hosts stay, without samples.
pub fn clear(shared: &Mutex<Shared>, cfg: &Settings) {
    let mut g = lock(shared);
    g.loss_active = cfg.loss_mode == "active";
    g.targets = cfg.ping_hosts.iter().map(|h| Target::new(h.clone(), cfg.loss_window as usize)).collect();
    g.dns.clear();
    g.captive = Captive { state: "unknown".into(), url: None };
    g.public_ip = None;
}

/// (Re)starts every task for the given settings. Abort the returned handles to stop them.
pub fn start(shared: &Arc<Mutex<Shared>>, cfg: &Settings) -> Vec<JoinHandle<()>> {
    clear(shared, cfg);
    let every = Duration::from_secs(cfg.ping_interval_s as u64);
    let stretch = cfg.slow_probes_on_battery;
    let mut tasks: Vec<JoinHandle<()>> =
        cfg.ping_hosts.iter().enumerate().map(|(i, h)| spawn(ping_loop(shared.clone(), i, h.clone(), every, stretch))).collect();
    if cfg.loss_mode == "active" {
        let every = Duration::from_secs(cfg.active_interval_s as u64);
        // No bursts at web servers: one HEAD every few seconds is plenty.
        for (i, h) in cfg.ping_hosts.iter().enumerate().filter(|(_, h)| !is_web(h)) {
            tasks.push(spawn(burst_loop(shared.clone(), i, h.clone(), every, cfg.active_burst, stretch)));
        }
    }
    if cfg.dns_probe {
        tasks.push(spawn(dns_loop(shared.clone())));
    }
    // A change of default route wakes the captive and public IP checks at once.
    let mut checks = vec![];
    if cfg.captive_check {
        checks.push(Arc::new(Notify::new()));
        tasks.push(spawn(captive_loop(shared.clone(), checks[checks.len() - 1].clone())));
    }
    if cfg.public_ip {
        checks.push(Arc::new(Notify::new()));
        tasks.push(spawn(ip_loop(shared.clone(), checks[checks.len() - 1].clone())));
    }
    if !checks.is_empty() {
        tasks.push(spawn(route_watch(checks)));
    }
    tasks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(v: &[Option<f32>]) -> VecDeque<Option<f32>> {
        v.iter().copied().collect()
    }

    #[test]
    fn clear_keeps_the_hosts_and_drops_the_samples() {
        let cfg = Settings { ping_hosts: vec!["1.1.1.1".into()], ..Settings::default() };
        let shared = Mutex::new(Shared::default());
        clear(&shared, &cfg);
        lock(&shared).targets[0].push(Some(300.0));
        lock(&shared).public_ip = Some("1.2.3.4".into());
        clear(&shared, &cfg);
        let v = lock(&shared).view();
        assert_eq!((v.targets[0].host.as_str(), v.targets[0].samples, v.targets[0].last, v.public_ip), ("1.1.1.1", 0, None, None));
    }

    #[test]
    fn summary_stats() {
        let s = summarize("h", &win(&[Some(10.0), Some(20.0), None, Some(30.0)]));
        assert_eq!((s.min, s.avg, s.max), (10.0, 20.0, 30.0));
        assert_eq!(s.loss, 25.0);
        assert_eq!(s.jitter, 10.0); // loss breaks adjacency; only 10→20 contributes
        assert_eq!(s.last, Some(30.0));
    }

    #[test]
    fn summary_all_lost_and_empty() {
        assert_eq!(summarize("h", &win(&[None, None])).loss, 100.0);
        assert_eq!(summarize("h", &win(&[])), Summary { host: "h".into(), ..Summary::default() });
    }

    #[test]
    fn burst_window_overrides_loss() {
        let mut t = Target::new("h".into(), 3);
        [Some(1.0), Some(2.0), Some(3.0)].into_iter().for_each(|v| t.push(v));
        assert_eq!(summarize_with("h", &t.window, Some(&t.burst)).loss, 0.0); // no bursts yet: passive
        [true, false, false, true].into_iter().for_each(|ok| t.push_burst(ok));
        assert_eq!(t.burst.len(), 3); // capped
        assert!((summarize_with("h", &t.window, Some(&t.burst)).loss - 66.666_67).abs() < 0.01);
        assert_eq!(summarize_with("h", &t.window, None).loss, 0.0);
    }

    #[tokio::test]
    async fn icmp_target_falls_back_to_tcp_and_says_so() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                drop(s);
            }
        });
        // A target already on the fallback keeps measuring over TCP.
        let mut p = Prober::Icmp {
            host: "127.0.0.1".into(),
            ident: 7,
            pinger: None,
            seq: 0,
            fails: FALLBACK_AFTER,
            tcp: true,
            since: 0,
            port,
            addr: None,
            miss: 0,
            family: None,
        };
        assert!(p.probe().await.is_ok(), "TCP answers while on the fallback");
        assert!(p.via_tcp());
        // Nothing listens: the fallback is kept through a miss or two, then dropped.
        let mut q = Prober::Icmp {
            host: "127.0.0.1".into(),
            ident: 8,
            pinger: None,
            seq: 0,
            fails: 0,
            tcp: true,
            since: 0,
            port: 1,
            addr: None,
            miss: 0,
            family: None,
        };
        assert!(q.probe().await.is_err());
        assert!(q.via_tcp(), "one missed connect is one lost sample");
        for _ in 1..FALLBACK_AFTER {
            let _ = q.probe().await;
        }
        assert!(!q.via_tcp(), "a run of misses drops the fallback");
    }

    #[tokio::test]
    async fn one_missed_connect_keeps_the_fallback() {
        // Bind, then drop the listener: the port refuses connections.
        let port = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
        let mut p = Prober::Icmp {
            host: "127.0.0.1".into(),
            ident: 9,
            pinger: None,
            seq: 0,
            fails: FALLBACK_AFTER,
            tcp: true,
            since: 0,
            port,
            addr: None,
            miss: 0,
            family: None,
        };
        assert!(p.probe().await.is_err(), "the missed probe is lost");
        assert!(p.via_tcp(), "the flag survives a single miss");
    }

    #[tokio::test]
    async fn tcp_target_resolves_once_and_reads_the_handshake() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                drop(s);
            }
        });
        let mut addr = None;
        let first = tcp_target("127.0.0.1", port, &mut addr, None).await.expect("the listener answers");
        assert_eq!(addr, Some(SocketAddr::from(([127, 0, 0, 1], port))), "the address is kept for the next probe");
        assert!(first < 1000.0, "a local handshake takes milliseconds");
        assert!(tcp_target("127.0.0.1", port, &mut addr, None).await.is_ok());
    }

    #[test]
    fn a_failed_lookup_keeps_the_public_address() {
        let mut slot = Some("203.0.113.7".to_string());
        apply_ip(&mut slot, None);
        assert_eq!(slot.as_deref(), Some("203.0.113.7"));
        apply_ip(&mut slot, Some("198.51.100.2".into()));
        assert_eq!(slot.as_deref(), Some("198.51.100.2"));
    }

    #[test]
    fn prober_specs() {
        assert!(matches!(Prober::new("tcp:example.com:443", 1), Prober::Tcp { port: 443, .. }));
        assert!(
            matches!(Prober::new("tcp:[2606:4700::1111]:443", 1), Prober::Tcp { ref host, port: 443, .. } if host == "2606:4700::1111")
        );
        assert!(matches!(Prober::new("1.1.1.1", 1), Prober::Icmp { .. }));
        assert!(matches!(Prober::new("https://example.com/", 1), Prober::Http { .. }));
        assert_eq!(parse_http("200 0.042"), Some(42.0));
        assert_eq!(parse_http("405 0.1"), Some(100.0), "a server that refuses HEAD still answered");
        assert_eq!(parse_http("503 0.1"), None);
        assert_eq!(parse_http("000 0.000"), None);
        assert_eq!(parse_http(""), None);
        assert_eq!(interval_for("https://x/", Duration::from_secs(2)), Duration::from_secs(5));
        assert_eq!(interval_for("1.1.1.1", Duration::from_secs(2)), Duration::from_secs(2));
    }

    #[test]
    fn icmp_suffix_picks_family_or_port() {
        assert_eq!(split_icmp("1.1.1.1@v4"), ("1.1.1.1".into(), Some(4), 443));
        assert_eq!(split_icmp("example.com@v6"), ("example.com".into(), Some(6), 443));
        assert_eq!(split_icmp("mail.example.com@587"), ("mail.example.com".into(), None, 587));
        assert_eq!(split_icmp("1.1.1.1"), ("1.1.1.1".into(), None, 443));
        assert!(matches!(Prober::new("mail.example.com@587", 1), Prober::Icmp { port: 587, family: None, .. }));
        assert!(matches!(Prober::new("example.com@v6", 1), Prober::Icmp { port: 443, family: Some(6), .. }));
    }

    #[test]
    fn family_filter_takes_the_first_address_of_that_family() {
        let v4: SocketAddr = "192.0.2.1:0".parse().unwrap();
        let v6: SocketAddr = "[2001:db8::1]:0".parse().unwrap();
        let both = [v6, v4];
        assert_eq!(pick_addr(&both, None), Some(v6), "no suffix keeps the resolver order");
        assert_eq!(pick_addr(&both, Some(4)), Some(v4));
        assert_eq!(pick_addr(&both, Some(6)), Some(v6));
        assert_eq!(pick_addr(&[v6], Some(4)), None, "no IPv4 address");
        assert_eq!(no_address(&[v6]), Fail::Family);
        assert_eq!(no_address(&[]), Fail::Dns);
    }

    #[test]
    fn power_stretches_the_probe_interval() {
        let base = Duration::from_secs(2);
        assert_eq!(probe_every(base, true, false, false), base, "on the adapter");
        assert_eq!(probe_every(base, true, true, false), base * 2, "on battery");
        assert_eq!(probe_every(base, true, false, true), base * 2, "Low Power Mode");
        assert_eq!(probe_every(base, false, true, true), base, "setting switched off");
    }

    #[test]
    fn route_change_triggers_once_and_a_failed_read_is_not_a_change() {
        let mut w = NetWatch::default();
        let (wifi, vpn) = (Some(IpAddr::from([192, 168, 1, 20])), Some(IpAddr::from([10, 8, 0, 2])));
        let triggers = [wifi, wifi, None, wifi, vpn, vpn, None, vpn, wifi].into_iter().filter(|a| w.observe(*a)).count();
        assert_eq!(triggers, 2, "Wi-Fi to VPN and back, and nothing else");
    }

    #[test]
    fn dns_is_measured_only_while_somebody_looks() {
        assert!(dns_wanted(1000, 1000) && dns_wanted(1000, 1000 + DNS_WANTED_S));
        assert!(!dns_wanted(1000, 1001 + DNS_WANTED_S), "the window closed a while ago");
        assert!(!dns_wanted(0, 1_800_000_000), "nobody has looked yet");
    }

    #[cfg(unix)] // Windows retries a refused local connect until the timeout
    #[tokio::test]
    async fn refused_and_unresolvable_targets_say_why() {
        let port = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
        assert_eq!(tcp_target("127.0.0.1", port, &mut None, None).await, Err(Fail::Refused));
        assert_eq!(tcp_target("no-such-host.invalid", 443, &mut None, None).await, Err(Fail::Dns));
        assert_eq!(Fail::Refused.label(), "connection refused");
    }

    #[test]
    fn target_window_is_capped() {
        let mut t = Target::new("h".into(), 3);
        (0..5).for_each(|i| t.push(Some(i as f32)));
        assert_eq!(t.window.iter().flatten().copied().collect::<Vec<_>>(), vec![2.0, 3.0, 4.0]);
    }

    #[test]
    fn dns_packet_roundtrip() {
        let q = dns_query(0xBEEF, "example.com");
        assert_eq!(q.len(), 12 + 13 + 4);
        assert_eq!(&q[..2], &[0xBE, 0xEF]);
        let mut reply = q.clone();
        reply[2] |= 0x80; // QR
        assert!(dns_reply_ok(0xBEEF, &reply));
        assert!(!dns_reply_ok(0x1234, &reply));
        reply[3] = 0x02; // SERVFAIL
        assert!(!dns_reply_ok(0xBEEF, &reply));
        reply[3] = 0x03; // NXDOMAIN still proves the resolver answered
        assert!(dns_reply_ok(0xBEEF, &reply));
    }

    #[test]
    fn scutil_dns_picks_the_default_resolvers_upstream() {
        // Resolver #1 is the local stub only, #2 is mDNS (no servers), #3 is the router.
        let t = "DNS configuration\n\nresolver #1\n  search domain[0] : lan\n  nameserver[0] : 127.0.0.1\n  flags    : Request A records\n\n\
resolver #2\n  domain   : local\n  options  : mdns\n  timeout  : 5\n\n\
resolver #3\n  nameserver[0] : 192.168.1.1\n  nameserver[1] : fe80::1%en0\n  nameserver[2] : 192.168.1.1\n  if_index : 15 (en0)\n  reach    : 0x00020002 (Reachable)\n\n\
DNS configuration (for scoped queries)\n\nresolver #1\n  nameserver[0] : 10.8.0.1\n  if_index : 20 (utun3)\n";
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let found = parse_scutil_dns(t);
        assert_eq!(found.iter().map(|r| r.0).collect::<Vec<_>>(), vec![ip("192.168.1.1"), ip("fe80::1")]);
        assert!(parse_scutil_dns("resolver #1\n  nameserver[0] : ::1\n").is_empty());
    }

    #[test]
    fn resolv_conf_parsing() {
        let t = "# c\nnameserver 192.168.1.1\nnameserver fe80::1%7\nnameserver 192.168.1.1\nsearch lan\n";
        let found = parse_resolv(t);
        assert_eq!(found, vec![(IpAddr::from([192, 168, 1, 1]), 0), ("fe80::1".parse().unwrap(), 7)]);
    }

    #[test]
    fn link_local_resolver_keeps_its_zone_for_the_probe() {
        // The zone survives parsing and reaches the socket address, so the probe can connect.
        let (ip, scope) = parse_scoped("fe80::1%7").unwrap();
        assert_eq!((ip.to_string().as_str(), scope), ("fe80::1", 7));
        let dest = resolver_dest((ip, scope));
        assert_eq!(dest, SocketAddr::V6(SocketAddrV6::new("fe80::1".parse().unwrap(), 53, 0, 7)));
        assert!(matches!(resolver_dest((IpAddr::from([8, 8, 8, 8]), 0)), SocketAddr::V4(a) if a.port() == 53));
        #[cfg(unix)]
        {
            // A named zone resolves to the interface index: the loopback interface always exists.
            let lo = if cfg!(target_os = "macos") { "lo0" } else { "lo" };
            assert!(parse_scoped(&format!("fe80::1%{lo}")).is_some_and(|r| r.1 > 0));
        }
    }

    #[test]
    fn captive_classification() {
        let ok = format!("HTTP/1.0 200 OK\r\n\r\n{PROBE_BODY}");
        assert_eq!(classify_captive(Some(ok.as_str())).state, "ok");
        let portal = "HTTP/1.1 302 Found\r\nLocation: http://login.example/x\r\n\r\n";
        let c = classify_captive(Some(portal));
        assert_eq!((c.state.as_str(), c.url.as_deref()), ("portal", Some("http://login.example/x")));
        let shouting = "HTTP/1.1 302 Found\r\nLOCATION:  https://login.example/\r\n\r\n";
        assert_eq!(classify_captive(Some(shouting)).url.as_deref(), Some("https://login.example/"), "header names have no case");
        assert_eq!(classify_captive(None).state, "offline");
        assert_eq!(classify_captive(Some("garbage")).state, "offline");
    }

    #[test]
    fn captive_needs_the_exact_probe_body_and_ignores_server_errors() {
        let banner = "HTTP/1.0 200 OK\r\n\r\n<html><body><div>Success! Sign in to use this network.</div></body></html>";
        assert_eq!(classify_captive(Some(banner)).state, "portal", "the word alone is not the probe page");
        let down = "HTTP/1.1 503 Service Unavailable\r\n\r\n";
        assert_eq!(classify_captive(Some(down)).state, "unknown", "a failure on the probe host is not a portal");
        let sign_in = "HTTP/1.1 511 Network Authentication Required\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(classify_captive(Some(sign_in)).state, "portal", "the status made for sign-in networks");
        assert_eq!(classify_captive(Some("HTTP/1.1 404 Not Found\r\n\r\n")).state, "unknown");
    }
}
