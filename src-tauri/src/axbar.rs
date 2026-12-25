//! The icons on the menu bar as macOS's Accessibility interface lists them, and clicks and keys sent to macOS: needed
//! to open the real menu of a hidden icon and to put icons in order. Only after you allow Accessibility for Top Frame,
//! which is asked for the first time one of these is used.
//!
//! On macOS 27 one program, MenuBarAgent, draws every icon. Its tree holds one window per display with one group per
//! icon. In the group is the icon's button, which belongs to the app that made it, or that app as a whole on displays
//! that are not in use, or for macOS's own items a group with an `AXMenuBarItem` such as `com.apple.menuextra.wifi`.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::Serialize;

/// One icon that is on the bar now.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Icon {
    /// Bundle id of its app; empty for an item of macOS.
    pub app: String,
    /// macOS's name of its own item, such as `com.apple.menuextra.battery`.
    pub item: String,
    pub name: String,
    pub pid: i32,
    /// Left, top, width and height in points; the origin is the main display's top left corner.
    pub frame: [f64; 4],
}

impl Icon {
    pub fn middle(&self) -> (f64, f64) {
        (self.frame[0] + self.frame[2] / 2.0, self.frame[1] + self.frame[3] / 2.0)
    }
}

/// macOS's own items by the numbers the allow-list uses (see `hide.rs`).
const SYSTEM: [(i32, &[&str]); 9] = [
    (0, &["battery"]),
    (1, &["bluetooth"]),
    (2, &["clock"]),
    (3, &["display"]),
    (4, &["textinput", "keyboard"]),
    (5, &["sound"]),
    (6, &["wifi"]),
    (7, &["screenmirroring", "airplay"]),
    (8, &["controlcenter"]),
];

/// The number of macOS's item with this name.
pub fn system_number(item: &str) -> Option<i32> {
    let name = item.rsplit('.').next()?.to_ascii_lowercase();
    SYSTEM.iter().find(|(_, names)| names.iter().any(|n| name.starts_with(n))).map(|(i, _)| *i)
}

/// Whether an icon is on the display with these bounds. Displays can sit above each other, so the left edge alone
/// does not tell.
fn is_on(i: &Icon, [x, y, w, h]: [f64; 4]) -> bool {
    i.frame[0] >= x && i.frame[0] < x + w && i.frame[1] >= y && i.frame[1] < y + h
}

/// Whether a menu bar click at `p` on `display` hit macOS's item `system`. The bar is a little higher than its icons.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn hits(icons: &[Icon], system: i32, p: (f64, f64), display: [f64; 4]) -> bool {
    let here = |i: &Icon| p.0 >= i.frame[0] && p.0 < i.frame[0] + i.frame[2] && p.1 < i.frame[1] + i.frame[3] + 4.0;
    icons.iter().any(|i| system_number(&i.item) == Some(system) && is_on(i, display) && here(i))
}

/// The icon to use for `app` or macOS's item `system`: the one on `display` if there are several.
pub fn find<'a>(icons: &'a [Icon], app: &str, system: Option<i32>, display: Option<[f64; 4]>) -> Option<&'a Icon> {
    let mut all = icons.iter().filter(|i| match system {
        Some(n) => !i.item.is_empty() && system_number(&i.item) == Some(n),
        None => i.item.is_empty() && i.app == app,
    });
    let first = all.next()?;
    let here = |i: &&Icon| display.is_some_and(|d| is_on(i, d));
    if here(&first) {
        return Some(first);
    }
    Some(all.find(here).unwrap_or(first))
}

/// Ids as `hide.icon_names` has them: an app's bundle id, or `sys:N` for an item of macOS with a number.
pub fn id_of(icon: &Icon) -> Option<String> {
    if icon.item.is_empty() {
        return Some(icon.app.clone());
    }
    system_number(&icon.item).map(|n| format!("sys:{n}"))
}

/// The icons of one display from left to right.
pub fn in_order(icons: &[Icon], display: Option<[f64; 4]>) -> Vec<&Icon> {
    let on = |i: &&Icon| display.is_none_or(|d| is_on(i, d));
    let mut all: Vec<&Icon> = icons.iter().filter(on).collect();
    all.sort_by(|a, b| a.frame[0].total_cmp(&b.frame[0]));
    all
}

/// Where to let go of an icon so that macOS puts it before or after `next`: just past that one's middle.
pub fn drop_point(from: &Icon, next: &Icon, after: bool) -> (f64, f64) {
    let [x, _, w, _] = next.frame;
    let edge = if after { x + w - 2.0 } else { x + 2.0 };
    (edge, from.middle().1)
}

