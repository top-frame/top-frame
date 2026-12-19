//! Lid (clamshell) state and events, and external displays. macOS only.
//!
//! Event driven like Lidkill's `lid-events`: one idle thread blocked in its run loop, woken by
//! IOKit only when the lid opens or closes. Nothing polls.

use core_foundation::{
    base::{kCFAllocatorDefault, CFType, TCFType},
    boolean::CFBoolean,
    dictionary::CFDictionaryRef,
    runloop::{kCFRunLoopDefaultMode, CFRunLoop, CFRunLoopSource},
    string::CFString,
};
use io_kit_sys::{
    keys::kIOGeneralInterest, types::io_service_t, IONotificationPortCreate, IONotificationPortGetRunLoopSource, IOObjectRelease,
    IORegistryEntryCreateCFProperty, IOServiceAddInterestNotification, IOServiceGetMatchingService, IOServiceMatching,
};
use std::{ffi::c_void, sync::OnceLock, thread};

/// `iokit_family_msg(sub_iokit_powermanagement, 0x100)`: `kIOPMMessageClamshellStateChange`.
const CLAMSHELL_STATE_CHANGE: u32 = 0xe003_4100;
/// `kClamshellStateBit`: set while the lid is closed.
const CLAMSHELL_CLOSED: usize = 1;

type Handler = Box<dyn Fn(bool) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();

fn root_domain() -> io_service_t {
    // SAFETY: `IOServiceGetMatchingService` consumes the matching dictionary; 0 = default port.
    unsafe { IOServiceGetMatchingService(0, IOServiceMatching(c"IOPMrootDomain".as_ptr()) as CFDictionaryRef) }
}

/// Whether the lid is closed right now; `None` on Macs without a lid.
pub fn closed() -> Option<bool> {
    let domain = root_domain();
    if domain == 0 {
        return None;
    }
    let key = CFString::from_static_string("AppleClamshellState");
    // SAFETY: the property is adopted under the create rule and the service is released.
    unsafe {
        let v = IORegistryEntryCreateCFProperty(domain, key.as_concrete_TypeRef(), kCFAllocatorDefault, 0);
        IOObjectRelease(domain);
        if v.is_null() {
            return None;
        }
        CFType::wrap_under_create_rule(v).downcast::<CFBoolean>().map(bool::from)
    }
}

/// Whether this Mac has a lid at all (asked once).
pub fn has_lid() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| closed().is_some())
}

/// The clamshell argument of `kIOPMMessageClamshellStateChange`: bit 0 set means closed.
fn closed_from_arg(arg: usize) -> bool {
    arg & CLAMSHELL_CLOSED != 0
}

unsafe extern "C" fn on_interest(_: *mut c_void, _: io_service_t, msg: u32, arg: *mut c_void) {
    if msg == CLAMSHELL_STATE_CHANGE {
        if let Some(h) = HANDLER.get() {
            h(closed_from_arg(arg as usize));
        }
    }
}

/// Calls `f(closed)` on every lid change, on a dedicated thread. Only the first call that
/// registers with IOKit installs a handler; a failed registration is logged and a later call retries.
pub fn watch(f: impl Fn(bool) + Send + Sync + 'static) {
    if HANDLER.get().is_some() {
        return;
    }
    let spawned = thread::Builder::new().name("bw-lid".into()).stack_size(256 << 10).spawn(move || {
        let domain = root_domain();
        if domain == 0 {
            eprintln!("topframe: lid watcher: no power root domain, lid actions are off");
            return;
        }
        // SAFETY: plain IOKit/CoreFoundation calls. The port, the notification and the service
        // live as long as the process, so nothing is released.
        unsafe {
            let port = IONotificationPortCreate(0);
            let mut note = 0;
            let kr = if port.is_null() {
                -1
            } else {
                IOServiceAddInterestNotification(port, domain, kIOGeneralInterest, on_interest, std::ptr::null_mut(), &mut note)
            };
            if kr != 0 {
                eprintln!("topframe: lid watcher: IOKit refused the lid notification ({kr:#x}), lid actions are off");
                return;
            }
            let source = CFRunLoopSource::wrap_under_get_rule(IONotificationPortGetRunLoopSource(port));
            CFRunLoop::get_current().add_source(&source, kCFRunLoopDefaultMode);
        }
        // Stored only once registered, and before the run loop can deliver anything.
        let _ = HANDLER.set(Box::new(f));
        CFRunLoop::run_current();
    });
    if let Err(e) = spawned {
        eprintln!("topframe: lid watcher: {e}");
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetOnlineDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayIsBuiltin(id: u32) -> u32;
}

/// Connected displays other than the built-in one (mirrored ones included).
pub fn external_displays() -> usize {
    let (mut ids, mut n) = ([0u32; 16], 0u32);
    // SAFETY: the buffer holds 16 ids and CoreGraphics writes at most `max` of them.
    unsafe {
        if CGGetOnlineDisplayList(16, ids.as_mut_ptr(), &mut n) != 0 {
            return 0;
        }
        ids[..(n as usize).min(16)].iter().filter(|&&id| CGDisplayIsBuiltin(id) == 0).count()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clamshell_bit_zero_is_open_and_one_is_closed() {
        assert!(!super::closed_from_arg(0));
        assert!(super::closed_from_arg(1));
        assert!(!super::closed_from_arg(2));
        assert!(super::closed_from_arg(0b101));
    }

    #[test]
    fn lid_and_displays_answer() {
        // Any Mac answers without crashing; a laptop reports its lid state as a real bool.
        if super::has_lid() {
            assert!(super::closed().is_some());
        }
        let _ = super::external_displays();
    }
}
