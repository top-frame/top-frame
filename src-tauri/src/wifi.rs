//! Wi-Fi details from CoreWLAN (Stats shows the same): radio state, signal, noise, link speed,
//! channel, band and, once Location Services allow it, the network name. macOS only.

use serde::Serialize;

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
    /// Can the network name be read: `allowed`, `ask` (not decided yet), `denied`, or `off`
    /// (Location Services switched off for the whole Mac). Empty while the name is known.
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

/// `None` only when this Mac has no Wi-Fi hardware.
#[cfg(target_os = "macos")]
pub fn read() -> Option<Wifi> {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2_core_wlan::{CWChannelBand, CWInterface, CWWiFiClient};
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
                let name_access = if ssid.is_some() { "" } else { location::status() };
                Some(Wifi {
                    on: true,
                    ssid,
                    bssid: iface.bssid().map(|s| s.to_string()),
                    rssi,
                    noise,
                    snr: snr_db(rssi, noise),
                    tx_rate: iface.transmitRate(),
                    channel: ch.as_ref().map_or(0, |c| c.channelNumber() as u32),
                    band: match ch.map(|c| c.channelBand()) {
                        Some(CWChannelBand::Band2GHz) => 2,
                        Some(CWChannelBand::Band5GHz) => 5,
                        Some(CWChannelBand::Band6GHz) => 6,
                        _ => 0,
                    },
                    phy: phy_name(iface.activePHYMode()),
                    name_access,
                })
            }
        })
    })
}

#[cfg(not(target_os = "macos"))]
pub fn read() -> Option<Wifi> {
    None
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
    pub const SETTINGS_URL: &str = "";
    pub fn status() -> &'static str {
        "off"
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
