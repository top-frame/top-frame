//! The platform boundary.
//!
//! Everything Top Frame needs from the operating system is meant to sit behind this module, so the
//! settings, dashboard, history, alerts, CLI and MCP code stay platform-neutral. macOS has all of it;
//! Windows and Linux have the readers in this folder and stand-ins (`stubs`) for the rest.
//!
//! `capabilities()` is the single source of truth for what the running platform can actually do. It is
//! reported by `topframe status` and `topframe platform`, and the dashboard reads it to explain what is
//! missing instead of offering switches that cannot work. See docs/PLATFORMS.md for the status matrix.

/// The operating system this build is running on.
///
/// Only the variant matching the target triple is ever constructed, so the others look unused to
/// the compiler on any single platform: they exist for the capability report and the docs.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Macos,
    Windows,
    Linux,
    Other,
}

impl Os {
    pub fn id(self) -> &'static str {
        match self {
            Os::Macos => "macos",
            Os::Windows => "windows",
            Os::Linux => "linux",
            Os::Other => "other",
        }
    }
}

/// The compiled-for platform. Not a runtime check: this is decided by the target triple.
#[cfg(target_os = "macos")]
pub const fn current() -> Os {
    Os::Macos
}

#[cfg(target_os = "windows")]
pub const fn current() -> Os {
    Os::Windows
}

#[cfg(target_os = "linux")]
pub const fn current() -> Os {
    Os::Linux
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub const fn current() -> Os {
    Os::Other
}

/// What this build can do, feature by feature.
///
/// Field names are stable and only ever grow, the same rule the `status` payload follows. `native`
/// is the one to test for "is this the platform Top Frame was built for": it is true on macOS and
/// false everywhere else until the port for that platform is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Capabilities {
    /// "macos", "windows", "linux" or "other".
    pub os: &'static str,
    /// Hostname shown in the dashboard subtitle, per platform convention.
    pub host_name_style: &'static str,
    /// Full native support, meaning every field below is honest.
    pub native: bool,
    /// Hosts a tray / menu bar item and can open the dashboard window.
    pub tray_hosting: bool,
    /// The portable half: settings, dashboard, history, alerts, CLI, MCP.
    pub shared_core: bool,
    /// CPU, memory, disk, network sampling.
    pub system_stats: bool,
    /// Temperatures, fans, CPU and GPU clocks.
    pub sensors: bool,
    /// Battery, charge and cycle data.
    pub battery: bool,
    /// Wi-Fi network, signal and channel.
    pub wifi: bool,
    /// Hide and reveal other apps' menu bar items.
    pub icon_hiding: bool,
    /// Keep the machine awake, with or without the lid closed.
    pub keep_awake: bool,
    /// Battery charge limit.
    pub charge_limit: bool,
    /// Run an action when the lid closes.
    pub lid_action: bool,
    /// The optional privileged helper used by power bank mode, lid actions and charge-limit control.
    pub privileged_helper: bool,
    /// Reorder and space out menu bar items process-wide.
    pub bar_layout_control: bool,
    /// Keep awake while a call is on or audio plays: needs the camera, microphone and audio readers.
    pub call_audio_triggers: bool,
    /// Keep awake while an app fills the screen.
    pub fullscreen_trigger: bool,
    /// Connected Bluetooth devices: their battery levels and the keep-awake trigger.
    pub bluetooth: bool,
}

impl Capabilities {
    /// Fields that are false on this build, ready to show a user.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for (on, name) in [
            (self.system_stats, "system stats"),
            (self.sensors, "sensors"),
            (self.battery, "battery"),
            (self.wifi, "Wi-Fi"),
            (self.icon_hiding, "hide icons"),
            (self.keep_awake, "keep awake"),
            (self.charge_limit, "charge limit"),
            (self.lid_action, "lid action"),
            (self.privileged_helper, "power helper"),
            (self.bar_layout_control, "menu bar spacing"),
            (self.call_audio_triggers, "call and audio triggers"),
            (self.fullscreen_trigger, "the full-screen trigger"),
            (self.bluetooth, "Bluetooth devices"),
        ] {
            if !on {
                out.push(name);
            }
        }
        out
    }

    /// One line a person can read: what is missing, or that nothing is.
    pub fn summary(&self) -> String {
        if self.native {
            return "Full native support.".into();
        }
        let missing = self.missing();
        if missing.is_empty() {
            return "Portable build.".into();
        }
        format!("Portable build for {}. Not available yet: {}.", self.os, missing.join(", "))
    }
}

#[cfg(any(not(target_os = "macos"), test))]
pub mod av;
#[cfg(target_os = "linux")]
pub mod bluetooth;
#[cfg(any(target_os = "linux", test))]
pub mod desktop;
#[cfg(any(not(target_os = "macos"), test))]
pub mod displays;
#[cfg(any(target_os = "linux", test))]
pub mod hwmon;
#[cfg(any(not(target_os = "macos"), test))]
pub mod idle;
#[cfg(any(not(target_os = "macos"), test))]
pub mod power;
pub mod proc;
#[cfg(any(not(target_os = "macos"), test))]
pub mod route;
#[cfg(any(target_os = "linux", test))]
pub mod tray;
#[cfg(any(not(target_os = "macos"), test))]
pub mod tray_number;
#[cfg(any(not(target_os = "macos"), test))]
pub mod wifi;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod other;

