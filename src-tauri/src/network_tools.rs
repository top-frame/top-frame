//! On-demand, read-only network diagnostics and guarded process controls.
//! Calls target one host selected by the caller; no port or host scanning.

use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Connection {
    pub pid: u32,
    pub process: String,
    pub protocol: String,
    pub local: String,
    pub remote: String,
    pub state: Option<String>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct DnsLatency {
    pub key: String,
    pub resolver: String,
    pub server: String,
    pub median_ms: Option<f64>,
    /// Fastest and slowest answered query; `None` when no query was answered.
    pub min_ms: Option<f64>,
    pub max_ms: Option<f64>,
    /// Queries answered, out of `asked`.
    pub samples: u8,
    pub asked: u8,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct TlsExpiry {
    pub host: String,
    pub port: u16,
    pub expires_unix: i64,
    pub days_remaining: i64,
    /// Common name of the issuer, when the certificate names one.
    pub issuer: Option<String>,
    /// Whether the host is one of the certificate's subject alternative names.
    pub name_match: bool,
}

/// macOS has these at fixed places; elsewhere they are looked for on the PATH.
const LSOF: &str = if cfg!(target_os = "macos") { "/usr/sbin/lsof" } else { "lsof" };
const OPENSSL: &str = if cfg!(target_os = "macos") { "/usr/bin/openssl" } else { "openssl" };

/// Undoes how `lsof` writes a name: a space or any byte that is not plain ASCII is `\xNN`.
pub fn unescape_lsof(name: &str) -> String {
    let mut out = Vec::with_capacity(name.len());
    let mut rest = name;
    while let Some(at) = rest.find("\\x") {
        out.extend_from_slice(&rest.as_bytes()[..at]);
        let hex = rest.get(at + 2..at + 4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => out.push(byte),
            None => {
                out.extend_from_slice(b"\\x");
                rest = &rest[at + 2..];
                continue;
            }
        }
        rest = &rest[at + 4..];
    }
    out.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&out).into_owned()
}

/// Read current TCP/UDP sockets with `lsof`; deliberately invoked only on demand.
pub fn connections(pid: Option<u32>) -> Result<Vec<Connection>, String> {
    let text = crate::tools::run_timeout(LSOF, &["-nP", "-i", "-FpcPnT"], 5).ok_or("lsof timed out or is unavailable")?;
    Ok(parse_connections(&text, pid))
}

pub fn parse_connections(text: &str, pid_filter: Option<u32>) -> Vec<Connection> {
    if text.lines().next().is_some_and(|l| l.starts_with('p')) {
        return parse_field_connections(text, pid_filter);
    }
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 10 {
                return None;
            }
            if !matches!(f[4], "IPv4" | "IPv6") {
                return None;
            }
            let (pid, proto, name) = (f[1].parse::<u32>().ok()?, f[7], f[8..].join(" "));
            if pid_filter.is_some_and(|p| p != pid) {
                return None;
            }
            let protocol = match proto {
                "TCP" | "UDP" => proto.to_string(),
                _ => return None,
            };
            let (ends, state) =
                name.split_once(" (").map_or((name.as_str(), None), |(e, s)| (e, Some(s.trim_end_matches(')').to_string())));
            let (local, remote) = ends.split_once("->").map_or((ends, ""), |(l, r)| (l, r));
            Some(Connection { pid, process: unescape_lsof(f[0]), protocol, local: local.to_string(), remote: remote.to_string(), state })
        })
        .collect()
}

fn parse_field_connections(text: &str, pid_filter: Option<u32>) -> Vec<Connection> {
    let (mut pid, mut process, mut protocol) = (None, String::new(), None::<String>);
    let mut out: Vec<Connection> = Vec::new();
    // The `T` rows of a socket follow its `n`; they count only when that `n` was kept.
    let mut kept = false;
    for row in text.lines() {
        let Some((field, value)) = row.split_at_checked(1) else { continue };
        match field {
            "p" => {
                pid = value.parse::<u32>().ok();
                process.clear();
                protocol = None;
            }
            "c" => process = unescape_lsof(value),
            "T" if kept => {
                if let (Some(state), Some(last)) = (value.strip_prefix("ST="), out.last_mut()) {
                    last.state = Some(state.to_string());
                }
            }
            "P" => protocol = matches!(value, "TCP" | "UDP").then(|| value.to_string()),
            "n" => {
                kept = false;
                let (Some(pid), Some(protocol)) = (pid, protocol.clone()) else { continue };
                if pid_filter.is_some_and(|wanted| wanted != pid) {
                    continue;
                }
                let (local, remote) = value.split_once("->").unwrap_or((value, ""));
                out.push(Connection { pid, process: process.clone(), protocol, local: local.into(), remote: remote.into(), state: None });
                kept = true;
            }
            _ => {}
        }
    }
    out
}

