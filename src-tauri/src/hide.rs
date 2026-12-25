//! Dimble part: hide menu bar icons (macOS 27).
//!
//! There are two ways, and each does what the other cannot:
//! - **The switch** (`switches.rs`): macOS's own setting for one app. It takes away the icon of the apps you
//!   pick and nothing else. This is what hides the Hidden and Always Hidden apps.
//! - **The allow-list**: an "assessment mode" assertion in the private MenuBarClientCore framework (the same
//!   mechanism Dimble uses). While it is held, everything that is not on the list disappears; letting go of it
//!   brings every icon back. It can hide macOS's own items and every app that is not in Visible, so it is held
//!   for those only (`needs_list`): macOS also takes away icons that no list can keep, above all those of apps
//!   that run from outside the Applications folder. Top Frame's own would go as well if it ran from there, so then
//!   no list is held at all (`own_goes`).
//!
//! The assertion belongs to this process, so it ends with it. The switches do not: see `switches.rs`.
//!
//! Older macOS versions have no such mechanism and the old "push icons off screen with a huge status item"
//! trick no longer works on macOS 27, so `supported()` is false there.

use crate::{
    ping::lock,
    settings::HideSettings,
    switches::{self, Cover},
};
use serde::Serialize;
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
        Mutex,
    },
    time::{Duration, Instant},
};

/// Bundle id of the bundled app: must always stay visible or the user loses the menu.
// The bundle id keeps the old name: changing it would cut existing installs off from updates.
pub const OWN_ID: &str = "io.github.ollama123.barwatch";
/// Legacy menu extras (Siri, Time Machine, VPN...) live in this one bundle.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const SYSTEM_UI_SERVER: &str = "com.apple.systemuiserver";

/// What the menu bar shows right now.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Only the Visible section.
    Hidden,
    /// Visible + Hidden sections (everything except Always Hidden).
    Revealed,
    /// Everything; nothing is held back.
    All,
}

static MODE: AtomicU8 = AtomicU8::new(2);

pub fn mode() -> Mode {
    match MODE.load(Relaxed) {
        0 => Mode::Hidden,
        1 => Mode::Revealed,
        _ => Mode::All,
    }
}

fn set_mode(m: Mode) {
    MODE.store(m as u8, Relaxed);
}

#[derive(Serialize, Clone, Debug)]
pub struct Status {
    pub supported: bool,
    pub active: bool,
    pub mode: Mode,
    pub backend: &'static str,
    pub note: String,
    /// Input Monitoring granted. Without it hover, click-away and middle-click never fire (#114).
    pub input_monitoring: bool,
    /// What the bar holds back right now, the numbers macOS is told.
    pub counts: Counts,
    /// Why hiding does not work as it should (see `problem`).
    pub problem: Option<String>,
    /// Apps whose icons macOS takes away too, because the allow-list is held.
    pub gone_too: Vec<String>,
    /// Whether Top Frame may use macOS's switches. Without that only the allow-list can hide an app.
    pub switch_access: bool,
    /// Picked apps still show until it may (see `ASKS`).
    pub asks: bool,
    /// The clock and the like show for now: Top Frame's own icons would go with them until it is moved to the
    /// Applications folder.
    pub misplaced: bool,
    /// The user clicked Allow, and macOS still keeps its switches.
    pub denied: bool,
    /// Whether Top Frame has Full Disk Access, which covers the switches as well.
    pub disk_access: bool,
}

/// The allow-list is needed right now, whether or not macOS holds it.
static LISTED: AtomicBool = AtomicBool::new(false);
/// A picked app that runs has no switch yet: macOS lists an app once it has shown an icon.
static WAITING: AtomicBool = AtomicBool::new(false);
/// A switch is only half way (`switches::Left::soon`) or waits for the allow-list (`held`): another call in a moment does
/// the rest.
static HALF_WAY: AtomicBool = AtomicBool::new(false);
/// Picked apps show for now: Top Frame may not use macOS's switches, and an allow-list would take along icons that
/// nobody picked.
static ASKS: AtomicBool = AtomicBool::new(false);
/// An allow-list is needed but not held, because Top Frame's own icons would go (`own_goes`).
static MISPLACED: AtomicBool = AtomicBool::new(false);
/// See `Status::denied`.
pub static DENIED: AtomicBool = AtomicBool::new(false);
/// Picked apps that show although Top Frame may use the switches: they have none of their own, and an allow-list would
/// take along icons that nobody picked.
static NOT_ALONE: Mutex<Vec<String>> = Mutex::new(vec![]);
/// The allow-list was let go only for as long as Top Frame's own icons are made (`lift`): picked apps stay off.
static LIFTED: AtomicBool = AtomicBool::new(false);
/// What macOS said when it refused an allow-list, until one works again.
static REFUSED: Mutex<Option<String>> = Mutex::new(None);
/// An allow-list is needed, whether or not one may be held right now.
static WANTED: AtomicBool = AtomicBool::new(false);
/// Why the switches could not be used the last time.
static UNSWITCHED: Mutex<Option<String>> = Mutex::new(None);

/// Why hiding does not work as it should, if it does not, as a sentence for the user. The 27.4 beta reportedly
/// refuses the allow-list to every app without an Apple entitlement; before this was kept, hiding just did
/// nothing then.
pub fn problem() -> Option<String> {
    let refused = lock(&REFUSED).clone().filter(|_| LISTED.load(Relaxed)).map(|why| {
        let way_out =
            if switches::no_access() { ". Allow Top Frame to use macOS's switches, and it can hide apps another way" } else { "" };
        format!("macOS refused to hide icons: {}{way_out}", why.trim_end_matches('.'))
    });
    let shared = || {
        let ids = lock(&NOT_ALONE).clone();
        let names: Vec<String> = ids.iter().map(|id| imp::name_of(id).unwrap_or_else(|| id.clone())).collect();
        (!names.is_empty() && mode() != Mode::All)
            .then(|| format!("macOS cannot hide {} without taking other icons along, so it still shows", names.join(", ")))
    };
    if misplaced() {
        let why = "Top Frame does not run from the Applications folder, so macOS would hide CPU, RAM and its other icons as well. The clock and other icons of macOS stay until you move it there";
        return Some(why.into());
    }
    let what = if stuck() { "Some hidden icons could not be brought back" } else { "Not every icon you picked could be hidden" };
    refused.or_else(|| lock(&UNSWITCHED).clone().map(|why| format!("{what}: {why}"))).or_else(shared)
}

/// Whether something is still missing that another try may bring: the allow-list is needed but not held (macOS
/// refused or dropped it), a picked app has no switch yet, or the switches could not be used.
pub fn unfinished() -> bool {
    LISTED.load(Relaxed) && !imp::is_active() || WAITING.load(Relaxed) || asks() || lock(&UNSWITCHED).is_some()
}

/// See `ASKS`.
pub fn asks() -> bool {
    ASKS.load(Relaxed) && mode() != Mode::All
}

/// See `MISPLACED`.
pub fn misplaced() -> bool {
    MISPLACED.load(Relaxed) && mode() != Mode::All
}

/// A Live Activity runs and has to stay on the bar, so no allow-list is held (see `liveact`).
pub static LIVE: AtomicBool = AtomicBool::new(false);

/// Whether an allow-list is needed for the current rules, held or not.
pub fn wants_list() -> bool {
    WANTED.load(Relaxed) && mode() != Mode::All
}

/// Whether an allow-list takes Top Frame's own icons away, CPU and RAM and all: macOS knows a program outside the
/// Applications folder by its path, and no list keeps those.
pub fn own_goes() -> bool {
    static GOES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *GOES.get_or_init(|| {
        let exe = std::env::current_exe().and_then(|p| p.canonicalize());
        exe.is_ok_and(|p| switches::known_by_path(&p.to_string_lossy()))
    })
}

/// Whether every icon should show but one is still switched off, because macOS did not take the change.
pub fn stuck() -> bool {
    mode() == Mode::All && !LIFTED.load(Relaxed) && switches::holding()
}

/// Whether any icon is held back now, one way or the other.
pub fn holding() -> bool {
    imp::is_active() || switches::holding()
}

/// Running apps and system items the bar shows or holds back, from `allowlist` (see `counts`).
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Running apps whose icons stay on the bar (Visible, unsorted when they are shown, or revealed).
    pub apps_shown: usize,
    /// Running apps held back in Hidden or Always Hidden, or unsorted while new apps are hidden.
    pub apps_hidden: usize,
    /// Allowed system items, of the nine.
    pub system_shown: usize,
    /// System items held back, of the nine.
    pub system_hidden: usize,
}

