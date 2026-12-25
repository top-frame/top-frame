//! Conditions that bring a hidden icon back, or switch the menu bar layout or the mode by themselves: "on battery", "on
//! another Wi-Fi than Home", "while Zoom runs", "on weekdays from 9 to 17".
//!
//! A `When` holds while everything it asks for is true, and one that asks for nothing never holds. The
//! decisions here are pure: the sampler hands in what it read (`Facts`), and `needs` tells it what to read, so
//! a condition nobody uses costs nothing.

use crate::{
    iokit::Battery,
    modes::Mode,
    settings::{valid_bundle_id, valid_icon_id, HideSettings, Settings},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// How long something has to stay gone before an icon hides again, and how long another layout has to be the
/// right one before the bar changes. Wi-Fi and VPN drop for a few seconds on every wake.
pub const SETTLE: Duration = Duration::from_secs(5);
/// Rules for switching layouts or modes, and icons with conditions, kept at most.
const MAX_RULES: usize = 24;
const MAX_ICONS: usize = 64;

/// What has to be true. Every part left at its default is not looked at.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct When {
    /// `battery`, `charger` or empty.
    pub power: String,
    /// The battery is below this many percent. 0 = not looked at.
    pub battery_below: u8,
    /// `on`: joined to the network `ssid`. `other`: joined to any other network. Empty: not looked at.
    pub wifi: String,
    pub ssid: String,
    pub vpn: Option<bool>,
    pub external_display: Option<bool>,
    /// The camera or the microphone is in use.
    pub call: bool,
    /// Bundle id of an app that runs.
    pub app: String,
    /// Local days, 0 = Sunday .. 6 = Saturday. Empty = every day.
    pub days: Vec<u8>,
    /// Local minutes after midnight, `[from, to)`; may pass midnight. Equal = all day.
    pub from_min: u16,
    pub to_min: u16,
}

/// The menu bar layout to use while a condition holds.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct LayoutRule {
    /// Name of a layout snapshot.
    pub layout: String,
    pub when: When,
}

/// The mode to switch to while a condition holds.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ModeRule {
    /// A mode's key, such as `gaming`.
    pub mode: String,
    pub when: When,
}

/// What the sampler has to read for the conditions in use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub battery: bool,
    pub wifi: bool,
    pub vpn: bool,
    pub call: bool,
    pub apps: bool,
    pub display: bool,
}

/// What is true right now. A reading that is missing makes the conditions on it false, never true.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts<'a> {
    pub battery: Option<&'a Battery>,
    pub ssid: Option<&'a str>,
    pub vpn: bool,
    pub external_display: bool,
    pub call: bool,
    pub running: &'a [String],
    /// Seconds since 1970.
    pub now: u64,
}

impl When {
    pub fn sanitize(&mut self) {
        if !["battery", "charger"].contains(&self.power.as_str()) {
            self.power.clear();
        }
        self.battery_below = self.battery_below.min(100);
        self.ssid = self.ssid.trim().chars().filter(|c| !c.is_control()).take(64).collect();
        if !["on", "other"].contains(&self.wifi.as_str()) {
            self.wifi.clear();
        }
        if !valid_bundle_id(&self.app) {
            self.app.clear();
        }
        self.days.retain(|d| *d <= 6);
        self.days.sort_unstable();
        self.days.dedup();
        self.from_min = self.from_min.min(1439);
        self.to_min = self.to_min.min(1439);
    }

    /// Whether a network is named: "on" or "other" without a name is a half-filled form, not a condition.
    fn names_wifi(&self) -> bool {
        !self.wifi.is_empty() && !self.ssid.is_empty()
    }

    /// Asks for nothing, so it never holds.
    pub fn is_empty(&self) -> bool {
        self.power.is_empty()
            && self.battery_below == 0
            && !self.names_wifi()
            && self.vpn.is_none()
            && self.external_display.is_none()
            && !self.call
            && self.app.is_empty()
            && self.days.is_empty()
            && self.from_min == self.to_min
    }

    pub fn holds(&self, f: &Facts) -> bool {
        // On the charger is `plugged`, as for the battery icon: a full or charge-limited Mac is still on it.
        let power = match self.power.as_str() {
            "battery" => f.battery.is_some_and(|b| !b.plugged),
            "charger" => f.battery.is_some_and(|b| b.plugged),
            _ => true,
        };
        !self.is_empty()
            && power
            && (self.battery_below == 0 || f.battery.is_some_and(|b| b.percent < f32::from(self.battery_below)))
            && (!self.names_wifi() || f.ssid.is_some_and(|s| (s == self.ssid) == (self.wifi == "on")))
            && self.vpn.is_none_or(|want| want == f.vpn)
            && self.external_display.is_none_or(|want| want == f.external_display)
            && (!self.call || f.call)
            && (self.app.is_empty() || f.running.contains(&self.app))
            && in_window(&self.days, self.from_min, self.to_min, f.now)
    }
}

