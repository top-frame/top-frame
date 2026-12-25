//! What brings hidden icons back without a click: the battery or Wi-Fi icon while it matters, a Live Activity that
//! runs, an icon shown on its own, and a display where every icon stays. The settings are never changed by any of
//! it: `apply` gives the rules that hold right now.

use crate::{iokit::Battery, settings::HideSettings, stats::Iface};
use std::{
    sync::{atomic::AtomicBool, atomic::Ordering::Relaxed, Mutex},
    time::{Duration, Instant},
};

/// macOS's numbers for its own items (see `hide::ALL_SYSTEM_ITEMS`).
const BATTERY: i32 = 0;
const WIFI: i32 = 6;

/// When the battery icon comes back (`hide.when_battery`); empty never.
pub const BATTERY_RULES: [&str; 6] = ["battery", "below20", "below30", "below40", "charging", "charging_or_low"];
/// When the Wi-Fi icon comes back (`hide.when_wifi`); empty never.
pub const WIFI_RULES: [&str; 2] = ["off_network", "off_network_or_hotspot"];

/// Wi-Fi loses its network for a few seconds on every wake and when it changes access points.
const WIFI_GRACE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub battery: bool,
    pub wifi: bool,
    /// Icons shown on their own until the next hide: apps, and items of macOS by number.
    pub apps: Vec<String>,
    pub system: Vec<i32>,
    /// Icons whose own condition holds (`hide.icon_when`), by icon id.
    pub icons: Vec<String>,
}

static NOW: Mutex<Moment> = Mutex::new(Moment { battery: false, wifi: false, apps: vec![], system: vec![], icons: vec![] });
/// The pointer is on a display where every icon stays (`hide.show_on`).
static SHOWN_HERE: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn now() -> Moment {
    lock(&NOW).clone()
}

/// Shows these icons on their own, or none any more. True when that changes something.
pub fn show_alone(apps: Vec<String>, system: Vec<i32>) -> bool {
    let mut now = lock(&NOW);
    let changed = now.apps != apps || now.system != system;
    (now.apps, now.system) = (apps, system);
    changed
}

/// Whether some icon is shown on its own.
pub fn alone() -> bool {
    let now = lock(&NOW);
    !now.apps.is_empty() || !now.system.is_empty()
}

/// Notes the icons whose own condition holds. True when that changes something.
pub fn matter(icons: Vec<String>) -> bool {
    let mut now = lock(&NOW);
    let changed = now.icons != icons;
    now.icons = icons;
    changed
}

pub fn shown_here() -> bool {
    SHOWN_HERE.load(Relaxed)
}

/// Whether the pointer's display has to be looked at: it is another one than last time, or the setting names other
/// displays now. Before, a change for the display in use did nothing until the pointer had been on another one.
pub fn look_again(last: &Option<(u32, Vec<String>)>, at: Option<u32>, show_on: &[String]) -> bool {
    at.is_some_and(|at| last.as_ref().is_none_or(|(id, list)| *id != at || list != show_on))
}

/// Notes the display the pointer is on. True when that changes what is shown.
pub fn on_display(name: &str, show_on: &[String]) -> bool {
    let shown = !name.is_empty() && show_on.iter().any(|d| d == name);
    SHOWN_HERE.swap(shown, Relaxed) != shown
}

pub fn battery_matters(rule: &str, b: Option<&Battery>) -> bool {
    let Some(b) = b else { return false };
    let low = |pct: f32| !b.plugged && b.percent < pct;
    match rule {
        "battery" => !b.plugged,
        "below20" => low(20.0),
        "below30" => low(30.0),
        "below40" => low(40.0),
        "charging" => b.charging,
        "charging_or_low" => b.charging || low(20.0),
        _ => false,
    }
}

/// `connected` is None while Wi-Fi is switched off or missing: that is no trouble to report.
/// `lost` holds since when the network is gone.
pub fn wifi_matters(rule: &str, connected: Option<bool>, ifaces: &[Iface], lost: &mut Option<Instant>, now: Instant) -> bool {
    if !WIFI_RULES.contains(&rule) || connected != Some(false) {
        *lost = None;
    }
    if !WIFI_RULES.contains(&rule) {
        return false;
    }
    if connected == Some(false) && now.saturating_duration_since(*lost.get_or_insert(now)) >= WIFI_GRACE {
        return true;
    }
    let hotspot = || ifaces.iter().any(|i| i.ips.iter().any(|ip| crate::hotspot::is_hotspot_ip(ip)));
    rule == "off_network_or_hotspot" && connected == Some(true) && hotspot()
}

/// Looks at the battery and Wi-Fi, for the sampler's tick. True when an icon has to come or go.
pub fn look(cfg: &HideSettings, battery: Option<&Battery>, wifi: impl FnOnce() -> Option<bool>, ifaces: &[Iface]) -> bool {
    static LOST: Mutex<Option<Instant>> = Mutex::new(None);
    let on = cfg.enabled && crate::hide::supported();
    let connected = if on && !cfg.when_wifi.is_empty() { wifi() } else { None };
    let battery = on && battery_matters(&cfg.when_battery, battery);
    let wifi = on && wifi_matters(&cfg.when_wifi, connected, ifaces, &mut lock(&LOST), Instant::now());
    let mut now = lock(&NOW);
    let changed = (now.battery, now.wifi) != (battery, wifi);
    (now.battery, now.wifi) = (battery, wifi);
    changed
}

