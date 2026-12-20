//! User settings: one small JSON file, sanitized on every load and save.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

/// Modules that can appear in the menu bar, in the order the settings list them.
pub const MODULES: [&str; 27] = [
    "cpu",
    "mem",
    "gpu",
    "disk",
    "net",
    "batt",
    "ping",
    "temp",
    "wifi",
    "clock",
    "timer",
    "awake",
    "power",
    "fan",
    "date",
    "today",
    "load",
    "privacy",
    "vpn",
    "meeting",
    "reminders",
    "focus",
    "btbatt",
    "audio",
    "weather",
    "timemachine",
    "countdown",
];
/// Widget styles a module can be drawn with. `auto` picks the module's default. `pie` is a filled
/// wedge (Stats' pie chart); `status` is PingBar's coloured dot and loss ring (ping only).
pub const STYLES: [&str; 8] = ["auto", "bars", "line", "gauge", "ring", "pie", "text", "status"];
pub const CHEVRON_STYLES: [&str; 9] = ["chevron", "arrow", "dots", "eye", "line", "circle", "grid", "panel", "twodots"];
/// Global shortcuts that can be changed: (id, default accelerator, what it does).
pub const HOTKEYS: [(&str, &str, &str); 9] = [
    ("toggle", "Alt+Cmd+Comma", "Reveal or hide menu bar icons"),
    ("reveal_all", "Ctrl+Alt+Cmd+Comma", "Reveal every icon"),
    ("dashboard", "Alt+Cmd+Period", "Open the dashboard"),
    ("find", "Alt+Cmd+KeyK", "Find a menu bar app"),
    ("awake", "Alt+Cmd+KeyA", "Keep awake on or off"),
    ("pause", "Alt+Cmd+KeyP", "Pause or resume monitoring"),
    ("timer", "", "Start or stop a 25 minute focus timer"),
    ("folder_cycle", "", "Cycle menu bar folders"),
    ("profile_cycle", "", "Cycle focus / energy profiles"),
];
/// Tray menu entries that can be left out (Dimble's right-click menu card).
pub const MENU_ITEMS: [&str; 11] =
    ["stats", "copy", "numbers", "hide", "awake", "powerbank", "lid", "schedule", "timer", "pause", "sparkline"];
/// Dashboard backdrop: opaque (small), classic blur or real Liquid Glass (macOS 26+); the two translucent ones need a transparent page, which costs GPU memory.
pub const ALERT_SOUNDS: &[&str] = &["Basso", "Glass", "Ping", "Pop", "Sosumi", "Submarine", "Tink"];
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
    /// Keep running with the lid closed (`pmset disablesleep`), for sessions you start yourself.
    /// Asks for the administrator password once per session.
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
    /// Keep working with the lid closed while an agent works (uses the power helper).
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
            lid: false,
            default_minutes: 0,
            end_action: "none".into(),
            timer: false,
            max_temp_c: 0,
            net_kbps: 0,
            external_display: false,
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
        one_of(&mut self.repeat, &SCHEDULE_REPEAT, "daily");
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
    /// Suggest a stretch on battery after this many days parked at 95%+ on the charger (#279);
    /// 0 is off, and the suggestion re-arms only after the SoC drops below ~90%.
    pub battery_high_days: u32,
    /// Remind to run a full calibration cycle every this many days; 0 is off (never nag by default).
    pub battery_calibration_days: u32,
}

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
            battery_high_days: 0,
            battery_calibration_days: 0,
        }
    }
}

/// Weather module: a city name or `lat,lon`, the display unit, and the refresh cadence. Air
/// quality rides along on the same location (and is off by default: it is its own request).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WeatherSettings {
    /// A city name (`Berlin`) or literal coordinates (`52.52,13.41`). Empty = nothing shown.
    pub location: String,
    /// `C` or `F`.
    pub unit: String,
    /// Minutes between forecast refreshes (5-120).
    pub refresh_min: u32,
    /// Fetch US AQI and particulate matter too (a separate request; off costs nothing).
    pub air_quality: bool,
    /// Minutes between air-quality refreshes (5-120).
    pub air_refresh_min: u32,
}