/// Whether the local time `now` is on one of `days` (none: any) and between two minutes of the day (equal: all
/// day). A window may pass midnight; the hours after it belong to the day it started on.
pub fn in_window(days: &[u8], from: u16, to: u16, now: u64) -> bool {
    use chrono::{Datelike, TimeZone, Timelike};
    if days.is_empty() && from == to {
        return true;
    }
    let Some(local) = chrono::Local.timestamp_opt(now as i64, 0).single() else { return false };
    let minute = (local.hour() * 60 + local.minute()) as u16;
    let late = from > to && minute < to;
    let inside = from == to || late || minute >= from && (from > to || minute < to);
    let day = (local.weekday().num_days_from_sunday() as u8 + if late { 6 } else { 0 }) % 7;
    inside && (days.is_empty() || days.contains(&day))
}

pub fn sanitize_rules(rules: &mut Vec<LayoutRule>, known: impl Fn(&str) -> bool) {
    rules.retain(|r| known(&r.layout));
    rules.truncate(MAX_RULES);
    rules.iter_mut().for_each(|r| r.when.sanitize());
}

pub fn sanitize_modes(rules: &mut Vec<ModeRule>) {
    rules.retain(|r| Mode::parse(&r.mode).is_some());
    rules.truncate(MAX_RULES);
    for r in rules {
        r.mode = Mode::parse(&r.mode).map_or("", Mode::key).into();
        r.when.sanitize();
    }
}

pub fn sanitize_icons(icons: &mut BTreeMap<String, When>) {
    icons.retain(|id, _| valid_icon_id(id));
    while icons.len() > MAX_ICONS {
        icons.pop_last();
    }
    icons.values_mut().for_each(When::sanitize);
}

/// The conditions on icons, which count only while hiding is on and possible.
fn icon_rules(hide: &HideSettings, may_hide: bool) -> impl Iterator<Item = (&String, &When)> {
    hide.icon_when.iter().filter(move |_| may_hide && hide.enabled)
}

/// The conditions of the rules that switch the layout and the mode.
fn switch_rules(cfg: &Settings) -> impl Iterator<Item = &When> {
    cfg.layouts.auto.iter().map(|r| &r.when).chain(cfg.mode_when.iter().map(|r| &r.when))
}

/// The readings the conditions in use depend on.
pub fn needs(cfg: &Settings, may_hide: bool) -> Needs {
    let mut n = Needs::default();
    for w in switch_rules(cfg).chain(icon_rules(&cfg.hide, may_hide).map(|(_, w)| w)) {
        n.battery |= !w.power.is_empty() || w.battery_below > 0;
        n.wifi |= w.names_wifi();
        n.vpn |= w.vpn.is_some();
        n.call |= w.call;
        n.apps |= !w.app.is_empty();
        n.display |= w.external_display.is_some();
    }
    n
}

/// Whether some condition names a Wi-Fi network, which macOS tells only with Location Services.
pub fn names_wifi(cfg: &Settings) -> bool {
    switch_rules(cfg).chain(cfg.hide.icon_when.values()).any(When::names_wifi)
}

/// Which layout, mode and icons the conditions ask for, steadied over a few seconds.
#[derive(Default)]
pub struct Rt {
    /// The layout picked by hand (`topframe snapshot use`); it stays until `auto` or until Top Frame quits.
    pub by_hand: Option<String>,
    auto: String,
    /// Another answer than `auto`, and since when.
    next: Option<(String, Instant)>,
    started: bool,
    /// Icons that are back, with when their condition last held.
    icons: BTreeMap<String, Instant>,
    /// The mode the rules ask for, with when its rule last held.
    mode: Option<(Mode, Instant)>,
}

impl Rt {
    /// The layout in use when neither the hand nor a rule picks one is the display's: see `Layouts::pick`.
    pub fn auto(&self) -> &str {
        &self.auto
    }

    /// Another layout is about to take over, so somebody has to look again once `SETTLE` is over.
    pub fn undecided(&self) -> bool {
        self.next.is_some()
    }

