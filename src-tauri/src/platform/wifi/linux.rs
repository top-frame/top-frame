//! Linux: the interface and its radio switch from `/sys/class/net`, the connection from `iw`, or from
//! NetworkManager's `nmcli` where `iw` is not installed. Nearby networks come from `nmcli`.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use super::channel_of;
use crate::{
    tools,
    wifi::{Neighbour, Wifi},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

/// A program on the PATH, or in the system folders Debian leaves off a user's PATH (`iw` is there).
fn program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(["/usr/sbin", "/sbin"].map(PathBuf::from)).map(|dir| dir.join(name)).find(|file| file.is_file())
}

/// The first Wi-Fi interface under a `/sys/class/net` root, and whether its radio is on: neither switched
/// off by software (flight mode) nor by a key or a slider.
fn interface(root: &Path) -> Option<(String, bool)> {
    let mut names: Vec<String> = fs::read_dir(root).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    names.sort();
    let name = names.into_iter().find(|n| root.join(n).join("phy80211").exists() || root.join(n).join("wireless").exists())?;
    let blocked = |dir: PathBuf| ["soft", "hard"].iter().any(|f| fs::read_to_string(dir.join(f)).is_ok_and(|v| v.trim() == "1"));
    let off = fs::read_dir(root.join(&name).join("phy80211"))
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("rfkill") && blocked(e.path())))
        .unwrap_or(false);
    Some((name, !off))
}

/// `iw` writes the bytes of a name it cannot print as `\x..`: every letter outside ASCII, and spaces at the ends.
fn unescape(name: &str) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(name.len());
    let mut rest = name;
    while let Some(c) = rest.chars().next() {
        let byte = rest.strip_prefix("\\x").and_then(|r| r.get(..2)).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        let used = match byte {
            Some(b) => {
                out.push(b);
                4
            }
            None => {
                out.extend_from_slice(&rest.as_bytes()[..c.len_utf8()]);
                c.len_utf8()
            }
        };
        rest = &rest[used..];
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `iw dev <interface> link`. `None` when it is not that report; a radio without a connection reads as such.
fn parse_iw_link(out: &str) -> Option<Wifi> {
    if out.trim_start().starts_with("Not connected") {
        return Some(Wifi { on: true, name_access: "allowed", ..Default::default() });
    }
    let bssid = out.trim_start().strip_prefix("Connected to ")?.split_whitespace().next()?.to_string();
    let field = |name: &str| out.lines().find_map(|l| l.trim_start().strip_prefix(name)).map(str::trim);
    let first = |name: &str| field(name)?.split_whitespace().next()?.parse::<f64>().ok();
    let rate = field("tx bitrate:").unwrap_or("");
    let (channel, band) = channel_of(first("freq:").unwrap_or(0.0) as u32);
    let ssid = field("SSID:").map(unescape).filter(|s| !s.is_empty());
    Some(Wifi {
        on: true,
        name_access: if ssid.is_some() { "" } else { "allowed" },
        ssid,
        bssid: Some(bssid),
        rssi: first("signal:").unwrap_or(0.0) as i32,
        tx_rate: first("tx bitrate:").unwrap_or(0.0),
        channel,
        band,
        // The kind of modulation names the generation; an old network's bare number does not.
        phy: [("EHT-", "802.11be"), ("HE-", "802.11ax"), ("VHT-", "802.11ac"), ("MCS", "802.11n")]
            .iter()
            .find(|(mark, _)| rate.contains(mark))
            .map_or("", |(_, name)| name),
        ..Default::default()
    })
}

/// One line of `nmcli -t`: fields split at `:`, with `\:` and `\\` standing for the characters themselves.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        let c = match c {
            ':' => {
                out.push(String::new());
                continue;
            }
            '\\' => chars.next().unwrap_or('\\'),
            c => c,
        };
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// NetworkManager gives the signal in percent: 100 at -40 dBm, 0 at -100 dBm.
fn dbm(percent: i32) -> i32 {
    -40 - (100 - percent.clamp(0, 100)) * 60 / 100
}

/// `SECURITY` as nmcli writes it: `WPA2`, `WPA1 WPA2`, `WPA2 WPA3`, `WPA2 802.1X`, `WEP`, or nothing.
fn security(text: &str) -> &'static str {
    let has = |kind: &str| text.split_whitespace().any(|w| w == kind);
    match () {
        () if has("802.1X") => "Enterprise",
        () if has("WPA2") && has("WPA3") => "WPA2/WPA3",
        () if has("WPA3") => "WPA3",
        () if has("WPA2") => "WPA2",
        () if has("WPA1") || has("WPA") => "WPA",
        () if has("WEP") => "WEP",
        () if text.trim().is_empty() || text.trim() == "--" => "Open",
        () => "Unknown",
    }
}

