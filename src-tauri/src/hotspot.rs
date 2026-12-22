//! Phone hotspot statistics: while the Mac is connected to an iPhone or iPad Personal Hotspot
//! (Wi-Fi or USB), count the data it carries, how fast, and the Mac battery drain alongside it.
//!
//! Apple's Personal Hotspot always hands the Mac an address in 172.20.10.0/28 (gateway
//! 172.20.10.1), on Wi-Fi and over USB alike; that address range is what tells a hotspot apart
//! from a home router. The counters start the first time the connection is seen, so they are the
//! usage since then, never a guessed bill.

use crate::{iokit::Battery, stats::Iface};
use serde::Serialize;

/// A Personal Hotspot the Mac's internet runs over, and what has crossed it since Top Frame saw it.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub iface: String,
    pub ip: String,
    /// Unix time the connection was first seen; the byte counters start there.
    pub since: u64,
    /// Bytes received and sent on the hotspot interface since `since`.
    pub down: u64,
    pub up: u64,
    /// Bytes per second on the hotspot interface right now.
    pub rate_down: f64,
    pub rate_up: f64,
    /// Average battery discharge power while on the hotspot, watts (only samples on battery count).
    pub drain_w: Option<f32>,
}

/// Whether an IPv4 address is a client address of an Apple Personal Hotspot: 172.20.10.2–14
/// inside 172.20.10.0/28. `.1` is the iPhone itself and `.15` the broadcast address.
pub fn is_hotspot_ip(ip: &str) -> bool {
    let mut octets = ip.split('.');
    let (Some(a), Some(b), Some(c), Some(d), None) = (octets.next(), octets.next(), octets.next(), octets.next(), octets.next()) else {
        return false;
    };
    let Ok(last) = d.parse::<u8>() else { return false };
    a == "172" && b == "20" && c == "10" && (2..=14).contains(&last)
}

/// The hotspot session across ticks: which interface carries it, since when, and the totals.
#[derive(Default)]
pub struct Tracker {
    iface: Option<String>,
    ip: String,
    since: u64,
    down: u64,
    up: u64,
    drain_w: f64,
    drain_n: u32,
}

impl Tracker {
    /// One tick. `per_iface` is the tick's (name, received, sent) byte deltas, `dt` their period.
    /// `None` while there is no hotspot; the session ends and the next one starts from zero.
    pub fn observe(
        &mut self,
        now: u64,
        ifaces: &[Iface],
        per_iface: &[(String, u64, u64)],
        dt: f64,
        battery: Option<&Battery>,
    ) -> Option<Reading> {
        let found = ifaces.iter().find_map(|i| i.ips.iter().find(|ip| is_hotspot_ip(ip)).map(|ip| (i.name.clone(), ip.clone())));
        let Some((iface, ip)) = found else {
            *self = Self::default();
            return None;
        };
        if self.iface.as_deref() != Some(iface.as_str()) || self.ip != ip {
            *self = Self { iface: Some(iface.clone()), ip: ip.clone(), since: now, ..Self::default() };
        }
        let (mut down, mut up) = (0u64, 0u64);
        if let Some((_, rx, tx)) = per_iface.iter().find(|(n, _, _)| n == &iface) {
            (down, up) = (*rx, *tx);
        }
        self.down = self.down.saturating_add(down);
        self.up = self.up.saturating_add(up);
        if let Some(b) = battery {
            if !b.on_ac {
                if let Some(w) = b.watts.filter(|w| w.is_finite() && *w >= 0.0) {
                    self.drain_w += f64::from(w);
                    self.drain_n += 1;
                }
            }
        }
        let dt = dt.max(0.05);
        Some(Reading {
            iface,
            ip,
            since: self.since,
            down: self.down,
            up: self.up,
            rate_down: down as f64 / dt,
            rate_up: up as f64 / dt,
            drain_w: (self.drain_n > 0).then(|| (self.drain_w / f64::from(self.drain_n)) as f32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(name: &str, ip: &str) -> Iface {
        Iface { name: name.into(), ips: vec![ip.into()], mtu: None }
    }

    fn battery(on_ac: bool, watts: Option<f32>) -> Battery {
        Battery { percent: 60.0, on_ac, watts, ..Battery::default() }
    }

    #[test]
    fn only_apples_personal_hotspot_client_addresses_count() {
        assert!(is_hotspot_ip("172.20.10.2"));
        assert!(is_hotspot_ip("172.20.10.14"));
        assert!(!is_hotspot_ip("172.20.10.1"), "the iPhone's own gateway address");
        assert!(!is_hotspot_ip("172.20.10.15"), "the broadcast address");
        assert!(!is_hotspot_ip("172.20.10.20"));
        assert!(!is_hotspot_ip("192.168.1.24"));
        assert!(!is_hotspot_ip("172.20.10"), "not an address");
        assert!(!is_hotspot_ip("172.20.10.2.1"));
        assert!(!is_hotspot_ip("172.20.10.x"));
    }

    #[test]
    fn a_session_starts_at_zero_and_adds_each_tick() {
        let mut t = Tracker::default();
        let w = vec![iface("en0", "172.20.10.2")];
        let r = t.observe(1000, &w, &[("en0".into(), 500, 100)], 2.0, Some(&battery(false, Some(6.0)))).unwrap();
        assert_eq!((r.iface.as_str(), r.ip.as_str(), r.since, r.down, r.up), ("en0", "172.20.10.2", 1000, 500, 100));
        assert_eq!((r.rate_down, r.rate_up), (250.0, 50.0));
        assert_eq!(r.drain_w, Some(6.0));
        let r = t.observe(1002, &w, &[("en0".into(), 1500, 300)], 2.0, Some(&battery(false, Some(7.0)))).unwrap();
        assert_eq!((r.since, r.down, r.up), (1000, 2000, 400), "totals add up; the start time stays");
        assert_eq!(r.drain_w, Some(6.5), "the drain is the average of the on-battery samples");
        // Plugged in: the drain average only holds the samples taken on battery.
        let r = t.observe(1004, &w, &[], 2.0, Some(&battery(true, Some(20.0)))).unwrap();
        assert_eq!(r.drain_w, Some(6.5));
    }

    #[test]
    fn leaving_the_hotspot_ends_the_session() {
        let mut t = Tracker::default();
        assert_eq!(t.observe(1000, &[iface("en0", "192.168.1.24")], &[], 1.0, None), None, "not a hotspot");
        let w = vec![iface("en0", "172.20.10.2")];
        let r = t.observe(1010, &w, &[("en0".into(), 800, 200)], 1.0, None).unwrap();
        assert_eq!((r.since, r.down, r.up, r.drain_w), (1010, 800, 200, None));
        assert_eq!(t.observe(1020, &[], &[], 1.0, None), None);
        let r = t.observe(1030, &w, &[("en0".into(), 10, 5)], 1.0, None).unwrap();
        assert_eq!((r.since, r.down, r.up), (1030, 10, 5), "a new session starts from zero");
    }

    #[test]
    fn another_hotspot_interface_is_another_session() {
        let mut t = Tracker::default();
        let wifi = vec![iface("en0", "172.20.10.2")];
        let usb = vec![iface("en5", "172.20.10.3")];
        t.observe(1000, &wifi, &[("en0".into(), 900, 300)], 1.0, None).unwrap();
        let r = t.observe(1010, &usb, &[("en5".into(), 70, 30)], 1.0, None).unwrap();
        assert_eq!((r.iface.as_str(), r.ip.as_str(), r.since, r.down, r.up), ("en5", "172.20.10.3", 1010, 70, 30));
    }
}