#[cfg(target_os = "macos")]
pub use imp::{ask, click, drag, icons, key, location, media_key, pointer, pointer_area, trusted};

#[cfg(target_os = "macos")]
mod imp {
    use super::Icon;
    use core_foundation::{
        array::CFArray,
        base::{CFType, TCFType},
        boolean::CFBoolean,
        dictionary::CFDictionary,
        string::{CFString, CFStringRef},
    };
    use std::{ffi::c_void, thread::sleep, time::Duration};

    type Ref = *const c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        origin: Point,
        size: Point,
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> u8;
        fn AXIsProcessTrustedWithOptions(options: Ref) -> u8;
        fn AXUIElementCreateApplication(pid: i32) -> Ref;
        fn AXUIElementCopyAttributeValue(element: Ref, name: CFStringRef, value: *mut Ref) -> i32;
        fn AXUIElementGetPid(element: Ref, pid: *mut i32) -> i32;
        fn AXUIElementSetMessagingTimeout(element: Ref, seconds: f32) -> i32;
        fn AXValueGetValue(value: Ref, kind: u32, out: *mut c_void) -> u8;
        fn CGEventSourceCreate(state: i32) -> Ref;
        fn CGEventCreate(source: Ref) -> Ref;
        fn CGEventGetLocation(event: Ref) -> Point;
        fn CGEventCreateMouseEvent(source: Ref, kind: u32, at: Point, button: u32) -> Ref;
        fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
        fn CGEventSetFlags(event: Ref, flags: u64);
        fn CGEventSetIntegerValueField(event: Ref, field: u32, value: i64);
        fn CGEventPost(tap: u32, event: Ref);
        fn CGWarpMouseCursorPosition(at: Point) -> i32;
        fn CGAssociateMouseAndMouseCursorPosition(connected: u32) -> i32;
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
        fn CFRelease(object: Ref);
    }

    /// `kAXValueCGRectType`.
    const RECT: u32 = 3;
    const COMMAND: u64 = 0x10_0000;
    /// `kCGMouseEventClickState`: how many clicks in a row this is.
    const CLICK_STATE: u32 = 1;

    pub fn trusted() -> bool {
        // SAFETY: a query without arguments.
        unsafe { AXIsProcessTrusted() != 0 }
    }

    /// Asks for Accessibility: macOS shows its own question, once per app, and returns at once.
    pub fn ask() -> bool {
        let options = CFDictionary::from_CFType_pairs(&[(
            CFString::from_static_string("AXTrustedCheckOptionPrompt").as_CFType(),
            CFBoolean::true_value().as_CFType(),
        )]);
        // SAFETY: a live dictionary with the documented key.
        unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef() as Ref) != 0 }
    }

    /// An owned reference to an accessibility element.
    struct Element(CFType);

    impl Element {
        fn app(pid: i32) -> Self {
            // SAFETY: the create rule: the new reference is owned here. A program that hangs may not hold us up.
            unsafe {
                let r = AXUIElementCreateApplication(pid);
                AXUIElementSetMessagingTimeout(r, 0.5);
                Self(CFType::wrap_under_create_rule(r))
            }
        }

        fn get(&self, name: &'static str) -> Option<CFType> {
            let mut value: Ref = std::ptr::null();
            // SAFETY: a live element, a live string and an out pointer; the value is adopted under the copy rule.
            unsafe {
                let error = AXUIElementCopyAttributeValue(
                    self.0.as_concrete_TypeRef(),
                    CFString::from_static_string(name).as_concrete_TypeRef(),
                    &mut value,
                );
                (error == 0 && !value.is_null()).then(|| CFType::wrap_under_create_rule(value))
            }
        }

        fn text(&self, name: &'static str) -> String {
            self.get(name).and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string()).unwrap_or_default()
        }

        fn children(&self) -> Vec<Element> {
            let Some(list) = self.get("AXChildren").and_then(|v| v.downcast::<CFArray>()) else { return vec![] };
            // SAFETY: the array holds accessibility elements; each is retained for as long as it is used.
            list.iter().map(|item| unsafe { Element(CFType::wrap_under_get_rule(*item)) }).collect()
        }

        fn frame(&self) -> Option<[f64; 4]> {
            let value = self.get("AXFrame")?;
            let mut r = Rect::default();
            // SAFETY: an AXValue of the rectangle kind fills a CGRect, any other leaves it and returns 0.
            let ok = unsafe { AXValueGetValue(value.as_concrete_TypeRef(), RECT, (&mut r as *mut Rect).cast()) };
            (ok != 0).then_some([r.origin.x, r.origin.y, r.size.x, r.size.y])
        }

        fn pid(&self) -> i32 {
            let mut pid = 0;
            // SAFETY: a live element and an out pointer.
            unsafe { AXUIElementGetPid(self.0.as_concrete_TypeRef(), &mut pid) };
            pid
        }
    }

    /// Every icon on every display's menu bar. Not on the main thread: an app that hangs is waited for.
    pub fn icons() -> Result<Vec<Icon>, String> {
        if !trusted() {
            return Err("Allow Top Frame in System Settings › Privacy & Security › Accessibility first".into());
        }
        let agent = crate::hide::running().into_iter().find(|(id, _)| id == "com.apple.MenuBarAgent").map(|(_, pid)| pid);
        let agent = agent.or_else(agent_pid).ok_or("macOS's menu bar did not answer")?;
        let mut found = vec![];
        for window in Element::app(agent).children() {
            for group in window.children() {
                found.extend(icon(&group, agent));
            }
        }
        Ok(found)
    }

    fn agent_pid() -> Option<i32> {
        let out = std::process::Command::new("/usr/bin/pgrep").args(["-x", "MenuBarAgent"]).output().ok()?;
        String::from_utf8_lossy(&out.stdout).lines().next()?.trim().parse().ok()
    }

    fn icon(group: &Element, agent: i32) -> Option<Icon> {
        let frame = group.frame().filter(|f| f[2] > 0.0)?;
        for child in group.children() {
            let pid = child.pid();
            if pid != agent && pid > 0 {
                let (id, app) = crate::hide::bundle_of(pid)?;
                let title = ["AXTitle", "AXDescription"].iter().map(|k| child.text(k)).find(|t| !t.is_empty()).unwrap_or_default();
                let name = if app.is_empty() { title } else { app };
                return Some(Icon { app: id, item: String::new(), name, pid, frame });
            }
            for leaf in child.children() {
                let item = leaf.text("AXIdentifier");
                if leaf.text("AXRole") == "AXMenuBarItem" && !item.is_empty() {
                    return Some(Icon { app: String::new(), item, name: leaf.text("AXDescription"), pid, frame });
                }
            }
        }
        None
    }

    /// An event source whose events are released again.
    struct Source(Ref);

    impl Source {
        fn new() -> Option<Self> {
            // SAFETY: 1 is kCGEventSourceStateHIDSystemState; null is checked.
            let s = unsafe { CGEventSourceCreate(1) };
            (!s.is_null()).then_some(Self(s))
        }

        /// `clicks`: how many in a row, 0 to leave that to macOS: it takes no drag whose press says it is no click.
        fn mouse(&self, kind: u32, (x, y): (f64, f64), button: u32, flags: u64, clicks: i64) {
            // SAFETY: a live source; the event is posted and released once.
            unsafe {
                let e = CGEventCreateMouseEvent(self.0, kind, Point { x, y }, button);
                if !e.is_null() {
                    if clicks > 0 {
                        CGEventSetIntegerValueField(e, CLICK_STATE, clicks);
                    }
                    CGEventSetFlags(e, flags);
                    CGEventPost(0, e);
                    CFRelease(e);
                }
            }
        }

        fn key(&self, code: u16, down: bool, flags: u64) {
            // SAFETY: as in `mouse`.
            unsafe {
                let e = CGEventCreateKeyboardEvent(self.0, code, down);
                if !e.is_null() {
                    CGEventSetFlags(e, flags);
                    CGEventPost(0, e);
                    CFRelease(e);
                }
            }
        }
    }

    impl Drop for Source {
        fn drop(&mut self) {
            // SAFETY: owned since `new`.
            unsafe { CFRelease(self.0) }
        }
    }

    /// Where a live CGEvent happened.
    ///
    /// # Safety
    /// `event` is a CGEvent that lives through the call.
    pub unsafe fn location(event: *const c_void) -> (f64, f64) {
        let p = CGEventGetLocation(event);
        (p.x, p.y)
    }

    pub fn pointer() -> (f64, f64) {
        // SAFETY: an event without a source carries the pointer's place; released once.
        unsafe {
            let e = CGEventCreate(std::ptr::null());
            if e.is_null() {
                return (0.0, 0.0);
            }
            let p = CGEventGetLocation(e);
            CFRelease(e);
            (p.x, p.y)
        }
    }

    /// Holds the pointer still while Top Frame clicks somewhere else, and puts it back where it was.
    struct Borrowed((f64, f64));

    impl Borrowed {
        /// None while you hold a mouse button: a second press on top of it would confuse macOS.
        fn new() -> Option<Self> {
            for _ in 0..40 {
                // SAFETY: a query with documented arguments.
                if !(0..3).any(|b| unsafe { CGEventSourceButtonState(1, b) }) {
                    // SAFETY: undone in `drop`, and by macOS should Top Frame end before that.
                    unsafe { CGAssociateMouseAndMouseCursorPosition(0) };
                    return Some(Self(pointer()));
                }
                sleep(Duration::from_millis(50));
            }
            None
        }
    }

    impl Drop for Borrowed {
        fn drop(&mut self) {
            // SAFETY: a place the pointer was at before; reconnects the mouse.
            unsafe {
                CGWarpMouseCursorPosition(Point { x: self.0 .0, y: self.0 .1 });
                CGAssociateMouseAndMouseCursorPosition(1);
            }
        }
    }

    /// Clicks at a point of the menu bar and puts the pointer back. Any thread but the main one.
    pub fn click(at: (f64, f64), right: bool) -> bool {
        let (Some(source), Some(_borrowed)) = (Source::new(), Borrowed::new()) else { return false };
        let (down, up, button) = if right { (3, 4, 1) } else { (1, 2, 0) };
        source.mouse(down, at, button, 0, 1);
        sleep(Duration::from_millis(40));
        source.mouse(up, at, button, 0, 1);
        sleep(Duration::from_millis(60));
        true
    }

    /// Moves an icon along the bar the way you would: a drag with ⌘ held.
    pub fn drag(from: (f64, f64), to: (f64, f64)) -> bool {
        let (Some(source), Some(_borrowed)) = (Source::new(), Borrowed::new()) else { return false };
        source.mouse(1, from, 0, COMMAND, 0);
        // Long enough for macOS to take it for a grab.
        sleep(Duration::from_millis(180));
        let steps = (((to.0 - from.0).abs() / 40.0) as i32).clamp(6, 24);
        for i in 1..=steps {
            let t = f64::from(i) / f64::from(steps);
            source.mouse(6, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t), 0, COMMAND, 0);
            sleep(Duration::from_millis(25));
        }
        sleep(Duration::from_millis(120));
        // Without ⌘ from here on: it would stay down for macOS, and every later click would be a ⌘-click.
        source.mouse(2, to, 0, 0, 0);
        source.key(55, false, 0);
        sleep(Duration::from_millis(60));
        true
    }

    /// Bounds of the display the pointer is on.
    pub fn pointer_area() -> Option<[f64; 4]> {
        let (px, py) = pointer();
        crate::mouse::display_bounds().into_iter().find(|[x, y, w, h]| px >= *x && px < x + w && py >= *y && py < y + h)
    }

    /// Presses a media key, which macOS sends to the app that plays: 16 play or pause, 17 next, 18 previous.
    pub fn media_key(code: i64) -> bool {
        use objc2::{msg_send, rc::Retained, runtime::AnyObject};
        let Some(class) = objc2::runtime::AnyClass::get(c"NSEvent").filter(|_| trusted()) else { return false };
        crate::platform::proc::autorelease(|| {
            for state in [0xA_i64, 0xB] {
                // SAFETY: the documented NSEvent constructor with its argument types. 14 is NSEventTypeSystemDefined,
                // subtype 8 the auxiliary keys; the CGEvent belongs to the NSEvent, which lives until after the post.
                unsafe {
                    let event: Option<Retained<AnyObject>> = msg_send![class,
                        otherEventWithType: 14usize, location: objc2_foundation::NSPoint::new(0.0, 0.0),
                        modifierFlags: (state << 8) as usize, timestamp: 0.0f64, windowNumber: 0isize,
                        context: std::ptr::null::<AnyObject>(), subtype: 8i16,
                        data1: ((code << 16) | (state << 8)) as isize, data2: -1isize];
                    let Some(event) = event else { return false };
                    let cg: Ref = msg_send![&*event, CGEvent];
                    if !cg.is_null() {
                        CGEventPost(0, cg);
                    }
                }
                sleep(Duration::from_millis(30));
            }
            true
        })
    }

    /// Presses a key with these modifier flags. macOS drops it without Accessibility.
    pub fn key(code: u16, flags: u64) -> bool {
        let Some(source) = Source::new().filter(|_| trusted()) else { return false };
        source.key(code, true, flags);
        sleep(Duration::from_millis(30));
        source.key(code, false, 0);
        true
    }
}

