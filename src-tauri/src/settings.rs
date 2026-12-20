//! User settings: one small JSON file, sanitized on every load and save.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Modules that can appear in the menu bar, in the order the settings list them.
pub const MODULES: [&str; 19] = [
    "cpu", "mem", "gpu", "disk", "net", "batt", "ping", "temp", "wifi", "clock", "timer", "awake", "power", "fan", "date", "today", "load",
    "privacy", "vpn",
];
/// Widget styles a module can be drawn with. `auto` picks the module's default. `pie` is a filled
/// wedge (Stats' pie chart); `status` is PingBar's coloured dot and loss ring (ping only).
pub const STYLES: [&str; 8] = ["auto", "bars", "line", "gauge", "ring", "pie", "text", "status"];
pub const CHEVRON_STYLES: [&str; 9] = ["chevron", "arrow", "dots", "eye", "line", "circle", "grid", "panel", "twodots"];
/// Version of the settings file layout this build writes. A file without `schema` is version 0.
/// New migrations go in `Settings::migrate`, and each one is covered by a test that starts from a
/// fixture of the release it came from.
pub const SCHEMA_VERSION: u32 = 2;
/// The fields `Settings::load` last had to change, as (field, value now in use), for the Settings page.
static ADJUSTED: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
/// Global shortcuts that can be changed: (id, default accelerator, what it does).
pub const HOTKEYS: [(&str, &str, &str); 8] = [
    ("toggle", "Alt+Cmd+Comma", "Reveal or hide menu bar icons"),
    ("reveal_all", "Ctrl+Alt+Cmd+Comma", "Reveal every icon"),
    ("dashboard", "Alt+Cmd+Period", "Open the dashboard"),
    ("find", "Alt+Cmd+KeyK", "Find a menu bar app"),
    ("awake", "Alt+Cmd+KeyA", "Keep awake on or off"),
    ("pause", "Alt+Cmd+KeyP", "Pause or resume monitoring"),
    ("timer", "", "Start or stop a 25 minute focus timer"),
    ("folder_cycle", "", "Cycle menu bar folders"),
];
/// Tray menu entries that can be left out (Dimble's right-click menu card).
pub const MENU_ITEMS: [&str; 11] =
    ["stats", "copy", "numbers", "hide", "awake", "powerbank", "lid", "schedule", "timer", "pause", "sparkline"];
pub const ALERT_SOUNDS: &[&str] = &["Basso", "Glass", "Ping", "Pop", "Sosumi", "Submarine", "Tink"];
/// Dashboard backdrop. Only `solid` is supported: the translucent options (classic blur, Liquid Glass)
/// need a transparent page, which costs GPU memory.
pub const MATERIALS: [&str; 1] = ["solid"];
/// What closing the lid does while the lid action is armed (Lidkill's modes). `nuke` halts
/// without flushing the disk cache: closest to pulling the power, and it can lose data.
pub const LID_ACTIONS: [&str; 5] = ["poweroff", "reboot", "hard", "hard-restart", "nuke"];
/// Power source the lid action is limited to.
pub const LID_WHEN: [&str; 3] = ["any", "battery", "ac"];
/// What happens when a timed keep-awake session runs out.
pub const END_ACTIONS: [&str; 3] = ["none", "display", "sleep"];
/// What the scheduled power action does.
pub const SCHEDULE_ACTIONS: [&str; 2] = ["poweroff", "reboot"];
/// Which days the scheduled power action runs.
pub const SCHEDULE_REPEAT: [&str; 4] = ["daily", "weekdays", "weekends", "once"];

/// Keep-awake sessions: options, limits and triggers (a session runs while any trigger is true).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AwakeSettings {
    /// Also keep the display on; off lets the screen sleep while the Mac stays awake.
    pub display: bool,
    /// Notification when a session starts or ends.
    pub notify: bool,
    /// Begin an open-ended session when Top Frame starts.
    pub start_at_launch: bool,
    /// End the session on battery at or below this percent; 0 = never.
    pub low_battery: u32,
    /// Trigger: while on the power adapter.
    pub on_power: bool,
    /// Trigger: while any of these processes run (for example `Xcode`).
    pub apps: Vec<String>,
    /// Trigger: while connected to one of these Wi-Fi networks.
    pub wifi: Vec<String>,
    /// Trigger: while the battery is at or above this percent; 0 = off.
    pub battery_above: u32,
    /// Trigger: while the CPU is at or above this percent; 0 = off.
    pub cpu_above: u32,
    /// Use macOS clamshell mode for sessions started yourself (requires AC power and a supported
    /// external-display setup; the process-scoped sleep assertion needs no administrator access).
    pub lid: bool,
    /// Length of a session started from the menu toggle, `topframe awake` or at launch, in
    /// minutes; 0 = until stopped.
    pub default_minutes: u32,
    /// One of `END_ACTIONS`: sleep the display or the Mac when a timed session runs out.
    pub end_action: String,
    /// Trigger: while the countdown timer runs.
    pub timer: bool,
    /// End the session when the CPU reaches this temperature in °C; 0 = never.
    pub max_temp_c: u32,
    /// Trigger: while the network moves at least this many KB/s (a download or upload), held
    /// for a minute after it drops; 0 = off.
    pub net_kbps: u32,
    /// Trigger: while an external display is connected.
    pub external_display: bool,
    /// Trigger: while one of these Bluetooth devices (by name) is connected. The session ends a
    /// minute after the last one drops.
    pub bluetooth_devices: Vec<String>,
    /// Trigger: while the frontmost app fills a whole display (full-screen mode).
    pub fullscreen: bool,
    /// Trigger: while an AI coding agent in `agent_names` is working (Claude Code, OpenCode,
    /// Kilo Code, Codex...). The session ends once every agent has been idle for `agent_idle_min`.
    pub agents: bool,
    /// Process names of the agents, matched exactly (case matters, so the Claude desktop app is
    /// not the `claude` command line).
    pub agent_names: Vec<String>,
    /// Minutes an agent must stay quiet before it counts as done (1-30).
    pub agent_idle_min: u32,
    /// One of `END_ACTIONS`: what happens when the last agent finishes and nothing else keeps
    /// the Mac awake.
    pub agent_end_action: String,
    /// Keep working with the lid closed while an agent works (uses macOS's built-in assertion).
    pub agent_lid: bool,
    /// Trigger: during calls, while any app uses the camera or the microphone.
    pub calls: bool,
    /// Trigger: while sound plays through the default output.
    pub audio: bool,
    /// Trigger: on `schedule_days` between `schedule_from` and `schedule_to` (minutes after midnight).
    pub schedule: bool,
    /// Weekdays the schedule runs on, 0 = Monday.
    pub schedule_days: Vec<u8>,
    pub schedule_from: u32,
    pub schedule_to: u32,
    /// Minutes "Add time" adds to a running timed session (1-480).
    pub extend_minutes: u32,
    /// Trigger: while a Time Machine backup runs, so the Mac does not sleep and stop it part-way.
    pub backup: bool,
}

/// Agents recognised out of the box: the command each one runs as.
pub const AGENT_NAMES: [&str; 13] =
    ["claude", "claude-code", "opencode", "kilo", "kilocode", "codex", "gemini", "aider", "cursor-agent", "goose", "amp", "crush", "qwen"];

impl Default for AwakeSettings {
    fn default() -> Self {
        Self {
            display: true,
            notify: true,
            start_at_launch: false,
            low_battery: 0,
            on_power: false,
            apps: vec![],
            wifi: vec![],
            battery_above: 0,
            cpu_above: 0,
            lid: true,
            default_minutes: 0,
            end_action: "none".into(),
            timer: false,
            max_temp_c: 0,
            net_kbps: 0,
            external_display: false,
            bluetooth_devices: vec![],
            fullscreen: false,
            agents: false,
            agent_names: AGENT_NAMES.iter().map(|s| s.to_string()).collect(),
            agent_idle_min: 2,
            agent_end_action: "none".into(),
            agent_lid: false,
            calls: false,
            audio: false,
            schedule: false,
            schedule_days: vec![0, 1, 2, 3, 4],
            schedule_from: 9 * 60,
            schedule_to: 17 * 60,
            extend_minutes: 30,
            backup: false,
        }
    }
}

impl AwakeSettings {
    pub fn sanitize(&mut self) {
        self.low_battery = self.low_battery.min(90);
        self.battery_above = self.battery_above.min(100);
        self.cpu_above = self.cpu_above.min(100);
        self.default_minutes = self.default_minutes.min(1440);
        one_of(&mut self.end_action, &END_ACTIONS, "none");
        self.max_temp_c = if self.max_temp_c == 0 { 0 } else { self.max_temp_c.clamp(50, 110) };
        self.net_kbps = self.net_kbps.min(1_000_000);
        self.agent_idle_min = self.agent_idle_min.clamp(1, 30);
        self.extend_minutes = self.extend_minutes.clamp(1, 480);
        one_of(&mut self.agent_end_action, &END_ACTIONS, "none");
        self.schedule_days.retain(|d| *d < 7);
        self.schedule_days.sort_unstable();
        self.schedule_days.dedup();
        self.schedule_from = self.schedule_from.min(1439);
        self.schedule_to = self.schedule_to.min(1440);
        for list in [&mut self.apps, &mut self.wifi, &mut self.agent_names] {
            list.iter_mut().for_each(|s| clip(s, 60));
            list.retain(|s| !s.is_empty());
            dedupe(list);
            list.truncate(20);
        }
    }
}