    /// Looks at the layout rules; the first that holds wins. True when the layout has to change.
    pub fn observe_layout(&mut self, rules: &[LayoutRule], facts: &Facts, now: Instant) -> bool {
        let want = rules.iter().find(|r| r.when.holds(facts)).map_or("", |r| r.layout.as_str());
        if want == self.auto {
            (self.next, self.started) = (None, true);
            return false;
        }
        let since = match &self.next {
            Some((name, since)) if name == want => *since,
            _ => now,
        };
        // Right after the start there is no layout to hold on to.
        if self.started && now.saturating_duration_since(since) < SETTLE {
            self.next = Some((want.to_string(), since));
            return false;
        }
        self.auto = want.to_string();
        (self.next, self.started) = (None, true);
        true
    }

    /// The mode of the first rule that holds. It is asked for at once, because a switch of modes waits out its own
    /// three seconds, and stays a few seconds after its rule ended.
    pub fn observe_mode(&mut self, rules: &[ModeRule], facts: &Facts, now: Instant) -> Option<Mode> {
        if let Some(mode) = rules.iter().find(|r| r.when.holds(facts)).and_then(|r| Mode::parse(&r.mode)) {
            self.mode = Some((mode, now));
        }
        self.mode = self.mode.filter(|(_, seen)| !rules.is_empty() && now.saturating_duration_since(*seen) < SETTLE);
        self.mode.map(|(mode, _)| mode)
    }

