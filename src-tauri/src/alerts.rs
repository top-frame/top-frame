//! Opt-in notifications (Stats has thresholds, PingBar warns about outages). Rules are
//! evaluated by a pure function so they can be tested without a clock or a notification
//! center; delivery goes through `osascript`, which needs no bundle, entitlement or helper.

use crate::{history::Event, ping, settings::AlertSettings, stats::Snapshot};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};

#[derive(Debug, PartialEq, Clone)]
pub struct Alert {
    pub key: &'static str,
    pub title: String,
    pub body: String,
}

/// What became of a notice: shown, kept back for later, or dropped by the mode.
#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Shown,
    Held,
    BlockedByMode,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Entry {
    /// Unix seconds.
    pub at: u64,
    pub key: &'static str,
    pub title: String,
    pub outcome: Outcome,
    /// Why it was held or blocked; empty when shown.
    pub reason: String,
}

/// Most entries kept; the oldest go first.
pub const HISTORY_MAX: usize = 50;

/// The recent notices, in memory only (nothing is written to disk).
#[derive(Default)]
pub struct History {
    entries: VecDeque<Entry>,
}

impl History {
    pub fn record(&mut self, at: u64, key: &'static str, title: &str, outcome: Outcome, reason: &str) {
        if self.entries.len() == HISTORY_MAX {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { at, key, title: title.into(), outcome, reason: reason.into() });
    }

    /// Newest first.
    pub fn newest_first(&self) -> Vec<Entry> {
        self.entries.iter().rev().cloned().collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Default)]
pub struct Engine {
    /// Last time (unix seconds) each rule fired, for the cooldown.
    fired: HashMap<&'static str, u64>,
    cpu_since: Option<u64>,
    /// Last evaluation: a long gap (paused, asleep, alerts off) restarts the sustained-CPU clock.
    last_eval: u64,
    /// The notice for the current sign-in page, or stretch of throttling, went out.
    captive_said: bool,
    thermal_said: bool,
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
    /// Seconds since the last keyboard or mouse input, set by the caller before `evaluate`.
    pub idle_s: f64,
    /// When the current stretch at the Mac began (break reminder).
    work_since: Option<u64>,
    /// Devices already warned about, and whether each is an audio accessory.
    bluetooth_low: HashMap<String, bool>,
    /// Consecutive readings with a fan stalled while the CPU is hot.
    fan_stall_run: u32,
}

const GB: f64 = 1_073_741_824.0;

/// Today's traffic is over the daily data limit (0 = no limit).
fn over_data(cfg: &AlertSettings, s: &Snapshot) -> bool {
    cfg.data_gb > 0 && (s.today_down + s.today_up) as f64 >= f64::from(cfg.data_gb) * GB
}

/// Readings in a row a fan must read 0 rpm while hot before the alert fires.
const FAN_STALL_READINGS: u32 = 5;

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

/// The weekly summary's slot at or before `now`: the latest `day` (0 = Monday) at `hour`, as `YYYY-MM-DDTHH`.
pub fn weekly_key(now: chrono::NaiveDateTime, day: u32, hour: u32) -> String {
    use chrono::{Datelike, Duration};
    let back = (i64::from(now.weekday().num_days_from_monday()) - i64::from(day)).rem_euclid(7);
    let mut slot = (now.date() - Duration::days(back)).and_hms_opt(hour.min(23), 0, 0).unwrap_or(now);
    if slot > now {
        slot -= Duration::days(7);
    }
    slot.format("%Y-%m-%dT%H").to_string()
}

/// The slot to send now, when it differs from the one last sent (or first seen); `None` when this week is done.
pub fn weekly_due(now: chrono::NaiveDateTime, day: u32, hour: u32, last_sent: &str) -> Option<String> {
    let key = weekly_key(now, day, hour);
    (key != last_sent).then_some(key)
}