/// Power bank mode: carry the sleeping Mac in a bag and charge a phone from it without waking the
/// display or letting it idle-sleep. The mode keeps the Mac awake with the lid shut (so the USB
/// ports stay powered) and lets the screen sleep; it stops itself before the battery is drained.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PowerbankSettings {
    /// Stop the mode once the battery drops to or below this percent, even if that lets the Mac
    /// sleep again. 0 = never (charge the phone until the Mac dies).
    pub min_battery: u32,
    /// Stop the mode when the CPU reaches this temperature in °C; 0 = never. A closed Mac in a
    /// bag has no airflow, so this is the mode's safety stop.
    pub max_temp_c: u32,
    /// Let the screen sleep while the Mac stays awake (it is dark with the lid shut anyway).
    pub screen_off: bool,
    /// Space out Top Frame's own menu bar updates to cut the app's share of the heat.
    pub slow_updates: bool,
    /// Switch macOS Low Power Mode on while the mode runs (needs the power helper; it reduces
    /// background activity system-wide). Turned off again when the mode stops.
    pub low_power: bool,
    /// Notification when the mode starts or stops.
    pub notify: bool,
}

impl Default for PowerbankSettings {
    fn default() -> Self {
        Self { min_battery: 15, max_temp_c: 85, screen_off: true, slow_updates: true, low_power: true, notify: true }
    }
}

/// Lid action (merged from Lidkill): what closing the lid does while armed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct LidSettings {
    /// One of `LID_ACTIONS`.
    pub action: String,
    /// Seconds the lid must stay shut before the action runs (0-60). Opening it cancels.
    pub delay_s: u32,
    /// One of `LID_WHEN`.
    pub when: String,
    /// Ignore lid closes while an external display is connected (clamshell use at a desk).
    pub ignore_external: bool,
    /// Notification when a countdown starts.
    pub notify: bool,
    /// Log what would happen instead of doing it.
    pub dry_run: bool,
    /// Arm when Top Frame starts.
    pub arm_at_launch: bool,
    /// Armed (until stopped) when Top Frame last ran: it arms again at launch, without a password
    /// once the power helper is installed. Kept by Top Frame, not edited by the settings page.
    pub armed: bool,
    /// Run `hook` right before the action. Off by default; the path alone does nothing.
    pub hook_enabled: bool,
    /// Absolute path of a script of yours, run as you (never as root).
    pub hook: String,
    /// Seconds the hook may run before it is stopped (1-30).
    pub hook_timeout_s: u32,
    /// Opening the lid cancels a countdown (else only the menu or the Lid Page do).
    pub cancel_on_open: bool,
    /// The countdown notification plays a sound.
    pub sound: bool,
    /// Lid Page (from Lidkill): on lid close, show this site with the countdown and a Cancel
    /// button (visible on an external display while the lid is shut).
    pub page_enabled: bool,
    pub page_url: String,
    /// Countdown while the Lid Page shows (5-120 s).
    pub page_secs: u32,
}

impl Default for LidSettings {
    fn default() -> Self {
        Self {
            action: "poweroff".into(),
            delay_s: 1,
            when: "any".into(),
            ignore_external: false,
            notify: false,
            dry_run: false,
            arm_at_launch: false,
            armed: false,
            hook_enabled: false,
            hook: String::new(),
            hook_timeout_s: 5,
            cancel_on_open: true,
            sound: false,
            page_enabled: false,
            page_url: String::new(),
            page_secs: 25,
        }
    }
}

impl LidSettings {
    pub fn sanitize(&mut self) {
        one_of(&mut self.action, &LID_ACTIONS, "poweroff");
        self.delay_s = self.delay_s.min(60);
        one_of(&mut self.when, &LID_WHEN, "any");
        clip(&mut self.hook, 1024);
        self.hook_timeout_s = self.hook_timeout_s.clamp(1, 30);
        clip(&mut self.page_url, 2048);
        self.page_secs = self.page_secs.clamp(5, 120);
    }
}

/// Shut down or restart at a local clock time, with a countdown that can be cancelled.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ScheduleSettings {
    /// Off by default: a scheduled shutdown is opt-in.
    pub enabled: bool,
    /// Local time of day, minutes after midnight (0-1439).
    pub at: u32,
    /// One of `SCHEDULE_ACTIONS`.
    pub action: String,
    /// One of `SCHEDULE_REPEAT`.
    pub repeat: String,
    /// Countdown before the action, in seconds (0-300). 0 = no countdown.
    pub warn_s: u32,
    /// Notification when the countdown starts.
    pub notify: bool,
    /// Log what would happen instead of doing it.
    pub dry_run: bool,
}

impl Default for ScheduleSettings {
    fn default() -> Self {
        Self { enabled: false, at: 23 * 60, action: "poweroff".into(), repeat: "daily".into(), warn_s: 60, notify: true, dry_run: false }
    }
}

impl ScheduleSettings {
    pub fn sanitize(&mut self) {
        self.at = self.at.min(1439);
        one_of(&mut self.action, &SCHEDULE_ACTIONS, "poweroff");
        // A day set (`mon,wed,fri`) is kept in week order; any other unknown value becomes daily.
        match crate::schedule::day_mask(&self.repeat).filter(|m| *m != 0) {
            Some(mask) => self.repeat = crate::schedule::mask_name(mask),
            None => one_of(&mut self.repeat, &SCHEDULE_REPEAT, "daily"),
        }
        self.warn_s = self.warn_s.min(300);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct HideSettings {
    pub enabled: bool,
    /// Seconds before icons hide again after a reveal; 0 = never.
    pub auto_rehide_s: u32,
    /// Apps whose icons are always shown (Dimble's "Visible" section).
    #[serde(alias = "keep_visible")]
    pub visible: Vec<String>,
    /// Apps you picked to hide: they come back on a reveal (Dimble's "Hidden" section).
    pub hidden: Vec<String>,
    /// Where apps you have not sorted go: true keeps them visible, so only the apps you pick are
    /// hidden; false hides every app that is not in Visible (the Dimble way). Unset in settings
    /// written before 2.1: `sanitize` keeps those that curated a Visible list on the Dimble way.
    #[serde(default)] // missing reads as None (not the struct default), so `sanitize` can migrate
    pub show_new: Option<bool>,
    /// Apps that only come back on "reveal all" (Dimble's "Always Hidden" section).
    pub always_hidden: Vec<String>,
    /// Allowed system items while hidden, 0..=8 (macOS 27+).
    pub system_items: Vec<i32>,
    /// Reveal when the pointer rests in the menu bar's right part.
    pub hover: bool,
    pub hover_delay_ms: u32,
    /// Hide again as soon as you click somewhere else.
    pub click_away: bool,
    /// Middle click anywhere in the menu bar reveals or hides.
    pub middle_click: bool,
    /// The middle click also brings the Always Hidden section (Dimble lets it show either).
    pub middle_click_all: bool,
    /// A click on empty menu bar space reveals or hides.
    pub empty_click: bool,
    /// Show a chevron status item that reveals and hides.
    pub chevron: bool,
    pub chevron_style: String,
    /// Share of the menu bar's right side that arms hover reveal, in percent (15-90).
    pub hover_width: u32,
    /// A right click on empty menu bar space reveals or hides, like `empty_click` does for the left.
    pub empty_right_click: bool,
    /// Apps that stay visible during a Meeting, on top of the bare bar (clock and Top Frame).
    pub meeting_visible: Vec<String>,
}

impl Default for HideSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_rehide_s: 10,
            visible: vec![],
            hidden: vec![],
            show_new: Some(true),
            always_hidden: vec![],
            system_items: (0..=8).collect(),
            hover: false,
            hover_delay_ms: 300,
            click_away: true,
            middle_click: true,
            middle_click_all: false,
            empty_click: false,
            chevron: true,
            chevron_style: "chevron".into(),
            hover_width: 45,
            empty_right_click: false,
            meeting_visible: vec![],
        }
    }
}

/// Opt-in notifications. Every rule has its own threshold; `0` switches a rule off.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AlertSettings {
    pub enabled: bool,
    pub cpu_pct: u32,
    pub cpu_secs: u32,
    pub mem_critical: bool,
    pub disk_free_pct: u32,
    pub battery_low: u32,
    pub battery_full: bool,
    pub temp_c: u32,
    pub ping_ms: u32,
    pub loss_pct: u32,
    pub outage: bool,
    pub captive: bool,
    pub cooldown_min: u32,
    /// Remind to restart after this many days of uptime; 0 is off.
    pub restart_days: u32,
    /// No notifications from this hour to `quiet_to` (local time); equal hours = never quiet.
    pub quiet_from: u32,
    pub quiet_to: u32,
    /// Data moved today (down + up) above this many GB; 0 is off.
    pub data_gb: u32,
    /// Swap in use above this many GB; 0 is off.
    pub swap_gb: u32,
    /// Battery charged to this level on the adapter; 0 is off (`battery_full` covers 100%).
    pub battery_charged: u32,
    /// The Wi-Fi network changed.
    pub wifi_change: bool,
    /// A VPN connected or disconnected.
    pub vpn: bool,
    /// macOS slows the Mac down because it is hot (thermal state serious or critical).
    pub thermal: bool,
    /// A break reminder after this many minutes at the Mac; 0 is off.
    pub break_min: u32,
    pub bluetooth_low: bool,
    /// Suggest a stretch on battery after this many days on the adapter at 95 % or more; 0 is off.
    pub drain_days: u32,
    /// Remind to calibrate the battery this many months after `calibrated_on`; 0 is off.
    pub calibrate_months: u32,
    /// The last calibration the user logged on the Battery page, `YYYY-MM-DD`; empty when none.
    pub calibrated_on: String,
    /// Alert groups each mode still shows, keyed by `Mode::key`: any of `ALERT_GROUPS`. A mode
    /// with no entry shows every group.
    pub mode_groups: BTreeMap<String, Vec<String>>,
    /// The charger is rated below the Mac's draw for five minutes, so the battery drains while plugged in.
    pub charger_short: bool,
    /// A fan stalls (0 rpm) while the CPU is at or above this many °C; 0 is off.
    pub fan_stall_c: u32,
    /// Battery level (percent) at or below which the Bluetooth low-battery notice fires.
    pub bluetooth_low_pct: u32,
    /// Per-rule repeat cooldown in minutes, by rule key (`RULE_KEYS`). A rule without an entry uses `cooldown_min`.
    pub rule_cooldown: std::collections::BTreeMap<String, u32>,
    /// Each shown notice is also POSTed as JSON to this `https://` address; empty is off.
    pub webhook_url: String,
    /// A weekly summary (uptime, outages, battery health) at `weekly_day` (0 = Monday) and `weekly_hour`.
    pub weekly_summary: bool,
    pub weekly_day: u32,
    pub weekly_hour: u32,
    /// The slot last sent or first seen, `YYYY-MM-DDTHH` (local); empty until the first look. Kept in the
    /// settings so it survives a restart, and it is what makes a summary due once per week.
    pub weekly_sent: String,
}