    /// The icons to bring back. They come at once and go a few seconds after their condition ended.
    pub fn observe_icons(&mut self, hide: &HideSettings, may_hide: bool, facts: &Facts, now: Instant) -> Vec<String> {
        for (id, _) in icon_rules(hide, may_hide).filter(|(_, w)| w.holds(facts)) {
            self.icons.insert(id.clone(), now);
        }
        let wanted = |id: &String| icon_rules(hide, may_hide).any(|(i, w)| i == id && !w.is_empty());
        self.icons.retain(|id, seen| wanted(id) && now.saturating_duration_since(*seen) < SETTLE);
        self.icons.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::Layouts;

    fn battery(percent: f32, plugged: bool) -> Battery {
        Battery { percent, plugged, ..Battery::default() }
    }

    fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> u64 {
        use chrono::TimeZone;
        chrono::Local.with_ymd_and_hms(y, mo, d, h, mi, 0).single().unwrap().timestamp() as u64
    }

    fn wifi(kind: &str, ssid: &str) -> When {
        When { wifi: kind.into(), ssid: ssid.into(), ..When::default() }
    }

    #[test]
    fn a_condition_that_asks_for_nothing_never_holds() {
        let facts = Facts { vpn: true, external_display: true, call: true, ..Facts::default() };
        assert!(!When::default().holds(&facts));
        assert!(!wifi("on", "").holds(&facts), "a network without a name is a half-filled form");
        assert!(wifi("other", "").is_empty());
    }

    #[test]
    fn power_and_level() {
        let (away, low, plugged) = (battery(60.0, false), battery(19.0, false), battery(19.0, true));
        let at = |w: &When, b: Option<&Battery>| w.holds(&Facts { battery: b, ..Facts::default() });
        let on_battery = When { power: "battery".into(), ..When::default() };
        assert!(at(&on_battery, Some(&away)) && !at(&on_battery, Some(&plugged)));
        assert!(!at(&on_battery, None), "a Mac without a battery is not on battery");
        let on_charger = When { power: "charger".into(), ..When::default() };
        assert!(at(&on_charger, Some(&plugged)) && !at(&on_charger, None));
        let below = When { battery_below: 20, ..on_battery };
        assert!(at(&below, Some(&low)) && !at(&below, Some(&away)) && !at(&below, Some(&plugged)), "both parts have to hold");
    }

    #[test]
    fn wifi_by_name_and_any_other() {
        let at = |w: &When, ssid: Option<&str>| w.holds(&Facts { ssid, ..Facts::default() });
        assert!(at(&wifi("on", "Home"), Some("Home")) && !at(&wifi("on", "Home"), Some("Cafe")));
        assert!(at(&wifi("other", "Home"), Some("Cafe")) && !at(&wifi("other", "Home"), Some("Home")));
        assert!(!at(&wifi("other", "Home"), None), "no network, or its name is not allowed: nobody knows");
    }

    #[test]
    fn vpn_display_call_and_app() {
        let running = ["us.zoom.xos".to_string()];
        let facts = Facts { vpn: true, call: true, running: &running, ..Facts::default() };
        assert!(When { vpn: Some(true), ..When::default() }.holds(&facts));
        assert!(!When { vpn: Some(false), ..When::default() }.holds(&facts));
        assert!(When { external_display: Some(false), ..When::default() }.holds(&facts));
        assert!(!When { external_display: Some(true), ..When::default() }.holds(&facts));
        let zoom = When { call: true, app: "us.zoom.xos".into(), ..When::default() };
        assert!(zoom.holds(&facts));
        assert!(!zoom.holds(&Facts { running: &[], ..facts }) && !zoom.holds(&Facts { call: false, ..facts }));
    }

    #[test]
    fn days_and_hours() {
        // 2027-01-06 is a Wednesday.
        let work = When { days: vec![1, 2, 3, 4, 5], from_min: 540, to_min: 1020, ..When::default() };
        let at = |w: &When, now: u64| w.holds(&Facts { now, ..Facts::default() });
        assert!(at(&work, local(2027, 1, 6, 9, 0)) && at(&work, local(2027, 1, 6, 16, 59)));
        assert!(!at(&work, local(2027, 1, 6, 17, 0)) && !at(&work, local(2027, 1, 9, 10, 0)), "17:00 is out, and so is Saturday");
        let night = When { from_min: 1320, to_min: 420, ..When::default() };
        assert!(at(&night, local(2027, 1, 6, 23, 0)) && at(&night, local(2027, 1, 6, 6, 59)) && !at(&night, local(2027, 1, 6, 12, 0)));
        let weekend = When { days: vec![0, 6], ..When::default() };
        assert!(at(&weekend, local(2027, 1, 10, 3, 0)) && !at(&weekend, local(2027, 1, 6, 3, 0)));
    }

    #[test]
    fn sanitize_drops_what_no_form_can_make() {
        let mut w = When {
            power: "solar".into(),
            battery_below: 200,
            wifi: "maybe".into(),
            ssid: " Home\n ".into(),
            app: "not an id".into(),
            days: vec![9, 3, 3, 1],
            from_min: 5000,
            ..When::default()
        };
        w.sanitize();
        assert_eq!((w.power.as_str(), w.battery_below, w.wifi.as_str(), w.ssid.as_str(), w.app.as_str()), ("", 100, "", "Home", ""));
        assert_eq!((w.days, w.from_min), (vec![1, 3], 1439));
        let mut icons =
            BTreeMap::from([("sys:0".to_string(), When::default()), ("sys:12".into(), When::default()), ("a b".into(), When::default())]);
        sanitize_icons(&mut icons);
        assert_eq!(icons.into_keys().collect::<Vec<_>>(), ["sys:0"]);
        let rule = |l: &str| LayoutRule { layout: l.into(), ..LayoutRule::default() };
        let mut rules = vec![rule("Work"), rule("Gone")];
        sanitize_rules(&mut rules, |n| n == "Work");
        assert_eq!(rules, [rule("Work")]);
    }

    fn on_vpn(layout: &str) -> LayoutRule {
        LayoutRule { layout: layout.into(), when: When { vpn: Some(true), ..When::default() } }
    }

    #[test]
    fn the_first_rule_that_holds_picks_the_layout() {
        let display = LayoutRule { layout: "Desk".into(), when: When { external_display: Some(true), ..When::default() } };
        let rules = [on_vpn("Work"), display];
        let (start, both) = (Instant::now(), Facts { vpn: true, external_display: true, ..Facts::default() });
        let mut rt = Rt::default();
        assert!(rt.observe_layout(&rules, &both, start), "at the start there is nothing to wait for");
        assert_eq!(rt.auto(), "Work");
        assert!(!rt.observe_layout(&rules, &both, start), "nothing changed");
    }

    #[test]
    fn a_short_drop_does_not_switch_the_layout() {
        let rules = [on_vpn("Work")];
        let (on, off) = (Facts { vpn: true, ..Facts::default() }, Facts::default());
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut rt = Rt::default();
        assert!(rt.observe_layout(&rules, &on, at(0)));
        assert!(!rt.undecided(), "nothing to come back for");
        assert!(!rt.observe_layout(&rules, &off, at(1)) && !rt.observe_layout(&rules, &off, at(4)));
        assert!(rt.undecided(), "the sampler looks again soon, also when its ticks are a minute apart");
        assert!(!rt.observe_layout(&rules, &on, at(5)), "it came back in time");
        assert!(!rt.observe_layout(&rules, &off, at(8)) && !rt.observe_layout(&rules, &off, at(12)), "and counts from the start again");
        assert!(rt.observe_layout(&rules, &off, at(13)) && !rt.undecided());
        assert_eq!(rt.auto(), "");
    }

    fn hides(icon_when: BTreeMap<String, When>) -> HideSettings {
        HideSettings { enabled: true, icon_when, ..HideSettings::default() }
    }

    #[test]
    fn an_icon_comes_at_once_and_goes_a_little_later() {
        let cfg = hides(BTreeMap::from([("com.vpn".to_string(), When { vpn: Some(true), ..When::default() })]));
        let (on, off) = (Facts { vpn: true, ..Facts::default() }, Facts::default());
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut rt = Rt::default();
        assert!(rt.observe_icons(&cfg, true, &off, at(0)).is_empty());
        assert_eq!(rt.observe_icons(&cfg, true, &on, at(1)), ["com.vpn"]);
        assert_eq!(rt.observe_icons(&cfg, true, &off, at(5)), ["com.vpn"]);
        assert!(rt.observe_icons(&cfg, true, &off, at(6)).is_empty());
        assert_eq!(rt.observe_icons(&cfg, true, &on, at(7)), ["com.vpn"]);
        assert!(rt.observe_icons(&hides(BTreeMap::new()), true, &on, at(8)).is_empty(), "a removed condition ends at once");
        assert!(rt.observe_icons(&cfg, false, &on, at(9)).is_empty(), "macOS cannot hide here");
    }

    #[test]
    fn only_what_is_asked_for_is_read() {
        let with = |layouts: Vec<LayoutRule>, hide: HideSettings| Settings {
            layouts: Layouts { auto: layouts, ..Layouts::default() },
            hide,
            ..Settings::default()
        };
        assert_eq!(needs(&Settings::default(), true), Needs::default());
        let vpn = with(vec![on_vpn("Work")], HideSettings::default());
        assert_eq!(needs(&vpn, true), Needs { vpn: true, ..Needs::default() });
        let desk = LayoutRule { when: When { external_display: Some(false), ..When::default() }, ..LayoutRule::default() };
        assert_eq!(needs(&with(vec![desk], HideSettings::default()), true), Needs { display: true, ..Needs::default() });
        let icons = BTreeMap::from([("sys:0".to_string(), When { battery_below: 30, app: "com.a".into(), ..wifi("on", "Home") })]);
        let mut cfg = with(vec![], hides(icons));
        assert_eq!(needs(&cfg, true), Needs { battery: true, wifi: true, apps: true, ..Needs::default() });
        assert!(names_wifi(&cfg) && !names_wifi(&vpn));
        assert_eq!(needs(&cfg, false), Needs::default(), "no icon can come back where none can hide");
        cfg.hide.enabled = false;
        assert_eq!(needs(&cfg, true), Needs::default());
        cfg.mode_when = vec![ModeRule { mode: "work".into(), when: wifi("on", "Office") }];
        assert_eq!(needs(&cfg, false), Needs { wifi: true, ..Needs::default() }, "modes switch on every macOS");
    }

    #[test]
    fn the_first_mode_rule_that_holds_wins_and_a_short_drop_changes_nothing() {
        let rule = |mode: &str, when| ModeRule { mode: mode.into(), when };
        let mut rules = vec![
            rule("gaming", When { app: "com.game".into(), ..When::default() }),
            rule("battery-saver", When { vpn: Some(true), ..When::default() }),
            rule("party", When { call: true, ..When::default() }),
        ];
        sanitize_modes(&mut rules);
        assert_eq!(rules.iter().map(|r| r.mode.as_str()).collect::<Vec<_>>(), ["gaming", "battery_saver"]);
        let (start, game) = (Instant::now(), ["com.game".to_string()]);
        let at = |s: u64| start + Duration::from_secs(s);
        let (none, vpn) = (Facts::default(), Facts { vpn: true, ..Facts::default() });
        let mut rt = Rt::default();
        assert_eq!(rt.observe_mode(&rules, &none, at(0)), None);
        assert_eq!(rt.observe_mode(&rules, &vpn, at(1)), Some(Mode::BatterySaver));
        assert_eq!(rt.observe_mode(&rules, &Facts { running: &game, ..vpn }, at(2)), Some(Mode::Gaming), "the first rule");
        assert_eq!(rt.observe_mode(&rules, &none, at(6)), Some(Mode::Gaming), "gone for four seconds");
        assert_eq!(rt.observe_mode(&rules, &none, at(7)), None);
        rt.observe_mode(&rules, &vpn, at(8));
        assert_eq!(rt.observe_mode(&[], &vpn, at(9)), None, "without rules it ends at once");
    }
}