impl Default for WeatherSettings {
    fn default() -> Self {
        Self { location: String::new(), unit: "C".into(), refresh_min: 15, air_quality: false, air_refresh_min: 30 }
    }
}

impl WeatherSettings {
    pub fn sanitize(&mut self) {
        clip(&mut self.location, 64);
        // Drop a location the lookup cannot use (control characters, or a lone "lat,lon" mismatch),
        // so the bar shows "set a location" instead of a request that can never succeed.
        if !crate::weather::valid_location(&self.location) {
            self.location.clear();
        }
        one_of(&mut self.unit, &["C", "F"], "C");
        self.refresh_min = self.refresh_min.clamp(5, 120);
        self.air_refresh_min = self.air_refresh_min.clamp(5, 120);
    }
}

/// Time Machine module: warn when the last backup is older than `stale_hours`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TimemachineSettings {
    /// Warn when the last backup is older than this many hours; 0 = never.
    pub stale_hours: u32,
}

impl Default for TimemachineSettings {
    fn default() -> Self {
        Self { stale_hours: 24 }
    }
}

impl TimemachineSettings {
    pub fn sanitize(&mut self) {
        self.stale_hours = self.stale_hours.min(24 * 365);
    }
}

/// The "system insight pack" (4.0): a disk fill forecast, a SMART verdict, a thermal history, a
/// memory-growth hunter, a crash digest and the listening ports. Off by default; while off the
/// sampler records nothing and `lsof`/`diskutil` are never run for it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct InsightSettings {
    /// Master switch. While off, the whole pack is off and reads nothing.
    pub enabled: bool,
    /// F22: forecast when the boot volume fills up, from a recorded free-space history.
    pub disk_forecast: bool,
    /// F23: the SMART verdict for the boot disk.
    pub smart: bool,
    /// F24: keep a rolling thermal-state history (in memory only).
    pub thermal_history: bool,
    /// F25: rank the fastest-growing processes by memory.
    pub memory_leaks: bool,
    /// F27: a digest of the newest crash reports.
    pub crash_digest: bool,
    /// F29: the TCP ports listening on this Mac.
    pub ports: bool,
    /// Days of free-space history the fill forecast looks back over (7-365).
    pub forecast_days: u32,
    /// Days back the crash digest counts (1-90).
    pub crash_days: u32,
    /// Only processes using at least this much memory are watched for growth (50-64000 MB).
    pub leak_floor_mb: u32,
}

impl Default for InsightSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            disk_forecast: true,
            smart: true,
            thermal_history: true,
            memory_leaks: true,
            crash_digest: true,
            ports: true,
            forecast_days: 30,
            crash_days: 7,
            leak_floor_mb: 200,
        }
    }
}

impl InsightSettings {
    pub fn sanitize(&mut self) {
        self.forecast_days = self.forecast_days.clamp(7, 365);
        self.crash_days = self.crash_days.clamp(1, 90);
        self.leak_floor_mb = self.leak_floor_mb.clamp(50, 64_000);
    }
}

/// Battery insights (F15-F19): the read-only battery pack. `power_log` is the only costly switch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BatterySettings {
    /// Read `pmset -g log` for sleep/wake diagnostics. It is a ~13 s process, cached five minutes,
    /// so it stays off by default: without it, the sleep card says so rather than stalling.
    pub power_log: bool,
    /// Battery health (%) that counts as end of life for the aging forecast (50-95).
    pub eol_pct: u8,
    /// Window of the charge-rate graph, in minutes (60-1440).
    pub graph_minutes: u32,
}

