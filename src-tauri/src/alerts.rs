//! Opt-in notifications (Stats has thresholds, PingBar warns about outages). Rules are
//! evaluated by a pure function so they can be tested without a clock or a notification
//! center; delivery goes through `osascript`, which needs no bundle, entitlement or helper.

use crate::{history::Event, ping, settings::AlertSettings, stats::Snapshot};
use std::collections::{HashMap, HashSet};

#[derive(Debug, PartialEq, Clone)]
pub struct Alert {
    pub key: &'static str,
    pub title: String,
    pub body: String,
}

#[derive(Default)]
pub struct Engine {
    /// Last time (unix seconds) each rule fired, for the cooldown.
    fired: HashMap<&'static str, u64>,
    cpu_since: Option<u64>,
    /// Last evaluation: a long gap (paused, asleep, alerts off) restarts the sustained-CPU clock.
    last_eval: u64,
    captive_was_portal: bool,
    /// Today's traffic was over the data limit at the last check: the alert fires once per crossing,
    /// so it comes again the day after (the counters reset at midnight), not 24 h after the last one.
    data_was_over: bool,
    full_sent: bool,
    charged_sent: bool,
    /// The "let it drain" nudge was shown for the current stretch at 95%+ on AC (#279): stays
    /// quiet until the pack actually dips (`cycles::HIGH_SOC_RESET`) and the stretch ends.
    drain_sent: bool,
    last_ssid: Option<String>,
    /// VPN up at the last look; `None` before the first.
    vpn_was: Option<bool>,
    thermal_was: u8,
    /// Seconds since the last keyboard or mouse input, set by the caller before `evaluate`.
    pub idle_s: f64,
    /// When the current stretch at the Mac began (break reminder).
    work_since: Option<u64>,
    bluetooth_low: HashSet<String>,
}

/// Quiet hours from `from` to `to` (local hours, wrapping past midnight); equal = never quiet.
pub fn quiet(hour: u32, from: u32, to: u32) -> bool {
    if to == 24 {
        return from < 24 && hour >= from;
    }
    match from.cmp(&to) {
        std::cmp::Ordering::Equal => false,
        std::cmp::Ordering::Less => (from..to).contains(&hour),
        std::cmp::Ordering::Greater => hour >= from || hour < to,
    }
}

/// "3½ days", "1 day", "20 hours": how long a stretch at high charge has lasted, in the roundest
/// unit that reads naturally in one line of advice (#279).
fn stretch_span(secs: f64) -> String {
    let days = secs / 86_400.0;
    if days < 1.0 {
        let h = (secs / 3600.0).round().max(1.0) as u64;
        return format!("{h} hour{}", if h == 1 { "" } else { "s" });
    }
    let (n, half) = if (days.fract() - 0.5).abs() < 0.25 { (days.floor() as u64, true) } else { (days.round() as u64, false) };
    if half {
        format!("{n}½ days")
    } else {
        format!("{n} day{}", if n == 1 { "" } else { "s" })
    }
}

impl Engine {
    /// Emits one low battery alert per connected peripheral until it recovers or disconnects.
    pub fn evaluate_bluetooth(&mut self, devices: &[(String, u32)]) -> Vec<Alert> {
        self.bluetooth_low.retain(|name| devices.iter().any(|(n, pct)| n == name && *pct <= 15));
        // One combined alert for everything that newly dropped low: the delivery queue dedupes by
        // `key`, so separate alerts with the same key would overwrite one another and lose a
        // warning the latch would not repeat (Astra F31/F24).
        let mut fresh: Vec<String> = Vec::new();
        for (name, percent) in devices.iter().filter(|(_, pct)| *pct <= 15) {
            if self.bluetooth_low.insert(name.clone()) {
                fresh.push(format!("{name} is at {percent}%"));
            }
        }
        if fresh.is_empty() {
            return Vec::new();
        }
        let body =
            if fresh.len() == 1 { format!("{}.", fresh[0]) } else { format!("{} devices are low: {}.", fresh.len(), fresh.join(", ")) };
        vec![Alert { key: "bluetooth_low", title: "Bluetooth battery low".into(), body }]
    }

    fn cooled(&mut self, key: &'static str, now: u64, cooldown_s: u64) -> bool {
        match self.fired.get(key) {
            // A time from the future (the clock stepped back) counts as expired.
            Some(t) if *t <= now && now - *t < cooldown_s => false,
            _ => {
                self.fired.insert(key, now);
                true
            }
        }
    }

