//! macOS: the platform Top Frame was built for. Everything is available.

use super::Capabilities;

pub fn base() -> Capabilities {
    Capabilities {
        os: "macos", // overwritten from the target triple in mod.rs
        // macOS reports `Name.local` for the local hostname; the dashboard shows it as-is.
        host_name_style: "local_hostname",
        native: true,
        tray_hosting: true,
        shared_core: true,
        system_stats: true,
        sensors: true,
        battery: true,
        wifi: true,
        icon_hiding: true,
        keep_awake: true,
        charge_limit: true,
        lid_action: true,
        privileged_helper: true,
        bar_layout_control: true,
        call_audio_triggers: true,
        fullscreen_trigger: true,
        bluetooth: true,
    }
}
