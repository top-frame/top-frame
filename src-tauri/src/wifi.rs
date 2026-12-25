//! Wi-Fi details from CoreWLAN (Stats shows the same): radio state, signal, noise, link speed,
//! channel, band and, once Location Services allow it, the network name. Windows and Linux fill the
//! same fields from their own readers (see platform::wifi).

use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    /// The radio is switched on.
    pub on: bool,
    /// `None` until Location Services are granted to this app (see `name_access`).
    pub ssid: Option<String>,
    /// The access point's address, when macOS reports it (also gated by Location Services).
    pub bssid: Option<String>,
    /// Received signal strength in dBm (about -30 great, -90 unusable); 0 when not connected.
    pub rssi: i32,
    pub noise: i32,
    /// Signal-to-noise ratio in dB (`rssi - noise`); 0 when the noise reading is unavailable.
    pub snr: i32,
    /// Link speed in Mbit/s.
    pub tx_rate: f64,
    pub channel: u32,
    /// 2, 5 or 6 (GHz); 0 when unknown.
    pub band: u8,
    /// Active PHY mode: `802.11ax`, `802.11ac`, ... Empty when not associated.
    pub phy: &'static str,
    /// Can the network name be read: `allowed`, `ask` (not decided yet), `denied`, `restricted` (a profile
    /// or parental controls block it, so the user cannot change it), or `off` (Location Services switched
    /// off for the whole Mac). Empty while the name is known.
    pub name_access: &'static str,
}

/// `rssi - noise` in dB; 0 when either reading is missing (CoreWLAN reports 0 for unknown).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn snr_db(rssi: i32, noise: i32) -> i32 {
    if rssi != 0 && noise != 0 {
        rssi - noise
    } else {
        0
    }
}

impl Wifi {
    pub fn connected(&self) -> bool {
        self.on && self.rssi != 0
    }

    /// 0..=4 bars from the signal strength.
    pub fn bars(&self) -> u8 {
        if !self.connected() {
            return 0;
        }
        match self.rssi {
            r if r >= -55 => 4,
            r if r >= -65 => 3,
            r if r >= -75 => 2,
            r if r >= -85 => 1,
            _ => 0,
        }
    }
}

/// The CoreWLAN active PHY mode as the name macOS prints (`802.11ax`). Empty when not associated.
#[cfg(target_os = "macos")]
fn phy_name(m: objc2_core_wlan::CWPHYMode) -> &'static str {
    use objc2_core_wlan::CWPHYMode;
    if m == CWPHYMode::Mode11a {
        "802.11a"
    } else if m == CWPHYMode::Mode11b {
        "802.11b"
    } else if m == CWPHYMode::Mode11g {
        "802.11g"
    } else if m == CWPHYMode::Mode11n {
        "802.11n"
    } else if m == CWPHYMode::Mode11ac {
        "802.11ac"
    } else if m == CWPHYMode::Mode11ax {
        "802.11ax"
    } else if m.0 == 7 {
        // kCWPHYMode11be, macOS 15 and newer (not in the bindings yet).
        "802.11be"
    } else {
        ""
    }
}

/// One entry in the roaming log: the network identity seen at a Unix time.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Roam {
    pub ssid: Option<String>,
    pub bssid: Option<String>,
    pub ts: u64,
    /// `joined` (first seen), `roamed` (same name, new access point) or `changed` (new name).
    pub event: &'static str,
}

/// The last few SSID/BSSID changes, in memory only. Feeds the Wi-Fi popover's roaming list.
#[derive(Default, Clone)]
pub struct RoamLog {
    entries: std::collections::VecDeque<Roam>,
}

impl RoamLog {
    /// How many changes are kept.
    pub const MAX: usize = 20;

    /// Record the current identity; false when nothing was known or nothing changed.
    pub fn observe(&mut self, ssid: Option<&str>, bssid: Option<&str>, now: u64) -> bool {
        if ssid.is_none() && bssid.is_none() {
            return false;
        }
        if let Some(last) = self.entries.back() {
            if last.ssid.as_deref() == ssid && last.bssid.as_deref() == bssid {
                return false;
            }
        }
        let event = match self.entries.back() {
            None => "joined",
            Some(last) if last.ssid.as_deref() == ssid => "roamed",
            Some(_) => "changed",
        };
        if self.entries.len() >= Self::MAX {
            self.entries.pop_front();
        }
        self.entries.push_back(Roam { ssid: ssid.map(str::to_string), bssid: bssid.map(str::to_string), ts: now, event });
        true
    }

