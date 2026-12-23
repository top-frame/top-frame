//! Windows and Linux stand-in for `system` (the macOS toolbox: camera and microphone activity,
//! thermal state, the Mac toggles, Time Machine and media keys). Those read macOS services, so
//! here they report nothing or refuse. The network tools (DNS lookup, port check, Wake-on-LAN) are
//! portable and shared with macOS.
#![allow(dead_code)]

pub use crate::network_tools::{dns_lookup, port_check, route_iface, vpn, wake_on_lan};
use serde::Serialize;

const UNAVAILABLE: &str = "not available on this platform yet";

pub fn mic_in_use() -> bool {
    false
}

pub fn audio_playing() -> bool {
    false
}

pub fn camera_in_use() -> bool {
    false
}

/// No reader yet: the bar counts as visible, so nothing is skipped.
pub fn display_asleep() -> bool {
    false
}

pub fn screen_locked() -> bool {
    false
}

pub fn thermal() -> (u8, bool) {
    (0, false)
}

pub fn thermal_name(t: u8) -> &'static str {
    ["Normal", "Fair", "Serious: slowed down", "Critical: slowed down"][usize::from(t.min(3))]
}

/// Seconds since the last keyboard or mouse input (see platform::idle). 0 where no source exists.
pub fn idle_secs() -> f64 {
    crate::platform::idle::idle_secs()
}

/// The default route's gateway, from `/proc/net/route` or `route print` (see platform::route).
pub fn gateway() -> Option<String> {
    crate::platform::route::default_route()?.gateway
}

/// Time Machine is macOS only.
pub fn backup_running() -> bool {
    false
}

#[derive(Serialize, Default)]
pub struct Backup {
    pub running: bool,
    pub phase: String,
    pub percent: Option<f64>,
}

pub fn time_machine() -> Option<Backup> {
    None
}

#[derive(Serialize, Default)]
pub struct Playing {
    pub app: String,
    pub state: String,
    pub track: String,
    pub artist: String,
}

pub fn now_playing() -> Option<Playing> {
    None
}

pub fn media(_app: &str, _action: &str) -> Result<(), String> {
    Err(UNAVAILABLE.into())
}

#[derive(Serialize)]
pub struct Toggles {
    pub dark_mode: bool,
    pub desktop_icons: bool,
    pub hidden_files: bool,
}

pub fn toggles() -> Toggles {
    Toggles { dark_mode: false, desktop_icons: false, hidden_files: false }
}

pub fn action(_id: &str) -> Result<String, String> {
    Err(UNAVAILABLE.into())
}

/// Whole disks from `diskutil`'s plist. Disk health is a macOS feature, so nothing is listed here.
pub fn parse_whole_disks(_plist: &str) -> Vec<String> {
    Vec::new()
}
