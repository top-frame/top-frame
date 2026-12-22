//! The Mac toolbox: camera, microphone and audio activity, thermal state, idle time, the router
//! and VPN, and one-click system toggles (dark mode, desktop icons, hidden files...). Every
//! reading here is a cheap property query; frameworks the menu bar process does not already use
//! (CoreAudio, CoreMediaIO) are loaded on first use, so the idle footprint stays the same while
//! nothing asks for them.

use crate::{
    ping::lock,
    tools::{run_ok, run_timeout},
};
use serde::Serialize;
use std::{
    ffi::c_void,
    net::{TcpStream, ToSocketAddrs, UdpSocket},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const fn fourcc(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}
const SYSTEM_OBJECT: u32 = 1;
const SCOPE_GLOBAL: u32 = fourcc(b"glob");
const RUNNING_SOMEWHERE: u32 = fourcc(b"gone");

#[repr(C)]
struct Addr {
    selector: u32,
    scope: u32,
    element: u32,
}

type AudioGet = unsafe extern "C" fn(u32, *const Addr, u32, *const c_void, *mut u32, *mut c_void) -> i32;
type CmioSize = unsafe extern "C" fn(u32, *const Addr, u32, *const c_void, *mut u32) -> i32;
type CmioGet = unsafe extern "C" fn(u32, *const Addr, u32, *const c_void, u32, *mut u32, *mut c_void) -> i32;

/// `dlsym` of `name` in the framework at `path`, loaded once.
fn sym(path: &std::ffi::CStr, name: &std::ffi::CStr) -> Option<*mut c_void> {
    // SAFETY: dlopen of a system framework and a lookup by name; the handle is never closed.
    unsafe {
        let h = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
        let f = if h.is_null() { std::ptr::null_mut() } else { libc::dlsym(h, name.as_ptr()) };
        (!f.is_null()).then_some(f)
    }
}

fn audio_get() -> Option<AudioGet> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let f = F.get_or_init(|| {
        sym(c"/System/Library/Frameworks/CoreAudio.framework/CoreAudio", c"AudioObjectGetPropertyData").map(|p| p as usize)
    });
    // SAFETY: the symbol has this C signature (AudioHardware.h).
    f.map(|p| unsafe { std::mem::transmute::<usize, AudioGet>(p) })
}

fn audio_u32(object: u32, selector: u32) -> Option<u32> {
    let get = audio_get()?;
    let addr = Addr { selector, scope: SCOPE_GLOBAL, element: 0 };
    let (mut v, mut size) = (0u32, 4u32);
    // SAFETY: a 4-byte property read into a u32.
    let err = unsafe { get(object, &addr, 0, std::ptr::null(), &mut size, (&raw mut v).cast()) };
    (err == 0).then_some(v)
}

/// Some app records from the default microphone.
pub fn mic_in_use() -> bool {
    audio_u32(SYSTEM_OBJECT, fourcc(b"dIn ")).filter(|d| *d != 0).and_then(|d| audio_u32(d, RUNNING_SOMEWHERE)).is_some_and(|r| r != 0)
}

/// Some app plays through the default output.
pub fn audio_playing() -> bool {
    audio_u32(SYSTEM_OBJECT, fourcc(b"dOut")).filter(|d| *d != 0).and_then(|d| audio_u32(d, RUNNING_SOMEWHERE)).is_some_and(|r| r != 0)
}

