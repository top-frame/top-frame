//! Windows and Linux: the port in progress.
//!
//! The shared core (settings, dashboard, plugins, history, alerts, CLI, MCP) is meant to be
//! platform-neutral and the tray is hosted by Tauri on every platform, so those stay true. The
//! system-facing half is macOS code today and reports itself as unavailable here, which is what the
//! dashboard shows a user instead of switches that would silently do nothing.
//!
//! Flipping a field to `true` here is the last step of porting that feature, never the first:
//! `capabilities()` is what the UI trusts.

use super::{current, Capabilities, Os};

pub fn base() -> Capabilities {
    let host_name_style = match current() {
        Os::Windows => "computer_name",
        _ => "hostname",
    };
    Capabilities {
        os: current().id(), // the real value comes from mod.rs
        host_name_style,
        native: false,
        tray_hosting: true,
        shared_core: true,
        // sysinfo reads CPU, memory, disks and interfaces everywhere; battery and keep-awake have
        // a platform reader (Windows power API, Linux sysfs and systemd-inhibit).
        system_stats: true,
        sensors: false,
        battery: true,
        wifi: false,
        icon_hiding: false,
        keep_awake: true,
        charge_limit: false,
        lid_action: false,
        privileged_helper: false,
        bar_layout_control: false,
        call_audio_triggers: false,
    }
}