#[cfg(target_os = "macos")]
use macos::base;
#[cfg(not(target_os = "macos"))]
use other::base;

/// What this build can do. The `os` field comes from the target triple so the per-platform impls
/// cannot drift from it.
pub fn capabilities() -> Capabilities {
    Capabilities { os: current().id(), ..base() }
}

/// One gated action: its name, the capability that decides whether it works here, and what to call
/// it when it does not.
type Gate = (&'static str, fn(&Capabilities) -> bool, &'static str);

/// Actions the app exposes that are bound to one operating system, and the capability that gates
/// them. The dispatch layer refuses them with `unsupported()` instead of failing in a strange way
/// somewhere deeper.
const GATED: &[Gate] = &[
    ("hide", |c| c.icon_hiding, "hiding menu bar icons"),
    ("reveal", |c| c.icon_hiding, "hiding menu bar icons"),
    ("reveal-all", |c| c.icon_hiding, "hiding menu bar icons"),
    ("move", |c| c.icon_hiding, "moving menu bar icons"),
    ("layout", |c| c.icon_hiding, "the menu bar layout"),
    ("charge", |c| c.charge_limit, "the charge limit"),
    ("lid", |c| c.lid_action, "the lid action"),
    ("wifi", |c| c.wifi, "Wi-Fi details"),
    ("sensors", |c| c.sensors, "sensors"),
    ("bar_spacing", |c| c.bar_layout_control, "menu bar spacing"),
    ("trigger:calls", |c| c.call_audio_triggers, "the call keep-awake trigger"),
    ("trigger:audio", |c| c.call_audio_triggers, "the audio keep-awake trigger"),
];

/// `Some(message)` when this platform cannot do `action` yet, so the caller can return it as-is.
pub fn unsupported_action(action: &str) -> Option<String> {
    let caps = capabilities();
    GATED.iter().find(|(name, ok, _)| *name == action && !ok(&caps)).map(|(_, _, what)| unsupported(what))
}

/// Top Frame's own words where they reach a person: off macOS there is no Mac to speak of.
pub fn wording(text: &str) -> String {
    if cfg!(target_os = "macos") || !text.contains("Mac") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("Mac") {
        let (before, after) = (&rest[..at], &rest[at + 3..]);
        let lower = before.to_ascii_lowercase();
        let spoken = ["the ", "this ", "your ", "a "].iter().any(|w| lower.ends_with(w));
        out.push_str(before);
        // "MacBook" is a name, not our word for the computer.
        out.push_str(if spoken && !after.starts_with(char::is_alphanumeric) { "computer" } else { "Mac" });
        rest = after;
    }
    out + rest
}

/// The message the app uses wherever a platform-bound action is asked for on a platform that does
/// not have it yet.
pub fn unsupported(what: &str) -> String {
    format!("{what} is not available on this platform yet")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_match_the_platform() {
        let c = capabilities();
        assert_eq!(c.os, current().id());
        assert!(c.shared_core, "the shared core is meant to be portable");
        // A Linux desktop without a tray host (GNOME without the extension) has no tray to host.
        assert!(c.tray_hosting || current() == Os::Linux, "every platform but Linux hosts the tray");
        if current() == Os::Macos {
            assert!(c.native);
            assert!(c.missing().is_empty(), "{:?}", c.missing());
            assert_eq!(c.summary(), "Full native support.");
        } else {
            assert!(!c.native);
            assert!(c.system_stats && c.battery && c.keep_awake, "the portable core is on Windows and Linux");
            // Sensors depend on the machine on Linux (hwmon), so only the always-missing ones are checked.
            assert!(!c.icon_hiding && !c.charge_limit && !c.bar_layout_control);
            assert_eq!(c.fullscreen_trigger, current() == Os::Windows);
            assert!(c.missing().contains(&"menu bar spacing"), "{:?}", c.missing());
            assert!(c.summary().contains("Not available yet"));
        }
    }

    #[test]
    fn gated_actions_follow_the_capabilities() {
        let caps = capabilities();
        for (action, ok, _) in GATED {
            assert_eq!(unsupported_action(action).is_some(), !ok(&caps), "{action} does not match its capability");
            assert!(unsupported_action("status").is_none());
        }
    }

    #[test]
    fn a_computer_is_only_called_a_mac_on_macos() {
        let said = wording("Agent finished. Your Mac can sleep again.");
        assert_eq!(said.contains("Your computer can"), current() != Os::Macos, "{said}");
        assert_eq!(wording("The MacBook Pro of Mac Miller, on macOS"), "The MacBook Pro of Mac Miller, on macOS");
    }

    #[test]
    fn os_ids_are_stable() {
        assert_eq!(Os::Macos.id(), "macos");
        assert_eq!(Os::Windows.id(), "windows");
        assert_eq!(Os::Linux.id(), "linux");
        assert_eq!(Os::Other.id(), "other");
    }
}