/// Some app uses a camera (any of them, built in or external).
pub fn camera_in_use() -> bool {
    static F: OnceLock<Option<(usize, usize)>> = OnceLock::new();
    let Some((size_f, get_f)) = *F.get_or_init(|| {
        let path = c"/System/Library/Frameworks/CoreMediaIO.framework/CoreMediaIO";
        Some((sym(path, c"CMIOObjectGetPropertyDataSize")? as usize, sym(path, c"CMIOObjectGetPropertyData")? as usize))
    }) else {
        return false;
    };
    // SAFETY: the symbols have these C signatures (CMIOHardwareObject.h); every buffer is sized
    // from the size the framework reports.
    unsafe {
        let (size_of, get) = (std::mem::transmute::<usize, CmioSize>(size_f), std::mem::transmute::<usize, CmioGet>(get_f));
        let devs = Addr { selector: fourcc(b"dev#"), scope: SCOPE_GLOBAL, element: 0 };
        let mut size = 0u32;
        if size_of(SYSTEM_OBJECT, &devs, 0, std::ptr::null(), &mut size) != 0 || size == 0 {
            return false;
        }
        let mut ids = vec![0u32; size as usize / 4];
        let mut used = 0u32;
        if get(SYSTEM_OBJECT, &devs, 0, std::ptr::null(), size, &mut used, ids.as_mut_ptr().cast()) != 0 {
            return false;
        }
        ids.truncate(used as usize / 4);
        let running = Addr { selector: RUNNING_SOMEWHERE, scope: SCOPE_GLOBAL, element: 0 };
        ids.iter().any(|id| {
            let mut on = 0u32;
            get(*id, &running, 0, std::ptr::null(), 4, &mut used, (&raw mut on).cast()) == 0 && on != 0
        })
    }
}

/// `NSProcessInfo.thermalState`: 0 nominal, 1 fair, 2 serious (macOS slows the Mac down),
/// 3 critical. And whether Low Power Mode is on.
pub fn thermal() -> (u8, bool) {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    // SAFETY: documented NSProcessInfo messages on the shared instance. Pooled: the ping loop calls
    // this from a worker thread that has no autorelease pool of its own.
    crate::platform::proc::autorelease(|| unsafe {
        let pi: Retained<AnyObject> = msg_send![class!(NSProcessInfo), processInfo];
        let state: isize = msg_send![&pi, thermalState];
        let low: bool = msg_send![&pi, isLowPowerModeEnabled];
        (state.clamp(0, 3) as u8, low)
    })
}

pub fn thermal_name(t: u8) -> &'static str {
    ["Normal", "Fair", "Serious: slowed down", "Critical: slowed down"][usize::from(t.min(3))]
}

/// Whether the main display sleeps, so nobody can see the menu bar.
pub fn display_asleep() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayIsAsleep(display: u32) -> u32;
    }
    // SAFETY: plain CoreGraphics queries.
    unsafe { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
}

/// Whether the screen is locked. About 0.2 ms: a round trip to the window server.
pub fn screen_locked() -> bool {
    use core_foundation::{
        base::{CFType, TCFType},
        boolean::CFBoolean,
        dictionary::{CFDictionary, CFDictionaryRef},
        string::CFString,
    };
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
    }
    // SAFETY: a copied dictionary or null; adopted under the create rule.
    let session: CFDictionary<CFString, CFType> = unsafe {
        let raw = CGSessionCopyCurrentDictionary();
        if raw.is_null() {
            return false;
        }
        CFDictionary::wrap_under_create_rule(raw)
    };
    session.find(CFString::from_static_string("CGSSessionScreenIsLocked")).and_then(|v| v.downcast::<CFBoolean>()).is_some_and(bool::from)
}

/// Seconds since the last keyboard, mouse or trackpad input.
pub fn idle_secs() -> f64 {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, kind: u32) -> f64;
    }
    // SAFETY: plain query; combined session state (0) and any input event type (all bits).
    unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) }
}

/// The default route's gateway (your router), from `route -n get default`.
pub fn gateway() -> Option<String> {
    parse_gateway(&run_timeout("/sbin/route", &["-n", "get", "default"], 2)?)
}

pub fn parse_gateway(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix("gateway:")).map(|g| g.trim().to_string()).filter(|g| !g.is_empty())
}

/// The first VPN tunnel with an IPv4 address: (interface, address). macOS keeps a few `utun`
/// interfaces of its own, but those carry only link-local IPv6 (already filtered out).
pub fn vpn(ifaces: &[crate::stats::Iface]) -> Option<(String, String)> {
    vpn_on_route(ifaces, route_iface(ifaces).as_deref())
}

/// The default route's interface for these interfaces (cached; see `default_iface`).
pub fn route_iface(ifaces: &[crate::stats::Iface]) -> Option<String> {
    default_iface(ifaces_key(ifaces))
}

