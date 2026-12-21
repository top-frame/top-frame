//! Outgoing webhooks (F39): POST alerts, rule fires, battery-low and mode changes to URLs the user
//! configured. Off until a URL is added, and nothing is ever sent anywhere else.
//!
//! Delivery runs on one background thread with a bounded queue (a slow or dead endpoint can never
//! grow memory), three attempts with exponential backoff, and a hard curl timeout. The shared
//! secret signs the body with HMAC-SHA256 (implemented here in pure Rust, checked against the RFC
//! 4231 vectors) and is passed to curl on stdin via `-K -`, so it never shows up in `ps`.
//!
//! The decision logic — URL validation, which events a hook wants, the retry schedule, the queue
//! cap, the signature — is all pure and tested without a network.

use crate::history;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Write,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver, SyncSender, TrySendError},
        Mutex, OnceLock,
    },
    thread,
    time::Duration,
};

/// A ceiling on configured hooks: enough for a homelab, not a way to turn Top Frame into a fan-out.
/// One more than Settings offers: the old single alert address joined a list that could be full.
pub const MAX: usize = 9;
/// Queued deliveries; beyond this a new one is dropped (and counted) rather than growing memory.
pub const QUEUE: usize = 64;
/// Total attempts per delivery (the first plus two retries).
pub const ATTEMPTS: usize = 3;
/// The events a hook may subscribe to. An empty `events` list means all of them.
pub const EVENTS: [&str; 4] = ["alert", "rule", "battery_low", "mode"];
/// curl's hard timeout per attempt, in seconds.
const TIMEOUT_S: u64 = 10;

/// One configured endpoint.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Webhook {
    /// `http(s)://…`; anything else is dropped on sanitize.
    pub url: String,
    pub enabled: bool,
    /// Shared secret for `X-TopFrame-Signature`; empty means unsigned.
    pub secret: String,
    /// Events to send; empty means every event in `EVENTS`.
    pub events: Vec<String>,
    /// `json`: `{event, time, data}`. `simple`: `{title, text, time}`, which chat services show as is.
    pub format: String,
}

impl Default for Webhook {
    fn default() -> Self {
        Self { url: String::new(), enabled: true, secret: String::new(), events: Vec::new(), format: "json".into() }
    }
}

impl Webhook {
    pub fn sanitize(&mut self) {
        self.url = self.url.trim().into();
        self.secret = self.secret.trim().chars().take(128).collect();
        self.events.retain(|e| EVENTS.contains(&e.as_str()));
        let mut seen = std::collections::HashSet::new();
        self.events.retain(|e| seen.insert(e.clone()));
        if self.format != "simple" {
            self.format = "json".into();
        }
    }

    /// Whether this hook wants `event`. An empty list means all of them.
    pub fn wants(&self, event: &str) -> bool {
        self.events.is_empty() || self.events.iter().any(|e| e == event)
    }
}