    /// Newest first.
    pub fn recent(&self) -> Vec<Roam> {
        self.entries.iter().rev().cloned().collect()
    }
}

/// `location::status()` for the sampler, asked again after half a minute: it is two calls to another process,
/// and the answer changes when someone opens System Settings.
#[cfg(target_os = "macos")]
fn recent_access() -> &'static str {
    static LAST: Mutex<Option<(Instant, &'static str)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match *last {
        Some((at, access)) if at.elapsed() < Duration::from_secs(30) => access,
        _ => last.insert((Instant::now(), location::status())).1,
    }
}

/// `None` only when this Mac has no Wi-Fi hardware.
#[cfg(target_os = "macos")]
pub fn read() -> Option<Wifi> {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2_core_wlan::{CWInterface, CWWiFiClient};
    use std::cell::RefCell;
    thread_local! {
        // One interface object per thread: asking the client for a new one on every read left
        // XPC request objects behind each time.
        static IFACE: RefCell<Option<Retained<CWInterface>>> = const { RefCell::new(None) };
    }
    // Every CoreWLAN getter is an XPC round trip that autoreleases its request objects. The
    // sampler thread has no run loop, so without this pool they were never freed.
    autoreleasepool(|_| {
        IFACE.with(|cell| {
            let mut cell = cell.borrow_mut();
            // SAFETY: plain property reads on CoreWLAN objects.
            unsafe {
                if cell.is_none() {
                    *cell = CWWiFiClient::sharedWiFiClient().interface();
                }
                let iface = cell.as_ref()?;
                if !iface.powerOn() {
                    return Some(Wifi::default());
                }
                let rssi = iface.rssiValue() as i32;
                // rssi 0 means "not associated".
                if rssi == 0 {
                    return Some(Wifi { on: true, ..Wifi::default() });
                }
                let ch = iface.wlanChannel();
                let ssid = iface.ssid().map(|s| s.to_string());
                let noise = iface.noiseMeasurement() as i32;
                let name_access = if ssid.is_some() { "" } else { recent_access() };
                Some(Wifi {
                    on: true,
                    ssid,
                    bssid: iface.bssid().map(|s| s.to_string()),
                    rssi,
                    noise,
                    snr: snr_db(rssi, noise),
                    tx_rate: iface.transmitRate(),
                    channel: ch.as_ref().map_or(0, |c| c.channelNumber() as u32),
                    band: band_of(ch.map(|c| c.channelBand())),
                    phy: phy_name(iface.activePHYMode()),
                    name_access,
                })
            }
        })
    })
}

#[cfg(not(target_os = "macos"))]
pub fn read() -> Option<Wifi> {
    crate::platform::wifi::read()
}

/// One network a scan found. `ssid` is `None` when macOS withholds the name: a hidden network, or
/// Location Services not allowed for Top Frame.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Neighbour {
    pub ssid: Option<String>,
    pub rssi: i32,
    pub channel: u32,
    /// 2, 5 or 6 (GHz); 0 when unknown.
    pub band: u8,
    /// `Open`, `WEP`, `WPA`, `WPA2`, `WPA3`, `WPA2/WPA3`, `Enterprise` or `Unknown`.
    pub security: &'static str,
    /// The network this Mac is joined to.
    pub joined: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Scan {
    /// Unix seconds when the scan ran.
    pub at: u64,
    /// As `Wifi::name_access`: explains missing names.
    pub name_access: &'static str,
    /// Strongest signal first.
    pub networks: Vec<Neighbour>,
    /// Networks per channel, for the channels that have any.
    pub channels: Vec<ChannelLoad>,
    /// The least used channels of 2.4 GHz and then 5 GHz.
    pub least: Vec<ChannelLoad>,
}

/// How many nearby networks sit on one channel of one band.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChannelLoad {
    pub band: u8,
    pub channel: u32,
    pub count: u32,
}

/// Networks per channel, ordered by band then channel. Only channels with a network are listed.
pub fn channel_load(nets: &[Neighbour]) -> Vec<ChannelLoad> {
    let mut out: Vec<ChannelLoad> = Vec::new();
    for n in nets {
        match out.iter_mut().find(|c| c.band == n.band && c.channel == n.channel) {
            Some(c) => c.count += 1,
            None => out.push(ChannelLoad { band: n.band, channel: n.channel, count: 1 }),
        }
    }
    out.sort_by_key(|c| (c.band, c.channel));
    out
}