/// A fingerprint of the interfaces and their addresses: a tunnel coming up or going down, or a
/// switch between Wi-Fi and Ethernet, changes it.
fn ifaces_key(ifaces: &[crate::stats::Iface]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for f in ifaces {
        (&f.name, &f.ips).hash(&mut h);
    }
    h.finish()
}

/// The default route's interface, cached until the interfaces change. `vpn` runs on every
/// ordinary sampler tick, and each uncached call spawns `/sbin/route` (a fork, an exec and a
/// wait) for a value that changes only when the network does. Re-reading it when the interface
/// fingerprint changes, and at least every `TTL` for a route change that keeps the same
/// addresses, keeps an idle Mac from spawning a process every few seconds.
fn default_iface(key: u64) -> Option<String> {
    const TTL: Duration = Duration::from_secs(60);
    static CACHE: Mutex<Option<(Instant, u64, Option<String>)>> = Mutex::new(None);
    let mut cache = lock(&CACHE);
    let stale = cache.as_ref().is_none_or(|(at, k, _)| *k != key || at.elapsed() >= TTL);
    if stale {
        let found = run_timeout("/sbin/route", &["-n", "get", "default"], 2).and_then(|s| parse_route_interface(&s));
        *cache = Some((Instant::now(), key, found.clone()));
        return found;
    }
    cache.as_ref().and_then(|(_, _, v)| v.clone())
}

/// The tunnel that owns the default route. Picking the first tunnel and then checking the route
/// missed a VPN listed after another tunnel (Tailscale on utun4, the VPN on utun5).
fn vpn_on_route(ifaces: &[crate::stats::Iface], route_iface: Option<&str>) -> Option<(String, String)> {
    ifaces
        .iter()
        .filter(|i| route_iface == Some(i.name.as_str()))
        .filter(|i| ["utun", "ppp", "ipsec", "tun", "tap", "wg"].iter().any(|p| i.name.starts_with(p)))
        .find_map(|i| i.ips.iter().find(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok()).map(|ip| (i.name.clone(), ip.clone())))
}

fn parse_route_interface(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix("interface:")).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

// ------------------------------------------------------------------ network tools

#[derive(Serialize)]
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
    let addr = (host, port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address for that host")?;
    let t = Instant::now();
    TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "no answer within 3 s (filtered)".to_string(),
        std::io::ErrorKind::ConnectionRefused => "closed (connection refused)".to_string(),
        _ => e.to_string(),
    })?;
    Ok(t.elapsed().as_secs_f64() * 1000.0)
}

