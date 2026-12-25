//! Pointer rules for the hide feature (Dimble's hover reveal and "hide again when I click
//! elsewhere"). A global mouse monitor tells us when the pointer rests in the menu bar's right
//! part or a click lands below the bar. It only exists while a pointer option is on, and only
//! follows mouse moves for hover reveal: a move monitor wakes the process on every move.

/// A screen in global coordinates (origin bottom left) plus its menu bar height.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub bar_h: f64,
}

/// Right part of the menu bar, where the status items live: the hover trigger.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn in_trigger_zone(p: (f64, f64), z: &Zone, right_frac: f64) -> bool {
    z.bar_h > 0.0 && p.1 >= z.y + z.h - z.bar_h && p.1 <= z.y + z.h && p.0 >= z.x + z.w * (1.0 - right_frac) && p.0 <= z.x + z.w
}

/// Share of the menu bar's right side that arms hover reveal, in percent (`hide.hover_width`). The
/// monitor reads it on every move, so a changed setting applies without reinstalling the monitor.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
static HOVER_PCT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(45);

/// Sets the hover width in percent, clamped to 15-90.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn set_hover_width(pct: u32) {
    HOVER_PCT.store(pct.clamp(15, 90), std::sync::atomic::Ordering::Relaxed);
}

/// Anywhere on the screen clearly below the menu bar.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn below_bar(p: (f64, f64), z: &Zone) -> bool {
    p.0 >= z.x && p.0 <= z.x + z.w && p.1 >= z.y && p.1 < z.y + z.h - z.bar_h - 4.0
}