/// The `take` least crowded channels of `band`, among the ones a router is normally set to (1, 6
/// and 11 at 2.4 GHz; the common 5 GHz ones). Fewest networks first, lower channel on a tie.
pub fn least_crowded(nets: &[Neighbour], band: u8, take: usize) -> Vec<ChannelLoad> {
    let usual: &[u32] = match band {
        2 => &[1, 6, 11],
        5 => &[36, 40, 44, 48, 149, 153, 157, 161, 165],
        _ => &[],
    };
    let mut out: Vec<ChannelLoad> = usual
        .iter()
        .map(|&channel| ChannelLoad { band, channel, count: nets.iter().filter(|n| n.band == band && n.channel == channel).count() as u32 })
        .collect();
    out.sort_by_key(|c| (c.count, c.channel));
    out.truncate(take);
    out
}

/// A successful scan is handed back for this long, so repeated presses do not scan again.
pub const SCAN_REUSE: Duration = Duration::from_secs(60);

pub fn reusable(age: Duration) -> bool {
    age < SCAN_REUSE
}

/// Strongest signal first; equal signals are ordered by name.
pub fn sort_by_signal(nets: &mut [Neighbour]) {
    nets.sort_by(|a, b| b.rssi.cmp(&a.rssi).then_with(|| a.ssid.cmp(&b.ssid)));
}

static LAST_SCAN: Mutex<Option<(Instant, Scan)>> = Mutex::new(None);

/// One Wi-Fi scan, started by the dashboard's button only (never by the sampler). It blocks while
/// the scan runs, so call it off the async workers. A press within `SCAN_REUSE` of a good scan gets
/// that scan; a failed scan is not kept. The lock is held during a scan, so a second press waits
/// for it and then gets its result.
pub fn scan() -> Result<Scan, String> {
    let mut last = LAST_SCAN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, s)) = last.as_ref() {
        if reusable(at.elapsed()) {
            return Ok(s.clone());
        }
    }
    let s = scan_now()?;
    *last = Some((Instant::now(), s.clone()));
    Ok(s)
}

/// The scan as the dashboard shows it: strongest first, with how crowded the channels are.
fn report(mut networks: Vec<Neighbour>) -> Scan {
    sort_by_signal(&mut networks);
    let channels = channel_load(&networks);
    let least = [2, 5].into_iter().flat_map(|b| least_crowded(&networks, b, 3)).collect();
    Scan { at: crate::history::unix_now(), name_access: location::status(), networks, channels, least }
}

#[cfg(target_os = "macos")]
fn scan_now() -> Result<Scan, String> {
    use objc2::rc::autoreleasepool;
    use objc2_core_wlan::CWWiFiClient;
    // Every CoreWLAN call here is an XPC round trip; the pool frees what each one autoreleases.
    autoreleasepool(|_| unsafe {
        let iface = CWWiFiClient::sharedWiFiClient().interface().ok_or("This Mac has no Wi-Fi interface")?;
        if !iface.powerOn() {
            return Err("Wi-Fi is off. Switch it on to scan.".to_string());
        }
        let joined = iface.ssid().map(|s| s.to_string());
        let found = iface.scanForNetworksWithName_error(None).map_err(|e| e.localizedDescription().to_string())?;
        let networks: Vec<Neighbour> = found
            .iter()
            .map(|n| {
                let ssid = n.ssid().map(|s| s.to_string());
                let ch = n.wlanChannel();
                Neighbour {
                    joined: ssid.is_some() && ssid == joined,
                    rssi: n.rssiValue() as i32,
                    channel: ch.as_ref().map_or(0, |c| c.channelNumber() as u32),
                    band: band_of(ch.map(|c| c.channelBand())),
                    security: security_of(&n),
                    ssid,
                }
            })
            .collect();
        Ok(report(networks))
    })
}

#[cfg(not(target_os = "macos"))]
fn scan_now() -> Result<Scan, String> {
    crate::platform::wifi::scan().map(report)
}

#[cfg(target_os = "macos")]
fn band_of(band: Option<objc2_core_wlan::CWChannelBand>) -> u8 {
    use objc2_core_wlan::CWChannelBand;
    match band {
        Some(CWChannelBand::Band2GHz) => 2,
        Some(CWChannelBand::Band5GHz) => 5,
        Some(CWChannelBand::Band6GHz) => 6,
        _ => 0,
    }
}

