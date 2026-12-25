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

/// A function of the private login framework by name; it is called only when macOS still has it.
fn login(name: &std::ffi::CStr) -> Option<*mut c_void> {
    let path = c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login";
    // SAFETY: dlopen of a system framework and a lookup by name.
    unsafe {
        let h = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
        let f = if h.is_null() { std::ptr::null_mut() } else { libc::dlsym(h, name.as_ptr()) };
        (!f.is_null()).then_some(f)
    }
}

/// Goes to another account's desktop, where macOS asks for the password; with an empty name to the login window.
pub fn switch_user(short_name: &str) {
    use core_foundation::{base::TCFType, string::CFString};
    // SAFETY: both functions exist when `login` found them. One takes no argument, the other a CFString that lives
    // through the call; each returns a status.
    unsafe {
        if short_name.is_empty() {
            if let Some(f) = login(c"SACSwitchToLoginWindow") {
                std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> i32>(f)();
            }
        } else if let Some(f) = login(c"SACSwitchToUser") {
            let name = CFString::new(short_name);
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const c_void) -> i32>(f)(name.as_concrete_TypeRef().cast());
        }
    }
}

/// Opens Siri the way its own menu bar icon does.
pub fn siri() {
    std::thread::spawn(|| {
        for press in ["pressBegan", "pressEnded"] {
            autorelease(|| reopen_siri(&format!("com.apple.Siri.event.statusMenu.{press}")));
            // The second one counts only once Siri has the first.
            std::thread::sleep(Duration::from_millis(400));
        }
    });
}

/// Siri reads which button was pressed from the text that comes with "open again".
fn reopen_siri(event: &str) {
    let code = |c: &[u8; 4]| u32::from_be_bytes(*c);
    let Some(descriptor) = AnyClass::get(c"NSAppleEventDescriptor") else { return };
    let Some(options) = AnyClass::get(c"NSWorkspaceOpenConfiguration") else { return };
    // SAFETY: documented Foundation and AppKit messages with their documented argument types on live objects; the
    // completion handler may be nil.
    unsafe {
        let none = std::ptr::null::<AnyObject>();
        let e: Option<Retained<AnyObject>> = msg_send![descriptor, appleEventWithEventClass: code(b"aevt"), eventID: code(b"rapp"), targetDescriptor: none, returnID: -1i16, transactionID: 0i32];
        let text: Option<Retained<AnyObject>> = msg_send![descriptor, descriptorWithString: &*NSString::from_str(event)];
        let config: Option<Retained<AnyObject>> = msg_send![options, configuration];
        let (Some(e), Some(text), Some(config)) = (e, text, config) else { return };
        let _: () = msg_send![&*e, setParamDescriptor: &*text, forKeyword: code(b"prdt")];
        let _: () = msg_send![&*config, setAppleEvent: &*e];
        let _: () = msg_send![&*config, setActivates: false];
        let url = objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str("/System/Library/CoreServices/Siri.app"));
        let _: () = msg_send![&NSWorkspace::sharedWorkspace(), openApplicationAtURL: &*url, configuration: &*config, completionHandler: std::ptr::null::<c_void>()];
    }
}

/// Opens a Quick Note with macOS's own shortcut for it, or Notes when that is off or Accessibility is not allowed.
pub fn quick_note() {
    std::thread::spawn(|| {
        let table = Command::new("/usr/bin/defaults").args(["export", "com.apple.symbolichotkeys", "-"]).output();
        let keys = quick_note_keys(&table.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default());
        if !keys.is_some_and(|(key, flags)| crate::axbar::key(key, flags)) {
            let _ = open_app("com.apple.Notes");
        }
    });
}

/// Key and modifiers of macOS's shortcut 190 (Quick Note) from the exported settings: fn+Q unless it was changed,
/// nothing when it is switched off.
fn quick_note_keys(xml: &str) -> Option<(u16, u64)> {
    let Some((_, entry)) = xml.split_once("<key>190</key>") else { return Some((12, 0x80_0000)) };
    // Up to the next shortcut, whose key is a number too.
    let end = entry.match_indices("<key>").find(|(i, _)| entry[i + 5..].starts_with(|c: char| c.is_ascii_digit()));
    let entry = &entry[..end.map_or(entry.len(), |(i, _)| i)];
    let (_, enabled) = entry.split_once("<key>enabled</key>")?;
    if !(enabled.trim_start().starts_with("<true/>") || enabled.trim_start().starts_with("<integer>1<")) {
        return None;
    }
    // Switched on, and never changed: macOS then writes down no keys.
    let Some((_, list)) = entry.split_once("<array>") else { return Some((12, 0x80_0000)) };
    let numbers: Vec<u64> =
        list.split("</array>").next()?.split("<integer>").skip(1).filter_map(|n| n.split('<').next()?.trim().parse().ok()).collect();
    match numbers[..] {
        [_, key, flags] if key < 128 => Some((key as u16, flags)),
        _ => None,
    }
}

/// Play or pause, next, previous: the keys on the keyboard, which reach whatever plays. Without Accessibility macOS
/// drops them, so Music or Spotify is asked directly.
pub fn media(action: &'static str) {
    std::thread::spawn(move || {
        if crate::axbar::trusted() {
            crate::axbar::media_key(match action {
                "next" => 17,
                "previous" => 18,
                _ => 16,
            });
        } else if let Some(now) = crate::system::now_playing() {
            let _ = crate::system::media(&now.app, action);
        } else {
            crate::axbar::ask();
        }
    });
}

pub fn airdrop() {
    spawn("/usr/bin/open", &["/System/Library/CoreServices/Finder.app/Contents/Applications/AirDrop.app"]);
}

/// Locks the screen at once, like ⌃⌘Q. Without the private call the display is put to sleep, which
/// locks as soon as the system's own setting says so.
pub fn lock_screen() {
    match login(c"SACLockScreenImmediate") {
        None => spawn("/usr/bin/pmset", &["displaysleepnow"]),
        // SAFETY: the function takes no argument and returns a status.
        Some(f) => unsafe {
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> i32>(f)();
        },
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
    fn quick_note_uses_its_own_shortcut() {
        use super::quick_note_keys as keys;
        let entry = |id: u32, body: &str| format!("<key>{id}</key>\n<dict>{body}</dict>\n");
        let list = |a: u32, b: u32, c: u32| {
            format!("<key>value</key><dict><key>parameters</key><array><integer>{a}</integer><integer>{b}</integer><integer>{c}</integer></array></dict>")
        };
        let on = "<key>enabled</key><true/>";
        let next = entry(20, &format!("{on}{}", list(1, 2, 3)));
        assert_eq!(keys(""), Some((12, 0x80_0000)), "fn+Q, as on a new Mac");
        assert_eq!(keys(&(entry(190, &format!("{on}{}", list(110, 45, 1_179_648))) + &next)), Some((45, 1_179_648)));
        assert_eq!(keys(&(entry(190, on) + &next)), Some((12, 0x80_0000)), "not the keys of the entry after it");
        assert_eq!(keys(&(entry(190, "<key>enabled</key><false/>") + &next)), None, "switched off");
    }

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