const FIELDS: &str = "IN-USE,BSSID,SSID,FREQ,RATE,SIGNAL,SECURITY";

/// The rows of `nmcli -t -f <FIELDS> device wifi list`, each with its address and link speed.
fn parse_nmcli(out: &str) -> Vec<(Neighbour, String, f64)> {
    let number = |s: &str| s.split_whitespace().next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
    out.lines()
        .filter_map(|line| {
            let f = fields(line);
            let [used, bssid, ssid, freq, rate, signal, sec] = f.as_slice() else { return None };
            let (channel, band) = channel_of(number(freq) as u32);
            let n = Neighbour {
                ssid: Some(ssid.clone()).filter(|s| !s.is_empty()),
                rssi: dbm(signal.parse().ok()?),
                channel,
                band,
                security: security(sec),
                joined: used.trim() == "*",
            };
            Some((n, bssid.clone(), number(rate)))
        })
        .collect()
}

fn nmcli_list(iface: &str, rescan: &str, secs: u64) -> Option<String> {
    let nmcli = program("nmcli")?;
    tools::run_ok(nmcli.to_str()?, &["-t", "-f", FIELDS, "device", "wifi", "list", "ifname", iface, "--rescan", rescan], secs)
}

fn read_now() -> Option<Wifi> {
    let (iface, on) = interface(Path::new("/sys/class/net"))?;
    if !on {
        return Some(Wifi::default());
    }
    if let Some(w) = program("iw").and_then(|iw| tools::run_ok(iw.to_str()?, &["dev", &iface, "link"], 2)).and_then(|o| parse_iw_link(&o)) {
        return Some(w);
    }
    let rows = parse_nmcli(&nmcli_list(&iface, "no", 3)?);
    let joined = rows.into_iter().find(|(n, ..)| n.joined);
    Some(joined.map_or(Wifi { on: true, name_access: "allowed", ..Default::default() }, |(n, bssid, rate)| Wifi {
        on: true,
        name_access: if n.ssid.is_some() { "" } else { "allowed" },
        ssid: n.ssid,
        bssid: Some(bssid),
        rssi: n.rssi,
        tx_rate: rate,
        channel: n.channel,
        band: n.band,
        ..Default::default()
    }))
}

/// Each reading starts a program, so one is used for five seconds.
pub fn read() -> Option<Wifi> {
    static LAST: Mutex<Option<(Instant, Option<Wifi>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, w)) = last.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(5)) {
        return w.clone();
    }
    let w = read_now();
    *last = Some((Instant::now(), w.clone()));
    w
}

pub fn readable() -> bool {
    interface(Path::new("/sys/class/net")).is_none() || program("iw").is_some() || program("nmcli").is_some()
}

pub fn scan() -> Result<Vec<Neighbour>, String> {
    let (iface, on) = interface(Path::new("/sys/class/net")).ok_or("This computer has no Wi-Fi interface")?;
    if !on {
        return Err("Wi-Fi is off. Switch it on to scan.".into());
    }
    if program("nmcli").is_none() {
        return Err("Scanning needs NetworkManager (the nmcli command)".into());
    }
    let out = nmcli_list(&iface, "yes", 20).ok_or("NetworkManager did not scan. Try again in a few seconds.")?;
    Ok(parse_nmcli(&out).into_iter().map(|(n, ..)| n).collect())
}