/// `aa:bb:cc:dd:ee:ff` (or with `-`) as six bytes.
pub fn parse_mac(s: &str) -> Option<[u8; 6]> {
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

// ------------------------------------------------------------------ Time Machine, media

#[derive(Serialize, Default)]
pub struct Backup {
    pub running: bool,
    pub phase: String,
    pub percent: Option<f64>,
}

/// `tmutil status` (no Full Disk Access needed).
pub fn time_machine() -> Option<Backup> {
    Some(parse_tmutil(&run_timeout("/usr/bin/tmutil", &["status"], 3)?))
}

/// Whether a Time Machine backup is running. `tmutil` is asked at most every 30 s, because the
/// keep-awake triggers are checked on every sampler tick.
pub fn backup_running() -> bool {
    static LAST: std::sync::Mutex<Option<(std::time::Instant, bool)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match *last {
        Some((at, running)) if at.elapsed() < std::time::Duration::from_secs(30) => running,
        _ => {
            let running = time_machine().is_some_and(|b| b.running);
            *last = Some((std::time::Instant::now(), running));
            running
        }
    }
}

pub fn parse_tmutil(text: &str) -> Backup {
    let val = |k: &str| {
        text.lines().find_map(|l| {
            let l = l.trim();
            l.strip_prefix(k)
                .and_then(|r| r.trim_start().strip_prefix('='))
                .map(|v| v.trim().trim_end_matches(';').trim_matches('"').to_string())
        })
    };
    let progress = |value: String| {
        let p = value.parse::<f64>().ok()?;
        if !p.is_finite() || p < 0.0 {
            return None;
        }
        // tmutil normally reports a fraction (0.42); `Percent` can also be a whole
        // percentage, and -1 is its documented "not measurable yet" sentinel.
        let percent = if p <= 1.0 { p * 100.0 } else { p };
        Some(percent.clamp(0.0, 100.0))
    };
    let percent = val("Percent").and_then(progress).or_else(|| val("FractionOfProgressBar").and_then(progress));
    Backup { running: val("Running").is_some_and(|r| r == "1"), phase: val("BackupPhase").unwrap_or_default(), percent }
}

#[derive(Serialize, Default)]
pub struct Playing {
    pub app: String,
    pub state: String,
    pub track: String,
    pub artist: String,
}

/// Music or Spotify, whichever runs (Spotify first); never launches either. The first read asks
/// macOS for permission to control that app (System Settings › Privacy › Automation).
pub fn now_playing() -> Option<Playing> {
    let script = r#"set out to ""
repeat with a in {"Spotify", "Music"}
  if out is "" and application a is running then
    if a as text is "Spotify" then
      tell application "Spotify" to set out to "Spotify" & (character id 30) & (player state as text) & (character id 30) & (name of current track) & (character id 30) & (artist of current track)
    else
      tell application "Music" to set out to "Music" & (character id 30) & (player state as text) & (character id 30) & (name of current track) & (character id 30) & (artist of current track)
    end if
  end if
end repeat
return out"#;
    let out = run_timeout("/usr/bin/osascript", &["-e", script], 4)?;
    let clean: String = out.chars().filter(|c| !c.is_control() || *c == '\u{1e}').collect();
    let f: Vec<&str> = clean.trim().split('\u{1e}').collect();
    (f.len() >= 4).then(|| Playing { app: f[0].into(), state: f[1].into(), track: f[2].into(), artist: f[3].into() })
}

/// play/pause, next or previous track in `app` (Music or Spotify only).
pub fn media(app: &str, action: &str) -> Result<(), String> {
    let verb = match action {
        "playpause" => "playpause",
        "next" => "next track",
        "previous" => "previous track",
        _ => return Err("unknown media action".into()),
    };
    if !matches!(app, "Music" | "Spotify") {
        return Err("only Music and Spotify can be controlled".into());
    }
    run_ok("/usr/bin/osascript", &["-e", &format!("tell application \"{app}\" to {verb}")], 4)
        .map(|_| ())
        .ok_or("the app did not answer".into())
}

// ------------------------------------------------------------------ one-click toggles

fn osa(script: &str) -> Result<String, String> {
    run_ok("/usr/bin/osascript", &["-e", script], 6)
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "macOS refused (allow Top Frame under System Settings › Privacy & Security › Automation)".into())
}

fn defaults_bool(domain: &str, key: &str) -> bool {
    run_timeout("/usr/bin/defaults", &["read", domain, key], 2).is_some_and(|v| matches!(v.trim(), "1" | "true" | "YES"))
}