/// The security kind a scan result reports. `supportsSecurity(WPA3Transition)` is true for plain
/// WPA2 networks, so it is not used: WPA3 is read from WPA3Personal, checked before WPA2 because a
/// WPA2/WPA3 network also supports WPA2.
#[cfg(target_os = "macos")]
fn security_of(n: &objc2_core_wlan::CWNetwork) -> &'static str {
    use objc2_core_wlan::CWSecurity as S;
    // SAFETY: plain capability queries on a scan result.
    let has = |k: S| unsafe { n.supportsSecurity(k) };
    if has(S::WPA3Personal) {
        return if has(S::WPA2Personal) { "WPA2/WPA3" } else { "WPA3" };
    }
    if has(S::WPA2Personal) {
        "WPA2"
    } else if has(S::WPAPersonal) {
        "WPA"
    } else if has(S::WEP) {
        "WEP"
    } else if has(S::WPA2Enterprise) || has(S::WPAEnterprise) || has(S::WPA3Enterprise) {
        "Enterprise"
    } else if has(S::None) {
        "Open"
    } else {
        "Unknown"
    }
}

/// `CLAuthorizationStatus` (the raw value) to `name_access`. 1 is restricted: a profile or parental
/// controls block it, so the user cannot change it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn authorization(st: i32) -> &'static str {
    match st {
        0 => "ask",
        1 => "restricted",
        3 | 4 => "allowed",
        _ => "denied",
    }
}

/// macOS only tells apps the Wi-Fi network name when Location Services allow it, and an app
/// only shows up in that list after it asked once.
#[cfg(target_os = "macos")]
pub mod location {
    use objc2::{
        msg_send,
        runtime::{AnyClass, AnyObject, Bool},
    };
    use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

    #[link(name = "CoreLocation", kind = "framework")]
    extern "C" {}

    /// Privacy & Security › Location Services.
    pub const SETTINGS_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_LocationServices";

