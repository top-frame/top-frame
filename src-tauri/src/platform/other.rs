//! Windows and Linux: the port in progress.
//!
//! The shared core (settings, dashboard, history, alerts, CLI, MCP) is meant to be
//! platform-neutral and the tray is hosted by Tauri on every platform, so those stay true. The
//! system-facing half is macOS code today and reports itself as unavailable here, which is what the
//! dashboard shows a user instead of switches that would silently do nothing.
//!
//! Flipping a field to `true` here is the last step of porting that feature, never the first:
//! `capabilities()` is what the UI trusts.

use super::{current, Capabilities, Os};

/// Linux: sensors count only when hwmon yields a reading on this machine. Read once, because the
/// capability report is built on every dashboard poll.
#[cfg(target_os = "linux")]
fn hwmon_reads() -> bool {
    static READS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READS.get_or_init(|| {
        let h = super::hwmon::read_hwmon(std::path::Path::new("/sys/class/hwmon"));
        !h.temps.is_empty() || !h.fans.is_empty()
    })
}

#[cfg(not(target_os = "linux"))]
fn hwmon_reads() -> bool {
    false
}

/// Linux: a tray icon needs a StatusNotifier host on the session bus (see platform::tray).
#[cfg(target_os = "linux")]
fn tray_host() -> bool {
    super::tray::host_present()
}

#[cfg(not(target_os = "linux"))]
fn tray_host() -> bool {
    true
}

pub fn base() -> Capabilities {
    let host_name_style = match current() {
        Os::Windows => "computer_name",
        _ => "hostname",
    };
    Capabilities {
        os: current().id(), // the real value comes from mod.rs
        host_name_style,
        native: false,
        tray_hosting: tray_host(),
        shared_core: true,
        // sysinfo reads CPU, memory, disks and interfaces everywhere; battery and keep-awake have
        // a platform reader (Windows power API, Linux sysfs and systemd-inhibit).
        system_stats: true,
        sensors: hwmon_reads(),
        battery: true,
        // Windows: the WLAN API. Linux: `iw` or `nmcli`, whichever is there (see platform::wifi).
        wifi: super::wifi::readable(),
        icon_hiding: false,
        keep_awake: true,
        charge_limit: false,
        lid_action: false,
        privileged_helper: false,
        bar_layout_control: false,
        // Windows: its own microphone list and the level meter. Linux: ALSA, where there is a sound card.
        call_audio_triggers: super::av::readable(),
        fullscreen_trigger: cfg!(windows),
        // Linux: sysfs and bluetoothctl (see platform::bluetooth). Windows has no reader yet.
        bluetooth: cfg!(target_os = "linux"),
    }
}
