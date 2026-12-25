//! Windows and Linux stand-in for `extras` (macOS apps, Shortcuts, AirDrop and the lock screen).
//! Nothing here has a portable equivalent yet, so the actions do nothing. App icons come from the
//! Linux desktop entries; Windows finds none yet.
#![allow(dead_code)]

pub fn open_app(_bundle: &str) -> Result<(), String> {
    Err(crate::platform::unsupported("opening apps"))
}

pub fn run_shortcut(_name: &str) {}

pub fn airdrop() {}

pub fn lock_screen() {}

pub fn switch_user(_short_name: &str) {}

/// Linux: the desktop entry's icon, looked up by its entry id (see platform::desktop).
#[cfg(target_os = "linux")]
pub fn app_icon(bundle: &str, px: usize) -> Option<(String, Vec<u8>)> {
    crate::platform::desktop::app_icon(bundle, px)
}

/// Windows: no icon yet (it needs the shell's icon API and a bitmap-to-PNG conversion).
#[cfg(not(target_os = "linux"))]
pub fn app_icon(_bundle: &str, _px: usize) -> Option<(String, Vec<u8>)> {
    None
}