impl Engine {
    /// Emits one low battery alert per connected peripheral until it recovers or disconnects.
    /// Each device is keyed by its `id`; the name is only for the text, since two can share one.
    pub fn evaluate_bluetooth(&mut self, devices: &[(String, String, u32)], low_pct: u32) -> Vec<Alert> {
        // Audio accessories (their id is their name) are read only while the dashboard is open, so one that
        // is missing has not gone away: only a higher reading re-arms it.
        self.bluetooth_low.retain(|id, audio| devices.iter().find(|(i, ..)| i == id).map_or(*audio, |(_, _, pct)| *pct <= low_pct));
        // One combined alert for everything that newly dropped low: the delivery queue dedupes by
        // `key`, so separate alerts with the same key would overwrite one another and lose a
        // warning the latch would not repeat (Astra F31/F24).
        let mut fresh: Vec<String> = Vec::new();
        for (id, name, percent) in devices.iter().filter(|(_, _, pct)| *pct <= low_pct) {
            if self.bluetooth_low.insert(id.clone(), id == name).is_none() {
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
            self.work_since = None;
        }
        self.last_eval = now;
        if !cfg.enabled {
            // Time with alerts off is not time at the Mac. The edge rules restart from what is true now,
            // so switching back on fires only for changes made after that.
            self.cpu_since = None;
            self.work_since = None;
            self.captive_said = v.captive.state == "portal";
            self.data_was_over = over_data(cfg, s);
            self.last_ssid = s.wifi.as_ref().and_then(|w| w.ssid.clone());
            self.vpn_was = Some(s.vpn.is_some());
            self.thermal_said = s.thermal >= 2;
            self.fan_stall_run = 0;
            return out;
        }
        let cd = cfg.cooldown_min as u64 * 60;
        // Rules with a timing of their own; added after the others.
        let mut own: Vec<Alert> = vec![];
        // Returns whether the notice went out: a latch must not be set by one the cooldown blocked.
        let mut push = |e: &mut Engine, key: &'static str, title: &str, body: String| -> bool {
            let secs = cfg.rule_cooldown.get(key).map_or(cd, |m| u64::from(*m) * 60);
            let fire = e.cooled(key, now, secs);
            if fire {
                out.push(Alert { key, title: title.into(), body });
            }
            fire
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
            if cfg.battery_full
                && (b.full || b.percent >= 99.5)
                && b.plugged
                && !self.full_sent
                && push(self, "batt_full", "Battery full", "You can unplug the charger.".into())
            {
                self.full_sent = true;
            }
        }
        if cfg.temp_c > 0 {
            if let Some(t) = s.cpu_temp.filter(|t| *t >= cfg.temp_c as f32) {
                push(self, "temp", "Mac is running hot", format!("CPU temperature is {t:.0} °C."));
            }
        }
        if let Some((rated, draw)) = s.charger_deficit.filter(|_| cfg.charger_short) {
            push(
                self,
                "charger",
                "Battery is draining on the charger",
                format!("Charger rated {rated} W, Mac drawing {draw:.0} W, so the battery is draining."),
            );
        }
        // Several readings in a row, so a fan that spins up late does not alarm.
        let stalled = s.sensors.as_ref().is_some_and(|x| crate::stats::fans_stalled(&x.fans));
        let hot = cfg.fan_stall_c > 0 && s.cpu_temp.is_some_and(|t| t >= cfg.fan_stall_c as f32);
        self.fan_stall_run = if stalled && hot { self.fan_stall_run + 1 } else { 0 };
        if self.fan_stall_run >= FAN_STALL_READINGS {
            push(self, "fan", "A fan has stopped", format!("A fan reads 0 rpm while the CPU is at {:.0} °C.", s.cpu_temp.unwrap_or(0.0)));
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
                    push(self, "outage", "Network is down", "No host answers any more.".into());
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
            // Only a notice that went out counts as said: one the cooldown held back comes when it is over.
            self.captive_said =
                portal && (self.captive_said || push(self, "captive", "Captive portal", "This network wants you to sign in.".into()));
        }
        let data_over = over_data(cfg, s);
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
                    if !self.charged_sent && push(self, "charged", "Battery charged", format!("Reached {:.0}%. You can unplug.", b.percent))
                    {
                        self.charged_sent = true;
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
        self.thermal_said = s.thermal >= 2
            && (self.thermal_said
                || !cfg.thermal
                || push(
                    self,
                    "thermal",
                    "Your Mac is slowing down to cool off",
                    "macOS reports a serious thermal state: performance is throttled.".into(),
                ));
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

/// The last notice the system refused, with the reason, for the doctor report. Cleared by the next one that goes through.
static LAST_FAILURE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn last_failure() -> Option<String> {
    LAST_FAILURE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn delivered(outcome: Result<(), String>) {
    if let Err(why) = &outcome {
        eprintln!("notification not delivered: {why}");
    }
    *LAST_FAILURE.lock().unwrap_or_else(|e| e.into_inner()) = outcome.err();
}

/// The AppleScript that shows a notification. `sound` is one of `ALERT_SOUNDS`; anything else is silent.
#[cfg(any(target_os = "macos", test))]
fn applescript(title: &str, body: &str, sound: &str) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut script = format!("display notification \"{}\" with title \"Top Frame\" subtitle \"{}\"", esc(body), esc(title));
    if crate::settings::ALERT_SOUNDS.contains(&sound) {
        script += &format!(" sound name \"{sound}\"");
    }
    script
}

/// `notify-send` arguments. The body may carry markup, so `&` and `<` in it are escaped; `--` keeps a
/// title that starts with a dash from being read as an option.
#[cfg(any(target_os = "linux", test))]
fn notify_send_args(title: &str, body: &str) -> Vec<String> {
    let body = body.replace('&', "&amp;").replace('<', "&lt;");
    vec!["--app-name=Top Frame".into(), "--".into(), title.into(), body]
}

/// A Windows toast through the WinRT API Windows PowerShell can reach. Title and body arrive in the
/// environment, so nothing in them is ever parsed as script. Windows shows toasts only for an app it
/// knows from the Start menu: our own entry when an installer made one, else PowerShell's.
#[cfg(windows)]
const TOAST: &str = "$ErrorActionPreference = 'Stop'; \
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; \
    $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
    $text = $xml.GetElementsByTagName('text'); \
    [void]$text.Item(0).AppendChild($xml.CreateTextNode($env:TOPFRAME_NOTE_TITLE)); \
    [void]$text.Item(1).AppendChild($xml.CreateTextNode($env:TOPFRAME_NOTE_BODY)); \
    $app = $env:TOPFRAME_NOTE_APP; \
    if (-not (Get-StartApps | Where-Object { $_.AppID -eq $app })) { \
    $app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe' }; \
    $toast = New-Object Windows.UI.Notifications.ToastNotification $xml; \
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app).Show($toast)";

/// The command that shows a notification on this platform.
fn notifier(title: &str, body: &str, sound: &str) -> std::process::Command {
    #[cfg(target_os = "macos")]
    {
        let mut c = std::process::Command::new("/usr/bin/osascript");
        c.arg("-e").arg(applescript(title, body, sound));
        c
    }
    #[cfg(windows)]
    {
        let _ = sound; // the names are macOS sounds; Windows plays its own
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-Command", TOAST])
            .env("TOPFRAME_NOTE_TITLE", title)
            .env("TOPFRAME_NOTE_BODY", body)
            .env("TOPFRAME_NOTE_APP", crate::hide::OWN_ID);
        c
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = sound; // the names are macOS sounds; the desktop plays its own
        let mut c = std::process::Command::new("notify-send");
        c.args(notify_send_args(title, body));
        c
    }
}

pub fn notify_named(title: &str, body: &str, sound: &str) {
    let mut cmd = notifier(&crate::platform::wording(title), &crate::platform::wording(body), sound);
    match crate::platform::proc::no_window(&mut cmd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => {
            std::thread::spawn(move || {
                delivered(match c.wait_with_output() {
                    Ok(out) if out.status.success() => Ok(()),
                    Ok(out) => Err(format!("{}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim())),
                    Err(e) => Err(e.to_string()),
                })
            });
        }
        Err(e) => delivered(Err(e.to_string())),
    }
}

/// A curl config (`-K -`) naming the address and the body, each a quoted, escaped string.
fn webhook_config(url: &str, body: &str) -> String {
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("url = \"{}\"\ndata-binary = \"{}\"\n", quote(url), quote(body))
}

/// Posts a notice to the user's webhook from a thread, so a slow or dead endpoint never holds up sampling.
pub fn post_webhook(url: &str, title: &str, text: &str, time: u64) {
    if url.is_empty() {
        return;
    }
    let (url, title, text) = (url.to_string(), title.to_string(), text.to_string());
    std::thread::spawn(move || {
        if let Err(why) = webhook_send(&url, &title, &text, time) {
            eprintln!("alert webhook not delivered: {why}");
        }
    });
}

/// POSTs `{title, text, time}` as JSON with curl. Address and body go in a curl config on stdin, so
/// neither shows in the process list (webhook addresses often carry a secret). Fails on an HTTP
/// error or after ten seconds.
pub fn webhook_send(url: &str, title: &str, text: &str, time: u64) -> Result<(), String> {
    use std::io::Write;
    let body = serde_json::json!({ "title": title, "text": text, "time": time }).to_string();
    let config = webhook_config(url, &body);
    let mut child = crate::platform::proc::no_window(&mut std::process::Command::new(crate::tools::CURL))
        .args([
            "-q",
            "-sS",
            "-g",
            "-f",
            "--proto",
            "=https",
            "--max-time",
            "10",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-K",
            "-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        // A curl that exits early closes the pipe; its own exit status says why, so this error is not reported.
        let _ = stdin.write_all(config.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iokit::Battery;

    fn on() -> AlertSettings {
        AlertSettings { enabled: true, ..Default::default() }
    }

    #[test]
    fn notification_text_cannot_leave_its_quotes_or_become_an_option() {
        assert_eq!(
            applescript("CPU", "say \"hi\" \\ bye", "Ping"),
            "display notification \"say \\\"hi\\\" \\\\ bye\" with title \"Top Frame\" subtitle \"CPU\" sound name \"Ping\""
        );
        assert!(!applescript("a", "b", "not a sound").contains("sound name"));
        assert_eq!(notify_send_args("-u critical", "a < b & c"), ["--app-name=Top Frame", "--", "-u critical", "a &lt; b &amp; c"]);
    }

    /// The toast script is only ever run on Windows, so at least PowerShell must accept it there.
    #[cfg(windows)]
    #[test]
    fn powershell_parses_the_toast_script() {
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", "[void][scriptblock]::Create($env:TOPFRAME_SCRIPT)"])
            .env("TOPFRAME_SCRIPT", TOAST)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    fn stalled_fan_while_hot_and_deficit_charger_alert_once_per_cooldown() {
        use crate::stats::{Fan, Sensors};
        let (mut e, cfg) = (Engine::default(), AlertSettings { charger_short: true, ..on() });
        let v = ping::View::default();
        let hot_stall = Snapshot {
            cpu_temp: Some(95.0),
            sensors: Some(Sensors { fans: vec![Fan { rpm: 0.0, min: 1200.0, max: 6000.0 }], ..Default::default() }),
            ..Default::default()
        };
        for t in 0..4 {
            assert!(!e_keys(&mut e, t, &cfg, &hot_stall, &v).contains(&"fan"), "needs several readings");
        }
        assert!(e_keys(&mut e, 4, &cfg, &hot_stall, &v).contains(&"fan"));
        let cool = Snapshot { cpu_temp: Some(60.0), ..hot_stall.clone() };
        assert!(!e_keys(&mut e, 5, &cfg, &cool, &v).contains(&"fan"), "a cool Mac is not a stalled fan");
        let short = Snapshot { charger_deficit: Some((30, 45.0)), ..Default::default() };
        assert!(e_keys(&mut e, 6, &cfg, &short, &v).contains(&"charger"));
        assert!(
            !e_keys(&mut e, 7, &AlertSettings { charger_short: false, ..cfg.clone() }, &short, &v).contains(&"charger"),
            "the setting silences it"
        );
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
    fn battery_full_is_retried_when_the_cooldown_blocked_it() {
        let mut cfg = on(); // default cooldown, not zero
        cfg.battery_full = true;
        let v = ping::View::default();
        let mut e = Engine::default();
        let at = |percent: f32, plugged: bool| Snapshot {
            battery: Some(Battery { percent, plugged, full: percent >= 100.0, ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(e_keys(&mut e, 1, &cfg, &at(100.0, true), &v), ["batt_full"]);
        e_keys(&mut e, 2, &cfg, &at(90.0, false), &v); // unplugged
        assert!(e_keys(&mut e, 5, &cfg, &at(100.0, true), &v).is_empty(), "inside the cooldown");
        assert!(!e.full_sent, "a blocked notice does not use up the charge");
        assert_eq!(e_keys(&mut e, 700, &cfg, &at(100.0, true), &v), ["batt_full"], "sent once the cooldown ends");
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
        let low = vec![("aa".into(), "Keyboard".into(), 15)];
        assert_eq!(e.evaluate_bluetooth(&low, 15).len(), 1);
        assert!(e.evaluate_bluetooth(&low, 15).is_empty());
        e.evaluate_bluetooth(&[("aa".into(), "Keyboard".into(), 16)], 15);
        assert_eq!(e.evaluate_bluetooth(&low, 15).len(), 1);
        e.evaluate_bluetooth(&[], 15);
        assert_eq!(e.evaluate_bluetooth(&low, 15).len(), 1);
    }

    #[test]
    fn headphones_do_not_alert_again_each_time_the_dashboard_opens() {
        let mut e = Engine::default();
        let low = vec![("Buds".into(), "Buds".into(), 12)];
        assert_eq!(e.evaluate_bluetooth(&low, 15).len(), 1);
        e.evaluate_bluetooth(&[], 15);
        assert!(e.evaluate_bluetooth(&low, 15).is_empty());
        e.evaluate_bluetooth(&[("Buds".into(), "Buds".into(), 90)], 15);
        assert_eq!(e.evaluate_bluetooth(&low, 15).len(), 1);
    }

    #[test]
    fn bluetooth_devices_sharing_a_name_alert_separately() {
        let mut e = Engine::default();
        let both = vec![("aa".into(), "Keyboard".into(), 10), ("bb".into(), "Keyboard".into(), 12)];
        let first = e.evaluate_bluetooth(&both, 15);
        assert_eq!(first.len(), 1, "one combined notice");
        assert_eq!(
            first[0].body, "2 devices are low: Keyboard is at 10%, Keyboard is at 12%.",
            "the second keyboard is not hidden by the first"
        );
        // The first recovers while the second stays low: only the first re-arms.
        e.evaluate_bluetooth(&[("aa".into(), "Keyboard".into(), 90), ("bb".into(), "Keyboard".into(), 12)], 15);
        let again = e.evaluate_bluetooth(&both, 15);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].body, "Keyboard is at 10%.");
    }

    #[test]
    fn bluetooth_threshold_is_inclusive_and_configurable() {
        let mut e = Engine::default();
        let mouse = |pct| vec![("m".into(), "Mouse".into(), pct)];
        // At the threshold fires; one point above does not.
        assert!(e.evaluate_bluetooth(&mouse(21), 20).is_empty());
        assert_eq!(e.evaluate_bluetooth(&mouse(20), 20).len(), 1);
        let mut e = Engine::default();
        assert!(e.evaluate_bluetooth(&mouse(16), 15).is_empty());
        assert_eq!(e.evaluate_bluetooth(&mouse(15), 15).len(), 1);
    }

    #[test]
    fn a_rule_cooldown_overrides_the_global_one_for_that_rule_only() {
        let mut cfg = on();
        cfg.mem_critical = true;
        cfg.disk_free_pct = 50;
        cfg.rule_cooldown.insert("mem".into(), 1);
        let s = Snapshot { mem_pressure: 3, disk_total: 100, disk_used: 90, ..Default::default() };
        let v = ping::View::default();
        let mut e = Engine::default();
        assert_eq!(e_keys(&mut e, 0, &cfg, &s, &v), ["mem", "disk"]);
        // Two minutes later: mem's own 1-minute cooldown has passed, disk still waits for the global 10.
        assert_eq!(e_keys(&mut e, 120, &cfg, &s, &v), ["mem"]);
        assert_eq!(e_keys(&mut e, 620, &cfg, &s, &v), ["mem", "disk"]);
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
        assert_eq!(breaks_between(&mut e, 0, 1200, &cfg, &s, &v), [1200]);
        e.idle_s = 400.0; // walked away
        assert!(breaks_between(&mut e, 1260, 1260, &cfg, &s, &v).is_empty());
        e.idle_s = 0.0;
        assert!(breaks_between(&mut e, 1320, 2400, &cfg, &s, &v).is_empty(), "the clock restarted after the break");
        assert_eq!(breaks_between(&mut e, 2460, 2520, &cfg, &s, &v), [2520]);
    }

    #[test]
    fn time_with_alerts_off_is_not_time_at_the_mac() {
        let mut cfg = on();
        cfg.break_min = 20;
        let mut off = cfg.clone();
        off.enabled = false;
        let (v, s, mut e) = (ping::View::default(), Snapshot::default(), Engine::default());
        assert!(e_keys(&mut e, 0, &cfg, &s, &v).is_empty());
        assert!(e_keys(&mut e, 3600, &off, &s, &v).is_empty());
        assert!(e_keys(&mut e, 3601, &cfg, &s, &v).is_empty(), "re-enabling starts a fresh break clock");
        assert_eq!(breaks_between(&mut e, 3661, 4801, &cfg, &s, &v), [4801]);
    }

    /// The times in `from..=to`, sampled every minute, at which a break reminder fired.
    fn breaks_between(e: &mut Engine, from: u64, to: u64, cfg: &AlertSettings, s: &Snapshot, v: &ping::View) -> Vec<u64> {
        (from..=to).step_by(60).filter(|t| e_keys(e, *t, cfg, s, v).contains(&"break")).collect()
    }

    #[test]
    fn weekly_summary_slot_is_the_latest_one_passed() {
        // 2026-12-20 is a Sunday; the summary is due on Sundays (6) at 09:00.
        let at = |d: &str, h: u32| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap().and_hms_opt(h, 0, 0).unwrap();
        assert_eq!(weekly_key(at("2026-12-20", 10), 6, 9), "2026-12-20T09", "passed today");
        assert_eq!(weekly_key(at("2026-12-20", 8), 6, 9), "2026-12-13T09", "not yet today: last week's");
        assert_eq!(weekly_key(at("2026-12-23", 12), 6, 9), "2026-12-20T09", "a Wednesday");
        assert_eq!(weekly_key(at("2026-12-21", 3), 0, 9), "2026-12-14T09", "a Monday slot seen on Monday morning");
        assert_eq!(weekly_due(at("2026-12-23", 12), 6, 9, "2026-12-13T09"), Some("2026-12-20T09".into()));
        assert_eq!(weekly_due(at("2026-12-23", 12), 6, 9, "2026-12-20T09"), None, "already sent this week");
        // A Mac asleep through the slot: due on the first look after waking, and then only once.
        assert_eq!(weekly_due(at("2027-01-04", 15), 6, 9, "2026-12-20T09"), Some("2027-01-03T09".into()));
        assert_eq!(weekly_due(at("2027-01-04", 16), 6, 9, "2027-01-03T09"), None);
    }

    #[test]
    fn webhook_config_quotes_the_address_and_the_body() {
        let body = serde_json::json!({ "title": "A \"quoted\" title", "text": "back\\slash" }).to_string();
        let cfg = webhook_config("https://hooks.example.com/a?b=1", &body);
        let mut lines = cfg.lines();
        assert_eq!(lines.next(), Some("url = \"https://hooks.example.com/a?b=1\""));
        // curl's config unquoting: `\\` is a backslash, `\"` a quote.
        let data = lines.next().unwrap().strip_prefix("data-binary = \"").unwrap().strip_suffix('"').unwrap();
        let (mut out, mut chars) = (String::new(), data.chars());
        while let Some(c) = chars.next() {
            out.push(if c == '\\' { chars.next().unwrap() } else { c });
        }
        assert_eq!(out, body);
    }

    #[test]
    fn history_keeps_the_newest_fifty_newest_first() {
        let mut h = History::default();
        for i in 0..(HISTORY_MAX as u64 + 3) {
            h.record(i, "cpu", "High CPU load", Outcome::Shown, "");
        }
        let all = h.newest_first();
        assert_eq!(all.len(), HISTORY_MAX);
        assert_eq!(all[0].at, HISTORY_MAX as u64 + 2, "newest first");
        assert_eq!(all.last().unwrap().at, 3, "the three oldest were dropped");
        assert!(all.windows(2).all(|w| w[0].at > w[1].at));
        h.record(0, "mem", "Memory pressure is critical", Outcome::Held, "quiet hours");
        assert_eq!(h.newest_first()[0].reason, "quiet hours");
        h.clear();
        assert!(h.newest_first().is_empty());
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

    #[test]
    fn a_second_portal_or_throttling_waits_for_the_cooldown_and_is_not_lost() {
        let (mut e, mut cfg) = (Engine::default(), on());
        (cfg.captive, cfg.thermal) = (true, true);
        let (open, cool) = (ping::View::default(), Snapshot::default());
        let portal = ping::View { captive: ping::Captive { state: "portal".into(), url: None }, ..Default::default() };
        let hot = Snapshot { thermal: 2, ..Default::default() };
        assert_eq!(e_keys(&mut e, 0, &cfg, &hot, &portal), ["captive", "thermal"]);
        assert!(e_keys(&mut e, 60, &cfg, &cool, &open).is_empty());
        // Another network's sign-in page, and hot again, inside the ten minutes of the first notice.
        assert!(e_keys(&mut e, 120, &cfg, &hot, &portal).is_empty());
        assert_eq!(e_keys(&mut e, 700, &cfg, &hot, &portal), ["captive", "thermal"], "still so once the cooldown is over");
        assert!(e_keys(&mut e, 9000, &cfg, &hot, &portal).is_empty(), "each stretch is announced once");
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