    pub fn evaluate(&mut self, now: u64, cfg: &AlertSettings, s: &Snapshot, v: &ping::View, outage: Option<&Event>) -> Vec<Alert> {
        let mut out = vec![];
        if now.saturating_sub(self.last_eval) > 120 || now < self.last_eval {
            self.cpu_since = None;
        }
        self.last_eval = now;
        if !cfg.enabled {
            self.cpu_since = None;
            return out;
        }
        let cd = cfg.cooldown_min as u64 * 60;
        // Rules with a timing of their own; added after the others.
        let mut own: Vec<Alert> = vec![];
        let mut push = |e: &mut Engine, key: &'static str, title: &str, body: String| {
            if e.cooled(key, now, cd) {
                out.push(Alert { key, title: title.into(), body });
            }
        };

        // CPU: sustained, not a spike.
        if cfg.cpu_pct > 0 && s.cpu >= cfg.cpu_pct as f32 {
            let since = *self.cpu_since.get_or_insert(now);
            if now.saturating_sub(since) >= cfg.cpu_secs as u64 {
                push(
                    self,
                    "cpu",
                    "High CPU load",
                    format!("CPU has been above {}% for {} s ({:.0}% now).", cfg.cpu_pct, cfg.cpu_secs, s.cpu),
                );
            }
        } else {
            self.cpu_since = None;
        }
        if cfg.mem_critical && s.mem_pressure == 3 {
            push(self, "mem", "Memory pressure is critical", "macOS is compressing and swapping heavily. Close something.".into());
        }
        if cfg.disk_free_pct > 0 && s.disk_total > 0 {
            let free = 100.0 * (s.disk_total - s.disk_used.min(s.disk_total)) as f32 / s.disk_total as f32;
            if free <= cfg.disk_free_pct as f32 {
                push(self, "disk", "Disk almost full", format!("Only {free:.0}% of the startup disk is free."));
            }
        }
        if let Some(b) = &s.battery {
            if !b.plugged || b.percent < 95.0 {
                self.full_sent = false;
            }
            let on_battery = !b.on_ac && !b.charging;
            if cfg.battery_low > 0 && on_battery && b.percent <= cfg.battery_low as f32 {
                push(self, "batt_low", "Battery low", format!("{:.0}% left. Plug in soon.", b.percent));
            }
            if cfg.battery_full && (b.full || b.percent >= 99.5) && b.plugged && !self.full_sent {
                self.full_sent = true;
                push(self, "batt_full", "Battery full", "You can unplug the charger.".into());
            }
        }
        if cfg.temp_c > 0 {
            if let Some(t) = s.cpu_temp.filter(|t| *t >= cfg.temp_c as f32) {
                push(self, "temp", "Mac is running hot", format!("CPU temperature is {t:.0} °C."));
            }
        }
        if cfg.ping_ms > 0 {
            if let Some(t) = v.targets.iter().filter(|t| t.samples >= 5 && t.avg > 0.0).min_by(|a, b| a.avg.total_cmp(&b.avg)) {
                if t.avg >= cfg.ping_ms as f32 {
                    push(self, "ping", "Slow network", format!("Average latency to {} is {:.0} ms.", t.host, t.avg));
                }
            }
        }
        if cfg.loss_pct > 0 {
            if let Some(t) = v.targets.iter().find(|t| t.samples >= 20 && t.loss >= cfg.loss_pct as f32) {
                push(self, "loss", "Packet loss", format!("{:.0}% of probes to {} got no reply.", t.loss, t.host));
            }
        }
        if cfg.outage {
            match outage {
                Some(Event::Started) => {
                    // Each "down" gets its "back": a flapping network otherwise only heard "down".
                    self.fired.remove("outage_end");
                    push(self, "outage", "Network is down", "No host answers any more.".into())
                }
                Some(Event::Ended { secs }) => {
                    self.fired.remove("outage");
                    push(self, "outage_end", "Network is back", format!("The outage lasted {secs} s."));
                }
                None => {}
            }
        }
        if cfg.captive {
            let portal = v.captive.state == "portal";
            if portal && !self.captive_was_portal {
                push(self, "captive", "Captive portal", "This network wants you to sign in.".into());
            }
            self.captive_was_portal = portal;
        }
        const GB: f64 = 1_073_741_824.0;
        let data_over = cfg.data_gb > 0 && (s.today_down + s.today_up) as f64 >= f64::from(cfg.data_gb) * GB;
        let data_crossed = data_over && !self.data_was_over;
        self.data_was_over = data_over;
        if data_crossed {
            own.push(Alert {
                key: "data",
                title: "Daily data limit reached".into(),
                body: format!("{:.1} GB moved today (limit {} GB).", (s.today_down + s.today_up) as f64 / GB, cfg.data_gb),
            });
        }
        if cfg.swap_gb > 0 && s.swap_used as f64 >= f64::from(cfg.swap_gb) * GB {
            push(
                self,
                "swap",
                "Heavy swapping",
                format!("{:.1} GB of memory is swapped to disk. Quit something big.", s.swap_used as f64 / GB),
            );
        }
        if let Some(b) = &s.battery {
            if cfg.battery_charged > 0 && cfg.battery_charged < 100 {
                if b.plugged && b.percent >= cfg.battery_charged as f32 {
                    if !self.charged_sent {
                        self.charged_sent = true;
                        push(self, "charged", "Battery charged", format!("Reached {:.0}%. You can unplug.", b.percent));
                    }
                } else if !b.plugged || b.percent + 5.0 < cfg.battery_charged as f32 {
                    self.charged_sent = false;
                }
            }
        }
        // #279: a pack parked at 95%+ on AC for days. One quiet suggestion, and only a dip
        // below the reset level re-arms it. Advice, not a badge or a sound.
        if let Some(c) = &s.cycles {
            if c.high_ac_s <= 0.0 {
                self.drain_sent = false;
            } else if cfg.battery_high_days > 0 && !self.drain_sent && c.high_ac_s >= f64::from(cfg.battery_high_days) * 86_400.0 {
                self.drain_sent = true;
                let percent = s.battery.as_ref().map_or(0.0, |b| b.percent);
                push(
                    self,
                    "drain",
                    "Let the battery drain a little",
                    format!(
                        "Plugged in at {percent:.0}% for the last {}. A stretch on battery helps the pack more than sitting at full.",
                        stretch_span(c.high_ac_s)
                    ),
                );
            }
        }
        if let Some(ssid) = s.wifi.as_ref().and_then(|w| w.ssid.clone()) {
            if cfg.wifi_change && self.last_ssid.as_ref().is_some_and(|l| *l != ssid) {
                self.fired.remove("wifi");
                push(self, "wifi", "Wi-Fi network changed", format!("Now on {ssid}."));
            }
            self.last_ssid = Some(ssid);
        }
        if cfg.vpn {
            let up = s.vpn.is_some();
            if self.vpn_was.is_some_and(|was| was != up) {
                self.fired.remove("vpn");
                let body =
                    s.vpn.as_ref().map_or("Traffic no longer goes through the tunnel.".to_string(), |(i, ip)| format!("{ip} on {i}."));
                push(self, "vpn", if up { "VPN connected" } else { "VPN disconnected" }, body);
            }
            self.vpn_was = Some(up);
        } else {
            self.vpn_was = None;
        }
        if cfg.thermal && s.thermal >= 2 && self.thermal_was < 2 {
            push(
                self,
                "thermal",
                "Your Mac is slowing down to cool off",
                "macOS reports a serious thermal state: performance is throttled.".into(),
            );
        }
        self.thermal_was = s.thermal;
        if cfg.break_min > 0 {
            if self.idle_s >= 300.0 {
                self.work_since = None; // away for five minutes: that was a break
            } else {
                let since = *self.work_since.get_or_insert(now);
                if now.saturating_sub(since) >= u64::from(cfg.break_min) * 60 {
                    self.work_since = Some(now);
                    own.push(Alert {
                        key: "break",
                        title: "Time for a break".into(),
                        body: format!("{} minutes at the Mac. Look 20 feet away for 20 seconds, stretch, drink some water.", cfg.break_min),
                    });
                }
            }
        } else {
            self.work_since = None;
        }
        out.extend(own);
        // Long uptimes: a gentle reminder, once a day at most.
        let days = u64::from(cfg.restart_days);
        if days > 0 && s.uptime >= days * 86_400 && self.cooled("restart", now, 86_400) {
            out.push(Alert {
                key: "restart",
                title: "Time for a restart".into(),
                body: format!("Your Mac has been up for {} days. A restart clears memory and applies updates.", s.uptime / 86_400),
            });
        }
        out
    }
}

