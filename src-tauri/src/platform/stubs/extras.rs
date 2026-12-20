//! Windows and Linux stand-in for `extras` (macOS apps, Shortcuts, AirDrop and the lock screen).
//! Nothing here has a portable equivalent yet, so the actions do nothing and no app icon is found.
#![allow(dead_code)]

pub fn open_app(_bundle: &str) -> Result<(), String> {
    Err(crate::platform::unsupported("opening apps"))
}

pub fn run_shortcut(_name: &str) {}

pub fn airdrop() {}

pub fn lock_screen() {}

pub fn app_icon(_bundle: &str, _px: usize) -> Option<(String, Vec<u8>)> {
    None
}