/// Inside the menu bar of one of the screens. A pointer pushed against the top edge is at exactly
/// `y + h`, so that belongs to it; a screen without a menu bar has none.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn in_bar(p: (f64, f64), z: &Zone) -> bool {
    z.bar_h > 0.0 && p.0 >= z.x && p.0 <= z.x + z.w && p.1 >= z.y + z.h - z.bar_h && p.1 <= z.y + z.h
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Event {
    Entered,
    Left,
    /// Click below the menu bar, in Quartz global coordinates (origin top left).
    ClickAway(f64, f64),
    /// Middle button pressed in the menu bar.
    MiddleClick,
    /// Left click with Quartz global point and the Quartz frame of the display under the pointer.
    BarClick(f64, f64, [f64; 4]),
    /// Right click in the menu bar, same data as `BarClick`. Status items still open their menus.
    BarRightClick(f64, f64, [f64; 4]),
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct QPoint {
    x: f64,
    y: f64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct QSize {
    width: f64,
    height: f64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct QRect {
    origin: QPoint,
    size: QSize,
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetDisplaysWithPoint(point: QPoint, max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGGetOnlineDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> QRect;
}

#[cfg(target_os = "macos")]
pub fn quartz_screen(p: (f64, f64)) -> [f64; 4] {
    let (mut id, mut count) = (0u32, 0u32);
    // SAFETY: one-element output buffer and a finite Quartz location.
    if unsafe { CGGetDisplaysWithPoint(QPoint { x: p.0, y: p.1 }, 1, &mut id, &mut count) } != 0 || count == 0 {
        return [0.0; 4];
    }
    // SAFETY: `id` was returned by CGGetDisplaysWithPoint.
    let r = unsafe { CGDisplayBounds(id) };
    [r.origin.x, r.origin.y, r.size.width, r.size.height]
}

/// The CoreGraphics number of the display the pointer is on. Any thread, no permission.
#[cfg(target_os = "macos")]
pub fn pointer_display() -> Option<u32> {
    let (x, y) = crate::axbar::pointer();
    let (mut id, mut count) = (0u32, 0u32);
    // SAFETY: the buffer holds one id and CoreGraphics writes at most one.
    let status = unsafe { CGGetDisplaysWithPoint(QPoint { x, y }, 1, &mut id, &mut count) };
    (status == 0 && count == 1).then_some(id)
}

#[cfg(not(target_os = "macos"))]
pub fn pointer_display() -> Option<u32> {
    None
}

/// Bounds of every online display, in the Quartz coordinates window bounds use. Unlike the
/// `NSScreen` frames this needs no main thread.
#[cfg(target_os = "macos")]
pub fn display_bounds() -> Vec<[f64; 4]> {
    let (mut ids, mut n) = ([0u32; 16], 0u32);
    // SAFETY: the buffer holds 16 ids and CoreGraphics writes at most `max` of them.
    if unsafe { CGGetOnlineDisplayList(16, ids.as_mut_ptr(), &mut n) } != 0 {
        return vec![];
    }
    ids[..(n as usize).min(16)]
        .iter()
        .map(|&id| {
            // SAFETY: `id` came from CGGetOnlineDisplayList.
            let r = unsafe { CGDisplayBounds(id) };
            [r.origin.x, r.origin.y, r.size.width, r.size.height]
        })
        .collect()
}

/// Whether a click at Quartz point `p` landed on an ordinary window or the desktop. Clicks in a
/// menu, a menu bar app's popover or panel (any raised window level) are not "clicking away":
/// hiding then would pull the icon out from under the menu you are using.
pub fn plain_click(p: (f64, f64), windows: &[(i64, [f64; 4])]) -> bool {
    windows.iter().find(|(_, [x, y, w, h])| p.0 >= *x && p.0 <= x + w && p.1 >= *y && p.1 <= y + h).is_none_or(|(l, _)| *l == 0)
}

/// Whether a menu bar click at Quartz point `p` hit empty space: no status item under it, and
/// no menu opened by it (checked a moment later by the caller, as app menus open on click).
#[cfg(test)]
fn empty_space(p: (f64, f64), windows: &[(i64, [f64; 4])]) -> bool {
    empty_space_internal(p, windows, None)
}

pub fn empty_space_on_screen(p: (f64, f64), windows: &[(i64, [f64; 4])], screen: [f64; 4]) -> bool {
    empty_space_internal(p, windows, Some(screen))
}

/// kCGStatusWindowLevel: status items sit here.
const STATUS_LEVEL: i64 = 25;

/// Whether a menu or a menu bar panel is open: a window above the status level and below the
/// screen saver level (1000), where the always-on overlays of some apps live.
pub fn menu_open(windows: &[(i64, [f64; 4])]) -> bool {
    windows.iter().any(|(l, [_, _, w, h])| *l > STATUS_LEVEL && *l < 1000 && *w > 0.0 && *h > 0.0)
}

fn empty_space_internal(p: (f64, f64), windows: &[(i64, [f64; 4])], screen: Option<[f64; 4]>) -> bool {
    let on_item = windows.iter().any(|(l, [x, y, w, h])| *l == STATUS_LEVEL && p.0 >= *x && p.0 <= x + w && p.1 >= *y && p.1 <= y + h);
    // Any window above the status level is a menu or panel (kCGPopUpMenuWindowLevel 101 is only
    // one of them: Control Center and other menu bar panels use other levels, #96).
    // Above the screen saver level are always-on overlays, not menus (see `menu_open`, #295).
    let popup = windows.iter().any(|(l, [x, y, w, h])| {
        *l > STATUS_LEVEL && *l < 1000 && screen.is_none_or(|[sx, sy, sw, sh]| *x < sx + sw && *x + *w > sx && *y < sy + sh && *y + *h > sy)
    });
    !on_item && !popup
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use block2::RcBlock;
    use objc2::{rc::Retained, runtime::AnyObject};
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSScreen};
    use objc2_foundation::MainThreadMarker;
    use std::{
        cell::{Cell, RefCell},
        ptr::NonNull,
        time::{Duration, Instant},
    };

    use core_foundation::{
        array::{CFArray, CFArrayRef},
        base::{CFType, TCFType},
        dictionary::CFDictionary,
        number::CFNumber,
        string::CFString,
    };

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFArrayRef;
        /// Input Monitoring (listen-event access). Without it no global event monitor fires.
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
    }

    /// (layer, owner pid, [x, y, w, h]) of every on-screen window. Needs no Screen Recording
    /// permission: only layers, owners and bounds are read, never titles.
    fn window_list() -> Vec<(i64, i64, [f64; 4])> {
        // kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements
        // SAFETY: documented CoreGraphics call; the array is adopted under the create rule.
        let raw = unsafe { CGWindowListCopyWindowInfo(1 | 16, 0) };
        if raw.is_null() {
            return vec![];
        }
        let list: CFArray<CFDictionary<CFString, CFType>> = unsafe { CFArray::wrap_under_create_rule(raw) };
        let num =
            |d: &CFDictionary<CFString, CFType>, k: &'static str| d.find(CFString::from_static_string(k))?.downcast::<CFNumber>()?.to_f64();
        list.iter()
            .filter_map(|d| {
                let layer = num(&d, "kCGWindowLayer")? as i64;
                let pid = num(&d, "kCGWindowOwnerPID")? as i64;
                let b = d.find(CFString::from_static_string("kCGWindowBounds"))?.downcast::<CFDictionary>()?;
                // SAFETY: re-typing a dictionary we just proved is one; the get rule retains it.
                let b = unsafe { CFDictionary::<CFString, CFType>::wrap_under_get_rule(b.as_concrete_TypeRef()) };
                Some((layer, pid, [num(&b, "X")?, num(&b, "Y")?, num(&b, "Width")?, num(&b, "Height")?]))
            })
            .collect()
    }

    /// (layer, [x, y, w, h]) of every on-screen window.
    pub fn windows() -> Vec<(i64, [f64; 4])> {
        window_list().into_iter().map(|(layer, _, rect)| (layer, rect)).collect()
    }

    /// Whether Notification Center is open: its program then has a tall window that is not a desktop widget. It has
    /// that window for as long as a notification is on the screen, too.
    pub fn notifications_open() -> bool {
        let running = crate::hide::running();
        let Some((_, pid)) = running.iter().find(|(id, _)| id == "com.apple.notificationcenterui") else { return false };
        window_list().iter().any(|(layer, owner, [_, _, _, h])| *owner == i64::from(*pid) && *layer >= 0 && *h > 300.0)
    }

    /// Whether Input Monitoring is granted. Without it the global monitor is installed but never
    /// called, so hover and click-away silently do nothing (#114).
    pub fn input_monitoring() -> bool {
        // SAFETY: parameterless CoreGraphics query.
        unsafe { CGPreflightListenEventAccess() }
    }

    /// Whether the global monitor is installed and can deliver events (see `install`).
    pub fn live() -> bool {
        LIVE.with(|l| l.get().is_some())
    }

    /// Frames of every screen (Cocoa global coordinates). Main thread only.
    pub fn screen_frames() -> Vec<[f64; 4]> {
        let Some(mtm) = MainThreadMarker::new() else { return vec![] };
        NSScreen::screens(mtm)
            .iter()
            .map(|s| {
                let f = s.frame();
                [f.origin.x, f.origin.y, f.size.width, f.size.height]
            })
            .collect()
    }

    /// Whether the frontmost app owns a normal (layer 0) window that covers a whole display, that
    /// is, full-screen mode. Reads only layers, owners and bounds, never titles.
    pub fn fullscreen_frontmost() -> bool {
        let pid = crate::platform::proc::autorelease(|| {
            let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
            // SAFETY: `processIdentifier` is a plain NSRunningApplication getter returning pid_t.
            Some(unsafe { objc2::msg_send![&*front, processIdentifier] })
        });
        let Some(pid): Option<i32> = pid else { return false };
        let pid = i64::from(pid);
        let displays = display_bounds();
        window_list().iter().any(|(layer, owner, r)| *layer == 0 && *owner == pid && displays.iter().any(|d| same_rect(r, d)))
    }

    fn same_rect(a: &[f64; 4], b: &[f64; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.0)
    }

    /// Asks macOS for Input Monitoring (the system prompt shows only while it is undecided).
    pub fn request_input_monitoring() -> bool {
        // SAFETY: parameterless CoreGraphics request.
        unsafe { CGRequestListenEventAccess() }
    }

    thread_local! {
        static MONITOR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
        static ZONES: RefCell<Option<(Instant, Vec<Zone>)>> = const { RefCell::new(None) };
        static INSIDE: Cell<bool> = const { Cell::new(false) };
        /// `moves` of the monitor that can deliver events (installed and permitted), else None.
        static LIVE: Cell<Option<bool>> = const { Cell::new(None) };
    }

    /// Whether `f` holds for the bar of any screen. Runs on every mouse move, so it copies nothing.
    fn any_zone(mtm: MainThreadMarker, f: impl Fn(&Zone) -> bool) -> bool {
        ZONES.with(|z| {
            let mut z = z.borrow_mut();
            // Screens rarely change; reading them on every mouse move would be wasteful.
            if z.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(3)) {
                let list = NSScreen::screens(mtm)
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let (f, v) = (s.frame(), s.visibleFrame());
                        let bar = f.origin.y + f.size.height - (v.origin.y + v.size.height);
                        Zone {
                            x: f.origin.x,
                            y: f.origin.y,
                            w: f.size.width,
                            h: f.size.height,
                            // Only the first screen owns the menu bar: any other without one has no bar zone (#296).
                            bar_h: if bar >= 20.0 {
                                bar
                            } else if i == 0 {
                                24.0
                            } else {
                                0.0
                            },
                        }
                    })
                    .collect();
                *z = Some((Instant::now(), list));
            }
            z.as_ref().is_some_and(|(_, list)| list.iter().any(f))
        })
    }

    /// Main thread only. Replaces a previous monitor.
    /// `moves`: also follow the pointer (hover reveal). Without it only clicks wake the process.
    /// Returns false when events cannot arrive (no Input Monitoring). A live monitor with the same
    /// options is kept as it is, so saving unrelated settings does not reset the pointer state
    /// (a pointer resting in the bar would otherwise need to leave and re-enter it, #96).
    pub fn install(moves: bool, on_event: impl Fn(Event) + 'static) -> bool {
        let Some(mtm) = MainThreadMarker::new() else { return false };
        if LIVE.with(|l| l.get()) == Some(moves) {
            return true;
        }
        uninstall();
        INSIDE.with(|i| i.set(false));
        let block = RcBlock::new(move |e: NonNull<NSEvent>| {
            // SAFETY: AppKit hands us a live event for the duration of the callback.
            let ev = unsafe { e.as_ref() };
            let p = NSEvent::mouseLocation();
            let p = (p.x, p.y);
            let kind = ev.r#type();
            // NSEvent mouseLocation and Zone both use Quartz global coordinates (bottom-left origin).
            if kind == NSEventType::MouseMoved {
                let part = HOVER_PCT.load(std::sync::atomic::Ordering::Relaxed) as f64 / 100.0;
                let inside = any_zone(mtm, |z| in_trigger_zone(p, z, part));
                if INSIDE.with(|i| i.replace(inside)) != inside {
                    on_event(if inside { Event::Entered } else { Event::Left });
                }
            } else if any_zone(mtm, |z| in_bar(p, z)) {
                if kind == NSEventType::OtherMouseDown && ev.buttonNumber() == 2 {
                    on_event(Event::MiddleClick);
                } else if kind == NSEventType::LeftMouseDown || kind == NSEventType::RightMouseDown {
                    let cg: *mut std::ffi::c_void = unsafe { objc2::msg_send![ev, CGEvent] };
                    if !cg.is_null() {
                        // SAFETY: `cg` is the live CGEvent associated with `ev` for this callback.
                        let q = unsafe { crate::axbar::location(cg) };
                        let at = (q.0, q.1, quartz_screen(q));
                        on_event(if kind == NSEventType::LeftMouseDown {
                            Event::BarClick(at.0, at.1, at.2)
                        } else {
                            Event::BarRightClick(at.0, at.1, at.2)
                        });
                    }
                }
            } else if kind != NSEventType::OtherMouseDown && any_zone(mtm, |z| below_bar(p, z)) {
                let cg: *mut std::ffi::c_void = unsafe { objc2::msg_send![ev, CGEvent] };
                if !cg.is_null() {
                    // SAFETY: `cg` is the live CGEvent associated with `ev` for this callback.
                    let q = unsafe { crate::axbar::location(cg) };
                    on_event(Event::ClickAway(q.0, q.1));
                }
            }
        });
        let mut mask = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        if moves {
            mask |= NSEventMask::MouseMoved;
        }
        let monitor = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &block);
        let ok = monitor.is_some() && input_monitoring();
        MONITOR.with(|m| *m.borrow_mut() = monitor);
        LIVE.with(|l| l.set(ok.then_some(moves)));
        ok
    }

    pub fn uninstall() {
        LIVE.with(|l| l.set(None));
        MONITOR.with(|m| {
            if let Some(monitor) = m.borrow_mut().take() {
                // SAFETY: `monitor` came from addGlobalMonitorForEventsMatchingMask.
                unsafe { NSEvent::removeMonitor(&monitor) };
            }
        });
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    pub fn install(_: bool, _: impl Fn(Event) + 'static) -> bool {
        false
    }
    pub fn uninstall() {}
    pub fn windows() -> Vec<(i64, [f64; 4])> {
        vec![]
    }
    pub fn notifications_open() -> bool {
        false
    }
    pub fn input_monitoring() -> bool {
        false
    }
    pub fn request_input_monitoring() -> bool {
        false
    }
    pub fn live() -> bool {
        false
    }
    pub fn screen_frames() -> Vec<[f64; 4]> {
        vec![]
    }
    pub fn fullscreen_frontmost() -> bool {
        crate::platform::av::fullscreen()
    }
}