/// Counts for `mode` over the `running` apps. Nothing is held back when hiding is off, not live, or
/// the mode shows everything. Our own item is never counted.
pub fn counts(cfg: &HideSettings, own: &str, mode: Mode, active: bool, running: &[String], known: &[String]) -> Counts {
    let running: Vec<&String> = running.iter().filter(|id| id.as_str() != own).collect();
    let hiding = active && cfg.enabled && mode != Mode::All;
    let (system, ids) = if hiding { allowlist(cfg, own, mode, known) } else { (ALL_SYSTEM_ITEMS.to_vec(), vec![]) };
    let system_shown = system.iter().filter(|i| ALL_SYSTEM_ITEMS.contains(i)).count();
    let apps_shown = running.iter().filter(|id| !hiding || ids.contains(id)).count();
    Counts { apps_shown, apps_hidden: running.len() - apps_shown, system_shown, system_hidden: ALL_SYSTEM_ITEMS.len() - system_shown }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
}

/// Standard base64 (for `data:` URLs).
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// Apps worth listing for the menu bar: Apple's background helpers (loginwindow, coreautha,
/// WebKit's processes...) only add noise; Apple's own menu extras are the system items.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn listed(id: &str, regular: bool) -> bool {
    regular || !id.starts_with("com.apple.")
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse_major(version: &str) -> u32 {
    version.split('.').next().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Every system item: a reveal brings them all back. Seen on macOS 27.0.1: 0 battery, 1 Bluetooth, 2 clock,
/// 3 displays, 4 keyboard, 5 sound, 6 Wi-Fi, 7 screen mirroring, 8 Control Center; higher numbers do nothing.
pub const ALL_SYSTEM_ITEMS: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
const CLOCK: i32 = 2;

/// (allowed system items, allowed bundle ids) for `mode`. Our own bundle id is always included.
/// `known` are the bundle ids of apps that are or may be running (see `known`): a reveal allows
/// all of them except the Always Hidden section, and with `show_new` hiding allows every one
/// that is not in Hidden or Always Hidden.
pub fn allowlist(cfg: &HideSettings, own: &str, mode: Mode, known: &[String]) -> (Vec<i32>, Vec<String>) {
    let mut ids = vec![own.to_string()];
    let mut taken = HashSet::from([own]);
    ids.extend(cfg.visible.iter().filter(|id| taken.insert(id)).cloned());
    let revealed = mode == Mode::Revealed;
    if revealed || cfg.show_new.unwrap_or(true) {
        let held = |id: &String| cfg.always_hidden.contains(id) || !revealed && cfg.hidden.contains(id);
        ids.extend(known.iter().filter(|id| !held(id) && taken.insert(id)).cloned());
    }
    let system = if revealed {
        ALL_SYSTEM_ITEMS.iter().copied().filter(|i| !cfg.system_always_hidden.contains(i)).collect()
    } else {
        cfg.system_items.clone()
    };
    (system, ids)
}

/// What putting an allow-list in place did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// The allow-list is live (or already was).
    Done,
    /// Not all is in place yet: hide again after `SETTLE`. macOS was just told which icon a switch is for, or still
    /// has to place icons that came back.
    Released,
}

/// How long macOS takes to put icons back after a release, before hiding again.
pub const SETTLE: Duration = Duration::from_millis(700);

/// Whether `new` lets in something `old` kept out.
pub fn lets_back(old: &(Vec<i32>, Vec<String>), new: &(Vec<i32>, Vec<String>)) -> bool {
    let allowed: HashSet<&String> = old.1.iter().collect();
    new.0.iter().any(|i| !old.0.contains(i)) || new.1.iter().any(|id| !allowed.contains(id))
}