/// Switches the radio through NetworkManager.
pub fn switch(on: bool) -> Result<(), String> {
    let nmcli = program("nmcli").ok_or("could not switch Wi-Fi: NetworkManager (the nmcli command) is not installed")?;
    let run = tools::run_ran(&nmcli.to_string_lossy(), &["radio", "wifi", if on { "on" } else { "off" }], 5)
        .ok_or("could not switch Wi-Fi: nmcli did not start")?;
    if run.code == Some(0) {
        return Ok(());
    }
    Err(format!("could not switch Wi-Fi: {}", tools::last_line(&run.stderr).unwrap_or("NetworkManager refused")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "Connected to 04:18:d6:aa:bb:cc (on wlp3s0)\n\tSSID: Caf\\xc3\\xa9 5G\n\tfreq: 5180.0\n\tRX: 38020 bytes (162 packets)\n\tTX: 25322 bytes (152 packets)\n\tsignal: -52 dBm\n\trx bitrate: 1200.9 MBit/s 80MHz HE-MCS 11 HE-NSS 2 HE-GI 0 HE-DCM 0\n\ttx bitrate: 1080.6 MBit/s 80MHz HE-MCS 10 HE-NSS 2 HE-GI 0 HE-DCM 0\n\tbss flags:\tshort-slot-time\n\tdtim period:\t1\n\tbeacon int:\t100\n";

    #[test]
    fn a_connection_is_read_from_iw() {
        let w = parse_iw_link(LINK).unwrap();
        assert_eq!((w.ssid.as_deref(), w.bssid.as_deref()), (Some("Café 5G"), Some("04:18:d6:aa:bb:cc")));
        assert_eq!((w.rssi, w.channel, w.band, w.phy, w.tx_rate), (-52, 36, 5, "802.11ax", 1080.6));
        assert_eq!((w.on, w.bars(), w.name_access), (true, 4, ""));
        // Older versions print whole megahertz, and an old network no modulation index.
        let old = LINK.replace("5180.0", "2437").replace("1080.6 MBit/s 80MHz HE-MCS 10 HE-NSS 2 HE-GI 0 HE-DCM 0", "54.0 MBit/s");
        let w = parse_iw_link(&old).unwrap();
        assert_eq!((w.channel, w.band, w.phy, w.tx_rate), (6, 2, "", 54.0));
        for (rate, phy) in [
            ("780.0 MBit/s VHT-MCS 8 80MHz VHT-NSS 2", "802.11ac"),
            ("52.0 MBit/s MCS 11", "802.11n"),
            ("2882.4 MBit/s 160MHz EHT-MCS 13 EHT-NSS 2", "802.11be"),
        ] {
            assert_eq!(parse_iw_link(&LINK.replace("1080.6 MBit/s 80MHz HE-MCS 10 HE-NSS 2 HE-GI 0 HE-DCM 0", rate)).unwrap().phy, phy);
        }
    }

    #[test]
    fn a_radio_without_a_connection_is_on_and_not_connected() {
        let w = parse_iw_link("Not connected.\n").unwrap();
        assert!(w.on && !w.connected());
        assert_eq!(parse_iw_link("nl80211 not found.\n"), None);
        assert_eq!(parse_iw_link(""), None);
    }

    #[test]
    fn names_iw_cannot_print_are_restored() {
        assert_eq!(unescape("\\x20Lab\\x20"), " Lab ");
        assert_eq!(unescape("a\\xzz"), "a\\xzz");
        assert_eq!(unescape("C:\\x5cnet"), "C:\\net");
        assert_eq!(unescape("naïve\\x"), "naïve\\x");
    }

    #[test]
    fn networks_are_read_from_nmcli() {
        let out = "*:04\\:18\\:D6\\:AA\\:BB\\:CC:Home\\: up\\\\stairs:5180 MHz:540 Mbit/s:80:WPA2 WPA3\n \
                   :04\\:18\\:D6\\:AA\\:BB\\:CD::2412 MHz:130 Mbit/s:35:WPA1 WPA2\n \
                   :04\\:18\\:D6\\:AA\\:BB\\:CE:Uni:6135 MHz:1201 Mbit/s:50:WPA3 802.1X\n \
                   :04\\:18\\:D6\\:AA\\:BB\\:CF:Guest:2437 MHz:54 Mbit/s:100:\nnot a row\n";
        let rows = parse_nmcli(out);
        assert_eq!(rows.len(), 4);
        let (n, bssid, rate) = &rows[0];
        assert_eq!((n.ssid.as_deref(), n.joined, bssid.as_str(), *rate), (Some("Home: up\\stairs"), true, "04:18:D6:AA:BB:CC", 540.0));
        assert_eq!((n.channel, n.band, n.rssi, n.security), (36, 5, -52, "WPA2/WPA3"));
        assert_eq!((rows[1].0.ssid.as_deref(), rows[1].0.joined, rows[1].0.security, rows[1].0.rssi), (None, false, "WPA2", -79));
        assert_eq!((rows[2].0.security, rows[2].0.channel, rows[2].0.band), ("Enterprise", 37, 6));
        assert_eq!((rows[3].0.security, rows[3].0.rssi), ("Open", -40));
    }

    #[test]
    fn the_interface_and_its_switch_are_found() {
        let root = std::env::temp_dir().join(format!("topframe-wifi-{}", std::process::id()));
        fs::create_dir_all(root.join("eth0")).unwrap();
        assert_eq!(interface(&root), None);
        let rfkill = root.join("wlp3s0/phy80211/rfkill0");
        fs::create_dir_all(&rfkill).unwrap();
        fs::write(rfkill.join("soft"), "0\n").unwrap();
        fs::write(rfkill.join("hard"), "0\n").unwrap();
        assert_eq!(interface(&root), Some(("wlp3s0".into(), true)));
        fs::write(rfkill.join("soft"), "1\n").unwrap();
        assert_eq!(interface(&root), Some(("wlp3s0".into(), false)));
        fs::remove_dir_all(&root).unwrap();
    }
}