/// Shows a notification through the system. Fire and forget, never on the sampling path.
pub fn notify(title: &str, body: &str) {
    notify_sound(title, body, false);
}

/// `notify`, optionally with the system's alert sound.
pub fn notify_sound(title: &str, body: &str, sound: bool) {
    notify_named(title, body, if sound { "Sosumi" } else { "" });
}

pub fn notify_named(title: &str, body: &str, sound: &str) {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut script = format!("display notification \"{}\" with title \"Top Frame\" subtitle \"{}\"", esc(body), esc(title));
    if crate::settings::ALERT_SOUNDS.contains(&sound) {
        script += &format!(" sound name \"{sound}\"");
    }
    let _ = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|mut c| {
            std::thread::spawn(move || {
                let _ = c.wait();
            })
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iokit::Battery;

    fn on() -> AlertSettings {
        AlertSettings { enabled: true, ..Default::default() }
    }

    #[test]
    fn disabled_means_silent() {
        let mut e = Engine::default();
        let s = Snapshot { cpu: 100.0, mem_pressure: 3, ..Default::default() };
        assert!(e.evaluate(0, &AlertSettings::default(), &s, &ping::View::default(), None).is_empty());
    }

    #[test]
    fn cpu_needs_to_be_sustained_and_cools_down() {
        let (mut e, cfg) = (Engine::default(), on());
        let hot = Snapshot { cpu: 95.0, ..Default::default() };
        let v = ping::View::default();
        assert!(e.evaluate(100, &cfg, &hot, &v, None).is_empty()); // just started
        assert!(e.evaluate(120, &cfg, &hot, &v, None).is_empty()); // 20 s < 30 s
        assert_eq!(e.evaluate(131, &cfg, &hot, &v, None).len(), 1);
        assert!(e.evaluate(200, &cfg, &hot, &v, None).is_empty()); // cooldown (10 min)
        let calm = Snapshot { cpu: 10.0, ..Default::default() };
        assert!(e.evaluate(210, &cfg, &calm, &v, None).is_empty());
        assert!(e.evaluate(300, &cfg, &hot, &v, None).is_empty()); // timer restarted
    }

    #[test]
    fn a_pause_or_a_clock_step_back_does_not_skew_the_rules() {
        let (mut e, cfg) = (Engine::default(), on());
        let hot = Snapshot { cpu: 95.0, ..Default::default() };
        let v = ping::View::default();
        assert!(e.evaluate(100, &cfg, &hot, &v, None).is_empty());
        // Paused (or asleep) for an hour: one hot sample afterwards is not "sustained".
        assert!(e.evaluate(3700, &cfg, &hot, &v, None).is_empty());
        assert_eq!(e.evaluate(3731, &cfg, &hot, &v, None).len(), 1);
        // The clock steps back 30 min: the cooldown must not mute the rule for 40 min.
        assert!(e.evaluate(1900, &cfg, &hot, &v, None).is_empty()); // sustain clock restarted
        assert_eq!(e.evaluate(1931, &cfg, &hot, &v, None).len(), 1);
    }

    #[test]
    fn restart_reminder_once_a_day() {
        let mut cfg = on();
        let s = Snapshot { uptime: 15 * 86_400, ..Default::default() };
        let v = ping::View::default();
        assert!(e_keys(&mut Engine::default(), 10, &cfg, &s, &v).is_empty(), "off by default");
        cfg.restart_days = 14;
        let mut e = Engine::default();
        assert_eq!(e_keys(&mut e, 10, &cfg, &s, &v), ["restart"]);
        assert!(e_keys(&mut e, 70, &cfg, &s, &v).is_empty());
        assert_eq!(e_keys(&mut e, 10 + 86_400, &cfg, &s, &v), ["restart"]);
    }

    fn e_keys(e: &mut Engine, now: u64, cfg: &AlertSettings, s: &Snapshot, v: &ping::View) -> Vec<&'static str> {
        e.evaluate(now, cfg, s, v, None).into_iter().map(|a| a.key).collect()
    }

    #[test]
    fn battery_low_only_on_battery() {
        let (mut e, cfg) = (Engine::default(), on());
        let mk = |plugged| Snapshot {
            battery: Some(Battery { percent: 12.0, plugged, on_ac: plugged, ..Default::default() }),
            ..Default::default()
        };
        assert!(e.evaluate(0, &cfg, &mk(true), &ping::View::default(), None).is_empty());
        let a = e.evaluate(1, &cfg, &mk(false), &ping::View::default(), None);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].key, "batt_low");
        let drain = Snapshot {
            battery: Some(Battery { percent: 12.0, plugged: true, charging: false, on_ac: false, ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(Engine::default().evaluate(700, &cfg, &drain, &ping::View::default(), None)[0].key, "batt_low");
    }

    #[test]
    fn battery_full_latch_rearms_after_discharge() {
        let mut cfg = on();
        cfg.battery_full = true;
        cfg.cooldown_min = 0;
        let v = ping::View::default();
        let mut e = Engine::default();
        let full =
            Snapshot { battery: Some(Battery { percent: 100.0, plugged: true, full: true, ..Default::default() }), ..Default::default() };
        assert_eq!(e.evaluate(1, &cfg, &full, &v, None)[0].key, "batt_full");
        let discharge = Snapshot { battery: Some(Battery { percent: 90.0, plugged: true, ..Default::default() }), ..Default::default() };
        e.evaluate(2, &cfg, &discharge, &v, None);
        assert!(!e.full_sent);
        assert_eq!(e.evaluate(700, &cfg, &full, &v, None)[0].key, "batt_full");
    }

    #[test]
    fn quiet_hours_wrap_midnight() {
        assert!(!quiet(3, 5, 5));
        assert!(quiet(23, 22, 7) && quiet(3, 22, 7) && !quiet(12, 22, 7) && !quiet(7, 22, 7));
        assert!(quiet(13, 12, 14) && !quiet(14, 12, 14));
        assert!(quiet(23, 22, 24) && !quiet(21, 22, 24));
    }

    #[test]
    fn bluetooth_alert_rearms_after_recovery_or_disconnect() {
        let mut e = Engine::default();
        let low = vec![("Keyboard".into(), 15)];
        assert_eq!(e.evaluate_bluetooth(&low).len(), 1);
        assert!(e.evaluate_bluetooth(&low).is_empty());
        e.evaluate_bluetooth(&[("Keyboard".into(), 16)]);
        assert_eq!(e.evaluate_bluetooth(&low).len(), 1);
        e.evaluate_bluetooth(&[]);
        assert_eq!(e.evaluate_bluetooth(&low).len(), 1);
    }

    #[test]
    fn new_rules_fire_on_their_edges() {
        let mut cfg = on();
        cfg.wifi_change = true;
        cfg.vpn = true;
        cfg.swap_gb = 2;
        cfg.battery_charged = 80;
        cfg.data_gb = 1;
        let v = ping::View::default();
        let mut e = Engine::default();
        let wifi = |n: &str| Some(crate::wifi::Wifi { ssid: Some(n.into()), ..Default::default() });
        let mut s = Snapshot { wifi: wifi("Home"), ..Default::default() };
        assert!(e_keys(&mut e, 1, &cfg, &s, &v).is_empty(), "first network and first VPN look are not changes");
        s.wifi = wifi("Office");
        s.vpn = Some(("utun4".into(), "100.64.0.2".into()));
        assert_eq!(e_keys(&mut e, 2, &cfg, &s, &v), ["wifi", "vpn"]);
        s.vpn = None;
        assert_eq!(e_keys(&mut e, 3, &cfg, &s, &v), ["vpn"]);
        s.swap_used = 3 << 30;
        s.today_down = 2 << 30;
        s.battery = Some(Battery { percent: 81.0, plugged: true, ..Default::default() });
        assert_eq!(e_keys(&mut e, 4, &cfg, &s, &v), ["swap", "charged", "data"]);
        assert!(e_keys(&mut e, 5, &cfg, &s, &v).is_empty(), "each once");
        s.thermal = 2;
        assert_eq!(e_keys(&mut e, 6, &cfg, &s, &v), ["thermal"]);
        assert!(e_keys(&mut e, 7, &cfg, &s, &v).is_empty());
        s.today_down = 0;
        assert!(e_keys(&mut e, 8, &cfg, &s, &v).is_empty(), "midnight reset");
        s.today_down = 2 << 30;
        assert_eq!(e_keys(&mut e, 9, &cfg, &s, &v), ["data"], "over again the next day, hours later");
    }

    #[test]
    fn break_reminder_counts_time_at_the_mac() {
        let mut cfg = on();
        cfg.break_min = 20;
        let (v, s, mut e) = (ping::View::default(), Snapshot::default(), Engine::default());
        assert!(e_keys(&mut e, 0, &cfg, &s, &v).is_empty());
        assert!(e_keys(&mut e, 600, &cfg, &s, &v).is_empty());
        assert_eq!(e_keys(&mut e, 1200, &cfg, &s, &v), ["break"]);
        e.idle_s = 400.0; // walked away
        assert!(e_keys(&mut e, 1300, &cfg, &s, &v).is_empty());
        e.idle_s = 0.0;
        assert!(e_keys(&mut e, 1400, &cfg, &s, &v).is_empty(), "the clock restarted after the break");
        assert_eq!(e_keys(&mut e, 2600, &cfg, &s, &v), ["break"]);
    }

    #[test]
    fn outage_events_and_captive_edge() {
        let (mut e, cfg) = (Engine::default(), on());
        let v = ping::View::default();
        let s = Snapshot::default();
        assert_eq!(e.evaluate(10, &cfg, &s, &v, Some(&Event::Started))[0].key, "outage");
        // the end notice must not be swallowed by the start's cooldown
        assert_eq!(e.evaluate(20, &cfg, &s, &v, Some(&Event::Ended { secs: 10 }))[0].key, "outage_end");
        // a second outage inside the cooldown still says both
        assert_eq!(e.evaluate(25, &cfg, &s, &v, Some(&Event::Started))[0].key, "outage");
        assert_eq!(e.evaluate(28, &cfg, &s, &v, Some(&Event::Ended { secs: 3 }))[0].key, "outage_end");
        let portal = ping::View { captive: ping::Captive { state: "portal".into(), url: None }, ..Default::default() };
        assert_eq!(e.evaluate(30, &cfg, &s, &portal, None)[0].key, "captive");
        assert!(e.evaluate(31, &cfg, &s, &portal, None).is_empty()); // edge-triggered
    }

    /// A Snapshot with a battery parked on AC at `percent` and a cycles report showing a stretch.
    fn parked(high_ac_s: f64, percent: f32) -> Snapshot {
        Snapshot {
            battery: Some(Battery { percent, plugged: true, on_ac: true, ..Default::default() }),
            cycles: Some(crate::cycles::Report { high_ac_s, ..Default::default() }),
            ..Default::default()
        }
    }

    #[test]
    fn stretch_span_reads_naturally() {
        assert_eq!(stretch_span(3600.0), "1 hour");
        assert_eq!(stretch_span(20.0 * 3600.0), "20 hours");
        assert_eq!(stretch_span(86_400.0), "1 day");
        assert_eq!(stretch_span(2.5 * 86_400.0), "2½ days");
        assert_eq!(stretch_span(2.8 * 86_400.0), "3 days");
        assert_eq!(stretch_span(3.5 * 86_400.0), "3½ days");
    }

    #[test]
    fn drain_nudge_waits_for_the_threshold_and_never_nags() {
        let v = ping::View::default();
        // Off by default (0): even a very long stretch says nothing.
        assert!(e_keys(&mut Engine::default(), 1, &on(), &parked(10.0 * 86_400.0, 97.0), &v).is_empty());
        // Below the threshold (2.9 of 3 days): silent.
        let mut cfg = on();
        cfg.battery_high_days = 3;
        let mut e = Engine::default();
        assert!(e_keys(&mut e, 1, &cfg, &parked(2.9 * 86_400.0, 97.0), &v).is_empty());
        // At the threshold: one nudge.
        assert_eq!(e_keys(&mut e, 2, &cfg, &parked(3.0 * 86_400.0, 97.0), &v), ["drain"]);
        // Still parked, and longer still: quiet, however far the clock runs.
        assert!(e_keys(&mut e, 3, &cfg, &parked(5.0 * 86_400.0, 97.0), &v).is_empty());
        assert!(e_keys(&mut e, 100_000, &cfg, &parked(6.0 * 86_400.0, 98.0), &v).is_empty());
        // The pack dips below ~90% (the tracker zeroes the stretch), then climbs back: one nudge.
        assert!(e_keys(&mut e, 100_001, &cfg, &parked(0.0, 88.0), &v).is_empty());
        assert_eq!(e_keys(&mut e, 200_000, &cfg, &parked(3.5 * 86_400.0, 97.0), &v), ["drain"]);
    }
}