fn valid_dns_name(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

/// `example.com.` names the same host as `example.com`: one trailing dot is dropped before checking.
fn absolute_host(host: &str) -> &str {
    host.strip_suffix('.').unwrap_or(host)
}

/// One A query to `addr`; its latency when answered.
fn dns_query_at(host: &str, addr: SocketAddr) -> Option<f64> {
    dns_exchange(host, addr, 1).map(|(ms, _)| ms)
}

/// One query of `qtype` to `addr`, answered by a reply from that address with a matching ID. Other
/// datagrams are skipped until the reply comes or the 1.2 s budget ends. NXDOMAIN is an answer too.
/// Returns the latency and the reply.
fn dns_exchange(host: &str, addr: SocketAddr, qtype: u16) -> Option<(f64, Vec<u8>)> {
    static NEXT_ID: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(1);
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut q = vec![id.to_be_bytes()[0], id.to_be_bytes()[1], 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.split('.') {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    // The empty root label ends the name; without it no server understands the question.
    q.push(0);
    q.extend_from_slice(&qtype.to_be_bytes());
    q.extend_from_slice(&[0, 1]);
    let bind: SocketAddr = if addr.is_ipv4() { "0.0.0.0:0".parse().ok()? } else { "[::]:0".parse().ok()? };
    let socket = UdpSocket::bind(bind).ok()?;
    let budget = Duration::from_millis(1200);
    let start = Instant::now();
    socket.send_to(&q, addr).ok()?;
    let mut response = [0u8; 2048];
    loop {
        socket.set_read_timeout(Some(budget.checked_sub(start.elapsed())?)).ok()?;
        let (n, from) = socket.recv_from(&mut response).ok()?;
        if from.ip() != addr.ip() || n < 12 || response[..2] != q[..2] {
            continue;
        }
        let answered = response[2] & 0x80 != 0 && matches!(response[3] & 0x0f, 0 | 3);
        return answered.then(|| (start.elapsed().as_secs_f64() * 1000.0, response[..n].to_vec()));
    }
}

/// The name a reverse (PTR) lookup of `ip` asks for: `4.3.2.1.in-addr.arpa`, or reversed nibbles
/// under `ip6.arpa`.
pub fn reverse_name(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            format!("{}.{}.{}.{}.in-addr.arpa", o[3], o[2], o[1], o[0])
        }
        IpAddr::V6(v6) => {
            let nibbles: Vec<String> = v6.octets().iter().flat_map(|b| [b >> 4, b & 0x0f]).rev().map(|n| format!("{n:x}")).collect();
            format!("{}.ip6.arpa", nibbles.join("."))
        }
    }
}

/// A domain name at `pos` in a DNS message, following compression pointers; returns it and the
/// position just after its bytes at `pos`.
fn read_name(msg: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let (mut labels, mut end, mut jumps) = (Vec::new(), None, 0);
    loop {
        let len = *msg.get(pos)? as usize;
        if len & 0xc0 == 0xc0 {
            end.get_or_insert(pos + 2);
            pos = (len & 0x3f) << 8 | *msg.get(pos + 1)? as usize;
            jumps += 1;
            if jumps > 32 {
                return None;
            }
        } else if len & 0xc0 != 0 {
            return None;
        } else if len == 0 {
            return Some((labels.join("."), end.unwrap_or(pos + 1)));
        } else {
            labels.push(String::from_utf8_lossy(msg.get(pos + 1..pos + 1 + len)?).into_owned());
            pos += 1 + len;
        }
    }
}

/// The first PTR record's name in a DNS reply.
pub fn ptr_answer(msg: &[u8]) -> Option<String> {
    let u16_at = |i: usize| Some(u16::from_be_bytes([*msg.get(i)?, *msg.get(i + 1)?]));
    let (qdcount, ancount) = (u16_at(4)?, u16_at(6)?);
    let mut pos = 12;
    for _ in 0..qdcount {
        pos = read_name(msg, pos)?.1 + 4;
    }
    for _ in 0..ancount {
        let next = read_name(msg, pos)?.1;
        let (rtype, rdlen) = (u16_at(next)?, u16_at(next + 8)? as usize);
        if rtype == 12 {
            return read_name(msg, next + 10).map(|(name, _)| name).filter(|n| !n.is_empty());
        }
        pos = next + 10 + rdlen;
    }
    None
}

/// Reverse-lookup results for the session; `None` is an address without a name.
static PTR_CACHE: Mutex<BTreeMap<IpAddr, Option<String>>> = Mutex::new(BTreeMap::new());

fn ptr_cache() -> MutexGuard<'static, BTreeMap<IpAddr, Option<String>>> {
    PTR_CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Names for up to 16 remote addresses, looked up in parallel through the first system resolver
/// (each with the 1.2 s query budget) and cached for the session. Addresses without a name are left out;
/// one whose lookup got no answer is asked again next time.
pub fn reverse_names(addrs: &[IpAddr]) -> Vec<(String, String)> {
    let addrs = &addrs[..addrs.len().min(16)];
    let todo: Vec<IpAddr> = {
        let cache = ptr_cache();
        addrs.iter().copied().filter(|ip| !cache.contains_key(ip)).collect()
    };
    let resolver = if todo.is_empty() { None } else { crate::ping::system_resolvers().into_iter().next() };
    if let Some(resolver) = resolver.map(crate::ping::resolver_dest) {
        let found: Vec<(IpAddr, Option<String>)> = std::thread::scope(|s| {
            let ask = |ip| s.spawn(move || dns_exchange(&reverse_name(ip), resolver, 12).map(|(_, r)| (ip, ptr_answer(&r))));
            let handles: Vec<_> = todo.iter().copied().map(ask).collect();
            handles.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
        });
        ptr_cache().extend(found);
    }
    let cache = ptr_cache();
    addrs.iter().filter_map(|ip| cache.get(ip)?.clone().map(|name| (ip.to_string(), name))).collect()
}

/// Fixed public resolvers in the ranking. Keys are `dns::PRESETS` names, so "Use fastest" can
/// apply the row as-is (a test checks this).
const PUBLIC: &[(&str, &str, &str)] = &[
    ("cloudflare", "Cloudflare", "1.1.1.1"),
    ("google", "Google", "8.8.8.8"),
    ("quad9", "Quad9", "9.9.9.9"),
    ("adguard", "AdGuard", "94.140.14.14"),
    // Only answers for a NextDNS profile that lists this address.
    ("nextdns", "NextDNS (needs your profile)", "45.90.28.0"),
];

/// Resolvers to rank: the public list, then the user's custom one (if any), then up to three real
/// system resolvers. A system address already listed keeps its preset key; the loopback stub is never ranked.
/// The custom row has no preset key, so "Use fastest" never applies it.
fn resolver_targets(system: &[IpAddr], custom: Option<IpAddr>) -> Vec<(String, String, IpAddr)> {
    let mut out: Vec<(String, String, IpAddr)> =
        PUBLIC.iter().filter_map(|(key, label, ip)| Some((key.to_string(), label.to_string(), ip.parse().ok()?))).collect();
    let mut listed: Vec<IpAddr> = out.iter().map(|(_, _, ip)| *ip).collect();
    if let Some(ip) = custom.filter(|ip| !listed.contains(ip)) {
        out.push(("custom".into(), "Custom".into(), ip));
        listed.push(ip);
    }
    for ip in system.iter().filter(|ip| !ip.is_loopback() && !listed.contains(ip)).take(3) {
        out.push(("default".into(), "System".into(), *ip));
    }
    out
}

/// Median of the successful samples: the middle one, or the mean of the middle two.
pub fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

/// Fastest and slowest of the successful samples.
fn spread(ms: &[f64]) -> (Option<f64>, Option<f64>) {
    (ms.iter().copied().reduce(f64::min), ms.iter().copied().reduce(f64::max))
}

/// Median DNS response times for the system resolvers, the custom one and fixed public options.
/// Each resolver gets its own thread and three queries; a query has a 1.2 s timeout, so the whole run
/// takes about 3.6 s at most. `custom` is the settings value ("" for none).
pub fn benchmark_dns(host: &str, custom: &str) -> Result<Vec<DnsLatency>, String> {
    let host = absolute_host(host);
    if !valid_dns_name(host) {
        return Err("enter one valid DNS hostname".into());
    }
    let known = crate::ping::system_resolvers();
    let system: Vec<IpAddr> = known.iter().map(|(ip, _)| *ip).collect();
    let custom = custom.trim().parse::<IpAddr>().ok().filter(|ip| !ip.is_loopback() && !ip.is_unspecified());
    let targets = resolver_targets(&system, custom);
    if targets.is_empty() {
        return Err("no DNS resolvers are configured".into());
    }
    let mut results: Vec<DnsLatency> = std::thread::scope(|s| {
        let handles: Vec<_> = targets
            .into_iter()
            .map(|(key, label, ip)| {
                // A link-local resolver is reached only through its own interface.
                let addr = crate::ping::resolver_dest(*known.iter().find(|(known, _)| *known == ip).unwrap_or(&(ip, 0)));
                s.spawn(move || {
                    let ms: Vec<f64> = (0..3).filter_map(|_| dns_query_at(host, addr)).collect();
                    let (min_ms, max_ms) = spread(&ms);
                    DnsLatency {
                        key,
                        resolver: label,
                        server: ip.to_string(),
                        samples: ms.len() as u8,
                        asked: 3,
                        min_ms,
                        max_ms,
                        median_ms: median(ms),
                    }
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    sort_dns_results(&mut results);
    Ok(results)
}

/// More answers first (a resolver that answered all its queries beats a faster one that answered one),
/// then lower median; failed rows have no answers and so sort last.
fn sort_dns_results(results: &mut [DnsLatency]) {
    results.sort_by(|a, b| {
        b.samples.cmp(&a.samples).then_with(|| match (a.median_ms, b.median_ms) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.resolver.cmp(&b.resolver).then_with(|| a.server.cmp(&b.server)),
        })
    });
}

/// Why a TLS probe printed no certificate: the connection never completed, or it did and the
/// server sent none.
fn no_certificate(probe: &crate::tools::Ran) -> String {
    if probe.timed_out {
        return "could not connect to the TLS server: the probe timed out".into();
    }
    if probe.code == Some(0) {
        return "server did not provide a certificate".into();
    }
    let said = crate::tools::last_line(&probe.stderr).map(|l| format!(": {l}")).unwrap_or_default();
    format!("could not connect to the TLS server{said}")
}

/// A TLS target as typed: a DNS name (one trailing dot dropped), an IPv4 address, or a bracketed IPv6
/// address. Returns the host to show and whether it is an address (no SNI for those).
fn tls_host(raw: &str) -> Option<(&str, bool)> {
    if let Some(inner) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        return inner.parse::<Ipv6Addr>().ok().map(|_| (raw, true));
    }
    if raw.parse::<Ipv4Addr>().is_ok() {
        return Some((raw, true));
    }
    let name = absolute_host(raw);
    valid_dns_name(name).then_some((name, false))
}

/// The issuer's common name and the subject alternative names, from `openssl x509 -text`.
pub fn cert_names(text: &str) -> (Option<String>, Vec<String>) {
    fn common_name(line: &str) -> Option<String> {
        let rest = line.split_once("CN")?.1.trim_start().strip_prefix('=')?.trim_start();
        let cn = rest[..rest.find([',', '/']).unwrap_or(rest.len())].trim();
        (!cn.is_empty()).then(|| cn.to_string())
    }
    let issuer = text.lines().find(|l| l.trim_start().starts_with("Issuer:")).and_then(common_name);
    let mut lines = text.lines();
    let sans = lines
        .by_ref()
        .find(|l| l.contains("Subject Alternative Name"))
        .and_then(|_| lines.next())
        .map(|names| {
            names
                .split(',')
                .filter_map(|e| {
                    let e = e.trim();
                    e.strip_prefix("DNS:").or_else(|| e.strip_prefix("IP Address:")).map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    (issuer, sans)
}

/// Whether `host` (a name or an address) matches one of the names. A `*.` wildcard covers exactly one label.
pub fn name_matches(host: &str, sans: &[String]) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if let Ok(ip) = host.parse::<IpAddr>() {
        return sans.iter().any(|s| s.parse::<IpAddr>().is_ok_and(|x| x == ip));
    }
    sans.iter().any(|s| {
        let s = s.to_ascii_lowercase();
        match s.strip_prefix("*.") {
            Some(base) => host.split_once('.').is_some_and(|(label, rest)| !label.is_empty() && rest == base),
            None => s == host,
        }
    })
}

/// Check expiry for exactly one host:port using the system OpenSSL client, bounded to 8 seconds.
/// Also reads the issuer and the names the certificate covers, to say whether the host matches.
pub fn tls_expiry(host: &str, port: u16) -> Result<TlsExpiry, String> {
    let (host, is_ip) = tls_host(host).filter(|_| port != 0).ok_or("invalid TLS target")?;
    let connect = format!("{host}:{port}");
    // Not `-quiet`: that leaves out the certificates and waits for the server to hang up.
    let mut args = vec!["s_client", "-connect", connect.as_str(), "-showcerts"];
    if !is_ip {
        args.extend(["-servername", host]);
    }
    let probe = crate::tools::run_ran(OPENSSL, &args, 8).ok_or("TLS probe timed out or OpenSSL is unavailable")?;
    let out = probe.stdout.as_str();
    let cert = out
        .find("-----BEGIN CERTIFICATE-----")
        .and_then(|i| out[i..].find("-----END CERTIFICATE-----").map(|j| &out[i..i + j + 25]))
        .ok_or_else(|| no_certificate(&probe))?;
    let mut command = Command::new(OPENSSL);
    crate::platform::proc::no_window(&mut command);
    let mut child = command
        .args(["x509", "-noout", "-enddate", "-text"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    use std::io::Write;
    child.stdin.take().ok_or("could not read certificate")?.write_all(cert.as_bytes()).map_err(|e| e.to_string())?;
    let parsed = child.wait_with_output().map_err(|e| e.to_string())?;
    if !parsed.status.success() {
        return Err("could not parse server certificate expiry".into());
    }
    let text = String::from_utf8_lossy(&parsed.stdout);
    let raw = text.lines().find_map(|l| l.trim().strip_prefix("notAfter=")).ok_or("certificate expiry missing")?;
    let expires_unix = chrono::NaiveDateTime::parse_from_str(raw, "%b %e %H:%M:%S %Y GMT")
        .map_err(|_| "unrecognized certificate expiry")?
        .and_utc()
        .timestamp();
    let (issuer, sans) = cert_names(&text);
    Ok(TlsExpiry {
        host: host.to_string(),
        port,
        expires_unix,
        days_remaining: (expires_unix - chrono::Utc::now().timestamp()).div_euclid(86_400),
        issuer,
        name_match: name_matches(host, &sans),
    })
}

/// Healthiest responding configured ping target: least loss first (in 5-point steps, so small
/// differences do not decide), then lower average latency.
pub fn best_target(view: &crate::ping::View) -> Option<&crate::ping::Summary> {
    let loss_step = |t: &crate::ping::Summary| (t.loss / 5.0).round();
    view.targets
        .iter()
        .filter(|t| t.last.is_some())
        .min_by(|a, b| loss_step(a).total_cmp(&loss_step(b)).then_with(|| a.avg.total_cmp(&b.avg)))
}

fn safe_control_target(pid: u32) -> Result<(), String> {
    if pid < 500 || pid == std::process::id() {
        return Err("protected process".into());
    }
    let mut sys = sysinfo::System::new().map_err(|e| e.to_string())?;
    let process = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[process]), true, sysinfo::ProcessRefreshKind::nothing());
    let p = sys.process(process).ok_or("process not found")?;
    let uid = crate::platform::proc::current_uid();
    let owner = crate::platform::proc::process_owner(pid).or_else(|| p.user_id().and_then(|o| o.to_string().parse().ok()));
    if owner != Some(uid) {
        return Err("process is not owned by this user".into());
    }
    Ok(())
}

/// Sends only TERM, KILL, STOP or CONT to an existing same-user non-system process.
pub fn signal_process(pid: u32, signal: i32) -> Result<(), String> {
    if ![crate::platform::proc::SIGTERM, crate::platform::proc::SIGKILL, crate::platform::proc::SIGSTOP, crate::platform::proc::SIGCONT]
        .contains(&signal)
    {
        return Err("unsupported process signal".into());
    }
    safe_control_target(pid)?;
    if crate::platform::proc::kill(pid as i32, signal) != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

/// A process paused from the dashboard that Top Frame will continue: an id, the pid, the process start
/// time (checked again before resuming, so a reused pid is left alone) and the instant it is due.
struct PausedProc {
    id: u64,
    pid: u32,
    started: u64,
    due: Instant,
}

static PAUSED: Mutex<Vec<PausedProc>> = Mutex::new(Vec::new());
static NEXT_PAUSE: AtomicU64 = AtomicU64::new(1);

fn paused() -> MutexGuard<'static, Vec<PausedProc>> {
    PAUSED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Start time (seconds since the epoch) of a live process.
fn process_start(pid: u32) -> Option<u64> {
    let mut sys = sysinfo::System::new().ok()?;
    let process = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[process]), true, sysinfo::ProcessRefreshKind::nothing());
    sys.process(process).map(|p| p.start_time())
}

/// Continues `entry` if it is still the process that was paused: same start time, same user.
fn resume_paused(entry: &PausedProc) -> Result<(), String> {
    if process_start(entry.pid) != Some(entry.started) {
        return Err("process changed since it was paused".into());
    }
    signal_process(entry.pid, crate::platform::proc::SIGCONT)
}

fn take_paused(id: u64) -> Option<PausedProc> {
    let mut list = paused();
    let at = list.iter().position(|e| e.id == id)?;
    Some(list.remove(at))
}

/// Pauses `pid` from the dashboard and continues it after `secs` (or sooner, when Top Frame quits
/// or the pause is cancelled). Only the dashboard calls this; a CLI stop is not undone.
pub fn pause_with_resume(pid: u32, secs: u64) -> Result<(), String> {
    // Known before it stops: a process that stops without one would never be continued.
    let started = process_start(pid).ok_or("process not found")?;
    signal_process(pid, crate::platform::proc::SIGSTOP)?;
    schedule_resume(pid, started, Duration::from_secs(secs.clamp(1, 3600)));
    Ok(())
}

fn schedule_resume(pid: u32, started: u64, after: Duration) -> u64 {
    let id = NEXT_PAUSE.fetch_add(1, Relaxed);
    {
        let mut list = paused();
        // Paused again: the new time counts, not the one that is running.
        list.retain(|e| e.pid != pid);
        list.push(PausedProc { id, pid, started, due: Instant::now() + after });
    }
    std::thread::spawn(move || {
        std::thread::sleep(after);
        if let Some(entry) = take_paused(id) {
            if let Err(e) = resume_paused(&entry) {
                eprintln!("topframe: could not resume pid {pid}: {e}");
            }
        }
    });
    id
}

/// Drops the automatic resume for `pid` (the dashboard's Resume button sends SIGCONT itself).
pub fn cancel_pause(pid: u32) {
    paused().retain(|e| e.pid != pid);
}

/// Seconds left before each paused process is continued, for the dashboard countdown.
pub fn pending_resumes() -> Vec<(u32, u64)> {
    let now = Instant::now();
    paused().iter().map(|e| (e.pid, e.due.saturating_duration_since(now).as_secs())).collect()
}

/// Continues every process Top Frame paused and still has pending; called on quit.
pub fn resume_all() {
    let list: Vec<PausedProc> = std::mem::take(&mut *paused());
    for entry in &list {
        if let Err(e) = resume_paused(entry) {
            eprintln!("topframe: could not resume pid {} on quit: {e}", entry.pid);
        }
    }
}

/// Safe priority adjustment: same-user non-system process, nice only moves downward in priority.
pub fn renice(pid: u32, nice: i32) -> Result<(), String> {
    if !(0..=20).contains(&nice) {
        return Err("nice value must be 0 through 20".into());
    }
    safe_control_target(pid)?;
    if crate::platform::proc::set_priority(pid, nice) != 0 {
        // Windows has no setpriority, so its last OS error is stale: say what is missing instead.
        if cfg!(windows) {
            return Err(crate::platform::unsupported("process priority"));
        }
        let err = std::io::Error::last_os_error();
        eprintln!("topframe: renice {pid} to {nice} failed: {err}");
        return Err(priority_error(&err));
    }
    Ok(())
}

/// A plain sentence for a refused priority change (the OS needs an administrator to raise a priority
/// again); other failures keep the OS text.
pub fn priority_error(err: &std::io::Error) -> String {
    if err.kind() == std::io::ErrorKind::PermissionDenied || err.raw_os_error() == Some(1) {
        "Only an administrator can raise this process's priority again".into()
    } else {
        err.to_string()
    }
}

pub fn connections_for_app(pid: u32) -> Result<Vec<Connection>, String> {
    connections(Some(pid))
}

// ------------------------------------------------------------------ the way out, and one-shot checks

/// The interface that leads to the internet: the one whose address a packet there would carry. The system
/// looks that up when a UDP socket is connected, and nothing is sent. 192.0.2.1 is reserved for
/// documentation, so no one has a route for it alone.
pub fn route_iface(ifaces: &[crate::stats::Iface]) -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip().to_string();
    ifaces.iter().find(|i| i.ips.contains(&ip)).map(|i| i.name.clone())
}

/// The VPN tunnel the internet goes through: (interface, IPv4 address).
pub fn vpn(ifaces: &[crate::stats::Iface]) -> Option<(String, String)> {
    vpn_on_route(ifaces, &route_iface(ifaces)?)
}

/// A Windows adapter has to carry one of these in its name to count (a WireGuard tunnel named `wg0` does).
fn vpn_on_route(ifaces: &[crate::stats::Iface], route: &str) -> Option<(String, String)> {
    let i = ifaces.iter().find(|i| i.name == route)?;
    let tunnel = ["utun", "ppp", "ipsec", "tun", "tap", "wg"].iter().any(|p| i.name.starts_with(p));
    let ip = i.ips.iter().find(|ip| ip.parse::<Ipv4Addr>().is_ok())?;
    tunnel.then(|| (i.name.clone(), ip.clone()))
}

#[derive(serde::Serialize)]
pub struct Lookup {
    pub ips: Vec<String>,
    pub ms: f64,
}

/// Resolves `host` with the system resolver (the same path apps use).
pub fn dns_lookup(host: &str) -> Result<Lookup, String> {
    let t = Instant::now();
    let mut ips: Vec<String> = (host, 0).to_socket_addrs().map_err(|e| e.to_string())?.map(|a| a.ip().to_string()).collect();
    ips.dedup();
    Ok(Lookup { ips, ms: t.elapsed().as_secs_f64() * 1000.0 })
}

/// Opens a TCP connection to `host:port`: the time it took, or why it failed.
pub fn port_check(host: &str, port: u16) -> Result<f64, String> {
    connect_any((host, port))
}

/// Tries each address the target resolves to, in order, within one 3 s budget; the first to answer wins.
/// `localhost` is an example: many servers listen on only one of its two addresses.
fn connect_any(target: impl ToSocketAddrs) -> Result<f64, String> {
    const BUDGET: Duration = Duration::from_secs(3);
    let addrs: Vec<_> = target.to_socket_addrs().map_err(|e| e.to_string())?.collect();
    let t = Instant::now();
    let mut last = None;
    for (i, addr) in addrs.iter().enumerate() {
        // An address that never answers leaves time for the ones after it.
        let left = BUDGET.saturating_sub(t.elapsed()) / (addrs.len() - i).min(3) as u32;
        if left.is_zero() {
            break;
        }
        let tried = Instant::now();
        match TcpStream::connect_timeout(addr, left) {
            Ok(_) => return Ok(tried.elapsed().as_secs_f64() * 1000.0),
            Err(e) => last = Some(e),
        }
    }
    let e = last.ok_or("no address for that host")?;
    Err(match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "no answer within 3 s (filtered)".to_string(),
        std::io::ErrorKind::ConnectionRefused => "closed (connection refused)".to_string(),
        _ => e.to_string(),
    })
}

/// `aa:bb:cc:dd:ee:ff` (or with `-`) as six bytes.
fn parse_mac(s: &str) -> Option<[u8; 6]> {
    let parts: Vec<u8> =
        s.trim().split([':', '-']).map(|p| u8::from_str_radix(p, 16).ok().filter(|_| p.len() == 2)).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// Wake-on-LAN: the magic packet (six 0xFF, then the address 16 times) to the local broadcast.
pub fn wake_on_lan(mac: &str) -> Result<(), String> {
    let mac = parse_mac(mac).ok_or("type the address as aa:bb:cc:dd:ee:ff")?;
    let mut pkt = vec![0xFFu8; 6];
    (0..16).for_each(|_| pkt.extend_from_slice(&mac));
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    sock.set_broadcast(true).map_err(|e| e.to_string())?;
    for port in [9, 7] {
        sock.send_to(&pkt, ("255.255.255.255", port)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_vpn_is_the_tunnel_on_the_route() {
        let iface = |name: &str, ips: &[&str]| crate::stats::Iface {
            name: name.into(),
            ips: ips.iter().map(|i| i.to_string()).collect(),
            ..Default::default()
        };
        let ifs = [iface("en0", &["192.168.1.2"]), iface("utun4", &["fd7a::1", "100.101.1.2"]), iface("utun5", &["10.8.0.2"])];
        assert_eq!(super::vpn_on_route(&ifs, "utun4"), Some(("utun4".into(), "100.101.1.2".into())));
        assert_eq!(super::vpn_on_route(&ifs, "utun5"), Some(("utun5".into(), "10.8.0.2".into())), "the tunnel on the route, not the first");
        assert_eq!(super::vpn_on_route(&ifs, "en0"), None);
        assert_eq!(super::vpn_on_route(&ifs, "utun9"), None);
        // Whatever this machine's route is, it is one of its interfaces.
        let all = crate::stats::ifaces();
        assert!(super::route_iface(&all).is_none_or(|r| all.iter().any(|i| i.name == r)));
        assert_eq!(super::route_iface(&[]), None);
    }

    #[test]
    fn a_refused_first_address_does_not_fail_the_check() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        // A port that was just free, so connecting to it is refused.
        let refused = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(super::connect_any(&[refused, open][..]).is_ok());
        assert!(super::connect_any(&[refused][..]).is_err());
        assert_eq!(super::connect_any(&[] as &[SocketAddr]), Err("no address for that host".into()));
    }

    #[test]
    fn mac_addresses_are_six_pairs() {
        assert_eq!(super::parse_mac("AA:bb:0c:dd:ee:ff"), Some([0xaa, 0xbb, 0x0c, 0xdd, 0xee, 0xff]));
        assert_eq!(super::parse_mac("aa-bb-cc-dd-ee-ff").map(|m| m[5]), Some(0xff));
        for bad in ["aa:bb:cc", "aaa:bb:cc:dd:ee:ff", "zz:bb:cc:dd:ee:ff"] {
            assert_eq!(super::parse_mac(bad), None);
        }
    }

    use super::*;
    #[test]
    fn validates_one_host_and_parses_lsof() {
        assert!(valid_dns_name("example.com"));
        assert!(!valid_dns_name("example.com;scan"));
        let sample = "COMMAND PID USER FD TYPE DEVICE SIZE/OFF NODE NAME\nSafari 123 jonas 20u IPv4 0x0 0t0 TCP 10.0.0.2:51000->93.184.216.34:443 (ESTABLISHED)\n";
        let rows = parse_connections(sample, Some(123));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].remote, "93.184.216.34:443");
        assert!(parse_connections(sample, Some(456)).is_empty());
        let fields = "p123\ncGoogle Chrome Helper\nPTCP\nn10.0.0.2:5->93.184.216.34:443\nTST=ESTABLISHED\nTQR=0\nPUDP\nn*:5353\n\
                      p456\ncnode\nPTCP\nn*:8080\nTST=LISTEN\n";
        let row = parse_connections(fields, Some(123));
        assert_eq!(row[0].process, "Google Chrome Helper");
        assert_eq!(row[0].protocol, "TCP");
        let states = |pid| parse_connections(fields, pid).into_iter().map(|c| c.state).collect::<Vec<_>>();
        assert_eq!(states(Some(123)), [Some("ESTABLISHED".to_string()), None]);
        assert_eq!(states(None), [Some("ESTABLISHED".to_string()), None, Some("LISTEN".to_string())]);
    }
    #[test]
    fn best_target_ignores_unreachable_and_uses_loss_tiebreak() {
        let mk = |host: &str, avg, loss, last| crate::ping::Summary { host: host.into(), avg, loss, last, ..Default::default() };
        let view = crate::ping::View {
            targets: vec![mk("down", 1.0, 0.0, None), mk("loss", 5.0, 5.0, Some(5.0)), mk("best", 5.0, 1.0, Some(5.0))],
            ..Default::default()
        };
        assert_eq!(best_target(&view).unwrap().host, "best");
    }
    #[cfg(unix)]
    #[test]
    fn controls_a_throwaway_same_user_child() {
        let mut child = Command::new("/bin/sleep").arg("10").spawn().unwrap();
        let found = (|| {
            signal_process(child.id(), crate::platform::proc::SIGSTOP)?;
            signal_process(child.id(), crate::platform::proc::SIGCONT)?;
            renice(child.id(), 20)?;
            signal_process(child.id(), crate::platform::proc::SIGTERM)
        })();
        if found.is_err() {
            let _ = child.kill();
        }
        let result = child.wait().unwrap();
        found.unwrap();
        assert_eq!(crate::platform::proc::exit_signal(&result), Some(crate::platform::proc::SIGTERM));
    }

    #[test]
    fn signal_and_nice_are_bounded() {
        assert!(signal_process(22, crate::platform::proc::SIGTERM).is_err());
        assert!(signal_process(600, 999).is_err());
        assert!(renice(600, -1).is_err());
    }

    #[test]
    fn median_is_a_real_median_of_the_successful_samples() {
        assert_eq!(median(vec![]), None);
        assert_eq!(median(vec![7.0]), Some(7.0));
        assert_eq!(median(vec![10.0, 2.0]), Some(6.0), "two samples: the mean of the middle two");
        assert_eq!(median(vec![9.0, 1.0, 3.0]), Some(3.0));
    }

    #[test]
    fn benchmark_targets_use_preset_keys_dedupe_and_skip_the_stub() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        // The router hands out Cloudflare and the stub is listed: no duplicate row, no loopback row.
        let system = [ip("127.0.0.1"), ip("1.1.1.1"), ip("192.168.1.1"), ip("10.0.0.1"), ip("10.0.0.2")];
        let targets = resolver_targets(&system, None);
        let keys: Vec<&str> = targets.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(keys, ["cloudflare", "google", "quad9", "adguard", "nextdns", "default", "default", "default"]);
        assert_eq!(targets.iter().filter(|t| t.2 == ip("1.1.1.1")).count(), 1);
        assert!(targets.iter().all(|t| !t.2.is_loopback()));
        // Listed public addresses do not use up the three system slots.
        let listed_first = [ip("1.1.1.1"), ip("8.8.8.8"), ip("10.0.0.1"), ip("10.0.0.2"), ip("10.0.0.3")];
        assert_eq!(resolver_targets(&listed_first, None).iter().filter(|t| t.0 == "default").count(), 3);
        // At most three system resolvers are ranked, however many the VPN pushes.
        let many: Vec<IpAddr> = (1..=6).map(|i| ip(&format!("10.0.0.{i}"))).collect();
        assert_eq!(resolver_targets(&many, None).iter().filter(|t| t.0 == "default").count(), 3);
        // Every public key is a real preset that contains the address we probe.
        for (key, _, addr) in PUBLIC {
            let preset = crate::dns::PRESETS.iter().find(|(n, _)| n == key).expect("preset exists");
            assert!(preset.1.contains(addr), "{key} must set {addr}");
        }
    }

    #[test]
    fn benchmark_targets_do_not_count_public_resolvers_toward_the_system_limit() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let system = [ip("1.1.1.1"), ip("8.8.8.8"), ip("10.0.0.1"), ip("10.0.0.2"), ip("10.0.0.3")];
        let targets = resolver_targets(&system, None);
        let defaults: Vec<IpAddr> = targets.iter().filter(|t| t.0 == "default").map(|t| t.2).collect();
        assert_eq!(defaults, [ip("10.0.0.1"), ip("10.0.0.2"), ip("10.0.0.3")]);
    }

    #[test]
    fn dns_ranking_preserves_keys_and_puts_failed_resolvers_last() {
        let mut rows = vec![
            DnsLatency {
                key: "default".into(),
                resolver: "System".into(),
                server: "1.1.1.1".into(),
                median_ms: None,
                min_ms: None,
                max_ms: None,
                samples: 0,
                asked: 3,
            },
            DnsLatency {
                key: "cloudflare".into(),
                resolver: "Cloudflare".into(),
                server: "1.1.1.1".into(),
                median_ms: Some(5.0),
                min_ms: Some(5.0),
                max_ms: Some(5.0),
                samples: 3,
                asked: 3,
            },
            DnsLatency {
                key: "google".into(),
                resolver: "Google".into(),
                server: "8.8.8.8".into(),
                median_ms: Some(15.0),
                min_ms: Some(15.0),
                max_ms: Some(15.0),
                samples: 3,
                asked: 3,
            },
        ];
        sort_dns_results(&mut rows);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["cloudflare", "google", "default"]);
    }

    #[test]
    fn dns_ranking_counts_answers_before_latency() {
        let row = |key: &str, median_ms: Option<f64>, samples: u8| DnsLatency {
            key: key.into(),
            resolver: key.into(),
            server: "0.0.0.0".into(),
            median_ms,
            min_ms: median_ms,
            max_ms: median_ms,
            samples,
            asked: 3,
        };
        let mut rows = vec![row("failed", None, 0), row("one-of-three", Some(5.0), 1), row("three-of-three", Some(6.0), 3)];
        sort_dns_results(&mut rows);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["three-of-three", "one-of-three", "failed"]);
    }

    #[test]
    fn spread_reports_fastest_and_slowest_answer() {
        assert_eq!(spread(&[]), (None, None));
        assert_eq!(spread(&[4.0, 9.0]), (Some(4.0), Some(9.0)));
        assert_eq!(spread(&[7.0]), (Some(7.0), Some(7.0)));
    }

    #[test]
    fn custom_resolver_gets_one_row_without_a_preset_key() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let targets = resolver_targets(&[ip("10.0.0.1")], Some(ip("10.0.0.9")));
        let custom: Vec<_> = targets.iter().filter(|t| t.0 == "custom").collect();
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].1, "Custom");
        assert!(!crate::dns::PRESETS.iter().any(|(n, _)| *n == "custom"), "Use fastest must not apply it");
        // A custom address that is already a public preset keeps only the preset row.
        let dup = resolver_targets(&[], Some(ip("1.1.1.1")));
        assert_eq!(dup.iter().filter(|t| t.2 == ip("1.1.1.1")).count(), 1);
        assert!(dup.iter().all(|t| t.0 != "custom"));
    }

    #[test]
    fn tls_targets_accept_ips_and_valid_names_only() {
        assert_eq!(tls_host("192.168.1.1"), Some(("192.168.1.1", true)));
        assert_eq!(tls_host("[::1]"), Some(("[::1]", true)));
        assert_eq!(tls_host("example.com."), Some(("example.com", false)));
        assert_eq!(tls_host("exa mple.com"), None);
        assert_eq!(tls_host("::1"), None, "bare IPv6 needs brackets");
        assert_eq!(tls_host("[example.com]"), None);
    }

    #[test]
    fn certificate_names_show_issuer_and_flag_a_mismatch() {
        let text = "Certificate:\n    Issuer: C = US, O = Example Trust, CN = Example Intermediate R1\n        Not After : Jan  1 00:00:00 2030 GMT\n        X509v3 extensions:\n            X509v3 Subject Alternative Name: \n                DNS:www.other.example, DNS:*.cdn.example\n";
        let (issuer, sans) = cert_names(text);
        assert_eq!(issuer.as_deref(), Some("Example Intermediate R1"));
        assert_eq!(sans, ["www.other.example", "*.cdn.example"]);
        assert!(!name_matches("example.com", &sans), "a mismatch is reported");
        assert!(name_matches("WWW.other.example", &sans));
        assert!(name_matches("a.cdn.example", &sans));
        assert!(!name_matches("x.y.cdn.example", &sans), "a wildcard covers one label");
        assert!(name_matches("192.168.1.1", &["IP Address:192.168.1.1".strip_prefix("IP Address:").unwrap().to_string()]));
    }

    #[test]
    fn trailing_dot_is_dropped_before_the_name_is_checked() {
        assert!(!valid_dns_name("example.com."));
        assert_eq!(absolute_host("example.com."), "example.com");
        assert!(valid_dns_name(absolute_host("example.com.")));
        assert!(!valid_dns_name(absolute_host("example.com..")));
    }

    #[test]
    fn dns_reply_skips_stray_datagrams_and_accepts_nxdomain() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let fake = std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            let (n, peer) = server.recv_from(&mut buf).unwrap();
            // The question is what a real server parses: both labels, the empty root, type A, class IN.
            assert_eq!(&buf[12..n], b"\x07example\x03com\0\0\x01\0\x01");
            // A stray datagram with another ID arrives first; the real reply is NXDOMAIN (RCODE 3).
            server.send_to(&[0xde, 0xad, 0x81, 0x80, 0, 0, 0, 0, 0, 0, 0, 0], peer).unwrap();
            let mut reply = buf[..n].to_vec();
            reply[2] = 0x81;
            reply[3] = 0x83;
            server.send_to(&reply, peer).unwrap();
        });
        assert!(dns_query_at("example.com", addr).is_some());
        fake.join().unwrap();
    }

    #[test]
    fn tls_failures_name_the_connection_problem() {
        use crate::tools::Ran;
        let refused = Ran { code: Some(1), stderr: "connect: Connection refused\n".into(), ..Default::default() };
        assert_eq!(no_certificate(&refused), "could not connect to the TLS server: connect: Connection refused");
        let timed = Ran { timed_out: true, ..Default::default() };
        assert!(no_certificate(&timed).starts_with("could not connect"));
        let finished = Ran { code: Some(0), ..Default::default() };
        assert_eq!(no_certificate(&finished), "server did not provide a certificate");
    }

    #[cfg(unix)] // signals and /bin/sleep
    #[test]
    fn scheduled_resume_continues_a_paused_child() {
        let mut child = Command::new("/bin/sleep").arg("10").spawn().unwrap();
        let pid = child.id();
        let started = process_start(pid).unwrap();
        signal_process(pid, crate::platform::proc::SIGSTOP).unwrap();
        schedule_resume(pid, started, Duration::from_millis(100));
        assert!(pending_resumes().iter().any(|(p, _)| *p == pid));
        std::thread::sleep(Duration::from_millis(600));
        assert!(!pending_resumes().iter().any(|(p, _)| *p == pid), "the entry is used once");
        let state = Command::new("/bin/ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap();
        assert!(!String::from_utf8_lossy(&state.stdout).trim_start().starts_with('T'), "the child was continued");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn priority_refusal_reads_as_a_sentence() {
        let refused = priority_error(&std::io::Error::from_raw_os_error(1));
        assert_eq!(refused, "Only an administrator can raise this process's priority again");
        let other = std::io::Error::from_raw_os_error(3);
        assert_eq!(priority_error(&other), other.to_string());
    }

    #[test]
    fn reverse_names_and_ptr_replies() {
        assert_eq!(reverse_name("17.57.144.102".parse().unwrap()), "102.144.57.17.in-addr.arpa");
        let v6 = reverse_name("2001:db8::1".parse().unwrap());
        assert!(v6.starts_with("1.0.0.0.") && v6.ends_with(".8.b.d.0.1.0.0.2.ip6.arpa"));
        assert_eq!(v6.split('.').filter(|l| l.len() == 1).count(), 32, "32 nibbles");
        // Reply: one question (the reversed name), one PTR answer whose name is a pointer to it.
        let mut msg = vec![0, 7, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0];
        for label in ["102", "144", "57", "17", "in-addr", "arpa"] {
            msg.push(label.len() as u8);
            msg.extend_from_slice(label.as_bytes());
        }
        msg.extend_from_slice(&[0, 0, 12, 0, 1]);
        let target = [4, b'h', b'o', b's', b't', 7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3, b'n', b'e', b't', 0];
        msg.extend_from_slice(&[0xc0, 0x0c, 0, 12, 0, 1, 0, 0, 0, 60]);
        msg.extend_from_slice(&(target.len() as u16).to_be_bytes());
        msg.extend_from_slice(&target);
        assert_eq!(ptr_answer(&msg).as_deref(), Some("host.example.net"));
        assert_eq!(ptr_answer(&msg[..msg.len() - 4]), None, "a truncated reply is not read");
    }

    #[test]
    fn best_target_puts_loss_before_latency() {
        let mk = |host: &str, avg, loss, last| crate::ping::Summary { host: host.into(), avg, loss, last, ..Default::default() };
        let view = crate::ping::View {
            targets: vec![mk("lossy", 5.0, 60.0, Some(5.0)), mk("clean", 30.0, 0.0, Some(30.0))],
            ..Default::default()
        };
        assert_eq!(best_target(&view).unwrap().host, "clean");
    }
}