#[cfg(not(target_os = "macos"))]
mod other {
    pub fn trusted() -> bool {
        false
    }
    pub fn ask() -> bool {
        false
    }
    pub fn pointer_area() -> Option<[f64; 4]> {
        None
    }
    pub fn click(_: (f64, f64), _: bool) -> bool {
        false
    }
    pub fn drag(_: (f64, f64), _: (f64, f64)) -> bool {
        false
    }
    pub fn icons() -> Result<Vec<super::Icon>, String> {
        Err(crate::platform::unsupported("menu bar icons"))
    }
}

#[cfg(not(target_os = "macos"))]
pub use other::{ask, click, drag, icons, pointer_area, trusted};

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(app: &str, item: &str, x: f64) -> Icon {
        Icon { app: app.into(), item: item.into(), name: String::new(), pid: 1, frame: [x, 0.0, 30.0, 24.0] }
    }

    #[test]
    fn macos_items_have_the_numbers_of_the_allow_list() {
        assert_eq!(system_number("com.apple.menuextra.battery"), Some(0));
        assert_eq!(system_number("com.apple.menuextra.wifi"), Some(6));
        assert_eq!(system_number("com.apple.menuextra.controlcenter"), Some(8));
        assert_eq!(system_number("com.apple.menuextra.TextInputMenu"), Some(4));
        assert_eq!(system_number("com.apple.menuextra.vpn"), None);
    }

    #[test]
    fn the_icon_on_the_display_in_use_is_taken() {
        let all = [icon("com.a", "", 900.0), icon("com.a", "", 2900.0), icon("", "com.apple.menuextra.wifi", 1000.0)];
        let second = Some([2000.0, 0.0, 1500.0, 900.0]);
        assert_eq!(find(&all, "com.a", None, second).unwrap().frame[0], 2900.0);
        assert_eq!(find(&all, "com.a", None, None).unwrap().frame[0], 900.0);
        assert_eq!(find(&all, "", Some(6), second).unwrap().frame[0], 1000.0, "it is only on the other one");
        assert!(find(&all, "com.b", None, None).is_none());
        assert_eq!(all[0].middle(), (915.0, 12.0));
    }

    #[test]
    fn displays_above_each_other_are_told_apart() {
        let on =
            |item: &str, x: f64, y: f64| Icon { frame: [x, y, 30.0, 24.0], ..icon(if item.is_empty() { "com.a" } else { "" }, item, x) };
        let (main, above) = ([0.0, 0.0, 1500.0, 900.0], [0.0, -1000.0, 1800.0, 1000.0]);
        let all = [on("", 900.0, 0.0), on("", 1200.0, -1000.0), on("com.apple.menuextra.clock", 1400.0, 0.0)];
        assert_eq!(find(&all, "com.a", None, Some(above)).unwrap().frame[1], -1000.0);
        assert_eq!(find(&all, "com.a", None, Some(main)).unwrap().frame[1], 0.0);
        assert!(hits(&all, 2, (1410.0, 0.0), main), "the pointer pushed against the top edge");
        assert!(hits(&all, 2, (1410.0, 26.0), main));
        assert!(!hits(&all, 2, (1300.0, 10.0), main), "beside the clock");
        assert!(!hits(&all, 2, (1410.0, -990.0), above), "the bar above has something else there");
    }

    #[test]
    fn icons_are_put_next_to_each_other() {
        let all =
            [icon("com.b", "", 1000.0), icon("com.a", "", 900.0), icon("", "com.apple.menuextra.clock", 1100.0), icon("com.b", "", 3000.0)];
        let order = in_order(&all, Some([0.0, 0.0, 1500.0, 900.0]));
        assert_eq!(order.iter().map(|i| id_of(i).unwrap()).collect::<Vec<_>>(), ["com.a", "com.b", "sys:2"]);
        assert_eq!(in_order(&all, None).len(), 4);
        assert_eq!(drop_point(&all[0], &all[1], false), (902.0, 12.0));
        assert_eq!(drop_point(&all[1], &all[0], true), (1028.0, 12.0));
    }
}