/// A webhook address Top Frame will post to: https only, no spaces or control characters, a sane length.
pub fn valid_webhook(url: &str) -> bool {
    url.len() <= 2048 && url.strip_prefix("https://").is_some_and(|host| !host.is_empty()) && url.bytes().all(|b| b.is_ascii_graphic())
}

/// The groups a mode can let through: battery, thermal, network, and other (everything else).
pub const ALERT_GROUPS: [&str; 4] = ["battery", "thermal", "network", "other"];

/// Today's choices: Gaming and Cooldown show battery and thermal notices, Battery Saver only
/// battery, Meeting none.
fn default_mode_groups() -> BTreeMap<String, Vec<String>> {
    // Sorted, as `sanitize` keeps them, so the defaults need no cleaning.
    let list = |names: &[&str]| {
        let mut v = names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        v.sort_unstable();
        v
    };
    BTreeMap::from([
        ("work".to_string(), list(&ALERT_GROUPS)),
        ("gaming".to_string(), list(&["battery", "thermal"])),
        ("cooldown".to_string(), list(&["battery", "thermal"])),
        ("battery_saver".to_string(), list(&["battery"])),
        ("meeting".to_string(), list(&[])),
    ])
}

/// Alert rule keys that take their own cooldown in `rule_cooldown`.
pub const RULE_KEYS: [&str; 18] = [
    "cpu",
    "mem",
    "disk",
    "batt_low",
    "batt_full",
    "temp",
    "ping",
    "loss",
    "outage",
    "outage_end",
    "captive",
    "swap",
    "charged",
    "wifi",
    "vpn",
    "thermal",
    "bluetooth_low",
    "data",
];

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            cpu_pct: 90,
            cpu_secs: 30,
            mem_critical: true,
            disk_free_pct: 10,
            battery_low: 20,
            battery_full: false,
            temp_c: 95,
            ping_ms: 0,
            loss_pct: 20,
            outage: true,
            captive: true,
            cooldown_min: 10,
            restart_days: 0,
            quiet_from: 0,
            quiet_to: 0,
            data_gb: 0,
            swap_gb: 0,
            battery_charged: 0,
            wifi_change: false,
            vpn: false,
            thermal: true,
            break_min: 0,
            bluetooth_low: false,
            drain_days: 0,
            calibrate_months: 0,
            calibrated_on: String::new(),
            mode_groups: default_mode_groups(),
            charger_short: false,
            fan_stall_c: 90,
            bluetooth_low_pct: 15,
            rule_cooldown: Default::default(),
            webhook_url: String::new(),
            weekly_summary: false,
            weekly_day: 0,
            weekly_hour: 9,
            weekly_sent: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub bar: Vec<String>,
    /// `items`: one status item per module (like Stats). `single`: one combined item.
    pub bar_mode: String,
    pub bar_labels: bool,
    /// Numbers only: no graph, capsule or ring next to any module.
    pub bar_text_only: bool,
    pub bar_interval_s: u32,
    /// Slower menu bar updates while on battery, in seconds; 0 = same as `bar_interval_s`.
    pub battery_interval_s: u32,
    /// Per-module widget style (see `STYLES`); missing = `auto`.
    pub widgets: BTreeMap<String, String>,
    pub ping_hosts: Vec<String>,
    pub ping_interval_s: u32,
    pub ping_warn_ms: u32,
    pub loss_window: u32,
    /// `passive`: loss from the regular probes. `active`: extra probe bursts (PingBar style).
    pub loss_mode: String,
    pub active_interval_s: u32,
    pub active_burst: u32,
    pub dns_probe: bool,
    pub captive_check: bool,
    /// Switch DNS back to the system default while a captive portal is active (asks for a
    /// password, like any DNS change).
    pub dns_auto_revert: bool,
    pub public_ip: bool,
    /// Look up the public IP's approximate city and country for the VPN stat (ipinfo.io).
    pub vpn_geo: bool,
    pub paused: bool,
    /// Show a Dock icon (off by default, like Stats).
    pub dock_icon: bool,
    /// One of `MATERIALS`; read when the dashboard opens.
    pub material: String,
    /// Seconds a closed dashboard stays ready (hidden) so opening it again is instant; then its
    /// process and memory are freed. 0 = free at once (lightest).
    pub ui_keep_s: u32,
    /// Install new releases automatically: checked every 6 hours, installed while Top Frame is
    /// idle (no keep-awake session, timer, lid countdown or open window), then restarted.
    pub update_check: bool,
    /// Count each app's network traffic per day (a cheap `nettop` reading every 5 s while traffic flows, else once a minute).
    pub net_apps: bool,
    pub awake: AwakeSettings,
    pub powerbank: PowerbankSettings,
    pub lid: LidSettings,
    /// Scheduled power off or restart at a clock time.
    pub schedule: ScheduleSettings,
    /// Extra IANA time zones shown in the dashboard, e.g. `Europe/Berlin`.
    pub clocks: Vec<String>,
    pub alerts: AlertSettings,
    pub hide: HideSettings,
    /// Global shortcuts by `HOTKEYS` id: an accelerator such as `Alt+Cmd+KeyA`, or "" for none.
    /// Missing ids keep their default.
    pub hotkeys: BTreeMap<String, String>,
    /// `MENU_ITEMS` left out of the tray menu.
    pub menu_hide: Vec<String>,
    /// Updates include beta releases (GitHub pre-releases).
    pub update_beta: bool,
    /// Packet loss at or above this percent turns the PingBar ring amber, `loss_bad_pct` red.
    pub loss_warn_pct: u32,
    pub loss_bad_pct: u32,
    /// Opacity of separators in the menu bar, 10-100 %.
    pub sep_opacity: u32,
    /// 12-hour clock (`2:41` instead of `14:41`) in the menu bar.
    pub clock_12h: bool,
    /// The timer plays a sound when it ends.
    pub timer_sound: bool,
    pub mode_auto: crate::modes::SettingsAuto,
    pub dvr_enabled: bool,
    pub agent_history: bool,
    pub leak_hours: u32,
    pub mcp_writes: bool,
    pub theme_install: Option<serde_json::Value>,
    pub layouts: crate::layouts::Layouts,
    pub bar_templates: BTreeMap<String, String>,
    pub bar_thresholds: bool,
    pub alert_sounds: BTreeMap<String, String>,
    pub metered_wifi: Vec<String>,
    pub app_quotas_mb: BTreeMap<String, u64>,
    /// Screenshots also go to the clipboard (they are always saved to Downloads).
    pub screenshot_clipboard: bool,
    /// Run the speed test every this many hours while Top Frame runs; 0 = off.
    pub speed_every_h: u32,
    /// Extra DNS resolver ranked by the DNS benchmark as "Custom"; "" for none.
    pub dns_custom: String,
    /// Plan download and upload speeds in Mbit/s for the speed-test verdict; 0 = not set.
    pub plan_down_mbps: f64,
    pub plan_up_mbps: f64,
    /// Look up names for remote addresses of a process's connections (sends the addresses to
    /// the first system resolver).
    pub ptr_lookups: bool,
    /// Days of local recordings kept: 1, 2 or 7. Each day is capped at 15 MB.
    pub dvr_days: u32,
    /// Layout version of this file, see `SCHEMA_VERSION`. Missing reads as 0.
    #[serde(default)]
    pub schema: u32,
    /// Packet loss after the latency in the ping menu bar item, when it is above zero.
    pub ping_loss_in_bar: bool,
    /// Full scale of the power gauge, in watts (50-1000).
    pub power_full_w: u32,
    /// Full scale of the temperature gauge, in °C (50-150).
    pub temp_full_c: u32,
    /// Columns in a module's bar chart (6-36), the line chart draws twice as many points.
    pub bar_history: BTreeMap<String, u32>,
    /// The charge limit Top Frame last set, percent (80-100); 0 = never set. macOS's own value is
    /// compared with it, so a change made elsewhere can be noticed.
    pub charge_limit: u32,
    /// Hold the charge limit at 80% while the pack is above 35 °C on the adapter (smart charging).
    pub hot_pack_hold: bool,
    /// "HH:MM": charge to 100% once, about two hours before this time. Empty = off.
    pub full_by: String,
    /// Ping probes run half as often on battery and in Low Power Mode.
    pub slow_probes_on_battery: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bar: vec!["cpu".into(), "mem".into(), "ping".into()],
            bar_mode: "items".into(),
            bar_labels: true,
            bar_text_only: false,
            bar_interval_s: 2,
            battery_interval_s: 0,
            widgets: BTreeMap::new(),
            ping_hosts: vec!["1.1.1.1".into(), "8.8.8.8".into()],
            ping_interval_s: 2,
            ping_warn_ms: 200,
            loss_window: 50,
            loss_mode: "passive".into(),
            active_interval_s: 30,
            active_burst: 5,
            dns_probe: true,
            captive_check: true,
            dns_auto_revert: false,
            public_ip: false,
            vpn_geo: true,
            paused: false,
            dock_icon: false,
            material: "solid".into(),
            ui_keep_s: 5,
            update_check: true,
            net_apps: true,
            awake: AwakeSettings::default(),
            powerbank: PowerbankSettings::default(),
            lid: LidSettings::default(),
            schedule: ScheduleSettings::default(),
            clocks: vec![],
            alerts: AlertSettings::default(),
            hide: HideSettings::default(),
            hotkeys: BTreeMap::new(),
            menu_hide: vec![],
            update_beta: false,
            loss_warn_pct: 3,
            loss_bad_pct: 10,
            sep_opacity: 30,
            clock_12h: false,
            timer_sound: true,
            mode_auto: crate::modes::SettingsAuto::default(),
            dvr_enabled: false,
            agent_history: false,
            leak_hours: 0,
            mcp_writes: false,
            theme_install: None,
            layouts: crate::layouts::Layouts::default(),
            bar_templates: BTreeMap::new(),
            bar_thresholds: false,
            alert_sounds: BTreeMap::new(),
            metered_wifi: Vec::new(),
            app_quotas_mb: BTreeMap::new(),
            screenshot_clipboard: false,
            speed_every_h: 0,
            dns_custom: String::new(),
            plan_down_mbps: 0.0,
            plan_up_mbps: 0.0,
            ptr_lookups: false,
            dvr_days: 2,
            schema: 0,
            ping_loss_in_bar: false,
            power_full_w: 150,
            temp_full_c: 110,
            bar_history: BTreeMap::new(),
            charge_limit: 0,
            hot_pack_hold: false,
            full_by: String::new(),
            slow_probes_on_battery: true,
        }
    }
}