thread_local! {
    /// When the assertion was last let go: hiding again must wait for the icons to come back.
    static RELEASED_AT: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    /// When macOS was last given an allow-list.
    static PUT_AT: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Whether an allow-list keeps `ids` hidden, whatever their switches say. `live` are the apps on the list that is held, if
/// any, and `put` is how long ago it was given to macOS, which needs `SETTLE` to follow it. A list that was refused is
/// not waited for a second time.
fn cover(live: Option<&[String]>, put: Option<Duration>, ids: &[String]) -> Cover {
    match (live, put) {
        (Some(live), Some(put)) if put >= SETTLE && !ids.iter().any(|id| live.contains(id)) => Cover::Held,
        (None, Some(put)) if (SETTLE..SETTLE * 4).contains(&put) => Cover::Never,
        _ => Cover::Later,
    }
}

/// See `cover`. Main thread only.
fn covered(ids: &[String]) -> Cover {
    let live = if imp::is_active() { imp::applied() } else { None };
    cover(live.as_ref().map(|l| l.1.as_slice()), PUT_AT.with(|p| p.get()).map(|t| t.elapsed()), ids)
}

/// Lets go of the allow-list, if one is held, and remembers when: `put` waits for the icons to come back before it
/// hides again. Main thread only.
fn let_go() {
    if imp::is_active() {
        RELEASED_AT.with(|r| r.set(Some(Instant::now())));
    }
    imp::deactivate();
}

/// True while icons are still coming back after a release. Main thread only.
pub fn settling() -> bool {
    RELEASED_AT.with(|r| r.get().is_some_and(|t| t.elapsed() < SETTLE * 2))
}

/// Whether a release at `released` is too recent to hide again at `now` (see `SETTLE`).
fn too_soon(released: Option<Instant>, now: Instant) -> bool {
    released.is_some_and(|t| now.saturating_duration_since(t) < SETTLE)
}

/// Whether `new` picks an app or system item to hide that `old` did not.
pub fn picks_more(old: &HideSettings, new: &HideSettings) -> bool {
    let picked = |cfg: &HideSettings, id: &String| cfg.hidden.contains(id) || cfg.always_hidden.contains(id);
    new.hidden.iter().chain(&new.always_hidden).any(|id| !picked(old, id)) || old.system_items.iter().any(|i| !new.system_items.contains(i))
}

/// Whether two allow-lists hold the same items and apps, in any order.
pub fn same_list(a: &(Vec<i32>, Vec<String>), b: &(Vec<i32>, Vec<String>)) -> bool {
    !lets_back(a, b) && !lets_back(b, a)
}

/// Puts `list` in place with as little churn as possible. Main thread only.
/// - Same list as the live assertion: nothing to do, unless `force` (every new assertion makes the
///   bar re-layout, which closes open menus).
/// - Otherwise the assertion is swapped for one with the new list (`imp::OVERLAP`). Icons come and go with that,
///   and no other one shows for a moment. Also when the list only adds an app that is not running: left out, that
///   app would start hidden.
fn put(list: (Vec<i32>, Vec<String>), force: bool) -> Result<Applied, String> {
    let live = if is_active() { imp::applied() } else { None };
    // A second change while icons are still coming back: hiding now would strand them off the bar.
    if live.is_none() && RELEASED_AT.with(|r| too_soon(r.get(), Instant::now())) {
        return Ok(Applied::Released);
    }
    if !force && live.is_some_and(|live| same_list(&list, &live)) {
        return Ok(Applied::Done);
    }
    PUT_AT.with(|p| p.set(Some(Instant::now())));
    activate(&list.0, &list.1).map(|_| Applied::Done)
}

/// The apps `mode` hides by name: Hidden and Always Hidden, or on a reveal Always Hidden alone.
fn picks(cfg: &HideSettings, mode: Mode) -> HashSet<String> {
    let hidden: &[String] = if mode == Mode::Hidden { &cfg.hidden } else { &[] };
    let always: &[String] = if mode == Mode::All { &[] } else { &cfg.always_hidden };
    hidden.iter().chain(always).filter(|id| *id != OWN_ID && !cfg.visible.contains(id)).cloned().collect()
}

/// The apps among `running` (bundle id, process id) that are picked to hide.
pub fn picked(cfg: &HideSettings, running: &[(String, i32)]) -> Vec<(String, i32)> {
    let picks = picks(cfg, Mode::Hidden);
    running.iter().filter(|(id, _)| picks.contains(id)).cloned().collect()
}

/// Whether `mode` needs the allow-list on top of the switches: to hide macOS's own items, every app that is not in
/// Visible, or `rest`, the picked apps without a switch.
pub fn needs_list(cfg: &HideSettings, mode: Mode, rest: &[String]) -> bool {
    match mode {
        Mode::Hidden => cfg.system_items.len() < ALL_SYSTEM_ITEMS.len() || cfg.show_new == Some(false) || !rest.is_empty(),
        Mode::Revealed => !cfg.system_always_hidden.is_empty() || !rest.is_empty(),
        Mode::All => false,
    }
}

/// Whether an allow-list would only be there for `rest`, the picked apps without a switch. One pick must never take
/// another icon along, so then they rather stay.
fn spares_others(cfg: &HideSettings, mode: Mode, rest: &[String]) -> bool {
    !rest.is_empty() && !needs_list(cfg, mode, &[])
}

/// Of the picks the switches could not hide, the ones that run now: whether some may get a switch yet (an app that
/// has not shown an icon so far, or whose icon was just put behind its switch), and the ones only the allow-list can
/// hide. These share a switch with an app that stays, or are macOS's own background programs, which have none.
fn without_switch(left: switches::Left, running: &[String], regular: impl Fn(&str) -> bool) -> (bool, Vec<String>) {
    let here = left.unlisted.into_iter().filter(|id| running.contains(id));
    let (mut listed, other): (Vec<String>, Vec<String>) = here.partition(|id| id.starts_with("com.apple.") && !regular(id));
    listed.extend(left.shared.into_iter().filter(|id| running.contains(id)));
    (!other.is_empty() || left.soon, listed)
}

/// Switches off the apps in `off`, and on again what an earlier call switched off. Returns the running ones it could
/// not do, which only the allow-list can hide, and whether it waits for that list (`switches::Left::held`). Main thread
/// only.
fn switch_off(off: &HashSet<String>, cover: impl Fn(&[String]) -> Cover) -> (Vec<String>, bool) {
    let done = switches::hold(off, cover);
    *lock(&UNSWITCHED) = done.as_ref().err().cloned();
    let held = done.as_ref().is_ok_and(|left| left.held);
    if let Some(left) = done.as_ref().ok().filter(|left| left.held || left.soon) {
        crate::app::debug(&format!("{} switches: {left:?}", chrono::Local::now().format("%H:%M:%S%.3f")));
    }
    HALF_WAY.store(held || done.as_ref().is_ok_and(|left| left.soon), Relaxed);
    let (waiting, rest) = match done {
        Ok(left) if left == switches::Left::default() => (false, vec![]),
        Ok(left) => without_switch(left, &running_ids(), imp::is_regular),
        Err(e) => {
            // Without access that is how it is, and Settings asks for it. It only matters for icons that are still
            // off from when Top Frame had it.
            if !switches::no_access() {
                eprintln!("topframe: hide: {e}");
            } else if switches::holding() {
                let how = "Top Frame may no longer use macOS's switches. Allow it again in Settings › Hide icons, or switch them on in System Settings › Menu Bar";
                *lock(&UNSWITCHED) = Some(how.into());
            } else {
                *lock(&UNSWITCHED) = None;
            }
            (false, running_ids().into_iter().filter(|id| off.contains(id)).collect())
        }
    };
    WAITING.store(waiting, Relaxed);
    (rest, held)
}

/// See `HALF_WAY`.
pub fn half_way() -> bool {
    HALF_WAY.load(Relaxed)
}

/// Switches the menu bar to `mode`. `force` re-applies an unchanged list (see `put`). Main thread only.
pub fn apply(cfg: &HideSettings, mode: Mode, force: bool) -> Result<Applied, String> {
    if mode == Mode::All || !cfg.enabled {
        return Ok(if deactivate() { Applied::Released } else { Applied::Done });
    }
    // Recorded before the calls: if one fails, `unfinished` tells the retry in app.rs. Recording it after used to
    // revert the state silently (#119).
    set_mode(mode);
    LIFTED.store(false, Relaxed);
    // The switches first: letting go of a list before them would show the picked icons for a moment.
    let (mut rest, held) = switch_off(&picks(cfg, mode), covered);
    let (mut asks, mut not_alone) = (false, vec![]);
    if spares_others(cfg, mode, &rest) && (own_goes() || !also_gone(cfg, mode).is_empty()) {
        asks = switches::no_access();
        not_alone = if asks { vec![] } else { std::mem::take(&mut rest) };
        rest.clear();
    }
    ASKS.store(asks, Relaxed);
    *lock(&NOT_ALONE) = not_alone;
    let listed = may_list(needs_list(cfg, mode, &rest));
    if held && !listed {
        // No list will come that hides them, so there is nothing to wait for.
        switch_off(&picks(cfg, mode), |_| Cover::Never);
    }
    if half_way() && !(held && listed) && !imp::is_active() {
        // A new list makes the menu bar look at every switch, also at one that is the wrong way round for now.
        return Ok(Applied::Released);
    }
    if !listed {
        // Not even a list that allows every known app: it would still hide an app it has not seen yet.
        let_go();
        return Ok(if half_way() { Applied::Released } else { Applied::Done });
    }
    let done = put(allowlist(cfg, OWN_ID, mode, &known()), force)?;
    Ok(if half_way() { Applied::Released } else { done })
}

/// Notes whether an allow-list is needed, and returns whether it may be held (see `own_goes` and `LIVE`).
fn may_list(needed: bool) -> bool {
    let misplaced = needed && own_goes();
    MISPLACED.store(misplaced, Relaxed);
    WANTED.store(needed && !misplaced, Relaxed);
    let held = needed && !misplaced && !LIVE.load(Relaxed);
    LISTED.store(held, Relaxed);
    held
}

/// Meeting mode's menu bar: the clock and Top Frame, plus the apps of its own Visible list (empty by
/// default, which is the bare bar).
pub fn meeting_list(cfg: &HideSettings, own: &str) -> (Vec<i32>, Vec<String>) {
    let mut ids = vec![own.to_string()];
    ids.extend(cfg.meeting_visible.iter().filter(|id| *id != own).cloned());
    (vec![CLOCK], ids)
}

/// Meeting mode's menu bar (see `meeting_list`). Leaves `mode()` alone, so leaving the meeting goes
/// back to it. Main thread only.
pub fn meeting(cfg: &HideSettings) -> Result<Applied, String> {
    // Picked apps stay off, except the ones the meeting shows: `Hidden` is also what follows it.
    let mut off = if cfg.enabled { picks(cfg, Mode::Hidden) } else { HashSet::new() };
    off.retain(|id| !cfg.meeting_visible.contains(id));
    switch_off(&off, |_| Cover::Never);
    if !may_list(true) {
        let_go();
        return Ok(Applied::Done);
    }
    put(meeting_list(cfg, OWN_ID), false)
}

/// Hiding is on but nothing is picked to hide: unsorted apps stay visible, no app is in Hidden or
/// Always Hidden, and every system item is allowed.
pub fn hides_nothing(cfg: &HideSettings) -> bool {
    cfg.show_new.unwrap_or(true)
        && cfg.hidden.is_empty()
        && cfg.always_hidden.is_empty()
        && cfg.system_items.len() == ALL_SYSTEM_ITEMS.len()
}

/// How often the installed apps are read again, so an app installed while Top Frame runs is allowed
/// before it starts (#297).
const KNOWN_RESCAN: Duration = Duration::from_secs(30);

thread_local! {
    /// Bundle ids of every installed app and every app seen running since start. Allowing them all
    /// up front means an app that launches later is already on the list, so its icon shows without
    /// a release (and the flash of hidden icons that comes with it).
    static KNOWN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// When the installed apps were last read.
    static SCANNED_AT: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Adds `ids` to `known` without duplicates. Ids are never removed, so a rescan cannot drop an app.
fn merge(known: &mut Vec<String>, ids: impl IntoIterator<Item = String>) {
    let seen: HashSet<&String> = known.iter().collect();
    let mut new: Vec<String> = ids.into_iter().filter(|id| !seen.contains(id)).collect();
    let mut once = HashSet::new();
    new.retain(|id| once.insert(id.clone()));
    known.extend(new);
}

/// Installed and seen apps (see `KNOWN`), with the running ones added. Main thread only.
pub fn known() -> Vec<String> {
    KNOWN.with(|k| {
        let mut k = k.borrow_mut();
        if SCANNED_AT.with(|t| t.get().is_none_or(|at| at.elapsed() >= KNOWN_RESCAN)) {
            SCANNED_AT.with(|t| t.set(Some(Instant::now())));
            merge(&mut k, imp::installed_ids());
        }
        merge(&mut k, running_ids());
        k.clone()
    })
}

/// Backoff for re-applying hiding while the assertion is missing (a failed call, or one macOS
/// dropped). Each attempt waits longer; a live assertion resets it. Main thread only.
#[derive(Default)]
pub struct Retry {
    attempts: u32,
    next: Option<Instant>,
}

impl Retry {
    pub fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|t| now >= t)
    }
    pub fn attempted(&mut self, now: Instant) {
        self.next = Some(now + retry_delay(self.attempts));
        self.attempts = self.attempts.saturating_add(1);
    }
    pub fn settled(&mut self) {
        *self = Self::default();
    }
}