/// Runs one Mac action; returns what to tell the user.
pub fn action(id: &str) -> Result<String, String> {
    match id {
        "dark_mode" => {
            let on = osa(
                "tell application \"System Events\" to tell appearance preferences to set dark mode to not dark mode\ntell application \"System Events\" to tell appearance preferences to return dark mode",
            )?;
            Ok(if on == "true" { "Dark Mode on" } else { "Light Mode on" }.into())
        }
        "desktop_icons" => {
            // CreateDesktop missing means "shown".
            let shown = run_timeout("/usr/bin/defaults", &["read", "com.apple.finder", "CreateDesktop"], 2)
                .is_none_or(|v| !matches!(v.trim(), "0" | "false" | "NO"));
            run_timeout(
                "/usr/bin/defaults",
                &["write", "com.apple.finder", "CreateDesktop", "-bool", if shown { "false" } else { "true" }],
                2,
            );
            run_timeout("/usr/bin/killall", &["Finder"], 3);
            Ok(if shown { "Desktop icons hidden" } else { "Desktop icons shown" }.into())
        }
        "hidden_files" => {
            let shown = defaults_bool("com.apple.finder", "AppleShowAllFiles");
            run_timeout(
                "/usr/bin/defaults",
                &["write", "com.apple.finder", "AppleShowAllFiles", "-bool", if shown { "false" } else { "true" }],
                2,
            );
            run_timeout("/usr/bin/killall", &["Finder"], 3);
            Ok(if shown { "Hidden files hidden" } else { "Hidden files shown in Finder" }.into())
        }
        "restart_finder" => {
            run_timeout("/usr/bin/killall", &["Finder"], 3);
            Ok("Finder restarted".into())
        }
        "restart_dock" => {
            run_timeout("/usr/bin/killall", &["Dock"], 3);
            Ok("Dock restarted".into())
        }
        "screen_saver" => {
            run_timeout("/usr/bin/open", &["-a", "ScreenSaverEngine"], 3).ok_or("could not start the screen saver")?;
            Ok("Screen saver started".into())
        }
        "mic_mute" => {
            let vol = osa("input volume of (get volume settings)")?.parse::<u32>().unwrap_or(0);
            let back = MIC_VOL.get_or_init(|| std::sync::Mutex::new(75));
            let mut keep = back.lock().unwrap_or_else(|e| e.into_inner());
            if vol > 0 {
                *keep = vol;
                osa("set volume input volume 0")?;
                Ok("Microphone muted".into())
            } else {
                osa(&format!("set volume input volume {}", (*keep).clamp(1, 100)))?;
                Ok("Microphone on".into())
            }
        }
        "eject" => {
            let out = run_timeout("/usr/sbin/diskutil", &["list", "-plist", "external", "physical"], 5).unwrap_or_default();
            let disks = parse_whole_disks(&out);
            if disks.is_empty() {
                return Ok("No external disks to eject".into());
            }
            let failed: Vec<&String> = disks.iter().filter(|d| run_ok("/usr/sbin/diskutil", &["eject", d], 30).is_none()).collect();
            if failed.is_empty() {
                Ok(format!("Ejected {} disk{}", disks.len(), if disks.len() > 1 { "s" } else { "" }))
            } else {
                Err(format!("Could not eject {} (in use?)", failed.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")))
            }
        }
        _ => Err("unknown action".into()),
    }
}

static MIC_VOL: OnceLock<std::sync::Mutex<u32>> = OnceLock::new();

/// Whole disks (`disk4`) in `diskutil list -plist`'s WholeDisks array.
pub fn parse_whole_disks(plist: &str) -> Vec<String> {
    let Some(i) = plist.find("<key>WholeDisks</key>") else { return vec![] };
    let rest = &plist[i..];
    let end = rest.find("</array>").unwrap_or(rest.len());
    rest[..end]
        .split("<string>")
        .skip(1)
        .filter_map(|s| s.split("</string>").next())
        .filter(|d| d.starts_with("disk") && d[4..].chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

/// Live states for the dashboard's Mac card.
#[derive(Serialize)]
pub struct Toggles {
    pub dark_mode: bool,
    pub desktop_icons: bool,
    pub hidden_files: bool,
}

pub fn toggles() -> Toggles {
    Toggles {
        dark_mode: run_timeout("/usr/bin/defaults", &["read", "-g", "AppleInterfaceStyle"], 2).is_some_and(|v| v.trim() == "Dark"),
        desktop_icons: run_timeout("/usr/bin/defaults", &["read", "com.apple.finder", "CreateDesktop"], 2)
            .is_none_or(|v| !matches!(v.trim(), "0" | "false" | "NO")),
        hidden_files: defaults_bool("com.apple.finder", "AppleShowAllFiles"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_cache_key_follows_interface_changes() {
        let en0 = crate::stats::Iface { name: "en0".into(), ips: vec!["192.168.1.2".into()], ..Default::default() };
        let tun = crate::stats::Iface { name: "utun4".into(), ips: vec!["100.64.0.2".into()], ..Default::default() };
        let base = ifaces_key(std::slice::from_ref(&en0));
        assert_eq!(base, ifaces_key(std::slice::from_ref(&en0)), "same interfaces, same key: no new `route` spawn");
        assert_ne!(base, ifaces_key(&[en0.clone(), tun]), "a tunnel coming up re-reads the route");
        let moved = crate::stats::Iface { ips: vec!["10.0.0.5".into()], ..en0 };
        assert_ne!(base, ifaces_key(&[moved]), "a new address re-reads the route");
    }

    #[test]
    fn backup_trigger_starts_while_running_and_ends_when_it_stops() {
        let running = parse_tmutil("Backup session status:\n{\n    BackupPhase = Copying;\n    Percent = \"0.42\";\n    Running = 1;\n}");
        let stopped = parse_tmutil("{\n    Running = 0;\n}");
        assert!(running.running && running.phase == "Copying");
        assert!(!stopped.running);
    }

    #[test]
    fn parsers() {
        assert_eq!(parse_gateway("   route to: default\n    gateway: 192.168.1.1\n  interface: en0").as_deref(), Some("192.168.1.1"));
        assert_eq!(parse_gateway("route: writing to routing socket: not in table"), None);
        assert_eq!(parse_mac("AA:bb:0c:dd:ee:ff"), Some([0xaa, 0xbb, 0x0c, 0xdd, 0xee, 0xff]));
        assert_eq!(parse_mac("aa-bb-cc-dd-ee-ff").map(|m| m[5]), Some(0xff));
        assert!(parse_mac("aa:bb:cc").is_none() && parse_mac("aaa:bb:cc:dd:ee:ff").is_none() && parse_mac("zz:bb:cc:dd:ee:ff").is_none());
        let tm = parse_tmutil("Backup session status:\n{\n    BackupPhase = Copying;\n    Percent = \"0.42\";\n    Running = 1;\n}");
        assert!(tm.running && tm.phase == "Copying" && tm.percent.is_some_and(|p| (p - 42.0).abs() < 1e-9));
        assert_eq!(parse_tmutil("Percent = \"1\";").percent, Some(100.0));
        assert_eq!(parse_tmutil("FractionOfProgressBar = \"0.42\";").percent, Some(42.0));
        assert_eq!(parse_tmutil("Percent = \"-1\";").percent, None, "tmutil uses -1 while progress is not measurable");
        assert_eq!(parse_tmutil("Percent = \"42\";").percent, Some(42.0));
        assert_eq!(parse_tmutil("Percent = \"101\";").percent, Some(100.0));
        assert_eq!(parse_route_interface("route to: default\n interface: utun4\n"), Some("utun4".into()));
        assert!(!parse_tmutil("{\n    Running = 0;\n}").running);
        let plist = "<dict><key>AllDisks</key><array><string>disk4</string><string>disk4s1</string></array><key>WholeDisks</key><array><string>disk4</string><string>disk6</string></array></dict>";
        assert_eq!(parse_whole_disks(plist), vec!["disk4", "disk6"]);
        assert!(parse_whole_disks("").is_empty());
        let ifs = vec![
            crate::stats::Iface { name: "en0".into(), ips: vec!["192.168.1.2".into()], ..Default::default() },
            crate::stats::Iface { name: "utun4".into(), ips: vec!["fd7a::1".into(), "100.101.1.2".into()], ..Default::default() },
        ];
        assert_eq!(vpn_on_route(&ifs, Some("utun4")), Some(("utun4".into(), "100.101.1.2".into())));
        assert_eq!(vpn_on_route(&ifs, Some("en0")), None);
        assert_eq!(vpn_on_route(&ifs[..1], Some("en0")), None);
        let mut two = ifs.clone();
        two.push(crate::stats::Iface { name: "utun5".into(), ips: vec!["10.8.0.2".into()], ..Default::default() });
        assert_eq!(vpn_on_route(&two, Some("utun5")), Some(("utun5".into(), "10.8.0.2".into())), "the tunnel on the route, not the first");
    }

    #[test]
    fn live_readings_do_not_crash() {
        // Values depend on the Mac; these only must not crash or hang.
        let _ = (mic_in_use(), audio_playing(), camera_in_use(), thermal(), idle_secs() >= 0.0);
        assert!(dns_lookup("localhost").is_ok_and(|l| !l.ips.is_empty()));
        assert!(port_check("127.0.0.1", 1).is_err());
    }
}
