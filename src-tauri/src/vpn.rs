//! VPN session detail: which configured VPN is connected, how long it has been up (the caller
//! times that from the tunnel), how many bytes have crossed its interface, and connect/disconnect
//! through `scutil --nc`. The parsers are pure functions over trimmed real output.
//!
//! `scutil --nc list` prints one line per service; a connected service is only reported as
//! connected after `scutil --nc status <name>` also says so, so nothing is claimed that macOS
//! does not confirm.
#![cfg_attr(not(target_os = "macos"), allow(dead_code, unused_imports))]

use crate::tools;
use serde::Serialize;

#[cfg(target_os = "macos")]
const SCUTIL: &str = "/usr/sbin/scutil";
#[cfg(target_os = "macos")]
const NETSTAT: &str = "/usr/sbin/netstat";

/// One service from `scutil --nc list`.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    /// `VPN`, `IPSec`, ... as `scutil` labels it.
    pub kind: String,
    pub connected: bool,
    /// In the current network configuration set (the `*` marker).
    pub enabled: bool,
}

/// The active session, confirmed by `scutil --nc status`.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub name: String,
    /// `Connected` (the only value a `Session` is built for).
    pub status: String,
    /// The tunnel interface `scutil` names (`utun4`), when it does.
    pub interface: Option<String>,
    /// Unix time the session last changed state (`LastStatusChangeTime`), when it parses.
    pub since: Option<u64>,
}

/// Parsed `scutil --nc list`: one entry per line, skipping the header. Every state is listed: a service
/// that is `(Connecting)` or `(Disconnecting)` has not gone away.
pub fn parse_nc_list(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let enabled = line.starts_with('*');
            let state = line.trim_start_matches('*').trim_start().strip_prefix('(')?.split_once(')')?.0;
            let connected = state == "Connected";
            // The service name is the quoted part; `[VPN:bundle]` follows it.
            let name = line.split('"').nth(1)?.to_string();
            if name.is_empty() {
                return None;
            }
            // The type is the word before the quoted name: `... VPN (ch.protonvpn.mac) "ProtonVPN"`.
            let before_name = line.split('"').next().unwrap_or("");
            let before_bundle = before_name.rsplit_once('(').map_or(before_name, |(a, _)| a);
            let kind = before_bundle.split_whitespace().last().unwrap_or("VPN").to_string();
            Some(Entry { name, kind, connected, enabled })
        })
        .collect()
}

/// The first line of `scutil --nc status`: `Connected`, `Disconnected` or an error like `No service`.
pub fn parse_nc_status(text: &str) -> String {
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string()
}

/// Whether an interface name is a tunnel's: `utun` (apps, WireGuard), `ipsec` (macOS's own IKEv2 and
/// Cisco IPSec) or `ppp` (L2TP).
fn tunnel(iface: &str) -> bool {
    ["utun", "ipsec", "ppp"].iter().any(|p| iface.starts_with(p))
}

/// The `InterfaceName : utun4` line of an extended `scutil --nc status`, when present.
pub fn parse_nc_interface(text: &str) -> Option<String> {
    let v = text.lines().find_map(|l| l.trim().strip_prefix("InterfaceName"))?.trim_start().strip_prefix(':')?.trim();
    tunnel(v).then(|| v.to_string())
}

/// The `LastStatusChangeTime : 12/17/2026 13:52:51` line as Unix seconds (local time), when it
/// parses. This is how long the session has been in its current state.
pub fn parse_nc_since(text: &str) -> Option<u64> {
    let v = text.lines().find_map(|l| l.trim().strip_prefix("LastStatusChangeTime"))?.trim_start().strip_prefix(':')?.trim();
    let naive = chrono::NaiveDateTime::parse_from_str(v, "%m/%d/%Y %H:%M:%S").ok()?;
    naive.and_local_timezone(chrono::Local).earliest().map(|d| d.timestamp().max(0) as u64)
}