/// `Alt+Cmd+KeyA`-style accelerator: modifiers then one key, all from the global shortcut
/// plugin's vocabulary. "" (no shortcut) is valid too.
pub fn valid_hotkey(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = parts.split_last().unwrap_or((&"", &[]));
    let key_ok = key.strip_prefix("Key").is_some_and(|k| k.len() == 1 && k.chars().all(|c| c.is_ascii_uppercase()))
        || key.strip_prefix("Digit").is_some_and(|k| k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()))
        || key.strip_prefix('F').is_some_and(|k| k.parse::<u8>().is_ok_and(|n| (1..=20).contains(&n)))
        || matches!(
            *key,
            "Comma"
                | "Period"
                | "Slash"
                | "Semicolon"
                | "Quote"
                | "BracketLeft"
                | "BracketRight"
                | "Backslash"
                | "Minus"
                | "Equal"
                | "Backquote"
                | "Space"
        );
    let mut seen = std::collections::HashSet::new();
    key_ok && !mods.is_empty() && mods.iter().all(|m| matches!(*m, "Alt" | "Cmd" | "Ctrl" | "Shift") && seen.insert(*m))
}

/// Accepts `host`, `host:port`, `scheme://host/path`, IPv4 and bare IPv6; returns the bare host.
pub fn normalize_host(raw: &str) -> Option<String> {
    let mut h = raw.trim();
    if let Some(i) = h.find("://") {
        h = &h[i + 3..];
    }
    h = h.split(['/', '?', '#']).next().unwrap_or("");
    if let Some(i) = h.rfind('@') {
        h = &h[i + 1..];
    }
    if h.matches(':').count() == 1 {
        h = h.split(':').next().unwrap_or("");
    }
    let h = h.trim_matches(['[', ']']);
    // No leading `-`: the host is an argument of `traceroute`, which would read it as an option.
    let ok = !h.is_empty()
        && h.len() <= 253
        && !h.starts_with('-')
        && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
    ok.then(|| h.to_ascii_lowercase())
}

/// `http(s)://host[:port]/path` with a lowercased scheme and host and a path free of anything a
/// URL may not hold. `None` for anything else.
fn normalize_url(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let scheme = ["https://", "http://"].into_iter().find(|s| lower.starts_with(s))?;
    let rest = raw[scheme.len()..].split('#').next().unwrap_or("");
    let (hostport, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h, Some(p.parse::<u16>().ok().filter(|p| *p > 0)?)),
        _ => (hostport, None),
    };
    let host = normalize_host(host).filter(|h| !h.contains(':'))?;
    let ok_path = path.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\\' | '<' | '>' | '`' | '{' | '}' | '|' | '^'));
    let url = format!("{scheme}{host}{}/{path}", port.map(|p| format!(":{p}")).unwrap_or_default());
    (ok_path && url.len() <= 300).then_some(url)
}

/// A ping target: a bare host (ICMP), `tcp:host:port` (time to open a TCP connection, for hosts
/// that drop ICMP) or an `http(s)://` URL (time to the first byte of a HEAD reply).
pub fn normalize_target(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return normalize_url(raw.trim());
    }
    let Some(rest) = lower.strip_prefix("tcp:") else { return normalize_icmp(&lower) };
    let rest = rest.trim_start_matches('/');
    let (host, port) = rest.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let host = normalize_host(host).filter(|h| !h.contains(':'))?;
    Some(format!("tcp:{host}:{port}"))
}

/// A bare host, optionally with `@v4` or `@v6` (address family) or `@port` (TCP port used when ICMP is blocked).
fn normalize_icmp(raw: &str) -> Option<String> {
    let Some((host, opt)) = raw.split_once('@') else { return normalize_host(raw) };
    let host = normalize_host(host)?;
    match opt {
        "v4" | "v6" => Some(format!("{host}@{opt}")),
        _ => {
            let port: u16 = opt.parse().ok().filter(|p| *p > 0)?;
            Some(format!("{host}@{port}"))
        }
    }
}

/// A Lid Page address: plain http(s), a host, no spaces or quotes (it reaches a command line
/// and a page script).
pub fn valid_page_url(u: &str) -> bool {
    let rest = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/'))
        && u.len() <= 2048
        && u.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '\\' | '<' | '>' | '`'))
}