    fn class() -> Option<&'static AnyClass> {
        AnyClass::get(c"CLLocationManager")
    }

    /// `allowed`, `ask`, `denied` or `off`. Not on the main thread: CoreLocation warns that
    /// `locationServicesEnabled` can stall it.
    pub fn status() -> &'static str {
        let Some(cls) = class() else { return "off" };
        // SAFETY: documented CLLocationManager class methods without arguments.
        let (enabled, st): (Bool, i32) = unsafe { (msg_send![cls, locationServicesEnabled], msg_send![cls, authorizationStatus]) };
        if !enabled.as_bool() {
            return "off";
        }
        super::authorization(st)
    }

    /// Shows the system's permission prompt (main thread). The manager has to outlive the
    /// prompt, so the one we make is kept for the life of the process.
    pub fn request() {
        static MGR: AtomicPtr<AnyObject> = AtomicPtr::new(std::ptr::null_mut());
        let Some(cls) = class() else { return };
        // SAFETY: main thread; `new` returns a +1 object that is deliberately never released;
        // requestWhenInUseAuthorization is a documented instance method (macOS 10.15+).
        unsafe {
            let mut m = MGR.load(Relaxed);
            if m.is_null() {
                m = msg_send![cls, new];
                MGR.store(m, Relaxed);
            }
            if !m.is_null() {
                let _: () = msg_send![m, requestWhenInUseAuthorization];
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub mod location {
    pub const SETTINGS_URL: &str = if cfg!(windows) { "ms-settings:privacy-location" } else { "" };
    /// The name needs no permission on Linux, and on Windows it is read a way that needs none.
    pub fn status() -> &'static str {
        "allowed"
    }
    pub fn request() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_authorization_keeps_restricted_apart_from_denied() {
        // Values of CLAuthorizationStatus: 0 not determined, 1 restricted, 2 denied, 3 and 4 allowed.
        let st = authorization;
        assert_eq!((st(0), st(1), st(2), st(3), st(4)), ("ask", "restricted", "denied", "allowed", "allowed"));
    }

    #[test]
    fn networks_sort_by_signal_then_name() {
        let n = |ssid: Option<&str>, rssi| Neighbour {
            ssid: ssid.map(String::from),
            rssi,
            channel: 1,
            band: 2,
            security: "WPA2",
            joined: false,
        };
        let mut v = vec![n(Some("b"), -70), n(None, -40), n(Some("a"), -70), n(Some("c"), -50)];
        sort_by_signal(&mut v);
        let order: Vec<_> = v.iter().map(|x| (x.ssid.clone(), x.rssi)).collect();
        assert_eq!(order, vec![(None, -40), (Some("c".into()), -50), (Some("a".into()), -70), (Some("b".into()), -70)]);
    }

    /// Manual check on a Mac with Wi-Fi on: `cargo test scan_this_mac -- --ignored --nocapture`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn scan_this_mac() {
        let s = scan().expect("scan");
        println!("name access: {}", s.name_access);
        for n in &s.networks {
            println!("{n:?}");
        }
    }

    #[test]
    fn channel_counts_and_least_crowded_channels() {
        let n = |band, channel| Neighbour { ssid: None, rssi: -60, channel, band, security: "WPA2", joined: false };
        let nets = [n(2, 1), n(2, 1), n(2, 6), n(5, 149)];
        let pairs = |v: Vec<ChannelLoad>| v.iter().map(|c| (c.band, c.channel, c.count)).collect::<Vec<_>>();
        assert_eq!(pairs(channel_load(&nets)), vec![(2, 1, 2), (2, 6, 1), (5, 149, 1)]);
        // 11 has no network at all, so it comes first; ties keep the lower channel.
        assert_eq!(pairs(least_crowded(&nets, 2, 3)), vec![(2, 11, 0), (2, 6, 1), (2, 1, 2)]);
        assert_eq!(pairs(least_crowded(&nets, 5, 2)), vec![(5, 36, 0), (5, 40, 0)]);
        assert!(least_crowded(&nets, 6, 3).is_empty(), "no channel list for 6 GHz yet");
    }

    #[test]
    fn a_good_scan_is_reused_for_a_minute() {
        assert!(reusable(Duration::from_secs(0)));
        assert!(reusable(Duration::from_secs(59)));
        assert!(!reusable(Duration::from_secs(60)));
    }

    #[test]
    fn snr_is_rssi_minus_noise_or_unknown() {
        assert_eq!(snr_db(-70, -90), 20);
        assert_eq!(snr_db(-70, -75), 5);
        assert_eq!(snr_db(-70, 0), 0, "no noise reading");
        assert_eq!(snr_db(0, -90), 0, "not associated");
    }

    #[test]
    fn signal_bars() {
        let w = |rssi| Wifi { on: true, rssi, ..Default::default() };
        assert_eq!(w(-40).bars(), 4);
        assert_eq!(w(-60).bars(), 3);
        assert_eq!(w(-70).bars(), 2);
        assert_eq!(w(-80).bars(), 1);
        assert_eq!(w(-95).bars(), 0);
        // on but not connected, and off
        assert_eq!(w(0).bars(), 0);
        assert_eq!(Wifi::default().bars(), 0);
        // not associated: nothing is invented
        assert_eq!(Wifi::default().phy, "");
        assert_eq!(Wifi::default().bssid, None);
    }

    #[test]
    fn roam_log_keeps_the_last_changes_newest_first() {
        let mut log = RoamLog::default();
        assert!(!log.observe(None, None, 1), "nothing known, nothing logged");
        assert!(log.observe(Some("Home"), Some("aa:bb:cc:00:00:01"), 10));
        assert!(!log.observe(Some("Home"), Some("aa:bb:cc:00:00:01"), 11), "unchanged");
        assert!(log.observe(Some("Home"), Some("aa:bb:cc:00:00:02"), 12), "same name, new AP");
        assert!(log.observe(Some("Cafe"), Some("aa:bb:cc:00:00:03"), 13), "new name");
        let r = log.recent();
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].event, "changed");
        assert_eq!(r[0].ssid.as_deref(), Some("Cafe"));
        assert_eq!(r[1].event, "roamed");
        assert_eq!(r[2].event, "joined");
        // Bounded.
        let mut log = RoamLog::default();
        for i in 0..(RoamLog::MAX as u64 + 5) {
            log.observe(Some(&format!("net{i}")), None, i);
        }
        assert_eq!(log.recent().len(), RoamLog::MAX);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn phy_modes_are_named_like_macos() {
        use objc2_core_wlan::CWPHYMode;
        assert_eq!(phy_name(CWPHYMode::Mode11ax), "802.11ax");
        assert_eq!(phy_name(CWPHYMode::Mode11ac), "802.11ac");
        assert_eq!(phy_name(CWPHYMode::ModeNone), "", "not associated");
    }
}