/// Wait after `attempts` tries: 2, 4, 8... s, at most a minute.
pub fn retry_delay(attempts: u32) -> Duration {
    Duration::from_secs((2u64 << attempts.min(5)).min(60))
}

/// Whether the Mac slept between two checks: the wall clock ran on much further than the
/// monotonic clock, which stops while the Mac sleeps.
pub fn slept(mono: Duration, wall: Duration) -> bool {
    wall > mono + Duration::from_secs(10)
}

/// What people call an item of macOS.
pub fn system_name(item: i32) -> &'static str {
    match item {
        0 => "Battery",
        1 => "Bluetooth",
        2 => "Clock",
        3 => "Displays",
        4 => "Keyboard",
        5 => "Sound",
        6 => "Wi-Fi",
        7 => "Screen Mirroring",
        _ => "Control Center",
    }
}

/// Whether the rules keep an icon on the bar: an app, or with `system` an item of macOS.
pub fn is_shown(cfg: &HideSettings, app: &str, system: Option<i32>) -> bool {
    let has = |list: &[String]| list.iter().any(|a| a == app);
    match system {
        Some(n) => cfg.system_items.contains(&n),
        None => has(&cfg.visible) || cfg.show_new != Some(false) && !has(&cfg.hidden) && !has(&cfg.always_hidden),
    }
}

/// What the bar holds back right now: `counts` over the running apps. Only running apps are counted,
/// and each one is known once it runs, so `running` serves as `known` (`known()` reads the app folders).
pub fn hidden_now(cfg: &HideSettings) -> Counts {
    let running = running_ids();
    counts(cfg, OWN_ID, mode(), holding(), &running, &running)
}

/// Names of the programs whose icons an allow-list takes away in `mode` although nobody asked for that.
fn also_gone(cfg: &HideSettings, mode: Mode) -> Vec<String> {
    let mut gone = switches::gone_with_a_list();
    // Top Frame is no accessory app to itself, so without access it is not among them.
    gone.extend(own_goes().then(|| (Some(OWN_ID.to_string()), "Top Frame".to_string())));
    unasked(cfg, mode, gone)
}

/// Names of the `gone` programs (bundle id, name) that should have stayed in `mode`: not the picked ones, and with
/// "Keep other apps visible" off only what was put in Visible.
fn unasked(cfg: &HideSettings, mode: Mode, gone: Vec<(Option<String>, String)>) -> Vec<String> {
    let picks = picks(cfg, mode);
    let kept = |id: &Option<String>| match id {
        Some(id) if picks.contains(id) => false,
        _ if mode == Mode::Revealed || cfg.show_new != Some(false) => true,
        id => id.as_ref().is_some_and(|id| id == OWN_ID || cfg.visible.contains(id)),
    };
    let mut names: Vec<String> = gone.into_iter().filter(|(id, _)| kept(id)).map(|(_, name)| name).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

pub fn status(cfg: &HideSettings) -> Status {
    let supported = imp::supported();
    // In a meeting the list is held as well, but then every icon is meant to go.
    let listed = LISTED.load(Relaxed) && mode() != Mode::All;
    Status {
        counts: hidden_now(cfg),
        supported,
        active: holding(),
        mode: mode(),
        backend: match (supported, listed) {
            (false, _) => "none",
            (_, false) => "switch",
            (_, true) => "assessment",
        },
        note: if supported {
            "Experimental: uses the switches in System Settings › Menu Bar for apps, and a private macOS 27 API for the rest.".into()
        } else {
            "Needs macOS 27 or later: older versions have no system hiding mechanism.".into()
        },
        input_monitoring: crate::mouse::input_monitoring(),
        problem: problem(),
        // While Top Frame asks, these are the icons that would go.
        gone_too: if listed || asks() { also_gone(cfg, mode()) } else { vec![] },
        switch_access: !switches::no_access(),
        misplaced: misplaced(),
        denied: DENIED.load(Relaxed),
        asks: asks(),
        disk_access: switches::full_disk_access(),
    }
}

/// `cfg` with the apps of the menu bar folders added to Always Hidden. A reveal then keeps them
/// out of the bar: their folder's tray item stands in for them, as #72 asks (folder apps must not
/// spill back out on a normal reveal).
pub fn with_folder_apps(cfg: &HideSettings, folder_apps: &[String]) -> HideSettings {
    let mut out = cfg.clone();
    for id in folder_apps {
        out.visible.retain(|visible| visible != id);
        out.hidden.retain(|hidden| hidden != id);
        if !out.always_hidden.contains(id) {
            out.always_hidden.push(id.clone());
        }
    }
    out
}

/// Debounced view of the running apps. Apps launching and quitting change which status items
/// macOS must hide, so the menu bar is re-applied for a change once it has been seen on two
/// checks in a row (#73, #68). The first look is only the baseline.
#[derive(Default)]
pub struct AppWatch {
    seen: Option<Vec<String>>,
    pending: Option<Vec<String>>,
}

/// Apps among `started` whose icon is held back only because new apps are hidden and the app is
/// in no section (#306), minus those already named. The caller passes accessory apps only: a
/// regular app shows in the Dock, so its launch is never in doubt.
pub fn unsorted_hidden(cfg: &HideSettings, started: &[String], told: &[String]) -> Vec<String> {
    if cfg.show_new != Some(false) {
        return vec![];
    }
    let sorted = |id: &String| cfg.visible.contains(id) || cfg.hidden.contains(id) || cfg.always_hidden.contains(id);
    started.iter().filter(|id| *id != OWN_ID && *id != SYSTEM_UI_SERVER && !sorted(id) && !told.contains(id)).cloned().collect()
}

impl AppWatch {
    /// The settled set of running bundle ids (sorted), once there is one.
    pub fn seen(&self) -> &[String] {
        self.seen.as_deref().unwrap_or_default()
    }

    /// One check of the running apps. True when the set changed and the change held.
    pub fn observe(&mut self, mut now: Vec<String>) -> bool {
        now.sort();
        now.dedup();
        if self.seen.is_none() {
            self.seen = Some(now);
            return false;
        }
        if self.seen.as_ref() == Some(&now) {
            self.pending = None;
            false
        } else if self.pending.as_ref() == Some(&now) {
            self.seen = Some(now);
            self.pending = None;
            true
        } else {
            self.pending = Some(now);
            false
        }
    }
}

/// The `.app` bundles directly in `dir`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apps_in(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "app")).collect())
        .unwrap_or_default()
}

/// The `.app` bundles in `dir` and one folder down, where vendors keep suites (`/Applications/Suite`).
/// Bundles are never entered, and nothing deeper is read.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn bundles_in(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let folders = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && !is_bundle(p));
    let mut out = apps_in(dir);
    for folder in folders {
        out.extend(apps_in(&folder));
    }
    out
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn is_bundle(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e == "app")
}

/// Bundle ids of `running`, once each. The process of the legacy menu extras counts as running.
pub fn ids_of(running: &[(String, i32)]) -> Vec<String> {
    let mut ids = vec![SYSTEM_UI_SERVER.to_string()];
    merge(&mut ids, running.iter().map(|(id, _)| id.clone()));
    ids
}

/// Bundle ids of every running app (see `running`).
pub fn running_ids() -> Vec<String> {
    ids_of(&running())
}

#[cfg(target_os = "macos")]
pub use imp::bundle_of;
pub use imp::{accessory_names, activate, is_active, running, running_apps, supported};

/// Brings every icon back. Main thread only. Safe to call when nothing is hidden. True when that takes another call in
/// a moment (`SETTLE`).
pub fn deactivate() -> bool {
    lift();
    LIFTED.store(false, Relaxed);
    switch_off(&HashSet::new(), |_| Cover::Never);
    half_way()
}

/// Brings every icon back before Top Frame ends. Main thread only.
pub fn quit() {
    deactivate();
    if switches::holding() {
        std::thread::sleep(SETTLE);
        deactivate();
    }
}