/// A menu bar item id: a module, or one of Dimble's extras (`airdrop`, `lock`,
/// `sep:<n>`, `app:<bundle id>`, `sc:<Shortcut name>`).
pub fn valid_module(m: &str) -> bool {
    MODULES.contains(&m)
        || matches!(m, "airdrop" | "lock")
        || m.strip_prefix("sep:").is_some_and(|n| (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
        || m.strip_prefix("app:").is_some_and(valid_bundle_id)
        || m.strip_prefix("sc:").is_some_and(|n| (1..=64).contains(&n.chars().count()) && !n.chars().any(char::is_control))
}

pub(crate) fn valid_bundle_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 255 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Resets `s` to `default` unless it is one of `allowed`.
fn one_of(s: &mut String, allowed: &[&str], default: &str) {
    if !allowed.contains(&s.as_str()) {
        *s = default.into();
    }
}

/// Trims `s` and keeps its first `max` characters.
fn clip(s: &mut String, max: usize) {
    *s = s.trim().chars().take(max).collect();
}

fn dedupe(v: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(x.clone()));
}

impl Settings {
    /// Clamps and repairs every field, runs the migrations, and returns each top-level field this
    /// changed with the value it has now. Migrations are not reported: an old file is not a bad one.
    pub fn sanitize(&mut self) -> Vec<(String, String)> {
        let before = serde_json::to_value(&*self).unwrap_or_default();
        self.sanitize_fields();
        let mut changed = vec![];
        if let (Some(old), Ok(new)) = (before.as_object(), serde_json::to_value(&*self)) {
            if let Some(new) = new.as_object() {
                for (field, value) in new {
                    if old.get(field) != Some(value) {
                        changed.push((field.clone(), value.to_string().chars().take(120).collect()));
                    }
                }
            }
        }
        self.migrate();
        changed
    }

    /// Every migration, oldest first, listed here and nowhere else. A file older than a step gets it
    /// once; `schema` then moves to the current version, so a migration never runs twice.
    /// 1: `hide.show_new` was not stored before 2.1, so it is inferred from whether Visible was empty.
    /// A file from a newer build keeps its values, with a warning, and its version is left alone.
    fn migrate(&mut self) {
        if self.schema > SCHEMA_VERSION {
            eprintln!("settings: file is schema {}, newer than this build's {SCHEMA_VERSION}; values kept as they are", self.schema);
            return;
        }
        if self.schema < 1 {
            self.hide.show_new.get_or_insert(self.hide.visible.is_empty());
        }
        if self.schema < 2 {
            // Keep awake now holds with the lid closed by default: closing the lid put the Mac to sleep
            // mid-session, which is not what keeping it awake means. Turned on once for older files; the
            // first session asks for the helper's password, and declining switches it off again.
            self.awake.lid = true;
        }
        self.schema = SCHEMA_VERSION;
    }

    fn sanitize_fields(&mut self) {
        self.bar.retain(|m| valid_module(m));
        dedupe(&mut self.bar);
        one_of(&mut self.bar_mode, &["items", "single"], "items");
        self.awake.sanitize();
        self.powerbank.min_battery = self.powerbank.min_battery.min(90);
        // The same "off, or 50-110 °C" as the keep-awake limit. Without the floor, a value from the
        // UI's 0-110 spinner that is below 50 made power bank mode stop on the very first tick.
        self.powerbank.max_temp_c = if self.powerbank.max_temp_c == 0 { 0 } else { self.powerbank.max_temp_c.clamp(50, 110) };
        self.lid.sanitize();
        self.schedule.sanitize();
        one_of(&mut self.material, &MATERIALS, "solid");
        self.widgets
            .retain(|m, s| MODULES.contains(&m.as_str()) && STYLES.contains(&s.as_str()) && s != "auto" && (s != "status" || m == "ping"));
        self.bar_interval_s = self.bar_interval_s.clamp(1, 60);
        self.ui_keep_s = self.ui_keep_s.min(120);
        if !matches!(self.speed_every_h, 0 | 1 | 2 | 4 | 6 | 12 | 24) {
            self.speed_every_h = 0;
        }
        self.battery_interval_s = self.battery_interval_s.min(120);
        self.ping_interval_s = self.ping_interval_s.clamp(1, 60);
        self.ping_warn_ms = self.ping_warn_ms.clamp(10, 5000);
        self.power_full_w = self.power_full_w.clamp(50, 1000);
        self.temp_full_c = self.temp_full_c.clamp(50, 150);
        self.bar_history.retain(|m, _| MODULES.contains(&m.as_str()));
        self.bar_history.values_mut().for_each(|c| *c = (*c).clamp(6, 36));
        self.loss_window = self.loss_window.clamp(10, 500);
        one_of(&mut self.loss_mode, &["passive", "active"], "passive");
        self.active_interval_s = self.active_interval_s.clamp(5, 600);
        self.active_burst = self.active_burst.clamp(2, 20);
        self.ping_hosts = self.ping_hosts.iter().filter_map(|h| normalize_target(h)).collect();
        dedupe(&mut self.ping_hosts);
        self.ping_hosts.truncate(4);
        if self.ping_hosts.is_empty() {
            self.ping_hosts = Settings::default().ping_hosts;
        }
        self.clocks.iter_mut().for_each(|z| clip(z, usize::MAX));
        self.clocks.retain(|z| {
            !z.is_empty() && z.len() <= 64 && z.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
        });
        dedupe(&mut self.clocks);
        self.clocks.truncate(6);

        self.hotkeys.retain(|k, v| HOTKEYS.iter().any(|h| h.0 == k) && valid_hotkey(v));
        self.menu_hide.retain(|m| MENU_ITEMS.contains(&m.as_str()));
        dedupe(&mut self.menu_hide);
        self.loss_warn_pct = self.loss_warn_pct.clamp(1, 100);
        self.loss_bad_pct = self.loss_bad_pct.clamp(self.loss_warn_pct, 100);
        self.sep_opacity = self.sep_opacity.clamp(10, 100);

        let a = &mut self.alerts;
        a.cpu_pct = a.cpu_pct.min(100);
        a.cpu_secs = a.cpu_secs.clamp(5, 3600);
        a.disk_free_pct = a.disk_free_pct.min(90);
        a.battery_low = a.battery_low.min(90);
        a.temp_c = if a.temp_c == 0 { 0 } else { a.temp_c.clamp(40, 120) };
        a.ping_ms = a.ping_ms.min(5000);
        a.loss_pct = a.loss_pct.min(100);
        a.cooldown_min = a.cooldown_min.clamp(1, 1440);
        a.restart_days = a.restart_days.min(365);
        a.drain_days = a.drain_days.min(30);
        a.calibrate_months = a.calibrate_months.min(12);
        if chrono::NaiveDate::parse_from_str(&a.calibrated_on, "%Y-%m-%d").is_err() {
            a.calibrated_on.clear();
        }
        a.quiet_from = a.quiet_from.min(23);
        a.quiet_to = a.quiet_to.min(24);
        a.data_gb = a.data_gb.min(10_000);
        a.swap_gb = a.swap_gb.min(512);
        a.battery_charged = a.battery_charged.min(100);
        a.break_min = if a.break_min == 0 { 0 } else { a.break_min.clamp(10, 240) };
        a.mode_groups.retain(|mode, groups| {
            groups.retain(|g| ALERT_GROUPS.contains(&g.as_str()));
            groups.sort_unstable();
            groups.dedup();
            crate::modes::Mode::ALL.iter().any(|m| m.key() == mode.as_str())
        });
        a.fan_stall_c = if a.fan_stall_c == 0 { 0 } else { a.fan_stall_c.clamp(50, 120) };
        a.bluetooth_low_pct = a.bluetooth_low_pct.clamp(5, 50);
        a.weekly_day = a.weekly_day.min(6);
        a.weekly_hour = a.weekly_hour.min(23);
        if chrono::NaiveDateTime::parse_from_str(&format!("{}:00:00", a.weekly_sent), "%Y-%m-%dT%H:%M:%S").is_err() {
            a.weekly_sent.clear();
        }
        a.webhook_url = a.webhook_url.trim().to_string();
        if !a.webhook_url.is_empty() && !valid_webhook(&a.webhook_url) {
            a.webhook_url.clear();
        }
        // 0 means "no own cooldown" (the entry is dropped); anything set is kept within 1-1440 minutes.
        a.rule_cooldown.retain(|k, v| RULE_KEYS.contains(&k.as_str()) && *v > 0);
        a.rule_cooldown.values_mut().for_each(|v| *v = (*v).clamp(1, 1440));

        self.layouts.sanitize();
        // A folder's shortcut must not repeat a `HOTKEYS` shortcut (as the user set it) or another folder's.
        let mut used: Vec<String> =
            HOTKEYS.iter().map(|(id, default, _)| self.hotkeys.get(*id).cloned().unwrap_or_else(|| default.to_string())).collect();
        for folder in &mut self.layouts.folders {
            if folder.hotkey.is_empty() {
                continue;
            }
            if used.contains(&folder.hotkey) {
                folder.hotkey.clear();
            } else {
                used.push(folder.hotkey.clone());
            }
        }
        if let Some(theme) = self.theme_install.take() {
            let parsed = if theme["builtIn"] == true {
                theme["id"]
                    .as_str()
                    .filter(|s| s.len() <= 32 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
                    .map(|id| serde_json::json!({"id":id,"builtIn":true}))
            } else {
                crate::plugins::sanitize_theme(&theme).ok()
            };
            self.theme_install = parsed.map(|mut clean| {
                clean["installed_at"] = serde_json::json!(theme["installed_at"].as_u64().unwrap_or(0));
                clean
            });
        }
        self.leak_hours = self.leak_hours.min(24);
        if !matches!(self.dvr_days, 1 | 2 | 7) {
            self.dvr_days = 2;
        }
        self.bar_templates
            .retain(|k, v| MODULES.contains(&k.as_str()) && !v.is_empty() && v.chars().count() <= 80 && v.chars().all(|c| !c.is_control()));
        self.alert_sounds.retain(|k, v| {
            matches!(k.as_str(), "thermal" | "battery" | "network" | "timer" | "pomodoro")
                && (v == "Silent" || ALERT_SOUNDS.contains(&v.as_str()))
        });
        self.metered_wifi.retain(|s| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| !c.is_control()));
        dedupe(&mut self.metered_wifi);
        self.metered_wifi.truncate(32);
        self.dns_custom = match self.dns_custom.trim().parse::<std::net::IpAddr>() {
            Ok(ip) if !ip.is_loopback() && !ip.is_unspecified() => ip.to_string(),
            _ => String::new(),
        };
        self.plan_down_mbps = if self.plan_down_mbps.is_finite() { self.plan_down_mbps.clamp(0.0, 100_000.0) } else { 0.0 };
        self.plan_up_mbps = if self.plan_up_mbps.is_finite() { self.plan_up_mbps.clamp(0.0, 100_000.0) } else { 0.0 };
        if self.charge_limit != 0 {
            self.charge_limit = self.charge_limit.clamp(80, 100);
        }
        if !self.full_by.is_empty() && chrono::NaiveTime::parse_from_str(&self.full_by, "%H:%M").is_err() {
            self.full_by.clear();
        }
        self.app_quotas_mb.retain(|name, cap| {
            !name.is_empty() && name.len() <= 128 && name.chars().all(|c| !c.is_control()) && (1..=100_000_000).contains(cap)
        });
        while self.app_quotas_mb.len() > 64 {
            self.app_quotas_mb.pop_last();
        }
        let h = &mut self.hide;
        h.auto_rehide_s = h.auto_rehide_s.min(3600);
        h.hover_delay_ms = h.hover_delay_ms.clamp(100, 2000);
        h.hover_width = h.hover_width.clamp(15, 90);
        h.meeting_visible.retain(|b| valid_bundle_id(b));
        dedupe(&mut h.meeting_visible);
        h.meeting_visible.truncate(200);
        one_of(&mut h.chevron_style, &CHEVRON_STYLES, "chevron");
        h.system_items.retain(|i| (0..=8).contains(i));
        h.system_items.sort_unstable();
        h.system_items.dedup();
        h.visible.retain(|b| valid_bundle_id(b));
        h.always_hidden.retain(|b| valid_bundle_id(b));
        h.hidden.retain(|b| valid_bundle_id(b));
        dedupe(&mut h.visible);
        dedupe(&mut h.always_hidden);
        dedupe(&mut h.hidden);
        // One section per app: Visible wins over Always Hidden, which wins over Hidden.
        let visible = h.visible.clone();
        h.always_hidden.retain(|b| !visible.contains(b));
        let (visible, always) = (h.visible.clone(), h.always_hidden.clone());
        h.hidden.retain(|b| !visible.contains(b) && !always.contains(b));
        h.visible.truncate(200);
        h.always_hidden.truncate(200);
        h.hidden.truncate(200);
    }

    /// Missing or corrupt files fall back to defaults; a settings file must never block start-up.
    pub fn load(path: &Path) -> Self {
        let mut s = match fs::read(path) {
            Ok(bytes) => match String::from_utf8(bytes).map_err(|e| e.to_string()).and_then(|text| parse_per_key(&text)) {
                Ok((s, bad, unknown)) => {
                    if !bad.is_empty() {
                        // Keep the original: the next save writes defaults for the reset keys.
                        eprintln!("settings: {} has bad values for {bad:?}; those reset, kept as .bad", path.display());
                        let _ = fs::copy(path, path.with_extension("json.bad"));
                    }
                    if !unknown.is_empty() {
                        // Keys from a newer build are not part of `Settings`, so the next save drops them: keep a copy.
                        eprintln!("settings: {} has keys this build does not know {unknown:?}; kept as .unknown", path.display());
                        let _ = fs::copy(path, path.with_extension("json.unknown"));
                    }
                    s
                }
                Err(e) => {
                    // Keep the broken file: the next save would otherwise overwrite the user's settings.
                    eprintln!("settings: {} is not valid ({e}); kept as .bad, using defaults", path.display());
                    let _ = fs::copy(path, path.with_extension("json.bad"));
                    Settings::default()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
            Err(e) => {
                // Unreadable is treated like corrupt: keep the file before the next save replaces it.
                eprintln!("settings: {} cannot be read ({e}); kept as .bad, using defaults", path.display());
                let _ = fs::copy(path, path.with_extension("json.bad"));
                Settings::default()
            }
        };
        *ADJUSTED.lock().unwrap_or_else(|e| e.into_inner()) = s.sanitize();
        s
    }

    /// The fields the last `load` changed, for the Settings page to explain.
    pub fn adjusted() -> Vec<(String, String)> {
        ADJUSTED.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Keep five versioned backups of the exact config before replacement.
    pub fn backup(path: &Path) -> io::Result<Option<PathBuf>> {
        static BACKUP: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = BACKUP.lock().unwrap_or_else(|e| e.into_inner());
        let Some(parent) = path.parent() else { return Ok(None) };
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let dir = parent.join("settings-backups");
        fs::create_dir_all(&dir)?;
        let now = chrono::Local::now().format("%Y%m%d-%H%M%S%.9f");
        let name = format!("settings-{now}.json");
        let dest = dir.join(&name);
        let staging = dest.with_extension("pending");
        let mut file = crate::platform::proc::with_mode(fs::OpenOptions::new().write(true).create_new(true), 0o600).open(&staging)?;
        if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()).and_then(|_| fs::rename(&staging, &dest)) {
            let _ = fs::remove_file(&staging);
            return Err(e);
        }
        let mut files = fs::read_dir(dir)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.file_name().and_then(|x| x.to_str()).is_some_and(|x| x.starts_with("settings-") && x.ends_with(".json")))
            .collect::<Vec<_>>();
        files.sort_unstable();
        let excess = files.len().saturating_sub(5);
        for old in files.into_iter().take(excess) {
            fs::remove_file(old)?;
        }
        Ok(Some(dest))
    }

    /// Atomic write (temp file + rename) so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // One temp name per write: two saves at once must not rename each other's half file.
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = path.with_extension(format!("json.{}.{n}.tmp", std::process::id()));
        // A file from a newer build keeps its higher version, so its layout is never read as an older one.
        let mut out = self.clone();
        out.schema = self.schema.max(SCHEMA_VERSION);
        crate::history::replace_file(&tmp, path, &serde_json::to_vec_pretty(&out).map_err(io::Error::other)?)
    }

    /// The automatic backups, newest first, at most five: file name, date and time, and size.
    pub fn backups(path: &Path) -> Vec<serde_json::Value> {
        let Some(dir) = path.parent().map(|p| p.join("settings-backups")) else { return vec![] };
        backup_files(&dir)
            .into_iter()
            .take(5)
            .map(|file| {
                let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
                let date = name
                    .strip_prefix("settings-")
                    .and_then(|s| s.strip_suffix(".json"))
                    .and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y%m%d-%H%M%S%.9f").ok())
                    .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string());
                let bytes = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
                serde_json::json!({"name": name, "date": date, "bytes": bytes})
            })
            .collect()
    }

    /// Restores one backup. The current file is backed up first; the chosen one then replaces it and is
    /// loaded through `load`, so sanitizing and the `.bad` handling apply. Returns the settings now in use.
    pub fn restore_backup(path: &Path, name: &str) -> io::Result<Settings> {
        let is_backup =
            name.starts_with("settings-") && name.ends_with(".json") && Path::new(name).file_name() == Some(std::ffi::OsStr::new(name));
        if !is_backup {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a settings backup"));
        }
        let Some(dir) = path.parent().map(|p| p.join("settings-backups")) else { return Err(io::ErrorKind::NotFound.into()) };
        // Read first: the new backup may prune the oldest file, which may be the one being restored.
        let bytes = fs::read(dir.join(name))?;
        Settings::backup(path)?;
        let tmp = path.with_extension("json.restore.tmp");
        crate::history::replace_file(&tmp, path, &bytes)?;
        let restored = Settings::load(path);
        restored.save(path)?;
        Ok(restored)
    }
}