/// An `http(s)://host[:port]/path` with no spaces, quotes or control characters. The address reaches
/// curl inside a quoted config on stdin, never a shell, so what a URL may carry (`&`, `(`, `$`...) is
/// fine: Teams and Power Automate addresses need it. Settings and the RPC share this one rule.
pub fn valid_url(url: &str) -> bool {
    let u = url.trim();
    let lower = u.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) else { return false };
    u.len() <= 2048
        && !rest.is_empty()
        && !rest.starts_with('/')
        && u.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\\' | '<' | '>' | '`'))
}

/// What one delivery attempt (or the final delivery) ended as.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Delivery {
    pub ok: bool,
    /// The HTTP status curl reported, when there was one.
    pub status: Option<u16>,
    /// Why it failed; `None` after a success.
    pub error: Option<String>,
    /// Unix time of the attempt.
    pub at: u64,
    /// How many attempts it took.
    pub attempts: u8,
}

// ------------------------------------------------------------------ HMAC-SHA256 (std only)

const SHA_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
    0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
    0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
    0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
        let (mut e, mut f, mut g, mut hh) = (h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].into_iter().enumerate() {
            h[i] = h[i].wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// HMAC-SHA256, block size 64.
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    let mut outer = Vec::with_capacity(64 + 32);
    for b in block {
        inner.push(b ^ 0x36);
        outer.push(b ^ 0x5c);
    }
    inner.extend_from_slice(msg);
    outer.extend_from_slice(&sha256(&inner));
    sha256(&outer)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The `X-TopFrame-Signature` value: `sha256=<hex>`, over `"<timestamp>.<body>"` (the same scheme
/// as Stripe's, so a receiver can reject a replayed old timestamp instead of trusting it forever).
/// Empty secret means no signature.
pub fn signature(secret: &str, timestamp: u64, body: &str) -> String {
    if secret.is_empty() {
        return String::new();
    }
    format!("sha256={}", hex(&hmac_sha256(secret.as_bytes(), format!("{timestamp}.{body}").as_bytes())))
}

// ------------------------------------------------------------------ queue + delivery

#[derive(Clone)]
struct Job {
    url: String,
    secret: String,
    body: String,
}

static TX: OnceLock<SyncSender<Job>> = OnceLock::new();
/// Deliveries refused because the queue was full.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// The last result per URL, so a list can say how it went.
static LAST: OnceLock<Mutex<HashMap<String, Delivery>>> = OnceLock::new();

/// How long to wait before retry number `attempt` (0-based), or `None` when there is no retry left.
/// 1 s, then 2 s: three attempts in under four seconds.
pub fn retry_delay(attempt: usize) -> Option<u64> {
    match attempt {
        0 => Some(1),
        1 => Some(2),
        _ => None,
    }
}

fn last_map() -> &'static Mutex<HashMap<String, Delivery>> {
    LAST.get_or_init(|| Mutex::new(HashMap::new()))
}

fn sender() -> &'static SyncSender<Job> {
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Job>(QUEUE);
        thread::Builder::new().name("bw-webhook".into()).stack_size(256 << 10).spawn(move || worker(rx)).expect("spawn webhook worker");
        tx
    })
}

fn worker(rx: Receiver<Job>) {
    while let Ok(job) = rx.recv() {
        let result = deliver(&job.url, &job.secret, &job.body);
        last_map().lock().unwrap_or_else(|e| e.into_inner()).insert(job.url.clone(), result);
    }
}

/// The JSON body of one event in the hook's `format`.
pub fn body_json(format: &str, event: &str, time: u64, data: &Value) -> String {
    if format != "simple" {
        return json!({ "event": event, "time": time, "data": data }).to_string();
    }
    let text = |k: &str| data[k].as_str().unwrap_or("");
    let (title, text) = match event {
        "rule" => (format!("Rule: {}", text("name")), text("body").to_string()),
        "mode" => ("Mode changed".into(), data["to"].as_str().unwrap_or("off").to_string()),
        _ => (text("title").to_string(), text("body").to_string()),
    };
    json!({ "title": title, "text": text, "time": time }).to_string()
}

/// Queues one event for every enabled hook that wants it. A no-op — no thread, no channel — when
/// nothing is configured, so an untouched install sends nothing at all.
pub fn emit(hooks: &[Webhook], event: &str, data: Value) {
    let wanted: Vec<&Webhook> = hooks.iter().filter(|h| h.enabled && h.wants(event) && valid_url(&h.url)).collect();
    if wanted.is_empty() {
        return;
    }
    let now = history::unix_now();
    for h in wanted {
        let job = Job { url: h.url.clone(), secret: h.secret.clone(), body: body_json(&h.format, event, now, &data) };
        if let Err(TrySendError::Full(_)) = sender().try_send(job) {
            DROPPED.fetch_add(1, Relaxed);
        }
    }
}

/// The hooks the tray is running with, refreshed by `set_hooks` whenever settings are applied.
/// Event sites (alerts, rules, modes) call `fire` without holding the settings lock.
static HOOKS: Mutex<Vec<Webhook>> = Mutex::new(Vec::new());

/// Replaces the live hook list. Called on start-up and after every settings change.
pub fn set_hooks(hooks: &[Webhook]) {
    *HOOKS.lock().unwrap_or_else(|e| e.into_inner()) = hooks.to_vec();
}

/// Queues `event` for every enabled hook that wants it. A no-op when nothing is configured.
pub fn fire(event: &str, data: Value) {
    let hooks = HOOKS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !hooks.is_empty() {
        emit(&hooks, event, data);
    }
}

/// Deliveries refused because the queue was full since start-up.
#[cfg_attr(not(test), allow(dead_code))]
pub fn dropped() -> u64 {
    DROPPED.load(Relaxed)
}

/// The last delivery result for a URL, if one has been attempted.
pub fn last_for(url: &str) -> Option<Delivery> {
    last_map().lock().unwrap_or_else(|e| e.into_inner()).get(url).cloned()
}

/// Sends one hook synchronously (used by `webhook_test`) with a small test body.
pub fn test(hook: &Webhook) -> Delivery {
    let data = json!({ "title": "Top Frame test", "body": "Your webhook works.", "message": "Top Frame webhook test" });
    let body = body_json(&hook.format, "test", history::unix_now(), &data);
    deliver(&hook.url, &hook.secret, &body)
}

/// One delivery with retries. Runs on the worker thread, so blocking is fine; curl's own
/// `--max-time` bounds each attempt.
fn deliver(url: &str, secret: &str, body: &str) -> Delivery {
    let ts = history::unix_now();
    let mut last = Delivery::default();
    for attempt in 0..ATTEMPTS {
        last = attempt_once(url, secret, body, ts);
        last.attempts = (attempt + 1) as u8;
        if last.ok {
            break;
        }
        match retry_delay(attempt) {
            Some(secs) if attempt + 1 < ATTEMPTS => thread::sleep(Duration::from_secs(secs)),
            _ => break,
        }
    }
    last.at = ts;
    last
}

fn curl_bin() -> &'static str {
    if cfg!(target_os = "macos") {
        "/usr/bin/curl"
    } else {
        "curl"
    }
}

/// The curl config handed to curl on stdin: the secret rides in a header here, never in argv.
fn curl_config(url: &str, secret: &str, body: &str, ts: u64) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut cfg = format!("url = \"{}\"\nheader = \"Content-Type: application/json\"\nheader = \"X-TopFrame-Timestamp: {ts}\"\n", esc(url));
    let sig = signature(secret, ts, body);
    if !sig.is_empty() {
        cfg.push_str(&format!("header = \"X-TopFrame-Signature: {sig}\"\n"));
    }
    cfg.push_str(&format!("data = \"{}\"\n", esc(body)));
    cfg
}

fn attempt_once(url: &str, secret: &str, body: &str, ts: u64) -> Delivery {
    let out = Command::new(curl_bin())
        // `-g`: brackets and braces in the address are the address, not a pattern for several.
        .args([
            "-q",
            "-sS",
            "-g",
            "--proto",
            "=http,https",
            "-m",
            &TIMEOUT_S.to_string(),
            "--connect-timeout",
            "5",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            {
                let mut stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("no stdin"))?;
                stdin.write_all(curl_config(url, secret, body, ts).as_bytes())?;
            } // drop stdin so curl sees EOF and starts
            child.wait_with_output()
        });
    match out {
        Ok(o) if o.status.success() => {
            let status = String::from_utf8_lossy(&o.stdout).trim().parse::<u16>().ok();
            let ok = status.is_some_and(|s| (200..300).contains(&s));
            Delivery {
                ok,
                status,
                error: (!ok).then(|| status.map_or_else(|| "no HTTP status".into(), |s| format!("HTTP {s}"))),
                ..Delivery::default()
            }
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().chars().take(200).collect::<String>();
            Delivery { error: Some(if err.is_empty() { "curl failed".into() } else { err }), ..Delivery::default() }
        }
        Err(e) => Delivery { error: Some(e.to_string().chars().take(200).collect()), ..Delivery::default() },
    }
}

/// The hooks as the UI sees them: secrets are never echoed, only whether one is set.
pub fn list_json(hooks: &[Webhook]) -> Value {
    Value::Array(
        hooks
            .iter()
            .map(|h| {
                json!({
                    "url": h.url,
                    "enabled": h.enabled,
                    "events": h.events,
                    "format": h.format,
                    "has_secret": !h.secret.is_empty(),
                    "last": last_for(&h.url),
                })
            })
            .collect(),
    )
}

/// A hook from RPC/settings arguments. The caller validates the URL.
pub fn from_args(url: &str, secret: &str, events: &Value, enabled: bool, format: &str) -> Webhook {
    let events = events.as_array().map_or_else(Vec::new, |a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect());
    let mut h = Webhook { url: url.to_string(), enabled, secret: secret.to_string(), events, format: format.to_string() };
    h.sanitize();
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bin(bytes: &[u8]) -> String {
        hex(bytes)
    }

    #[test]
    fn sha256_matches_the_known_vectors() {
        assert_eq!(bin(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(bin(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        // Test case 1.
        assert_eq!(bin(&hmac_sha256(&[0x0b; 20], b"Hi There")), "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
        // Test case 2.
        assert_eq!(
            bin(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Test case 3.
        assert_eq!(bin(&hmac_sha256(&[0xaa; 20], &[0xdd; 50])), "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe");
        // Test case 6: a key longer than the block size.
        let long_key = [0xaa; 131];
        assert_eq!(
            bin(&hmac_sha256(&long_key, b"Test Using Larger Than Block-Size Key - Hash Key First")),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn signature_covers_the_timestamp_and_is_empty_without_a_secret() {
        assert_eq!(signature("", 1, "{}"), "");
        // Same body, different timestamp: the signature must differ (no replay).
        assert_ne!(signature("s", 100, "{}"), signature("s", 101, "{}"));
        let want = format!("sha256={}", hex(&hmac_sha256(b"s", b"100.{}")));
        assert_eq!(signature("s", 100, "{}"), want);
    }

    #[test]
    fn urls_are_http_only_and_cannot_leave_the_curl_config() {
        assert!(valid_url("https://example.com/hook"));
        assert!(valid_url("http://10.0.0.5:9000/a?b=1"));
        assert!(!valid_url("ftp://example.com"));
        assert!(!valid_url("https://"));
        assert!(!valid_url("https:///path"));
        assert!(!valid_url("https://example.com/a b"));
        // A Power Automate address, as Teams hands it out.
        assert!(valid_url("https://prod-1.example.com:443/workflows/a/triggers/manual/paths/invoke?api-version=1&sp=%2Frun(x)!*;$&sig=b"));
        assert!(!valid_url("https://example.com/\"\nurl = \"file:///etc/passwd"));
        assert!(!valid_url("https://example.com/a\\"));
        assert!(!valid_url("file:///etc/passwd"));
    }

    #[test]
    fn hooks_only_want_the_events_they_asked_for() {
        let all = Webhook::default();
        assert!(all.wants("alert") && all.wants("mode"), "an empty list means everything");
        let some = Webhook { events: vec!["alert".into()], ..Default::default() };
        assert!(some.wants("alert") && !some.wants("mode"));
        // Unknown event names are dropped on sanitize.
        let mut bad = Webhook { events: vec!["alert".into(), "alert".into(), "rm -rf".into()], ..Default::default() };
        bad.sanitize();
        assert_eq!(bad.events, vec!["alert"]);
    }

    #[test]
    fn retry_schedule_is_three_attempts_with_backoff() {
        assert_eq!(retry_delay(0), Some(1));
        assert_eq!(retry_delay(1), Some(2));
        assert_eq!(retry_delay(2), None, "no fourth attempt");
        assert_eq!(ATTEMPTS, 3);
    }

    #[test]
    fn the_queue_is_bounded_and_refuses_the_overflow() {
        // The real mechanism: a bounded channel that never blocks the caller.
        let (tx, rx) = mpsc::sync_channel::<Job>(QUEUE);
        for i in 0..QUEUE {
            tx.try_send(Job { url: format!("u{i}"), secret: String::new(), body: "{}".into() }).expect("fits");
        }
        let overflow = tx.try_send(Job { url: "extra".into(), secret: String::new(), body: "{}".into() });
        assert!(matches!(overflow, Err(TrySendError::Full(_))), "the {}th delivery is refused, not queued", QUEUE + 1);
        drop(rx);
    }

    #[test]
    fn emit_is_a_no_op_when_nothing_is_configured() {
        // No enabled, valid hook: nothing is queued and no worker thread is started.
        let hooks = vec![Webhook { url: "not a url".into(), ..Default::default() }];
        let before = dropped();
        emit(&hooks, "alert", json!({ "x": 1 }));
        assert_eq!(dropped(), before);
    }

    #[test]
    fn the_body_carries_event_time_and_data() {
        let body = body_json("json", "mode", 42, &json!({ "mode": "work" }));
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["event"], "mode");
        assert_eq!(v["time"], 42);
        assert_eq!(v["data"]["mode"], "work");
    }

    #[test]
    fn the_simple_body_is_a_title_and_a_text_for_every_event() {
        let body = |event, data| serde_json::from_str::<Value>(&body_json("simple", event, 42, &data)).unwrap();
        let v = body("alert", json!({ "key": "cpu", "title": "CPU busy", "body": "95% for a minute" }));
        assert_eq!(v, json!({ "title": "CPU busy", "text": "95% for a minute", "time": 42 }));
        assert_eq!(body("rule", json!({ "name": "Hot", "body": "temp > 90" }))["title"], "Rule: Hot");
        assert_eq!(body("mode", json!({ "from": "work", "to": null }))["text"], "off");
    }

    #[test]
    fn from_args_sanitizes() {
        let h = from_args(" https://x.example/h  ", "  secret  ", &json!(["mode", "nope"]), true, "nope");
        assert_eq!(h.format, "json");
        assert_eq!(h.url, "https://x.example/h");
        assert_eq!(h.secret, "secret");
        assert_eq!(h.events, vec!["mode"]);
        assert!(h.enabled);
    }
}