pub use imp::{
    fullscreen_frontmost, input_monitoring, install, live, notifications_open, request_input_monitoring, screen_frames, uninstall, windows,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Manual check on a Mac: full-screen an app, then run with `--ignored --nocapture`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn fullscreen_probe() {
        eprintln!("displays {:?}\nfullscreen frontmost: {}", display_bounds(), fullscreen_frontmost());
    }

    const Z: Zone = Zone { x: 0.0, y: 0.0, w: 1000.0, h: 800.0, bar_h: 30.0 };

    #[test]
    fn trigger_zone_is_the_right_part_of_the_bar() {
        assert!(in_trigger_zone((900.0, 790.0), &Z, 0.45));
        assert!(!in_trigger_zone((100.0, 790.0), &Z, 0.45), "app menus on the left do not trigger");
        assert!(!in_trigger_zone((900.0, 700.0), &Z, 0.45), "below the bar does not trigger");
    }

    #[test]
    fn hover_width_edges() {
        // 25 %: the right quarter starts at x = 750; 65 %: the right two thirds start at x = 350.
        assert!(in_trigger_zone((760.0, 790.0), &Z, 0.25) && !in_trigger_zone((740.0, 790.0), &Z, 0.25));
        assert!(in_trigger_zone((360.0, 790.0), &Z, 0.65) && !in_trigger_zone((340.0, 790.0), &Z, 0.65));
    }

    #[test]
    fn empty_space_means_no_item_and_no_menu() {
        let item = (25, [900.0, 0.0, 30.0, 24.0]);
        assert!(empty_space((700.0, 10.0), &[item]));
        assert!(!empty_space((910.0, 10.0), &[item]), "on a status item");
        assert!(!empty_space((700.0, 10.0), &[item, (101, [0.0, 24.0, 200.0, 300.0])]), "a menu opened");
        assert!(menu_open(&[item, (101, [0.0, 24.0, 200.0, 300.0])]));
        assert!(!menu_open(&[item, (0, [0.0, 0.0, 900.0, 900.0])]), "plain windows are not menus");
        assert!(!menu_open(&[(2147483630, [0.0, 0.0, 9.0, 9.0])]), "cursor-level overlays do not count");
        assert!(empty_space((700.0, 10.0), &[(2147483630, [0.0, 24.0, 200.0, 300.0])]), "an always-on overlay is not a menu (#295)");
        assert!(!empty_space((700.0, 10.0), &[(26, [0.0, 24.0, 200.0, 300.0])]), "a panel above the status level (#96)");
        assert!(!empty_space((700.0, 10.0), &[(102, [0.0, 24.0, 200.0, 300.0])]), "an overlay level");
        assert!(
            empty_space((700.0, 10.0), &[(24, [0.0, 0.0, 1000.0, 24.0]), (0, [0.0, 0.0, 1000.0, 800.0])]),
            "the menu bar and windows are not menus"
        );
        assert!(empty_space_on_screen((1700.0, 10.0), &[(101, [0.0, 24.0, 200.0, 300.0])], [1000.0, 0.0, 1000.0, 800.0]));
        assert!(!empty_space_on_screen((1700.0, 10.0), &[(101, [1500.0, 24.0, 200.0, 300.0])], [1000.0, 0.0, 1000.0, 800.0]));
        assert!(in_bar((500.0, 800.0), &Z), "pushed against the top edge");
        assert!(in_bar((500.0, 790.0), &Z) && !in_bar((500.0, 700.0), &Z));
        // A display without a menu bar has no bar zone: its top edge is an ordinary window
        let no_bar = Zone { bar_h: 0.0, ..Z };
        assert!(!in_bar((500.0, 800.0), &no_bar) && !in_bar((500.0, 799.0), &no_bar), "no bar zone (#296)");
    }

    #[test]
    fn only_clicks_on_plain_windows_hide_again() {
        let popover = (101, [800.0, 24.0, 300.0, 400.0]);
        let doc = (0, [0.0, 24.0, 1000.0, 700.0]);
        assert!(!plain_click((900.0, 100.0), &[popover, doc]), "inside a menu bar app's popover");
        assert!(plain_click((100.0, 100.0), &[popover, doc]), "on a document window");
        assert!(plain_click((100.0, 100.0), &[]), "on the desktop");
    }

    #[test]
    fn clicks_below_the_bar_are_click_aways() {
        assert!(below_bar((500.0, 300.0), &Z));
        assert!(!below_bar((500.0, 790.0), &Z), "clicking the bar itself is not a click away");
        assert!(!below_bar((500.0, 768.0), &Z), "small margin under the bar");
        assert!(!below_bar((1500.0, 300.0), &Z), "other screens are ignored");
    }
}