/// Automatic backup files in `dir`, newest first.
fn backup_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.file_name().and_then(|x| x.to_str()).is_some_and(|x| x.starts_with("settings-") && x.ends_with(".json")))
                .collect()
        })
        .unwrap_or_default();
    files.sort_unstable();
    files.reverse();
    files
}

/// Parses top-level keys one at a time: a wrong-typed value resets only its own key to the default.
/// An object section is checked field by field, so one bad field keeps its siblings. Returns the
/// settings, the names of the reset keys (or `section.field`), and the keys this build does not know.
/// Err only when the file is not a JSON object.
pub fn parse_per_key(text: &str) -> Result<(Settings, Vec<String>, Vec<String>), String> {
    let serde_json::Value::Object(file) = serde_json::from_str(text).map_err(|e| e.to_string())? else {
        return Err("not a JSON object".into());
    };
    let serde_json::Value::Object(defaults) = serde_json::to_value(Settings::default()).map_err(|e| e.to_string())? else {
        return Err("defaults are not an object".into());
    };
    let fails =
        |m: &serde_json::Map<String, serde_json::Value>| serde_json::from_value::<Settings>(serde_json::Value::Object(m.clone())).is_err();
    let mut merged = defaults.clone();
    let mut bad = vec![];
    let mut unknown = vec![];
    for (key, value) in file {
        let Some(default) = defaults.get(&key).cloned() else {
            unknown.push(key);
            continue;
        };
        merged.insert(key.clone(), value.clone());
        if !fails(&merged) {
            continue;
        }
        match (value, default) {
            (serde_json::Value::Object(fields), serde_json::Value::Object(default_fields)) => {
                let mut section = default_fields.clone();
                for (field, v) in fields {
                    let Some(default_field) = default_fields.get(&field).cloned() else { continue };
                    section.insert(field.clone(), v);
                    merged.insert(key.clone(), serde_json::Value::Object(section.clone()));
                    if fails(&merged) {
                        section.insert(field.clone(), default_field);
                        bad.push(format!("{key}.{field}"));
                    }
                }
                merged.insert(key.clone(), serde_json::Value::Object(section));
            }
            (_, default) => {
                merged.insert(key.clone(), default);
                bad.push(key);
            }
        }
    }
    let s = serde_json::from_value(serde_json::Value::Object(merged)).map_err(|e| e.to_string())?;
    Ok((s, bad, unknown))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wrong_typed_key_resets_only_itself() {
        let (s, bad, _) = parse_per_key(r#"{"bar_interval_s": "2", "ping_warn_ms": 300, "ping_hosts": null}"#).unwrap();
        assert_eq!(s.ping_warn_ms, 300);
        assert_eq!(s.bar_interval_s, Settings::default().bar_interval_s);
        assert_eq!(s.ping_hosts, Settings::default().ping_hosts);
        let mut bad = bad;
        bad.sort();
        assert_eq!(bad, ["bar_interval_s", "ping_hosts"]);
        assert!(parse_per_key("[1, 2]").is_err());
    }

    #[test]
    fn one_wrong_field_in_a_section_keeps_its_siblings() {
        let (s, bad, _) = parse_per_key(r#"{"hide":{"enabled":"yes","visible":["com.a.b"]}}"#).unwrap();
        assert_eq!(s.hide.visible, ["com.a.b"]);
        assert_eq!(s.hide.enabled, HideSettings::default().enabled);
        assert_eq!(bad, ["hide.enabled"]);
    }

    #[test]
    fn keys_from_a_newer_build_are_reported_and_kept_as_a_copy() {
        let (_, bad, unknown) = parse_per_key(r#"{"future_key": 1, "ping_warn_ms": 300}"#).unwrap();
        assert!(bad.is_empty());
        assert_eq!(unknown, ["future_key"]);
        let dir = std::env::temp_dir().join(format!("topframe-settings-unknown-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"future_key": 1, "ping_warn_ms": 300}"#).unwrap();
        assert_eq!(Settings::load(&path).ping_warn_ms, 300);
        assert_eq!(fs::read_to_string(dir.join("settings.json.unknown")).unwrap(), r#"{"future_key": 1, "ping_warn_ms": 300}"#);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_settings_file_that_is_not_utf8_is_kept_before_defaults_replace_it() {
        let dir = std::env::temp_dir().join(format!("topframe-settings-bytes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.ping_warn_ms, Settings::default().ping_warn_ms);
        assert_eq!(fs::read(dir.join("settings.json.bad")).unwrap(), [0xff, 0xfe]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_with_one_bad_key_keeps_the_rest_and_a_copy() {
        let dir = std::env::temp_dir().join(format!("bw-settings-key-{}", std::process::id()));
        let path = dir.join("settings.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{"ping_warn_ms": 300, "bar_interval_s": null}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.ping_warn_ms, 300);
        assert_eq!(fs::read_to_string(dir.join("settings.json.bad")).unwrap(), r#"{"ping_warn_ms": 300, "bar_interval_s": null}"#);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_import_with_one_bad_key_keeps_the_rest_and_names_the_reset_key() {
        // The settings_import path: the pasted text goes through parse_per_key, not a strict parse.
        let (s, reset, _) = parse_per_key(r#"{"ping_warn_ms": 250, "timer_sound": "yes"}"#).unwrap();
        assert_eq!(s.ping_warn_ms, 250);
        assert_eq!(s.timer_sound, Settings::default().timer_sound);
        assert_eq!(reset, ["timer_sound"]);
        assert!(parse_per_key("42").unwrap_err().contains("not a JSON object"));
    }

    #[test]
    fn a_corrupt_file_is_kept_and_saves_round_trip() {
        let dir = std::env::temp_dir().join(format!("bw-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "{ not json").unwrap();
        let s = Settings::load(&path);
        assert_eq!(fs::read_to_string(dir.join("settings.json.bad")).unwrap(), "{ not json");
        s.save(&path).unwrap();
        assert!(serde_json::from_str::<Settings>(&fs::read_to_string(&path).unwrap()).is_ok());
        assert!(!fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_keeps_five_unmodified_copies() {
        let dir = std::env::temp_dir().join(format!("topframe-backups-{}", std::process::id()));
        let path = dir.join("settings.json");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for n in 0..7 {
            fs::write(&path, n.to_string()).unwrap();
            Settings::backup(&path).unwrap();
        }
        let mut saved: Vec<_> =
            fs::read_dir(dir.join("settings-backups")).unwrap().map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap()).collect();
        saved.sort();
        assert_eq!(saved, ["2", "3", "4", "5", "6"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn awake_settings_are_cleaned() {
        let mut a = AwakeSettings {
            low_battery: 500,
            cpu_above: 250,
            apps: vec![" Xcode ".into(), "xcode ".into(), "".into(), "Xcode".into()],
            default_minutes: 99_999,
            end_action: "explode".into(),
            max_temp_c: 20,
            ..Default::default()
        };
        a.sanitize();
        assert_eq!((a.low_battery, a.cpu_above), (90, 100));
        assert_eq!((a.default_minutes, a.end_action.as_str(), a.max_temp_c), (1440, "none", 50));
        assert_eq!(a.apps, vec!["Xcode".to_string(), "xcode".to_string()]);
        let mut s = Settings { material: "glass".into(), ..Default::default() };
        assert!(valid_module("app:com.spotify.client") && valid_module("sc:Focus 25") && valid_module("sep:2") && valid_module("lock"));
        assert!(!valid_module("app:bad id;rm") && !valid_module("sep:x") && !valid_module("sc:") && !valid_module("nope"));
        assert!(
            valid_page_url("https://example.com/lid?x=1") && !valid_page_url("javascript:alert(1)") && !valid_page_url("https://a.com/'x")
        );
        assert!(!valid_page_url("https://") && !valid_page_url("file:///etc/passwd"));
        s.lid = LidSettings {
            action: "explode".into(),
            delay_s: 600,
            when: "solar".into(),
            hook_timeout_s: 0,
            page_secs: 1,
            ..Default::default()
        };
        assert!(!s.lid.hook_enabled, "hooks are off by default");
        s.sanitize();
        assert_eq!((s.lid.hook_timeout_s, s.lid.page_secs), (1, 5));
        s.schedule =
            ScheduleSettings { at: 99_999, action: "explode".into(), repeat: "mondays".into(), warn_s: 5_000, ..Default::default() };
        s.sanitize();
        assert_eq!((s.schedule.at, s.schedule.warn_s), (1439, 300));
        assert_eq!((s.schedule.action.as_str(), s.schedule.repeat.as_str()), ("poweroff", "daily"));
        s.schedule.repeat = "fri,mon".into();
        s.sanitize();
        assert_eq!(s.schedule.repeat, "mon,fri");
        assert_eq!(s.material, "solid");
        assert_eq!((s.lid.action.as_str(), s.lid.delay_s, s.lid.when.as_str()), ("poweroff", 60, "any"));
    }

    #[test]
    fn hosts_are_normalized() {
        assert_eq!(normalize_host("https://www.Google.com/search?q=1").as_deref(), Some("www.google.com"));
        assert_eq!(normalize_host("1.1.1.1:53").as_deref(), Some("1.1.1.1"));
        assert_eq!(normalize_host("2606:4700::1111").as_deref(), Some("2606:4700::1111"));
        assert_eq!(normalize_host("[2606:4700::1111]").as_deref(), Some("2606:4700::1111"));
        assert_eq!(normalize_host("bad host!"), None);
        assert_eq!(normalize_host("-w"), None, "would be a traceroute option");
        assert_eq!(normalize_target("tcp:-p:80"), None);
        assert_eq!(normalize_host("   "), None);
    }

    #[test]
    fn targets_may_be_tcp() {
        assert_eq!(normalize_target("TCP://Example.com:443").as_deref(), Some("tcp:example.com:443"));
        assert_eq!(normalize_target("tcp:1.2.3.4:22").as_deref(), Some("tcp:1.2.3.4:22"));
        assert_eq!(normalize_target("tcp:example.com"), None); // port required
        assert_eq!(normalize_target("tcp:example.com:0"), None);
        assert_eq!(normalize_target("tcp:bad host:80"), None);
        assert_eq!(normalize_target("8.8.8.8").as_deref(), Some("8.8.8.8"));
        // ICMP suffixes: a family pin or a TCP fallback port.
        assert_eq!(normalize_target("Example.com@V4").as_deref(), Some("example.com@v4"));
        assert_eq!(normalize_target("example.com@v6").as_deref(), Some("example.com@v6"));
        assert_eq!(normalize_target("mail.example.com@587").as_deref(), Some("mail.example.com@587"));
        assert_eq!(normalize_target("mail.example.com@0"), None, "port 0");
        assert_eq!(normalize_target("mail.example.com@smtp"), None, "not numeric");
        assert_eq!(normalize_target("mail.example.com@70000"), None, "not a port");
        assert_eq!(normalize_target("HTTPS://Example.COM/Status?x=1#top").as_deref(), Some("https://example.com/Status?x=1"));
        assert_eq!(normalize_target("http://example.com:8080").as_deref(), Some("http://example.com:8080/"));
        assert_eq!(normalize_target("https://example.com/a b"), None);
        assert_eq!(normalize_target("https://example.com:0/"), None);
        assert_eq!(normalize_target("https://bad host/"), None);
    }

    #[test]
    fn mode_alert_groups_drop_unknown_names_and_modes() {
        let mut s = Settings::default();
        s.alerts.mode_groups.insert("gaming".into(), vec!["battery".into(), "bogus".into(), "battery".into()]);
        s.alerts.mode_groups.insert("nonsense".into(), vec!["thermal".into()]);
        s.alerts.mode_groups.insert("cooldown".into(), vec![]);
        s.sanitize();
        assert_eq!(s.alerts.mode_groups["gaming"], vec!["battery".to_string()]);
        assert!(!s.alerts.mode_groups.contains_key("nonsense"));
        assert!(s.alerts.mode_groups["cooldown"].is_empty(), "an empty list is a choice to show nothing");
        s.awake.extend_minutes = 9999;
        s.sanitize();
        assert_eq!(s.awake.extend_minutes, 480);
    }

    #[test]
    fn webhook_must_be_https_and_plain() {
        assert!(valid_webhook("https://hooks.example.com/abc?x=1"));
        for bad in ["http://example.com", "https://", "ftp://x", "https://a b", "https://a\n"] {
            assert!(!valid_webhook(bad), "{bad}");
        }
        let mut s = Settings::default();
        s.alerts.webhook_url = "  http://plain.example.com  ".into();
        s.sanitize();
        assert_eq!(s.alerts.webhook_url, "", "a non-https address is dropped on save");
        s.alerts.webhook_url = " https://ok.example.com/h ".into();
        s.sanitize();
        assert_eq!(s.alerts.webhook_url, "https://ok.example.com/h");
    }

    #[test]
    fn sanitize_clamps_and_repairs() {
        let mut s = Settings {
            bar: vec!["cpu".into(), "bogus".into(), "cpu".into()],
            bar_interval_s: 0,
            ping_interval_s: 9999,
            loss_window: 1,
            ping_hosts: vec!["!!".into()],
            ..Settings::default()
        };
        s.widgets.insert("cpu".into(), "line".into());
        s.widgets.insert("cpu2".into(), "line".into());
        s.widgets.insert("mem".into(), "nonsense".into());
        s.widgets.insert("net".into(), "status".into());
        s.widgets.insert("ping".into(), "status".into());
        s.hide.system_items = vec![-1, 3, 3, 99];
        s.hide.visible = vec!["com.a.b".into(), "bad id".into()];
        s.hide.always_hidden = vec!["com.a.b".into(), "com.c.d".into()];
        s.alerts.cpu_pct = 500;
        s.powerbank.min_battery = 500;
        s.powerbank.max_temp_c = 500;
        s.sanitize();
        assert_eq!(s.bar, vec!["cpu"]);
        assert_eq!((s.bar_interval_s, s.ping_interval_s, s.loss_window), (1, 60, 10));
        assert_eq!(s.ping_hosts, Settings::default().ping_hosts);
        // `status` is PingBar's dot and loss ring: kept for ping only.
        assert_eq!(s.widgets.len(), 2);
        assert_eq!(s.widgets.get("ping").map(String::as_str), Some("status"));
        assert_eq!(s.hide.system_items, vec![3]);
        assert_eq!(s.hide.visible, vec!["com.a.b"]);
        assert_eq!(s.hide.always_hidden, vec!["com.c.d"]); // visible wins
        assert_eq!(s.alerts.cpu_pct, 100);
        assert_eq!(s.powerbank.min_battery, 90);
        assert_eq!(s.powerbank.max_temp_c, 110);
    }

    #[test]
    fn custom_resolver_must_be_a_usable_address() {
        for (raw, kept) in [
            (" 192.168.1.1 ", "192.168.1.1"),
            ("2001:db8::53", "2001:db8::53"),
            ("127.0.0.1", ""),
            ("0.0.0.0", ""),
            ("::1", ""),
            ("dns.example", ""),
        ] {
            let mut s = Settings { dns_custom: raw.into(), ..Settings::default() };
            s.sanitize();
            assert_eq!(s.dns_custom, kept, "{raw}");
        }
        let mut s = Settings { plan_down_mbps: f64::NAN, plan_up_mbps: -5.0, ..Settings::default() };
        s.sanitize();
        assert_eq!((s.plan_down_mbps, s.plan_up_mbps), (0.0, 0.0));
    }

    #[test]
    fn powerbank_heat_limit_has_a_floor_like_the_keep_awake_one() {
        // The spinner offers 0-110; a value under 50 would end the session on the first tick.
        let mut s = Settings::default();
        s.powerbank.max_temp_c = 10;
        s.sanitize();
        assert_eq!(s.powerbank.max_temp_c, 50);
        s.powerbank.max_temp_c = 0;
        s.sanitize();
        assert_eq!(s.powerbank.max_temp_c, 0, "0 still means off");
    }

    #[test]
    fn new_settings_are_cleaned() {
        assert!(valid_hotkey("") && valid_hotkey("Alt+Cmd+KeyA") && valid_hotkey("Ctrl+Shift+F5") && valid_hotkey("Cmd+Alt+Digit1"));
        assert!(!valid_hotkey("KeyA") && !valid_hotkey("Alt+Alt+KeyA") && !valid_hotkey("Alt+Cmd+Keyaa") && !valid_hotkey("Hyper+KeyA"));
        let mut s = Settings {
            loss_warn_pct: 50,
            loss_bad_pct: 5,
            sep_opacity: 0,
            menu_hide: vec!["timer".into(), "schedule".into(), "bogus".into()],
            ..Default::default()
        };
        s.hotkeys.insert("awake".into(), "Alt+Cmd+KeyW".into());
        s.hotkeys.insert("awake2".into(), "Alt+Cmd+KeyW".into());
        s.hotkeys.insert("pause".into(), "nonsense".into());
        s.awake.schedule_days = vec![9, 2, 2, 0];
        s.awake.schedule_to = 5000;
        s.alerts.break_min = 3;
        s.alerts.quiet_from = 30;
        s.sanitize();
        assert_eq!((s.loss_warn_pct, s.loss_bad_pct, s.sep_opacity), (50, 50, 10));
        assert_eq!(s.menu_hide, vec!["timer", "schedule"]);
        assert_eq!(s.hotkeys.len(), 1);
        assert_eq!((s.awake.schedule_days.clone(), s.awake.schedule_to), (vec![0, 2], 1440));
        assert_eq!((s.alerts.break_min, s.alerts.quiet_from), (10, 23));
        assert!(valid_module("date") && valid_module("privacy") && STYLES.contains(&"status") && CHEVRON_STYLES.len() == 9);
    }

    #[test]
    fn gauge_scales_history_and_hover_width_are_clamped() {
        let mut s = Settings { power_full_w: 0, temp_full_c: 999, ..Settings::default() };
        s.bar_history.insert("cpu".into(), 99);
        s.bar_history.insert("not-a-module".into(), 12);
        s.hide.hover_width = 5;
        s.sanitize();
        assert_eq!((s.power_full_w, s.temp_full_c), (50, 150));
        assert_eq!(s.bar_history.get("cpu"), Some(&36));
        assert!(!s.bar_history.contains_key("not-a-module"));
        assert_eq!(s.hide.hover_width, 15);
        assert_eq!((Settings::default().power_full_w, Settings::default().temp_full_c), (150, 110), "defaults match the old constants");
    }

    #[test]
    fn partial_json_keeps_defaults() {
        let mut s: Settings = serde_json::from_str(r#"{"bar_labels":false,"unknown":1,"hide":{"keep_visible":["x.y"]}}"#).unwrap();
        s.sanitize();
        assert!(!s.bar_labels);
        assert_eq!(s.ping_interval_s, 2);
        assert_eq!(s.hide.visible, vec!["x.y"]); // old field name still reads
        assert_eq!(s.hide.show_new, Some(false), "a curated Visible list keeps hiding the rest");
        let mut s: Settings = serde_json::from_str(r#"{"hide":{"enabled":true,"visible":[]}}"#).unwrap();
        s.sanitize();
        assert_eq!(s.hide.show_new, Some(true), "nothing kept visible: unsorted apps stay");
    }

    fn scratch_settings(label: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("topframe-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn keep_awake_with_the_lid_closed_is_turned_on_once_for_older_files() {
        let dir = scratch_settings("schema-lid");
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"schema":1,"awake":{"lid":false}}"#).unwrap();
        let s = Settings::load(&path);
        assert!(s.awake.lid, "a schema-1 file gets the lid option on");
        s.save(&path).unwrap();
        // Switched off again on a current file (for example after declining the password): it stays off.
        fs::write(&path, format!(r#"{{"schema":{SCHEMA_VERSION},"awake":{{"lid":false}}}}"#)).unwrap();
        assert!(!Settings::load(&path).awake.lid);
        assert!(Settings::default().awake.lid, "new installs keep the Mac awake with the lid closed");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_without_schema_is_version_zero_and_saves_as_the_current_version() {
        let dir = scratch_settings("schema-old");
        let path = dir.join("settings.json");
        // Shaped like a file from before `schema` existed: no version, and no `show_new`.
        fs::write(&path, r#"{"hide":{"visible":[]}}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.schema, SCHEMA_VERSION);
        assert_eq!(s.hide.show_new, Some(true), "an empty Visible list means unsorted apps stay visible");
        s.save(&path).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["schema"], SCHEMA_VERSION);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_newer_file_keeps_its_values_and_its_version() {
        let dir = scratch_settings("schema-new");
        let path = dir.join("settings.json");
        let mut s = Settings { schema: SCHEMA_VERSION + 1, sep_opacity: 55, ..Settings::default() };
        s.sanitize();
        assert_eq!(s.schema, SCHEMA_VERSION + 1);
        assert_eq!(s.sep_opacity, 55);
        s.save(&path).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["schema"], SCHEMA_VERSION + 1, "saving must not reinterpret a newer layout as this build's");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn sanitize_names_each_field_it_changed_and_a_clean_file_names_none() {
        let mut s = Settings { sep_opacity: 0, ..Settings::default() };
        let changed = s.sanitize();
        assert!(changed.iter().any(|(field, value)| field == "sep_opacity" && value == "10"), "{changed:?}");
        let d = Settings::default().sanitize();
        assert!(d.is_empty(), "defaults need no change: {d:?}");
    }

    #[test]
    fn a_folder_shortcut_must_be_valid_and_must_not_repeat_another_shortcut() {
        let mut s = Settings::default();
        let folder = |name: &str, hotkey: &str| crate::layouts::Folder { name: name.into(), hotkey: hotkey.into(), ..Default::default() };
        s.layouts.folders = vec![
            folder("Work", "Ctrl+Alt+Cmd+KeyN"),
            folder("Side", "Ctrl+Alt+Cmd+KeyN"),
            folder("Dash", "Alt+Cmd+Period"),
            folder("Bad", "Bogus+KeyQ"),
        ];
        s.sanitize();
        let keys: Vec<&str> = s.layouts.folders.iter().map(|f| f.hotkey.as_str()).collect();
        assert_eq!(keys, ["Ctrl+Alt+Cmd+KeyN", "", "", ""]);
    }

    #[test]
    fn a_backup_restores_the_third_of_five_through_sanitize_and_backs_up_the_current_file_first() {
        let dir = scratch_settings("restore");
        let path = dir.join("settings.json");
        for opacity in [11, 12, 13, 14, 15] {
            fs::write(&path, format!(r#"{{"sep_opacity":{opacity}}}"#)).unwrap();
            Settings::backup(&path).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let listed = Settings::backups(&path);
        assert_eq!(listed.len(), 5);
        assert!(listed[0]["date"].is_string(), "{listed:?}");
        // Newest first: 15, 14, 13, so the third is 13.
        let third = listed[2]["name"].as_str().unwrap().to_owned();
        fs::write(&path, r#"{"sep_opacity":40}"#).unwrap();
        let restored = Settings::restore_backup(&path, &third).unwrap();
        assert_eq!(restored.sep_opacity, 13);
        assert_eq!(Settings::load(&path).sep_opacity, 13);
        let kept = Settings::backups(&path).iter().any(|b| {
            let text = fs::read_to_string(dir.join("settings-backups").join(b["name"].as_str().unwrap())).unwrap();
            text.contains("\"sep_opacity\":40")
        });
        assert!(kept, "the file that was replaced must be backed up first");
        assert!(Settings::restore_backup(&path, "../settings.json").is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
