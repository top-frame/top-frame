//! Windows and Linux stand-in for `system` (the macOS toolbox: camera and microphone activity,
//! thermal state, the Mac toggles, Time Machine and media keys). Those read macOS services, so
//! here they report nothing or refuse. The network tools (DNS lookup, port check, Wake-on-LAN) are
//! portable and do the same work as on macOS.
#![allow(dead_code)]

use serde::Serialize;
use std::{
    net::{TcpStream, ToSocketAddrs, UdpSocket},
    time::{Duration, Instant},
};

const UNAVAILABLE: &str = "not available on this platform yet";

pub fn mic_in_use() -> bool {
    false
}

pub fn audio_playing() -> bool {
    false
}

pub fn camera_in_use() -> bool {
    false
}

/// No reader yet: the bar counts as visible, so nothing is skipped.
pub fn display_asleep() -> bool {
    false
}

pub fn screen_locked() -> bool {
    false
}

pub fn thermal() -> (u8, bool) {
    (0, false)
}

pub fn thermal_name(t: u8) -> &'static str {
    ["Normal", "Fair", "Serious: slowed down", "Critical: slowed down"][usize::from(t.min(3))]
}

/// Seconds since the last keyboard or mouse input (see platform::idle). 0 where no source exists.
pub fn idle_secs() -> f64 {
    crate::platform::idle::idle_secs()
}

/// The default route's gateway, from `/proc/net/route` or `route print` (see platform::route).
pub fn gateway() -> Option<String> {
    crate::platform::route::default_route()?.gateway
}

/// The interface that owns the default route, by name. Windows names its routes by local address,
/// so the match also accepts an address of the interface.
pub fn route_iface(ifaces: &[crate::stats::Iface]) -> Option<String> {
    let r = crate::platform::route::default_route()?;
    match ifaces.iter().find(|i| i.name == r.iface || i.ips.contains(&r.iface)) {
        Some(i) => Some(i.name.clone()),
        None => (!cfg!(windows)).then_some(r.iface),
    }
}

/// Time Machine is macOS only.
pub fn backup_running() -> bool {
    false
}

/// Tunnel name prefixes, the same rule the macOS detection uses. A Windows adapter has to carry
/// one of these in its name to count (a WireGuard tunnel named `wg0` does).
const TUNNELS: [&str; 6] = ["utun", "ppp", "ipsec", "tun", "tap", "wg"];

/// The tunnel that owns the default route, with its first IPv4 address.
pub fn vpn(ifaces: &[crate::stats::Iface]) -> Option<(String, String)> {
    let route = route_iface(ifaces);
    ifaces
        .iter()
        .filter(|i| route.as_deref() == Some(i.name.as_str()))
        .filter(|i| TUNNELS.iter().any(|p| i.name.starts_with(p)))
        .find_map(|i| i.ips.iter().find(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok()).map(|ip| (i.name.clone(), ip.clone())))
}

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
    connect_any((host, port))
}

/// Tries each address the target resolves to, in order, within one 3 s budget.
fn connect_any(target: impl ToSocketAddrs) -> Result<f64, String> {
    let addrs: Vec<_> = target.to_socket_addrs().map_err(|e| e.to_string())?.collect();
    if addrs.is_empty() {
        return Err("no address for that host".into());
    }
    // Every resolved address gets a try within one shared 3 s budget; the first to answer wins.
    let t = Instant::now();
    let budget = Duration::from_secs(3);
    let mut last = None;
    for addr in &addrs {
        let left = budget.saturating_sub(t.elapsed());
        if left.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(addr, left) {
            Ok(_) => return Ok(t.elapsed().as_secs_f64() * 1000.0),
            Err(e) => last = Some(e),
        }
    }
    let e = last.ok_or_else(|| "no answer within 3 s (filtered)".to_string())?;
    Err(match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "no answer within 3 s (filtered)".to_string(),
        std::io::ErrorKind::ConnectionRefused => "closed (connection refused)".to_string(),
        _ => e.to_string(),
    })
}

/// Wake-on-LAN: the magic packet (six 0xFF, then the address 16 times) to the local broadcast.
pub fn wake_on_lan(mac: &str) -> Result<(), String> {
    let parts: Vec<u8> = mac
        .trim()
        .split([':', '-'])
        .map(|p| u8::from_str_radix(p, 16).ok().filter(|_| p.len() == 2))
        .collect::<Option<_>>()
        .ok_or("type the address as aa:bb:cc:dd:ee:ff")?;
    let mac: [u8; 6] = parts.try_into().map_err(|_| "type the address as aa:bb:cc:dd:ee:ff")?;
    let mut pkt = vec![0xFFu8; 6];
    (0..16).for_each(|_| pkt.extend_from_slice(&mac));
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    sock.set_broadcast(true).map_err(|e| e.to_string())?;
    for port in [9, 7] {
        sock.send_to(&pkt, ("255.255.255.255", port)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Serialize, Default)]
pub struct Backup {
    pub running: bool,
    pub phase: String,
    pub percent: Option<f64>,
}

pub fn time_machine() -> Option<Backup> {
    None
}

#[derive(Serialize, Default)]
pub struct Playing {
    pub app: String,
    pub state: String,
    pub track: String,
    pub artist: String,
}

pub fn now_playing() -> Option<Playing> {
    None
}

pub fn media(_app: &str, _action: &str) -> Result<(), String> {
    Err(UNAVAILABLE.into())
}

#[derive(Serialize)]
pub struct Toggles {
    pub dark_mode: bool,
    pub desktop_icons: bool,
    pub hidden_files: bool,
}

pub fn toggles() -> Toggles {
    Toggles { dark_mode: false, desktop_icons: false, hidden_files: false }
}

pub fn action(_id: &str) -> Result<String, String> {
    Err(UNAVAILABLE.into())
}

/// Whole disks from `diskutil`'s plist. Disk health is a macOS feature, so nothing is listed here.
pub fn parse_whole_disks(_plist: &str) -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::connect_any;
    use std::net::{SocketAddr, TcpListener};

    #[test]
    fn a_refused_first_address_does_not_fail_the_check() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        // A port that was just free, so connecting to it is refused.
        let refused = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(connect_any(&[refused, open][..]).is_ok());
        assert!(connect_any(&[refused][..]).is_err());
        assert!(connect_any(&[] as &[SocketAddr]).is_err());
    }
}