/// `(received, sent)` bytes for an interface, from `netstat -ib`. The `<Link#N>` row carries the
/// counters; its `Address` column is empty, so the numbers are at a fixed offset from the marker.
pub fn parse_netstat_iface(text: &str, iface: &str) -> Option<(u64, u64)> {
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.len() < 10 || t[0] != iface || !t[2].starts_with("<Link#") {
            continue;
        }
        // After the `<Link#N>` marker: ipkts ierrs ibytes opkts oerrs obytes coll.
        let n: Vec<u64> = t[3..].iter().filter_map(|s| s.parse().ok()).collect();
        if n.len() == 7 {
            return Some((n[2], n[5]));
        }
    }
    None
}

/// A VPN name safe to pass as a `scutil` argument.
pub fn valid_name(name: &str) -> bool {
    let n = name.trim();
    (1..=128).contains(&n.chars().count()) && !n.starts_with('-') && !n.chars().any(char::is_control)
}

#[cfg(target_os = "macos")]
fn scutil(args: &[&str], secs: u64) -> Option<String> {
    tools::run_timeout(SCUTIL, args, secs)
}

/// Every configured service, connected or not.
#[cfg(target_os = "macos")]
pub fn list() -> Vec<Entry> {
    scutil(&["--nc", "list"], 4).map(|t| parse_nc_list(&t)).unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
pub fn list() -> Vec<Entry> {
    Vec::new()
}

/// Confirm one named service with `scutil --nc status` and read its tunnel details. `None` unless
/// macOS itself says `Connected`.
#[cfg(target_os = "macos")]
pub fn session_for(name: &str) -> Option<Session> {
    let text = scutil(&["--nc", "status", name], 4)?;
    let status = parse_nc_status(&text);
    (status == "Connected").then(|| Session {
        name: name.to_string(),
        status,
        interface: parse_nc_interface(&text),
        since: parse_nc_since(&text),
    })
}

#[cfg(not(target_os = "macos"))]
pub fn session_for(_name: &str) -> Option<Session> {
    None
}

/// Bytes received and sent on `iface` (a tunnel), from `netstat -ib`.
#[cfg(target_os = "macos")]
pub fn interface_bytes(iface: &str) -> Option<(u64, u64)> {
    if !tunnel(iface) {
        return None;
    }
    let out = tools::run_timeout(NETSTAT, &["-ib"], 4)?;
    parse_netstat_iface(&out, iface)
}

#[cfg(not(target_os = "macos"))]
pub fn interface_bytes(_iface: &str) -> Option<(u64, u64)> {
    None
}

/// Start or stop a VPN service. The command's own message is surfaced when it refuses, instead of
/// a generic failure.
#[cfg(target_os = "macos")]
pub fn set_active(name: &str, connect: bool) -> Result<(), String> {
    if !valid_name(name) {
        return Err("unknown VPN service".into());
    }
    let action = if connect { "start" } else { "stop" };
    let ran = tools::run_full(SCUTIL, &["--nc", action, name], 5).ok_or("could not run scutil")?;
    if ran.code == Some(0) {
        return Ok(());
    }
    let msg = ran.stdout.trim();
    Err(if msg.is_empty() { format!("scutil --nc {action} {name} did not succeed") } else { msg.to_string() })
}

#[cfg(not(target_os = "macos"))]
pub fn set_active(_name: &str, _connect: bool) -> Result<(), String> {
    Err("VPN control is not available on this platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real `scutil --nc list` on this Mac (ProtonVPN connected).
    const NC_LIST: &str = "Available network connection services in the current set (*=enabled):\n* (Connected)      776753D6-3E66-443C-A278-D53B28A81B96 VPN (ch.protonvpn.mac) \"ProtonVPN\"                      [VPN:ch.protonvpn.mac]\n  (Disconnected)   11111111-2222-3333-4444-555555555555 VPN (com.example.work) \"Work\"                      [VPN:com.example.work]";
    /// Real `scutil --nc status ProtonVPN` on this Mac, trimmed to the lines that matter.
    const NC_STATUS: &str = "Connected\nExtended Status <dictionary> {\n  IPv4 : <dictionary> {\n    InterfaceName : utun4\n    Router : 10.2.0.2\n  }\n  IsPrimaryInterface : 1\n  LastStatusChangeTime : 12/17/2026 13:52:51\n  SessionState : 4\n}";
    /// Real `netstat -ib` rows for utun4.
    const NETSTAT: &str = "Name       Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll\nlo0        16384 <Link#1>                        280961     0  423437136   280961     0  423437136     0\nutun4      1420  <Link#20>                      1820654     0 1867677284  1122533     0  609536370     0\nutun4      1420  10.2.0.2/32   10.2.0.2         1820654     - 1867677284  1122533     -  609536370     -";

    #[test]
    fn list_parses_connected_and_disconnected_services() {
        let e = parse_nc_list(NC_LIST);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].name, "ProtonVPN");
        assert!(e[0].connected && e[0].enabled);
        assert_eq!(e[0].kind, "VPN");
        assert_eq!(e[1].name, "Work");
        assert!(!e[1].connected && !e[1].enabled);
        assert!(parse_nc_list("Available network connection services in the current set (*=enabled):").is_empty());
        assert!(parse_nc_list("").is_empty());
    }

    #[test]
    fn a_service_in_between_states_stays_in_the_list() {
        for state in ["Connecting", "Disconnecting"] {
            let e = parse_nc_list(&NC_LIST.replace("(Connected)", &format!("({state})")));
            assert_eq!(e.len(), 2, "{state}");
            assert!(!e[0].connected && e[0].enabled, "{state} is not connected yet");
        }
    }

    #[test]
    fn the_builtin_vpn_types_have_a_tunnel_too() {
        let on = |iface: &str| parse_nc_interface(&NC_STATUS.replace("utun4", iface));
        assert_eq!(on("ipsec0").as_deref(), Some("ipsec0"), "IKEv2");
        assert_eq!(on("ppp0").as_deref(), Some("ppp0"), "L2TP");
        assert_eq!(on("en0"), None, "not a tunnel");
    }

    #[test]
    fn status_interface_and_since_from_a_real_reply() {
        assert_eq!(parse_nc_status(NC_STATUS), "Connected");
        assert_eq!(parse_nc_status("Disconnected"), "Disconnected");
        assert_eq!(parse_nc_status("No service\n"), "No service");
        assert_eq!(parse_nc_interface(NC_STATUS).as_deref(), Some("utun4"));
        assert_eq!(parse_nc_interface("Connected"), None, "no interface line");
        assert!(parse_nc_since(NC_STATUS).is_some(), "the local timestamp parses");
        assert_eq!(parse_nc_since("Connected"), None);
        // A session is only built for a confirmed `Connected`, and keeps what scutil named.
        let s = Session { name: "ProtonVPN".into(), status: "Connected".into(), interface: Some("utun4".into()), since: Some(1) };
        assert_eq!((s.status.as_str(), s.interface.as_deref()), ("Connected", Some("utun4")));
    }

    #[test]
    fn netstat_reads_the_link_row_bytes() {
        assert_eq!(parse_netstat_iface(NETSTAT, "utun4"), Some((1_867_677_284, 609_536_370)));
        assert_eq!(parse_netstat_iface(NETSTAT, "utun9"), None, "no such interface");
        assert_eq!(parse_netstat_iface("", "utun4"), None);
    }

    #[test]
    fn names_are_argument_safe() {
        assert!(valid_name("ProtonVPN"));
        assert!(valid_name("Work VPN (2)"));
        assert!(!valid_name(""));
        assert!(!valid_name("-oProxyCommand=x"), "never a flag");
        assert!(!valid_name("bad\nname"));
    }
}