/// Lets go of the allow-list only, for an item of Top Frame's own that macOS does not place while one is held.
/// Picked apps stay off. The caller hides again (`hide_after_placed` in app.rs). Main thread only.
pub fn lift() {
    LISTED.store(false, Relaxed);
    LIFTED.store(true, Relaxed);
    let_go();
    set_mode(Mode::All);
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use block2::RcBlock;
    use objc2::{
        msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject},
        sel,
    };
    use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
    use objc2_foundation::{NSArray, NSError, NSNumber, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
    use std::{
        cell::RefCell,
        collections::HashMap,
        sync::{
            atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
            OnceLock,
        },
    };

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    /// Counts the assertions asked for and let go, so an answer can tell whether it is still about the bar.
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    // Only ever touched on the main thread (see `activate`/`deactivate`).
    thread_local! {
        static ASSERTION: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
        /// Replaced assertions that are still held (see `OVERLAP`), each with a number of its own.
        static REPLACED: RefCell<Vec<(u64, Retained<AnyObject>)>> = const { RefCell::new(vec![]) };
        /// The allow-list of the live assertion.
        static APPLIED: RefCell<Option<(Vec<i32>, Vec<String>)>> = const { RefCell::new(None) };
        /// Bundle ids by path, for the apps `installed_ids` has seen.
        static BUNDLE_IDS: RefCell<HashMap<std::path::PathBuf, String>> = RefCell::new(HashMap::new());
    }

    /// How long a replaced assertion is still held, in seconds. Let go at once, before macOS has the next one in
    /// place, every hidden icon showed for a moment. While both are held the newer one counts.
    const OVERLAP: f64 = 0.3;

    /// Lets go of `old` after `OVERLAP`.
    fn replace(old: Option<Retained<AnyObject>>) {
        let Some(old) = old else { return };
        let id = SERIAL.load(Relaxed);
        REPLACED.with(|r| r.borrow_mut().push((id, old)));
        let done = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            let old = REPLACED.with(|r| {
                let mut r = r.borrow_mut();
                r.iter().position(|(n, _)| *n == id).map(|at| r.remove(at).1)
            });
            invalidate(old);
        });
        // SAFETY: the block takes what the timer passes, and both live on the main thread.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(OVERLAP, false, &done);
            // Also while a menu is open.
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
    }

    /// The allow-list of the live assertion, if any. Main thread only.
    pub fn applied() -> Option<(Vec<i32>, Vec<String>)> {
        APPLIED.with(|a| a.borrow().clone())
    }

    /// Bundle ids of the apps in the usual app folders, and of the helpers inside them (menu bar
    /// apps often run as a login item in `Contents/Library/LoginItems`). Include Apple apps too:
    /// their app-owned items are not necessarily covered by the system-item switches.
    pub fn installed_ids() -> Vec<String> {
        let mut dirs: Vec<std::path::PathBuf> =
            ["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities"]
                .into_iter()
                .map(std::path::PathBuf::from)
                .collect();
        // Without HOME the per-user folder is skipped: an empty base would scan a relative path (#298).
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(std::path::PathBuf::from(home).join("Applications"));
        }
        // Only a bundle not looked at before is opened: the rest of a scan is directory listings.
        let mut out = vec![];
        let mut add = |app: &std::path::Path| {
            BUNDLE_IDS.with(|ids| {
                let mut ids = ids.borrow_mut();
                let id = match ids.get(app) {
                    Some(id) => Some(id.clone()),
                    None => crate::extras::info(app, "CFBundleIdentifier").inspect(|id| {
                        ids.insert(app.to_path_buf(), id.clone());
                    }),
                };
                out.extend(id);
            })
        };
        for dir in dirs {
            for app in bundles_in(&dir) {
                add(&app);
                for sub in ["Contents/Library/LoginItems", "Contents/Helpers", "Contents/Library/Helpers"] {
                    apps_in(&app.join(sub)).iter().for_each(|h| add(h));
                }
            }
        }
        out
    }

    pub fn is_active() -> bool {
        ACTIVE.load(Relaxed)
    }

    fn macos_major() -> u32 {
        let mut buf = [0u8; 32];
        let mut len = buf.len();
        // SAFETY: valid NUL-terminated name and a correctly sized buffer.
        let r =
            unsafe { libc::sysctlbyname(c"kern.osproductversion".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
        if r != 0 {
            return 0;
        }
        parse_major(&String::from_utf8_lossy(&buf[..len.min(buf.len())]).replace('\0', ""))
    }

    fn classes() -> Option<(&'static AnyClass, &'static AnyClass)> {
        static CLASSES: OnceLock<Option<(&'static AnyClass, &'static AnyClass)>> = OnceLock::new();
        *CLASSES.get_or_init(|| {
            // SAFETY: Apple platform binary in the dyld shared cache; dlopen by path.
            let handle = unsafe {
                libc::dlopen(c"/System/Library/PrivateFrameworks/MenuBarClientCore.framework/MenuBarClientCore".as_ptr(), libc::RTLD_LAZY)
            };
            if handle.is_null() {
                return None;
            }
            Some((AnyClass::get(c"MBAssessmentModeConfiguration")?, AnyClass::get(c"MBAssessmentModeAssertion")?))
        })
    }

    pub fn supported() -> bool {
        macos_major() >= 27 && (classes().is_some() || switches::usable())
    }

    /// Hides every menu bar item that is not allow-listed. Main thread only.
    pub fn activate(system_items: &[i32], bundle_ids: &[String]) -> Result<(), String> {
        let (config_cls, assertion_cls) = classes().ok_or("the macOS menu bar framework is not available")?;
        // The live assertion stays until the new one is in place, so a list change never leaves the bar without
        // one (#300). If macOS refuses the second, the completion clears ACTIVE and the next tick hides again, as
        // after any failed activation.
        let previous = ASSERTION.with(|a| a.borrow_mut().take());
        let init = sel!(initWithAllowedSystemItems:allowedBundleIdentifiers:);
        let activate = sel!(activateWithConfiguration:completionHandler:);
        // SAFETY: private API; selectors are checked first so a missing one is an error, not a crash.
        unsafe {
            let has_init: bool = msg_send![config_cls, instancesRespondToSelector: init];
            let has_activate: bool = msg_send![assertion_cls, instancesRespondToSelector: activate];
            if !has_init || !has_activate {
                invalidate(previous);
                APPLIED.with(|a| *a.borrow_mut() = None);
                ACTIVE.store(false, Relaxed);
                return Err("this macOS version does not offer the menu bar assessment API".into());
            }
            let items: Vec<Retained<NSNumber>> = system_items.iter().map(|i| NSNumber::new_i32(*i)).collect();
            let ids: Vec<Retained<NSString>> = bundle_ids.iter().map(|s| NSString::from_str(s)).collect();
            let (items, ids) = (NSArray::from_retained_slice(&items), NSArray::from_retained_slice(&ids));
            let config: Option<Retained<AnyObject>> =
                msg_send![msg_send![config_cls, alloc], initWithAllowedSystemItems: &*items, allowedBundleIdentifiers: &*ids];
            let Some(config) = config else {
                invalidate(previous);
                APPLIED.with(|a| *a.borrow_mut() = None);
                ACTIVE.store(false, Relaxed);
                return Err("could not create the menu bar configuration".into());
            };
            let assertion: Retained<AnyObject> = msg_send![msg_send![assertion_cls, alloc], init];
            let serial = SERIAL.fetch_add(1, Relaxed) + 1;
            let done = RcBlock::new(move |err: *mut NSError| {
                // The answer to an assertion that was replaced or let go since says nothing about the bar now.
                if SERIAL.load(Relaxed) != serial {
                    return;
                }
                let refused = err.as_ref().map(|e| format!("{} ({} {})", e.localizedDescription(), e.domain(), e.code()));
                if let Some(why) = &refused {
                    eprintln!("topframe: macOS refused to hide menu bar icons: {why}");
                    ACTIVE.store(false, Relaxed);
                } else if std::env::var_os("TOPFRAME_DEBUG").is_some() {
                    eprintln!("topframe: menu bar assertion active");
                }
                *lock(&REFUSED) = refused;
            });
            // Set before the call: the completion may run first and clear it on failure (#299).
            ACTIVE.store(true, Relaxed);
            let _: () = msg_send![&*assertion, activateWithConfiguration: &*config, completionHandler: &*done];
            ASSERTION.with(|a| *a.borrow_mut() = Some(assertion));
            APPLIED.with(|a| *a.borrow_mut() = Some((system_items.to_vec(), bundle_ids.to_vec())));
        }
        replace(previous);
        Ok(())
    }

    fn invalidate(assertion: Option<Retained<AnyObject>>) {
        let Some(assertion) = assertion else { return };
        // SAFETY: selector checked; `invalidate` takes no arguments.
        unsafe {
            let invalidate = sel!(invalidate);
            let ok: bool = msg_send![&*assertion, respondsToSelector: invalidate];
            if ok {
                let _: () = msg_send![&*assertion, invalidate];
            }
        }
    }

    /// Brings every icon back. Main thread only. Safe to call when nothing is hidden.
    pub fn deactivate() {
        SERIAL.fetch_add(1, Relaxed);
        invalidate(ASSERTION.with(|a| a.borrow_mut().take()));
        REPLACED.with(|r| r.take()).into_iter().for_each(|(_, old)| invalidate(Some(old)));
        APPLIED.with(|a| *a.borrow_mut() = None);
        ACTIVE.store(false, Relaxed);
    }

    /// On-device check for #300: a second assertion activated while the first is live succeeds,
    /// and stays live once the first is invalidated. Allows every item, so nothing on screen hides.
    /// Run on macOS 27+: `cargo test --features custom-protocol swap_keeps_an_assertion_live -- --ignored`
    #[test]
    #[ignore = "talks to the macOS 27 menu bar server"]
    fn swap_keeps_an_assertion_live() {
        if !supported() {
            return;
        }
        let all = running_ids();
        activate(&ALL_SYSTEM_ITEMS, &all).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert!(is_active(), "the first assertion activated");
        activate(&ALL_SYSTEM_ITEMS, &all).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(is_active(), "the swapped-in assertion stayed active after the old one was invalidated");
        deactivate();
    }

    /// Every running app, as (bundle id, process id), not just the curated editor list. Background/login
    /// helpers and Apple processes can own status items too; omitting them hides unrelated icons.
    pub fn running() -> Vec<(String, i32)> {
        // The pool frees the NSRunningApplication copies each call makes. Without it they piled
        // up on the polling thread forever (hundreds of MB after a day).
        crate::platform::proc::autorelease(|| {
            let running = NSWorkspace::sharedWorkspace().runningApplications();
            running
                .iter()
                // SAFETY: `processIdentifier` is a plain NSRunningApplication getter returning pid_t.
                .filter_map(|app| Some((app.bundleIdentifier()?.to_string(), unsafe { msg_send![&*app, processIdentifier] })))
                .collect()
        })
    }

    /// Whether an app with this id runs as an ordinary app, with a Dock icon.
    pub fn is_regular(id: &str) -> bool {
        crate::platform::proc::autorelease(|| {
            let running = NSWorkspace::sharedWorkspace().runningApplications();
            running.iter().any(|app| {
                app.activationPolicy() == NSApplicationActivationPolicy::Regular
                    && app.bundleIdentifier().is_some_and(|b| b.to_string() == id)
            })
        })
    }

    /// Bundle id and name of the app with this process id.
    pub fn bundle_of(pid: i32) -> Option<(String, String)> {
        crate::platform::proc::autorelease(|| {
            // SAFETY: a documented class method that takes a pid_t and returns an autoreleased object or nil.
            let app: Option<objc2::rc::Retained<objc2_app_kit::NSRunningApplication>> =
                unsafe { msg_send![objc2::class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid] };
            let app = app?;
            Some((app.bundleIdentifier()?.to_string(), app.localizedName().map(|n| n.to_string()).unwrap_or_default()))
        })
    }

    /// The name of a running app.
    pub fn name_of(id: &str) -> Option<String> {
        crate::platform::proc::autorelease(|| {
            let running = NSWorkspace::sharedWorkspace().runningApplications();
            let app = running.iter().find(|app| app.bundleIdentifier().is_some_and(|b| b.to_string() == id));
            app.and_then(|app| Some(app.localizedName()?.to_string()))
        })
    }

    /// Names of the running accessory apps (no Dock icon: the menu bar is their only face) among `ids`.
    pub fn accessory_names(ids: &[String]) -> Vec<(String, String)> {
        crate::platform::proc::autorelease(|| {
            NSWorkspace::sharedWorkspace()
                .runningApplications()
                .iter()
                .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Accessory)
                .filter_map(|app| Some((app.bundleIdentifier()?.to_string(), app.localizedName()?.to_string())))
                .filter(|(id, _)| ids.contains(id) && listed(id, false))
                .collect()
        })
    }

    /// Running apps that can own a menu bar item, for the "keep visible" list. Their icons are drawn
    /// apart from it (`extras::app_icon`), because macOS can take seconds for those.
    pub fn running_apps() -> Vec<AppInfo> {
        crate::platform::proc::autorelease(running_apps_in_pool)
    }

    fn running_apps_in_pool() -> Vec<AppInfo> {
        let mut out: Vec<AppInfo> = vec![];
        for app in NSWorkspace::sharedWorkspace().runningApplications().iter() {
            if app.activationPolicy() == NSApplicationActivationPolicy::Prohibited {
                continue;
            }
            let (Some(id), Some(name)) = (app.bundleIdentifier(), app.localizedName()) else { continue };
            let id = id.to_string();
            let regular = app.activationPolicy() == NSApplicationActivationPolicy::Regular;
            if id == OWN_ID || id == SYSTEM_UI_SERVER || !listed(&id, regular) || out.iter().any(|a| a.id == id) {
                continue;
            }
            out.push(AppInfo { id, name: name.to_string() });
        }
        out.sort_by_key(|a| a.name.to_lowercase());
        out.insert(0, AppInfo { id: SYSTEM_UI_SERVER.into(), name: "System extras (Siri, Time Machine, VPN…)".into() });
        out
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    pub fn is_active() -> bool {
        false
    }
    pub fn supported() -> bool {
        false
    }
    pub fn activate(_: &[i32], _: &[String]) -> Result<(), String> {
        Err("hiding menu bar icons is only available on macOS".into())
    }
    pub fn deactivate() {}
    pub fn applied() -> Option<(Vec<i32>, Vec<String>)> {
        None
    }
    pub fn installed_ids() -> Vec<String> {
        vec![]
    }
    pub fn running_apps() -> Vec<AppInfo> {
        vec![]
    }
    pub fn running() -> Vec<(String, i32)> {
        vec![]
    }

    pub fn accessory_names(_: &[String]) -> Vec<(String, String)> {
        vec![]
    }
    pub fn is_regular(_: &str) -> bool {
        false
    }
    pub fn name_of(_: &str) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_shown_unless_the_rules_hide_it() {
        let mut h = HideSettings { hidden: vec!["com.a".into()], system_items: vec![6], ..HideSettings::default() };
        assert!(is_shown(&h, "com.b", None) && !is_shown(&h, "com.a", None));
        assert!(is_shown(&h, "", Some(6)) && !is_shown(&h, "", Some(2)));
        h.show_new = Some(false);
        assert!(!is_shown(&h, "com.b", None));
    }

    #[test]
    fn only_unsorted_apps_are_named_when_new_apps_hide() {
        let mut cfg = HideSettings { show_new: Some(false), ..HideSettings::default() };
        cfg.visible = vec!["a.visible".into()];
        cfg.hidden = vec!["a.hidden".into()];
        let started: Vec<String> = ["a.visible", "a.hidden", "a.new", "a.told", OWN_ID].map(String::from).to_vec();
        assert_eq!(unsorted_hidden(&cfg, &started, &["a.told".into()]), vec!["a.new".to_string()]);
        cfg.show_new = Some(true);
        assert!(unsorted_hidden(&cfg, &started, &[]).is_empty(), "new apps show: nothing is held back");
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn apple_helpers_are_not_listed() {
        assert!(!listed("com.apple.loginwindow", false));
        assert!(listed("com.apple.Safari", true));
        assert!(listed("com.anthropic.claudefordesktop", false));
    }

    #[test]
    fn picked_apps_go_by_their_own_switch_and_need_no_list() {
        let cfg = HideSettings {
            enabled: true,
            visible: vec!["com.vis".into()],
            hidden: vec!["com.pick".into(), OWN_ID.into()],
            always_hidden: vec!["com.secret".into()],
            ..Default::default()
        };
        let ids = |mode| {
            let mut ids: Vec<String> = picks(&cfg, mode).into_iter().collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(Mode::Hidden), ["com.pick", "com.secret"], "never Top Frame itself");
        assert_eq!(ids(Mode::Revealed), ["com.secret"]);
        assert!(ids(Mode::All).is_empty());
        for mode in [Mode::Hidden, Mode::Revealed, Mode::All] {
            assert!(!needs_list(&cfg, mode, &[]), "{mode:?}: a list would take away icons nobody picked");
        }
        assert!(needs_list(&cfg, Mode::Hidden, &[SYSTEM_UI_SERVER.into()]), "macOS has no switch for its own programs");
    }

    #[test]
    fn a_picked_app_that_starts_again_is_a_new_one() {
        let cfg = HideSettings { hidden: vec!["com.pick".into()], always_hidden: vec!["com.secret".into()], ..Default::default() };
        let running = |pid| [("com.other".to_string(), 1), ("com.pick".to_string(), pid), ("com.secret".to_string(), 3)];
        let before = picked(&cfg, &running(2));
        assert_eq!(before, [("com.pick".to_string(), 2), ("com.secret".to_string(), 3)]);
        assert_ne!(picked(&cfg, &running(9)), before, "the same id with another process");
        assert_eq!(ids_of(&running(2)), [SYSTEM_UI_SERVER, "com.other", "com.pick", "com.secret"]);
    }

    #[test]
    fn the_list_is_held_only_for_what_the_switches_cannot_do() {
        let clock_hidden = HideSettings { system_items: vec![0, 1, 3, 4, 5, 6, 7, 8], ..Default::default() };
        assert!(needs_list(&clock_hidden, Mode::Hidden, &[]));
        assert!(!needs_list(&clock_hidden, Mode::Revealed, &[]), "a reveal brings it back");
        let clock_always = HideSettings { system_always_hidden: vec![2], ..clock_hidden };
        assert!(needs_list(&clock_always, Mode::Revealed, &[]), "also when no Always Hidden app runs");
        assert!(!needs_list(&clock_always, Mode::All, &[]));
        let only_visible = HideSettings { show_new: Some(false), ..Default::default() };
        assert!(needs_list(&only_visible, Mode::Hidden, &[]));
        assert!(!needs_list(&only_visible, Mode::Revealed, &[]));
        // A list that is only there for a pick is given up when it would take other icons along. Any other one stays.
        let rest = vec!["com.pick".to_string()];
        assert!(spares_others(&HideSettings::default(), Mode::Hidden, &rest));
        assert!(!spares_others(&HideSettings::default(), Mode::Hidden, &[]));
        assert!(!spares_others(&only_visible, Mode::Hidden, &rest) && spares_others(&only_visible, Mode::Revealed, &rest));
        assert!(!spares_others(&clock_always, Mode::Revealed, &rest));
    }

    #[test]
    fn only_icons_that_should_have_stayed_are_named() {
        let gone = || {
            vec![
                (Some("com.b".into()), "Beta".into()),
                (None, "tool".into()),
                (Some("com.a".into()), "alpha".into()),
                (Some("com.a".into()), "alpha".into()),
            ]
        };
        assert_eq!(unasked(&HideSettings::default(), Mode::Hidden, gone()), ["alpha", "Beta", "tool"]);
        let only_visible = HideSettings { show_new: Some(false), visible: vec!["com.b".into()], ..Default::default() };
        assert_eq!(unasked(&only_visible, Mode::Hidden, gone()), ["Beta"], "the others were meant to go");
        let own = vec![(Some(OWN_ID.to_string()), "Top Frame".to_string())];
        assert_eq!(unasked(&only_visible, Mode::Hidden, own), ["Top Frame"], "Top Frame itself never is");
        assert_eq!(unasked(&only_visible, Mode::Revealed, gone()), ["alpha", "Beta", "tool"], "a reveal shows them all");
        let picked = HideSettings { hidden: vec!["com.a".into()], always_hidden: vec!["com.b".into()], ..Default::default() };
        assert_eq!(unasked(&picked, Mode::Hidden, gone()), ["tool"], "a pick is meant to go");
        assert_eq!(unasked(&picked, Mode::Revealed, gone()), ["alpha", "tool"], "a reveal brings Hidden back");
    }

    #[test]
    fn picks_without_a_switch_wait_or_go_by_the_list() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let running = ids(&["com.new", "com.shared", SYSTEM_UI_SERVER, "com.apple.Safari"]);
        let rest = |unlisted: &[&str], shared: &[&str]| {
            let left = switches::Left { unlisted: ids(unlisted), shared: ids(shared), ..Default::default() };
            without_switch(left, &running, |id| id == "com.apple.Safari")
        };
        assert_eq!(rest(&["com.new"], &[]), (true, vec![]), "it may show its icon later");
        assert_eq!(rest(&["com.closed"], &["com.closed.too"]), (false, vec![]), "not running: nothing to hide");
        assert_eq!(rest(&[SYSTEM_UI_SERVER], &[]), (false, ids(&[SYSTEM_UI_SERVER])));
        assert_eq!(rest(&["com.apple.Safari"], &[]), (true, vec![]), "an ordinary app without an icon");
        assert_eq!(rest(&["com.new"], &["com.shared"]), (true, ids(&["com.shared"])), "its switch would take another icon along");
        let left = switches::Left { soon: true, ..Default::default() };
        assert_eq!(without_switch(left, &running, |_| false), (true, vec![]), "its switch goes off with the next try");
    }

    #[test]
    fn a_switch_goes_on_only_once_the_allow_list_hides_its_app() {
        let (list, a) = (vec![OWN_ID.to_string(), "b".into()], ["a".to_string()]);
        let ms = |n| Some(Duration::from_millis(n));
        assert_eq!(cover(None, None, &a), Cover::Later, "no list yet");
        assert_eq!(cover(Some(&list), ms(200), &a), Cover::Later, "macOS is still taking the icon away");
        assert_eq!([700, 3_600_000].map(|n| cover(Some(&list), ms(n), &a)), [Cover::Held; 2]);
        assert_eq!(cover(Some(&list), ms(3_600_000), &["b".to_string()]), Cover::Later, "the list lets this one show");
        assert_eq!(cover(None, ms(700), &a), Cover::Never, "macOS refused the list: do not wait again and again");
        assert_eq!(cover(None, ms(3_600_000), &a), Cover::Later, "that was another list, long ago");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_app_list_starts_with_the_system_extras() {
        assert_eq!(running_apps()[0].id, SYSTEM_UI_SERVER);
    }

    #[test]
    fn major_version() {
        assert_eq!(parse_major("27.2.1"), 27);
        assert_eq!(parse_major("26"), 26);
        assert_eq!(parse_major("garbage"), 0);
    }

    #[test]
    fn allowlist_per_mode() {
        let cfg = HideSettings {
            visible: vec!["com.vis".into(), OWN_ID.into()],
            always_hidden: vec!["com.secret".into()],
            system_items: vec![2, 8],
            show_new: Some(false),
            ..Default::default()
        };
        let running: Vec<String> = ["com.vis", "com.other", "com.secret"].iter().map(|s| s.to_string()).collect();
        let (items, hidden) = allowlist(&cfg, OWN_ID, Mode::Hidden, &running);
        assert_eq!(items, vec![2, 8]);
        assert_eq!(hidden, vec![OWN_ID.to_string(), "com.vis".to_string()]);
        let (items, revealed) = allowlist(&cfg, OWN_ID, Mode::Revealed, &running);
        assert_eq!(items, ALL_SYSTEM_ITEMS.to_vec(), "a reveal brings the system items back too");
        assert_eq!(revealed, vec![OWN_ID.to_string(), "com.vis".to_string(), "com.other".to_string()]);
        // #657: the clock and Control Center put in Always Hidden stay away on a normal reveal.
        let cfg = HideSettings { system_items: vec![6], system_always_hidden: vec![2, 8], ..cfg };
        assert_eq!(allowlist(&cfg, OWN_ID, Mode::Revealed, &running).0, vec![0, 1, 3, 4, 5, 6, 7]);
        assert_eq!(allowlist(&cfg, OWN_ID, Mode::Hidden, &running).0, vec![6], "hidden shows only the visible items");
    }

    #[test]
    fn show_new_hides_only_the_picked_apps() {
        let cfg = HideSettings {
            hidden: vec!["com.pick".into()],
            always_hidden: vec!["com.secret".into()],
            show_new: Some(true),
            ..Default::default()
        };
        let known: Vec<String> = ["com.pick", "com.other", "com.secret", "com.notyet"].iter().map(|s| s.to_string()).collect();
        let (_, hidden) = allowlist(&cfg, OWN_ID, Mode::Hidden, &known);
        assert_eq!(hidden, vec![OWN_ID.to_string(), "com.other".to_string(), "com.notyet".to_string()]);
        let (_, revealed) = allowlist(&cfg, OWN_ID, Mode::Revealed, &known);
        assert_eq!(revealed, vec![OWN_ID.to_string(), "com.pick".to_string(), "com.other".to_string(), "com.notyet".to_string()]);
    }

    #[test]
    fn nothing_picked_means_nothing_hidden() {
        let mut cfg = HideSettings { enabled: true, show_new: Some(true), ..Default::default() };
        assert!(hides_nothing(&cfg));
        cfg.hidden.push("com.pick".into());
        assert!(!hides_nothing(&cfg));
        cfg.hidden.clear();
        cfg.system_items.retain(|&i| i != 6);
        assert!(!hides_nothing(&cfg), "a hidden system item");
        let dimble = HideSettings { show_new: Some(false), ..Default::default() };
        assert!(!hides_nothing(&dimble));
    }

    #[test]
    fn lists_are_the_same_in_any_order() {
        let l = |items: &[i32], ids: &[&str]| (items.to_vec(), ids.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let live = l(&[2, 8], &["own", "a"]);
        assert!(lets_back(&live, &l(&[2, 8], &["own", "a", "b"])), "a newly visible app");
        assert!(lets_back(&live, &l(&[2, 8, 6], &["own", "a"])), "a newly visible system item");
        assert!(!lets_back(&live, &l(&[2], &["own"])), "hiding more is a plain swap");
        assert!(!lets_back(&live, &l(&[8, 2], &["a", "own"])), "order does not matter");
        assert!(same_list(&live, &l(&[8, 2], &["a", "own"])), "order does not matter");
        assert!(!same_list(&live, &l(&[2, 8], &["own", "a", "closed"])), "a closed app newly allowed is a change");
        assert!(!same_list(&live, &l(&[2], &["own", "a"])), "hiding more is a change");
    }

    #[test]
    fn hiding_waits_until_released_icons_are_back() {
        let t0 = Instant::now();
        assert!(!too_soon(None, t0), "nothing was released");
        assert!(too_soon(Some(t0), t0 + SETTLE / 2));
        assert!(!too_soon(Some(t0), t0 + SETTLE), "the retry after `SETTLE` goes through");
    }

    #[test]
    fn only_a_new_pick_hides_more() {
        let old = HideSettings { hidden: vec!["a".into()], ..Default::default() };
        let with = |hidden: &[&str], always: &[&str]| HideSettings {
            hidden: hidden.iter().map(|s| s.to_string()).collect(),
            always_hidden: always.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        assert!(picks_more(&old, &with(&["a", "b"], &[])));
        assert!(picks_more(&old, &with(&["a"], &["b"])));
        assert!(!picks_more(&old, &with(&[], &["a"])), "moved between the hidden sections");
        assert!(!picks_more(&old, &with(&[], &[])), "made visible again");
        assert!(picks_more(&old, &HideSettings { system_items: vec![0], ..old.clone() }), "a system item");
    }

    #[test]
    fn known_apps_merge_never_drops_one() {
        let mut known = vec!["a".to_string(), "running".into()];
        merge(&mut known, ["a".to_string(), "new".into()]);
        assert_eq!(known, ["a", "running", "new"]);
        merge(&mut known, Vec::<String>::new());
        assert_eq!(known.len(), 3, "a rescan that lists nothing keeps every app");
    }

    #[test]
    fn folder_apps_stay_out_of_a_reveal() {
        let cfg = HideSettings {
            visible: vec!["com.folder".into()],
            hidden: vec!["com.folder".into()],
            always_hidden: vec!["com.secret".into()],
            show_new: Some(false),
            ..Default::default()
        };
        let out = with_folder_apps(&cfg, &["com.folder".into(), "com.secret".into()]);
        assert_eq!(out.always_hidden, vec!["com.secret".to_string(), "com.folder".to_string()]);
        assert!(out.visible.is_empty());
        assert!(out.hidden.is_empty());
        let running: Vec<String> = ["com.folder", "com.other"].iter().map(|s| s.to_string()).collect();
        let (_, revealed) = allowlist(&out, OWN_ID, Mode::Revealed, &running);
        assert_eq!(revealed, vec![OWN_ID.to_string(), "com.other".to_string()]);
        assert_eq!(cfg.always_hidden, vec!["com.secret".to_string()], "the saved settings are not changed");
    }

    #[test]
    fn app_changes_count_once_they_settle() {
        let s = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut w = AppWatch::default();
        assert!(!w.observe(s(&["a"])), "the first look is the baseline");
        assert!(!w.observe(s(&["a"])));
        assert!(!w.observe(s(&["a", "b"])), "one check is not enough");
        assert!(w.observe(s(&["b", "a"])), "seen twice in a row (order does not matter)");
        assert!(!w.observe(s(&["b", "a"])), "nothing new since");
        assert!(!w.observe(s(&["a"])), "a change back is a new pending change");
        assert!(!w.observe(s(&["a", "b"])), "flapping resets the debounce");
    }

    #[test]
    fn retry_backs_off_until_the_assertion_holds() {
        let t0 = Instant::now();
        let mut r = Retry::default();
        assert!(r.due(t0), "nothing tried yet");
        r.attempted(t0);
        assert!(!r.due(t0 + Duration::from_secs(1)));
        assert!(r.due(t0 + Duration::from_secs(2)));
        r.attempted(t0 + Duration::from_secs(2));
        assert!(!r.due(t0 + Duration::from_secs(5)), "the second wait is longer");
        assert!(r.due(t0 + Duration::from_secs(6)));
        r.settled();
        assert!(r.due(t0 + Duration::from_secs(2)), "a live assertion starts over");
    }

    #[test]
    fn retry_wait_is_capped() {
        assert_eq!(retry_delay(0), Duration::from_secs(2));
        assert_eq!(retry_delay(1), Duration::from_secs(4));
        assert_eq!(retry_delay(4), Duration::from_secs(32));
        assert_eq!(retry_delay(9), Duration::from_secs(60));
        assert_eq!(retry_delay(u32::MAX), Duration::from_secs(60));
    }

    #[test]
    fn a_wall_clock_gap_without_monotonic_time_is_a_sleep() {
        assert!(slept(Duration::from_secs(2), Duration::from_secs(600)));
        assert!(!slept(Duration::from_secs(2), Duration::from_secs(4)), "normal tick");
        assert!(!slept(Duration::from_secs(600), Duration::from_secs(602)), "both clocks ran");
    }

    #[test]
    fn counts_follow_the_allow_list() {
        let cfg = HideSettings {
            enabled: true,
            show_new: Some(false),
            visible: vec!["com.a.safari".into()],
            hidden: vec!["com.b.drop".into()],
            always_hidden: vec!["com.c.spot".into()],
            system_items: vec![0, 1, 2],
            ..HideSettings::default()
        };
        let running: Vec<String> = ["com.a.safari", "com.b.drop", "com.c.spot", "com.d.new", OWN_ID].map(String::from).to_vec();
        let n = |apps_shown, apps_hidden, system_shown, system_hidden| Counts { apps_shown, apps_hidden, system_shown, system_hidden };
        // Hidden: only Visible (and our own item) stay; the unsorted app is held back while new apps are hidden.
        assert_eq!(counts(&cfg, OWN_ID, Mode::Hidden, true, &running, &running), n(1, 3, 3, 6));
        // Revealed: everything but Always Hidden, and every system item.
        assert_eq!(counts(&cfg, OWN_ID, Mode::Revealed, true, &running, &running), n(3, 1, 9, 0));
        // All, or hiding not live: nothing is held back.
        assert_eq!(counts(&cfg, OWN_ID, Mode::All, true, &running, &running), n(4, 0, 9, 0));
        assert_eq!(counts(&cfg, OWN_ID, Mode::Hidden, false, &running, &running), n(4, 0, 9, 0));
        assert_eq!(counts(&HideSettings { enabled: false, ..cfg }, OWN_ID, Mode::Hidden, true, &running, &running), n(4, 0, 9, 0));
    }

    #[test]
    fn meeting_is_the_bare_bar_unless_apps_are_listed() {
        assert_eq!(meeting_list(&HideSettings::default(), OWN_ID), (vec![CLOCK], vec![OWN_ID.to_string()]), "empty list: the bare bar");
        let cfg = HideSettings { meeting_visible: vec!["com.chat.app".into(), OWN_ID.into()], ..HideSettings::default() };
        assert_eq!(meeting_list(&cfg, OWN_ID).1, vec![OWN_ID.to_string(), "com.chat.app".to_string()], "our own id is not repeated");
    }

    #[test]
    fn suite_folders_are_scanned_one_level_without_entering_bundles() {
        let root = std::env::temp_dir().join(format!("topframe-apps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["Plain.app/Contents/Helpers/Tool.app", "Suite/Vendor.app", "Suite/Nested/Deep.app", "Notes.txt"] {
            std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
            if p.ends_with(".txt") {
                std::fs::write(root.join(p), "").unwrap();
            } else {
                std::fs::create_dir_all(root.join(p)).unwrap();
            }
        }
        let mut found: Vec<String> = bundles_in(&root).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        found.sort();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found, ["Plain.app", "Vendor.app"]);
    }

    #[test]
    fn mode_roundtrip() {
        set_mode(Mode::Revealed);
        assert_eq!(mode(), Mode::Revealed);
        deactivate();
        assert_eq!(mode(), Mode::All);
    }
}