impl Default for BatterySettings {
    fn default() -> Self {
        Self { power_log: false, eol_pct: 80, graph_minutes: 720 }
    }
}

impl BatterySettings {
    pub fn sanitize(&mut self) {
        self.eol_pct = self.eol_pct.clamp(50, 95);
        self.graph_minutes = self.graph_minutes.clamp(60, 1440);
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
    /// Keep a rolling 7-day history of per-app network bandwidth (#F32): at most one sample a
    /// minute while the Network monitor reports. Off by default; off writes nothing at all.
    pub net_apps_history: bool,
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
    /// How many days of DVR recordings to keep, today included (#B6): 1-30, default 2 (48 h).
    pub dvr_keep_days: u32,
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
    /// Smart charging: hold at the macOS limit and add one top-up so the pack is full by
    /// `charge_full_by`. Off by default: the macOS limit alone is the gentle default.
    pub charge_smart: bool,
    /// Local time for the full-by top-up, minutes after midnight (0-1439).
    pub charge_full_by: u32,
    /// Pause a running top-up above ~35 °C and resume once it cools.
    pub charge_hot_pause: bool,
    /// Focus / energy profiles (#293): the automatic switch, and nothing else — a hand-picked
    /// profile is runtime state, like modes.
    pub profiles: crate::profiles::ProfileSettings,
    /// Per-display menu bar items (#265): display name -> module list. A display that is not named
    /// here (a new screen) follows `bar`. Top Frame shows the list of the display hosting the menu
    /// bar, since AppKit has no per-screen status item; an empty list behaves like an empty `bar`.
    pub bar_displays: BTreeMap<String, Vec<String>>,
    /// Rules (#287): allow a rule to run a shell command or Shortcut. Off by default, and each
    /// rule must also set its own `allow_command`, so command actions are always opt-in twice.
    pub rules_allow_commands: bool,
    /// Outgoing webhooks (F39): alert/rule/battery_low/mode events POSTed to these URLs. Empty by
    /// default: with none configured, nothing ever leaves the Mac.
    pub webhooks: Vec<crate::webhook::Webhook>,
    /// Timeline replay (#288): record scrubbable gauge samples so the dashboard can look back at
    /// "what happened at 14:32". Off by default, and off records nothing at all.
    pub timeline_enabled: bool,
    /// Bluetooth battery module (`btbatt`): the device to show in the bar, empty for the lowest
    /// connected device that reports a level.
    pub bt_device: String,
    /// How often the Bluetooth module re-reads the device list, in seconds (its probe is a
    /// `system_profiler` process, so it is slower than the menu bar tick).
    pub bt_interval_s: u32,
    /// How often the audio output module re-reads the device and volume, in seconds.
    pub audio_interval_s: u32,
    /// Weather: the location, unit and refresh cadence, plus the air-quality switch.
    pub weather: WeatherSettings,
    /// Time Machine: after how many hours without a backup the bar warns.
    pub timemachine: TimemachineSettings,
    /// Clipboard history (F10). Off by default: nothing reads the pasteboard until it is on.
    pub clipboard_enabled: bool,
    /// Forget the whole clipboard history when Top Frame quits (on by default).
    pub clipboard_clear_on_quit: bool,
    /// Recent clipboard entries to keep; pinned ones are kept beyond this.
    pub clipboard_remember_n: u32,
    /// Countdowns (F12): labels and `YYYY-MM-DD` dates the bar counts down to.
    pub countdowns: Vec<crate::countdown::Countdown>,
    /// Per-module menu bar icon (F13): an SF Symbol name (`bolt.fill`) or one emoji.
    pub bar_icons: BTreeMap<String, String>,
    /// Move the highest-priority modules to the left where macOS is least likely to drop them,
    /// and let the rest overflow (F14).
    pub bar_overflow: bool,
    /// Module priority for the overflow, highest first (F14).
    pub bar_priority: Vec<String>,
    /// The 4.0 system insight pack: disk forecast, SMART, thermal, leaks, crashes, ports.
    pub insights: InsightSettings,
    /// Battery insights (F15-F19): the charger, charge-rate graph, sleep/wake and the aging forecast.
    pub battery: BatterySettings,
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
            net_apps_history: false,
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
            dvr_keep_days: 2,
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
            charge_smart: false,
            charge_full_by: 7 * 60,
            charge_hot_pause: true,
            profiles: crate::profiles::ProfileSettings::default(),
            bar_displays: BTreeMap::new(),
            rules_allow_commands: false,
            webhooks: Vec::new(),
            timeline_enabled: false,
            bt_device: String::new(),
            bt_interval_s: 60,
            audio_interval_s: 5,
            weather: WeatherSettings::default(),
            timemachine: TimemachineSettings::default(),
            clipboard_enabled: false,
            clipboard_clear_on_quit: true,
            clipboard_remember_n: 100,
            countdowns: Vec::new(),
            bar_icons: BTreeMap::new(),
            bar_overflow: false,
            bar_priority: Vec::new(),
            insights: InsightSettings::default(),
            battery: BatterySettings::default(),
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
    let Some(rest) = lower.strip_prefix("tcp:") else { return normalize_host(&lower) };
    let rest = rest.trim_start_matches('/');
    let (host, port) = rest.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    // `normalize_host` strips brackets, so a bracketed IPv6 literal comes back as an address with
    // colons in it; store it bracketed again (`tcp:[2606:4700::1111]:443`) because the prober
    // splits this form on the last colon (Astra F33).
    let host = normalize_host(host)?;
    let host = if host.contains(':') { format!("[{host}]") } else { host };
    Some(format!("tcp:{host}:{port}"))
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

/// A menu bar icon (F13): an SF Symbol name (`bolt.fill`) or one emoji/glyph. A symbol name may be
/// long; a drawn glyph must be a single character, so a pasted paragraph cannot become an icon.
pub fn valid_icon(s: &str) -> bool {
    if s.is_empty() || s.chars().any(char::is_control) {
        return false;
    }
    if icon_is_symbol(s) {
        s.chars().count() <= 16
    } else {
        s.chars().count() == 1
    }
}

/// Whether an icon string names an SF Symbol (an ASCII symbol name of two or more characters)
/// rather than an emoji or glyph to draw as text.
pub fn icon_is_symbol(s: &str) -> bool {
    s.chars().count() >= 2 && s.is_ascii() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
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

/// Writes the #B9 notice file next to `settings.json`. Best effort: a notice that cannot be
/// written must never stop settings from loading.
fn write_bad_note(path: &Path, text: &str) {
    let _ = fs::write(path.with_extension("json.bad-note"), text);
}

impl Settings {
    /// Whether `module` is on the bar. This is the switch that decides if a module is sampled at
    /// all: off the bar, no module spawns a thread or runs a command.
    pub fn on_bar(&self, module: &str) -> bool {
        self.bar.iter().any(|m| m == module)
    }

    pub fn sanitize(&mut self) {
        self.dvr_keep_days = self.dvr_keep_days.clamp(1, 30);
        self.webhooks.truncate(crate::webhook::MAX);
        self.webhooks.retain(|h| crate::webhook::valid_url(&h.url));
        for h in &mut self.webhooks {
            h.sanitize();
        }
        self.bar.retain(|m| valid_module(m));
        dedupe(&mut self.bar);
        // Per-display lists (#265): unknown displays and modules are dropped, so a settings file
        // with a renamed or unplugged screen still loads. 24 matches a layout snapshot's bar.
        self.bar_displays.retain(|name, _| !name.trim().is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control));
        for list in self.bar_displays.values_mut() {
            list.retain(|m| valid_module(m));
            dedupe(list);
            list.truncate(24);
        }
        one_of(&mut self.bar_mode, &["items", "single"], "items");
        self.awake.sanitize();
        self.powerbank.min_battery = self.powerbank.min_battery.min(90);
        // The same "off, or 50-110 °C" as the keep-awake limit. Without the floor, a value from the
        // UI's 0-110 spinner that is below 50 made power bank mode stop on the very first tick.
        self.powerbank.max_temp_c = if self.powerbank.max_temp_c == 0 { 0 } else { self.powerbank.max_temp_c.clamp(50, 110) };
        self.lid.sanitize();
        self.schedule.sanitize();
        self.charge_full_by = self.charge_full_by.min(1439);
        one_of(&mut self.material, &MATERIALS, "solid");
        self.weather.sanitize();
        self.timemachine.sanitize();
        self.battery.sanitize();
        self.widgets.retain(|m, s| MODULES.contains(&m.as_str()) && STYLES.contains(&s.as_str()) && s != "auto");
        self.bar_interval_s = self.bar_interval_s.clamp(1, 60);
        self.ui_keep_s = self.ui_keep_s.min(120);
        self.battery_interval_s = self.battery_interval_s.min(120);
        // The Bluetooth module's probe is a `system_profiler` process: never let it run hot.
        self.bt_interval_s = self.bt_interval_s.clamp(15, 3600);
        self.audio_interval_s = self.audio_interval_s.clamp(1, 3600);
        clip(&mut self.bt_device, 64);
        self.ping_interval_s = self.ping_interval_s.clamp(1, 60);
        self.ping_warn_ms = self.ping_warn_ms.clamp(10, 5000);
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
        a.quiet_from = a.quiet_from.min(23);
        a.quiet_to = a.quiet_to.min(24);
        a.data_gb = a.data_gb.min(10_000);
        a.swap_gb = a.swap_gb.min(512);
        a.battery_charged = a.battery_charged.min(100);
        a.break_min = if a.break_min == 0 { 0 } else { a.break_min.clamp(10, 240) };

        self.layouts.sanitize();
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
        self.bar_templates
            .retain(|k, v| MODULES.contains(&k.as_str()) && !v.is_empty() && v.chars().count() <= 80 && v.chars().all(|c| !c.is_control()));
        self.alert_sounds.retain(|k, v| {
            matches!(k.as_str(), "thermal" | "battery" | "network" | "timer" | "pomodoro")
                && (v == "Silent" || ALERT_SOUNDS.contains(&v.as_str()))
        });
        self.metered_wifi.retain(|s| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| !c.is_control()));
        dedupe(&mut self.metered_wifi);
        self.metered_wifi.truncate(32);
        self.app_quotas_mb.retain(|name, cap| {
            !name.is_empty() && name.len() <= 128 && name.chars().all(|c| !c.is_control()) && (1..=100_000_000).contains(cap)
        });
        while self.app_quotas_mb.len() > 64 {
            self.app_quotas_mb.pop_last();
        }
        let h = &mut self.hide;
        h.auto_rehide_s = h.auto_rehide_s.min(3600);
        h.hover_delay_ms = h.hover_delay_ms.clamp(100, 2000);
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
        // Settings from before 2.1: a curated Visible list means the Dimble way; an empty one hid
        // every app at start (the "everything disappears" report), so unsorted apps now stay.
        h.show_new.get_or_insert(h.visible.is_empty());

        self.clipboard_remember_n = self.clipboard_remember_n.clamp(1, 1000);
        self.countdowns.retain(|c| {
            let label = c.label.trim();
            !label.is_empty()
                && label.chars().count() <= 24
                && !label.chars().any(char::is_control)
                && crate::countdown::parse_date(&c.date).is_some()
        });
        self.countdowns.truncate(20);
        self.bar_icons.retain(|m, icon| MODULES.contains(&m.as_str()) && valid_icon(icon));
        self.bar_priority.retain(|m| valid_module(m));
        dedupe(&mut self.bar_priority);
        self.bar_priority.truncate(64);
        self.insights.sanitize();
    }

    /// Missing or corrupt files fall back to defaults; a settings file must never block start-up.
    pub fn load(path: &Path) -> Self {
        let mut s = match fs::read_to_string(path) {
            Ok(text) => match parse_per_key(&text) {
                Ok((s, bad)) => {
                    if !bad.is_empty() {
                        // Keep the original: the next save writes defaults for the reset keys.
                        eprintln!("settings: {} has bad values for {bad:?}; those reset, kept as .bad", path.display());
                        let _ = fs::copy(path, path.with_extension("json.bad"));
                        write_bad_note(
                            path,
                            &format!(
                                "Some settings had invalid values and were reset: {}. The original file is kept as settings.json.bad.",
                                bad.join(", ")
                            ),
                        );
                    }
                    s
                }
                Err(e) => {
                    // Keep the broken file: the next save would otherwise overwrite the user's settings.
                    eprintln!("settings: {} is not valid ({e}); kept as .bad, using defaults", path.display());
                    let _ = fs::copy(path, path.with_extension("json.bad"));
                    write_bad_note(path, &format!("settings.json could not be read ({e}); defaults are in use and the original file is kept as settings.json.bad."));
                    Settings::default()
                }
            },
            Err(_) => Settings::default(),
        };
        s.sanitize();
        s
    }

    /// The note left beside settings.json when the last load had to reset values (#B9), so the
    /// dashboard can say so once instead of only writing to stderr. `None` after a clean load or
    /// once the note is dismissed.
    pub fn bad_note(path: &Path) -> Option<String> {
        let text = fs::read_to_string(path.with_extension("json.bad-note")).ok()?;
        let text = text.trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// Drops the notice (#B9). The `.bad` copy of the file itself is kept for the user.
    pub fn clear_bad_note(path: &Path) {
        let _ = fs::remove_file(path.with_extension("json.bad-note"));
    }

    /// Keep five versioned backups of the exact config before replacement.
    pub fn backup(path: &Path) -> io::Result<()> {
        static BACKUP: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = BACKUP.lock().unwrap_or_else(|e| e.into_inner());
        let Some(parent) = path.parent() else { return Ok(()) };
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        let dir = parent.join("settings-backups");
        fs::create_dir_all(&dir)?;
        let now = chrono::Local::now().format("%Y%m%d-%H%M%S%.9f");
        let dest = dir.join(format!("settings-{now}.json"));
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
        Ok(())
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
        let res = crate::history::replace_file(&tmp, path, &serde_json::to_vec_pretty(self).map_err(io::Error::other)?);
        // A successful save accepts the reset, so the notice goes away — only once it really saved
        // (a failed save must keep the notice, Astra F59/F30).
        if res.is_ok() {
            Self::clear_bad_note(path);
        }
        res
    }
}

/// Parses top-level keys one at a time: a wrong-typed value resets only its own key to the default.
/// Returns the settings and the names of the reset keys. Err only when the file is not a JSON object.
fn parse_per_key(text: &str) -> Result<(Settings, Vec<String>), String> {
    let serde_json::Value::Object(file) = serde_json::from_str(text).map_err(|e| e.to_string())? else {
        return Err("not a JSON object".into());
    };
    let serde_json::Value::Object(defaults) = serde_json::to_value(Settings::default()).map_err(|e| e.to_string())? else {
        return Err("defaults are not an object".into());
    };
    let mut merged = defaults.clone();
    let mut bad = vec![];
    for (key, value) in file {
        let Some(default) = defaults.get(&key).cloned() else { continue };
        merged.insert(key.clone(), value);
        if serde_json::from_value::<Settings>(serde_json::Value::Object(merged.clone())).is_err() {
            merged.insert(key.clone(), default);
            bad.push(key);
        }
    }
    let s = serde_json::from_value(serde_json::Value::Object(merged)).map_err(|e| e.to_string())?;
    Ok((s, bad))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_modules_default_off_and_off_the_bar_is_not_sampled() {
        let mut s = Settings::default();
        // Weather and Time Machine are absent from the default bar, so their ticks spawn no thread
        // and run no command until the user adds them.
        assert!(!s.on_bar("weather") && !s.on_bar("timemachine"));
        // Air quality is a separate request and off by default, so it costs nothing when unused.
        assert!(!s.weather.air_quality);
        s.bar.push("weather".into());
        s.bar.push("timemachine".into());
        assert!(s.on_bar("weather") && s.on_bar("timemachine"));
    }

    #[test]
    fn an_unusable_location_is_dropped_to_empty() {
        let mut w = WeatherSettings { location: "bad\nname".into(), ..WeatherSettings::default() };
        w.sanitize();
        assert_eq!(w.location, "", "a location with control characters cannot be looked up");
        let mut w = WeatherSettings { location: "  Berlin  ".into(), ..WeatherSettings::default() };
        w.sanitize();
        assert_eq!(w.location, "Berlin", "a real place name is trimmed and kept");
    }

    #[test]
    fn one_wrong_typed_key_resets_only_itself() {
        let (s, bad) = parse_per_key(r#"{"bar_interval_s": "2", "ping_warn_ms": 300, "ping_hosts": null}"#).unwrap();
        assert_eq!(s.ping_warn_ms, 300);
        assert_eq!(s.bar_interval_s, Settings::default().bar_interval_s);
        assert_eq!(s.ping_hosts, Settings::default().ping_hosts);
        let mut bad = bad;
        bad.sort();
        assert_eq!(bad, ["bar_interval_s", "ping_hosts"]);
        assert!(parse_per_key("[1, 2]").is_err());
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
        assert_eq!(normalize_target("tcp:[2606:4700::1111]:443").as_deref(), Some("tcp:[2606:4700::1111]:443"));
        assert_eq!(normalize_target("tcp:bad host:80"), None);
        assert_eq!(normalize_target("8.8.8.8").as_deref(), Some("8.8.8.8"));
        assert_eq!(normalize_target("HTTPS://Example.COM/Status?x=1#top").as_deref(), Some("https://example.com/Status?x=1"));
        assert_eq!(normalize_target("http://example.com:8080").as_deref(), Some("http://example.com:8080/"));
        assert_eq!(normalize_target("https://example.com/a b"), None);
        assert_eq!(normalize_target("https://example.com:0/"), None);
        assert_eq!(normalize_target("https://bad host/"), None);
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
        assert_eq!(s.widgets.len(), 1);
        assert_eq!(s.hide.system_items, vec![3]);
        assert_eq!(s.hide.visible, vec!["com.a.b"]);
        assert_eq!(s.hide.always_hidden, vec!["com.c.d"]); // visible wins
        assert_eq!(s.alerts.cpu_pct, 100);
        assert_eq!(s.powerbank.min_battery, 90);
        assert_eq!(s.powerbank.max_temp_c, 110);
    }

    #[test]
    fn countdown_icons_and_overflow_settings_are_sanitized() {
        let mut s = Settings {
            clipboard_remember_n: 0,
            countdowns: vec![
                crate::countdown::Countdown { label: "Trip".into(), date: "2027-03-01".into() },
                crate::countdown::Countdown { label: "Bad".into(), date: "2027-02-29".into() }, // not a leap year
                crate::countdown::Countdown { label: "  ".into(), date: "2027-01-01".into() },
            ],
            ..Default::default()
        };
        s.bar_icons.insert("cpu".into(), "bolt.fill".into());
        s.bar_icons.insert("mem".into(), "🔥".into());
        s.bar_icons.insert("notamodule".into(), "bolt.fill".into());
        s.bar_icons.insert("disk".into(), String::new()); // empty icon is dropped
        s.bar_priority = vec!["net".into(), "net".into(), "bogus".into(), "cpu".into()];
        s.sanitize();
        assert_eq!(s.clipboard_remember_n, 1, "remember-N has a floor");
        assert_eq!(s.countdowns.len(), 1);
        assert_eq!(s.countdowns[0].label, "Trip");
        // Only real modules keep an icon, and an empty one is not an icon.
        assert_eq!(s.bar_icons.get("cpu").map(String::as_str), Some("bolt.fill"));
        assert_eq!(s.bar_icons.get("mem").map(String::as_str), Some("🔥"));
        assert!(!s.bar_icons.contains_key("notamodule") && !s.bar_icons.contains_key("disk"));
        assert_eq!(s.bar_priority, vec!["net", "cpu"], "deduped and unknown dropped");
        // F13 icon classification.
        assert!(crate::settings::icon_is_symbol("bolt.fill") && crate::settings::icon_is_symbol("rectangle.3.group"));
        assert!(!crate::settings::icon_is_symbol("🔥") && !crate::settings::icon_is_symbol("") && !crate::settings::icon_is_symbol("a"));
        assert!(crate::settings::valid_icon("🔥") && crate::settings::valid_icon("bolt.fill"));
        assert!(!crate::settings::valid_icon("") && !crate::settings::valid_icon("🔥🔥"), "one glyph only");
        assert!(!crate::settings::valid_icon(&"x".repeat(17)), "a symbol name has a cap");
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
    fn per_display_bars_are_cleaned() {
        let mut s = Settings::default();
        s.bar_displays.insert("Built-in Retina Display".into(), vec!["cpu".into(), "bogus".into(), "cpu".into()]);
        s.bar_displays.insert("  ".into(), vec!["mem".into()]);
        s.bar_displays.insert("\u{1}".into(), vec![]);
        s.sanitize();
        assert_eq!(s.bar_displays.len(), 1, "blank and control-character names are dropped");
        assert_eq!(s.bar_displays["Built-in Retina Display"], vec!["cpu"], "unknown modules and repeats are dropped");
    }

    #[test]
    fn timeline_replay_is_off_by_default() {
        assert!(!Settings::default().timeline_enabled, "nobody pays storage or RAM for a feature they did not switch on (#288)");
    }

    #[test]
    fn per_app_bandwidth_history_is_off_by_default() {
        assert!(!Settings::default().net_apps_history, "history is opt-in: nothing is recorded until it is switched on (#F32)");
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

    #[test]
    fn a_bad_load_leaves_a_notice_that_a_save_or_dismiss_clears() {
        let dir = std::env::temp_dir().join(format!("topframe-settings-badnote-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        // A clean load leaves no notice.
        fs::write(&path, r#"{"ping_warn_ms": 300}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!(Settings::bad_note(&path), None);
        // One wrong-typed key: the key resets, the .bad copy and the notice appear.
        fs::write(&path, r#"{"ping_warn_ms": 300, "bar_interval_s": null}"#).unwrap();
        let _ = Settings::load(&path);
        let note = Settings::bad_note(&path).expect("a notice after resetting a bad key");
        assert!(note.contains("bar_interval_s"), "{note}");
        assert!(dir.join("settings.json.bad").exists());
        // Saving the settings accepts the reset and removes the notice; the .bad copy stays.
        s.save(&path).unwrap();
        assert_eq!(Settings::bad_note(&path), None);
        assert!(dir.join("settings.json.bad").exists(), "the original is kept for the user");
        // An unparseable file: defaults + notice, and Dismiss clears it without touching the copy.
        fs::write(&path, "{ nope").unwrap();
        let _ = Settings::load(&path);
        assert!(Settings::bad_note(&path).unwrap().contains("could not be read"));
        Settings::clear_bad_note(&path);
        assert_eq!(Settings::bad_note(&path), None);
        assert!(dir.join("settings.json.bad").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
