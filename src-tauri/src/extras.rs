//! Dimble's built-in menu bar extras: app launchers, Shortcut buttons, AirDrop and lock screen.
//! macOS only.

use crate::platform::proc::{autorelease, within};
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject},
    AnyThread,
};
use objc2_app_kit::{NSImage, NSWorkspace};
use objc2_foundation::NSString;
use std::{
    ffi::c_void,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Runs a program without waiting for it.
fn spawn(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd).args(args).spawn().map(|mut c| std::thread::spawn(move || c.wait()));
}

/// Opens (or brings forward) the app with this bundle id. Errors when `open` cannot start.
pub fn open_app(bundle: &str) -> Result<(), String> {
    let mut child = Command::new("/usr/bin/open").args(["-b", bundle]).spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Runs a Shortcut from the Shortcuts app by name.
pub fn run_shortcut(name: &str) {
    spawn("/usr/bin/shortcuts", &["run", name]);
}

pub fn airdrop() {
    spawn("/usr/bin/open", &["/System/Library/CoreServices/Finder.app/Contents/Applications/AirDrop.app"]);
}

/// Locks the screen at once, like ⌃⌘Q. Without the private call the display is put to sleep, which
/// locks as soon as the system's own setting says so.
pub fn lock_screen() {
    type F = unsafe extern "C" fn() -> i32;
    let path = c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login";
    // SAFETY: dlopen of a system framework and a lookup by name; called only when found.
    unsafe {
        let h = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
        let f = if h.is_null() { std::ptr::null_mut() } else { libc::dlsym(h, c"SACLockScreenImmediate".as_ptr()) };
        if f.is_null() {
            spawn("/usr/bin/pmset", &["displaysleepnow"]);
        } else {
            std::mem::transmute::<*mut c_void, F>(f)();
        }
    }
}

/// What `draw` makes of app icons. macOS draws those in another process, and waits for it without end:
/// one that does not answer would freeze Top Frame. So the answer is `None` after `limit`, and for the
/// next minute nobody asks again.
pub fn drawn<T: Send + 'static>(limit: Duration, draw: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    static STUCK: Mutex<Option<Instant>> = Mutex::new(None);
    let stuck = || STUCK.lock().unwrap_or_else(|e| e.into_inner());
    if stuck().is_some_and(|at| at.elapsed() < Duration::from_secs(60)) {
        return None;
    }
    let answer = within(limit, draw);
    if answer.is_none() {
        *stuck() = Some(Instant::now());
    }
    answer
}

/// The app's name and icon (PNG, `px` square) for a bundle id, if it is installed. The icon macOS draws,
/// or the one inside the app when that does not come in time: the menu bar waits for this.
pub fn app_icon(bundle: &str, px: usize) -> Option<(String, Vec<u8>)> {
    let app = app_path(bundle)?;
    let name = app.file_stem()?.to_string_lossy().into_owned();
    let path = app.clone();
    let png = drawn(Duration::from_secs(2), move || system_icon(&path, px)).flatten().or_else(|| own_icon(&app, px))?;
    Some((name, png))
}

fn app_path(bundle: &str) -> Option<PathBuf> {
    // SAFETY: documented NSWorkspace / NSURL messages on live objects.
    autorelease(|| unsafe {
        let ws = NSWorkspace::sharedWorkspace();
        let url: Option<Retained<AnyObject>> = msg_send![&ws, URLForApplicationWithBundleIdentifier: &*NSString::from_str(bundle)];
        let path: Option<Retained<NSString>> = msg_send![&url?, path];
        Some(path?.to_string().into())
    })
}

fn system_icon(app: &Path, px: usize) -> Option<Vec<u8>> {
    // SAFETY: a documented NSWorkspace message on a live object; it answers with an image for any path.
    let icon: Retained<AnyObject> = unsafe { msg_send![&NSWorkspace::sharedWorkspace(), iconForFile: &*NSString::from_str(app.to_str()?)] };
    crate::widget::icon_png(&icon, px)
}

/// The icon file inside the app.
fn own_icon(app: &Path, px: usize) -> Option<Vec<u8>> {
    autorelease(|| {
        let file = info(app, "CFBundleIconFile")?;
        let file = app.join("Contents/Resources").join(file.trim_end_matches(".icns").to_string() + ".icns");
        let icon = NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(file.to_str()?))?;
        crate::widget::icon_png(&icon, px)
    })
}

/// A text entry of the app's `Info.plist`. Not through `NSBundle`, which keeps every bundle it was ever
/// asked about in memory: that is hundreds of apps for icon hiding.
pub fn info(app: &Path, key: &str) -> Option<String> {
    let cls = AnyClass::get(c"NSDictionary")?;
    let path = NSString::from_str(app.join("Contents/Info.plist").to_str()?);
    // SAFETY: documented NSDictionary class method and getter; both may return nil. The value is used
    // only when it is a string.
    unsafe {
        let info: Option<Retained<AnyObject>> = msg_send![cls, dictionaryWithContentsOfFile: &*path];
        let value: Option<Retained<AnyObject>> = msg_send![&*info?, objectForKey: &*NSString::from_str(key)];
        Some(value?.downcast::<NSString>().ok()?.to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_devices_and_icons() {
        let finder = super::app_icon("com.apple.finder", 32).expect("Finder is always installed");
        assert_eq!(finder.0, "Finder");
        assert!(finder.1.starts_with(b"\x89PNG"));
        assert!(super::app_icon("invalid.bundle.nothing", 32).is_none());
        // The one inside the app, for when macOS does not draw it.
        let own = super::own_icon("/System/Library/CoreServices/Finder.app".as_ref(), 32).expect("Finder has an icon file");
        assert!(own.starts_with(b"\x89PNG"));
    }
}