/// The rules with the icons that matter right now moved to Visible.
pub fn apply(mut rules: HideSettings, now: &Moment) -> HideSettings {
    let (mut system, mut apps) = (now.system.clone(), now.apps.clone());
    for id in &now.icons {
        match id.strip_prefix("sys:") {
            Some(n) => system.extend(n.parse::<i32>().ok()),
            None => apps.push(id.clone()),
        }
    }
    system.extend([(now.battery, BATTERY), (now.wifi, WIFI)].iter().filter(|(on, _)| *on).map(|(_, i)| *i));
    for i in system {
        rules.system_always_hidden.retain(|s| *s != i);
        if !rules.system_items.contains(&i) {
            rules.system_items.push(i);
        }
    }
    for id in &apps {
        rules.hidden.retain(|h| h != id);
        rules.always_hidden.retain(|h| h != id);
        if !rules.visible.contains(id) {
            rules.visible.push(id.clone());
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(percent: f32, plugged: bool, charging: bool) -> Option<Battery> {
        Some(Battery { percent, plugged, charging, ..Battery::default() })
    }

    #[test]
    fn a_changed_setting_counts_for_the_display_in_use() {
        let (one, two) = (vec!["Studio Display".to_string()], vec!["Studio Display".to_string(), "Built-in".to_string()]);
        assert!(look_again(&None, Some(1), &one));
        assert!(!look_again(&Some((1, one.clone())), Some(1), &one), "nothing changed");
        assert!(look_again(&Some((1, one.clone())), Some(2), &one), "the pointer moved");
        assert!(look_again(&Some((1, one.clone())), Some(1), &two), "the display in use was ticked");
        assert!(!look_again(&Some((1, one)), None, &two), "no display under the pointer");
    }

    #[test]
    fn the_battery_icon_comes_back_when_it_matters() {
        let shows = |rule: &str, b: &Option<Battery>| battery_matters(rule, b.as_ref());
        let (on_battery, low, charging, full) =
            (battery(60.0, false, false), battery(19.0, false, false), battery(15.0, true, true), battery(100.0, true, false));
        assert!(shows("battery", &on_battery) && !shows("battery", &charging));
        assert!(shows("below20", &low) && !shows("below20", &on_battery) && !shows("below20", &charging), "it is not low while it charges");
        assert!(shows("below30", &low) && !shows("below40", &on_battery));
        assert!(shows("charging", &charging) && !shows("charging", &full), "plugged in and full is not charging");
        assert!(shows("charging_or_low", &charging) && shows("charging_or_low", &low) && !shows("charging_or_low", &on_battery));
        assert!(!shows("", &low) && !battery_matters("battery", None), "off, or a Mac without a battery");
    }

    #[test]
    fn the_wifi_icon_waits_a_moment_and_can_name_a_hotspot() {
        let (start, mut lost) = (Instant::now(), None);
        let at = |s: u64| start + Duration::from_secs(s);
        assert!(!wifi_matters("off_network", Some(false), &[], &mut lost, at(0)), "every wake loses the network for a moment");
        assert!(wifi_matters("off_network", Some(false), &[], &mut lost, at(6)));
        assert!(!wifi_matters("off_network", Some(true), &[], &mut lost, at(7)));
        assert!(!wifi_matters("off_network", Some(false), &[], &mut lost, at(8)), "it counts from the start again");
        assert!(!wifi_matters("off_network", None, &[], &mut lost, at(20)), "switched off on purpose");
        let phone = [Iface { name: "en0".into(), ips: vec!["172.20.10.4".into()], mtu: None }];
        assert!(wifi_matters("off_network_or_hotspot", Some(true), &phone, &mut lost, at(21)));
        assert!(!wifi_matters("off_network", Some(true), &phone, &mut lost, at(22)));
        assert!(!wifi_matters("", Some(false), &phone, &mut lost, at(60)));
    }

    #[test]
    fn what_matters_counts_as_visible_for_now() {
        let rules = HideSettings {
            hidden: vec!["com.a".into()],
            always_hidden: vec!["com.b".into(), "com.c".into()],
            system_items: vec![2],
            system_always_hidden: vec![0, 8],
            ..Default::default()
        };
        assert_eq!(apply(rules.clone(), &Moment::default()), rules);
        let now = Moment { battery: true, wifi: true, apps: vec!["com.b".into()], system: vec![8], icons: vec![] };
        let shown = apply(rules, &now);
        assert_eq!(shown.system_items, vec![2, 8, BATTERY, WIFI]);
        assert_eq!(shown.system_always_hidden, Vec::<i32>::new());
        assert_eq!((shown.visible, shown.hidden, shown.always_hidden), (vec!["com.b".into()], vec!["com.a".into()], vec!["com.c".into()]));
    }

    #[test]
    fn an_icon_with_its_own_condition_counts_as_visible() {
        let rules =
            HideSettings { hidden: vec!["com.a".into()], system_items: vec![2], system_always_hidden: vec![0], ..Default::default() };
        let now = Moment { icons: vec!["com.a".into(), "sys:0".into()], ..Moment::default() };
        let shown = apply(rules, &now);
        assert_eq!((shown.visible, shown.hidden), (vec!["com.a".to_string()], vec![]));
        assert_eq!((shown.system_items, shown.system_always_hidden), (vec![2, 0], vec![]));
    }

    #[test]
    fn a_display_can_keep_every_icon() {
        let show = vec!["Studio Display".to_string()];
        assert!(on_display("Studio Display", &show) && shown_here());
        assert!(!on_display("Studio Display", &show), "nothing changed");
        assert!(on_display("Built-in", &show) && !shown_here());
        assert!(!on_display("", &show));
    }
}
