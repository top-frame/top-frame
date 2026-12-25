//! macOS's own switch for the menu bar icon of one app: System Settings › Menu Bar › Allow in the Menu Bar.
//!
//! Switching an app off there takes away its icon and nothing else, wherever the app runs from. The allow-list
//! in `hide.rs` cannot do that. macOS knows the icon of an app outside the Applications folder by the path of
//! its program, the list holds bundle ids, so while a list is held every one of those icons is gone too.
//!
//! macOS keeps the switches in the preferences of Control Center's group, under `trackedApplications`: a property
//! list inside the preference, an array of `location, app, location, app…`. An app is
//! `{ isAllowed, location, menuItemLocations }`; a location is `{ bundle: { _0: id } }` or
//! `{ adhocBinary: { _0: { relative: "file:///…" } } }`. The menu bar follows a change at once. None of this is
//! documented, so only entries that are already there are ever changed, and a list that looks different is left
//! alone.
//!
//! A switch is for the icons in `menuItemLocations`, whatever `location` says, and macOS gets that wrong at times. An
//! app that ran from somewhere else before it was moved to the Applications folder keeps its old path there, and its
//! switch does nothing. The icon of a program that another app started is filed under that app, in place of the app's
//! own icon. So an icon that is missing behind a switch is put there, and a switch is only used when it takes no icon
//! along that is to stay. What is left is for the allow-list.
//!
//! The menu bar hides and shows the icons behind a switch at the moment that is flipped, but does nothing when icons
//! are added in the same moment, so that takes two steps. And an icon that macOS takes from behind a switch that is off
//! stays hidden, so it has to be put back before the switch goes on. While an allow-list is held it is different: then
//! the menu bar follows such a change as well, and one step is enough.
//!
//! macOS keeps this list from other apps, and since macOS 27 it does not even ask. Two things open it: Full Disk Access,
//! or choosing its folder once in macOS's own file panel, which is one click (`ask`, the way Dimble does it). Without
//! either the allow-list has to do for everything.
//!
//! The switches outlive Top Frame, unlike an allow-list. So every app it switches off is written to a file
//! first, and switched on again when Top Frame quits or, after a crash, when it starts the next time.

use crate::ping::lock;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};

/// How macOS names an app in its list.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Bundle(String),
    /// The path of the program.
    Path(String),
}

/// One switch of macOS's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The app macOS files the icons under. The switch goes by this name.
    pub place: Place,
    pub allowed: bool,
    /// The icons the switch is for.
    pub icons: Vec<Icon>,
}

/// The switches macOS lists, and what runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    pub entries: Vec<Entry>,
    /// The running apps by bundle id, and how macOS knows their icons.
    pub running: BTreeMap<String, Place>,
}

/// An icon behind a switch.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    /// How macOS knows it. No allow-list keeps one it knows by path.
    pub place: Place,
    /// Bundle id of its app. For a program macOS names by path it is known once the app was seen running.
    pub id: Option<String>,
    pub running: bool,
    /// Its program is part of the app the entry is named after, a helper with an icon.
    pub inside: bool,
}

/// A running app: path of its program, bundle id, name.
type Running = (String, Option<String>, String);

/// An app Top Frame switched off.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Off {
    place: Place,
    id: String,
}

/// Puts together what macOS lists, (name of the switch, whether it is on, whose icons it is for), and what runs.
/// `seen` remembers the bundle ids of the programs that ran, by path.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn bar(listed: Vec<(Place, bool, Vec<Place>)>, running: &[Running], seen: &mut BTreeMap<String, String>) -> Bar {
    seen.extend(running.iter().filter_map(|(path, id, _)| Some((path.clone(), id.clone()?))));
    let copies = |id: &str| running.iter().filter(move |(_, i, _)| i.as_deref() == Some(id)).map(|(path, ..)| path).collect::<Vec<_>>();
    let icon = |place: &Place, owner: &Place| {
        let owner = if let Place::Bundle(id) = owner { Some(id) } else { None };
        let (id, here): (_, Vec<&String>) = match place {
            Place::Bundle(id) => (Some(id), copies(id).into_iter().filter(|path| icon_of(path, id) == *place).collect()),
            Place::Path(path) => {
                let here: Vec<&String> = running.iter().map(|(p, ..)| p).filter(|p| *p == path).collect();
                (seen.get(path).or(owner.filter(|_| here.is_empty())), here)
            }
        };
        // The app runs, but not from here: macOS kept what an older copy was known by, and this is not its icon.
        let id = id.filter(|id| !here.is_empty() || copies(id).is_empty()).cloned();
        let roots: Vec<&str> = owner.map(|id| copies(id)).unwrap_or_default().into_iter().filter_map(|p| bundle_of(p)).collect();
        let inside = id.as_ref() != owner && here.iter().any(|p| roots.iter().any(|root| p.starts_with(root)));
        Icon { place: place.clone(), id, running: !here.is_empty(), inside }
    };
    let entry = |(place, allowed, icons): (Place, bool, Vec<Place>)| {
        let icons = if icons.is_empty() { vec![place.clone()] } else { icons };
        Entry { icons: icons.iter().map(|i| icon(i, &place)).collect(), place, allowed }
    };
    let mut names = BTreeMap::new();
    for (path, id, _) in running {
        let Some(id) = id else { continue };
        let place = icon_of(path, id);
        // Of two copies of an app, the one macOS knows by id.
        if matches!(place, Place::Bundle(_)) || !names.contains_key(id) {
            names.insert(id.clone(), place);
        }
    }
    Bar { entries: listed.into_iter().map(entry).collect(), running: names }
}

/// How macOS knows the icon of the app `id` that runs from `path`: by its id in these folders, else by its path.
fn icon_of(path: &str, id: &str) -> Place {
    if ["/Applications/", "/Library/", "/System/"].iter().any(|folder| path.starts_with(folder)) {
        Place::Bundle(id.into())
    } else {
        Place::Path(path.into())
    }
}

/// Whether macOS knows the icons of the program at `path` by that path, so no allow-list keeps them.
pub fn known_by_path(path: &str) -> bool {
    matches!(icon_of(path, ""), Place::Path(_))
}

/// The app bundle the program at `path` is the main program of, with a slash at the end.
fn bundle_of(path: &str) -> Option<&str> {
    path.find(".app/Contents/MacOS/").map(|at| &path[..at + ".app/".len()])
}

/// A change to one switch.
#[derive(Clone, Debug, PartialEq)]
struct Flip {
    place: Place,
    on: bool,
    /// Icons to put behind it. The menu bar then does nothing until the next flip.
    add: Vec<Place>,
}

/// macOS's list of menu bar apps. The real one is `imp::Os`; tests use a fake.
trait List {
    fn read(&self) -> Result<Bar, String>;
    fn flip(&self, flips: &[Flip]) -> Result<(), String>;
}

/// The apps Top Frame has switched off, and the file that remembers them.
#[derive(Default)]
struct Ledger {
    off: Vec<Off>,
    file: Option<PathBuf>,
    /// The icons that were put behind a switch since start, once for each time.
    added: Vec<Place>,
    /// The switches that are only half way: icons were put behind them, or may be hidden although they are on.
    half: Vec<Place>,
}

/// How often an icon is put behind a switch before the allow-list has to do. macOS takes it away again when the app
/// starts another one, for example; should it ever do so at once, this ends the back and forth.
const TIMES: usize = 40;

impl Ledger {
    fn load(file: &Path) -> Self {
        let off = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { off, file: Some(file.to_path_buf()), added: vec![], half: vec![] }
    }

    /// Writes `off` to the file, or removes the file when there is nothing to remember.
    fn write(&self, off: &[Off]) -> Result<(), String> {
        let Some(file) = &self.file else { return Ok(()) };
        let done = if off.is_empty() {
            std::fs::remove_file(file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        } else {
            serde_json::to_vec(off).map_err(Into::into).and_then(|b| crate::history::replace_file(file, file, &b))
        };
        done.map_err(|e| format!("which icons are hidden could not be saved: {e}"))
    }
}

/// What the switches could not do.
#[derive(Default, Debug, PartialEq)]
pub struct Left {
    /// Picks macOS does not list: it lists an app once that app has shown an icon.
    pub unlisted: Vec<String>,
    /// Picks whose icon has no switch of its own: it shares one with an app that has to stay.
    pub shared: Vec<String>,
    /// An icon was just put behind a switch, which can be flipped in a moment.
    pub soon: bool,
    /// Nothing was done yet: a pick that is hidden now would show, and no allow-list is in place that hides it.
    pub held: bool,
}

/// Whether an allow-list hides the picks the switches cannot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// Not yet, so the switches have to wait.
    Later,
    /// Yes, one is held.
    Held,
    /// There will be none.
    Never,
}

/// What to do so that, of the switches Top Frame may touch, exactly those are off that take away nothing but picks.
#[derive(Default)]
struct Plan {
    flips: Vec<Flip>,
    /// What Top Frame has switched off then, and which switches are half way.
    after: Vec<Off>,
    half: Vec<Place>,
    left: Left,
    /// Picks that are hidden now and that only an allow-list hides once the flips are done.
    bare: Vec<String>,
}

/// The icon of a running app that is behind no switch.
struct Stray<'a> {
    id: &'a String,
    icon: &'a Place,
    /// A switch hid it before macOS took it away from there. It stays hidden until a switch goes on that it is behind.
    hidden: bool,
}

/// The strays that matter, picks and hidden ones, by the position of the entry they belong to: the one of their own
/// app, or else the one that hid them.
fn strays<'a>(bar: &'a Bar, off: &HashSet<String>, ledger: &Ledger) -> BTreeMap<usize, Vec<Stray<'a>>> {
    let mut strays: BTreeMap<usize, Vec<Stray>> = BTreeMap::new();
    for (id, icon) in &bar.running {
        let noted = ledger.off.iter().find(|o| o.id == *id);
        let filed = bar.entries.iter().any(|e| e.icons.iter().any(|i| i.id.as_ref() == Some(id)));
        let of = |place: &Place| bar.entries.iter().position(|e| e.place == *place);
        let home = of(&Place::Bundle(id.clone())).or_else(|| of(&noted?.place));
        if let Some(at) = home.filter(|_| !filed && (off.contains(id) || noted.is_some())) {
            strays.entry(at).or_default().push(Stray { id, icon, hidden: noted.is_some() });
        }
    }
    strays
}

/// An app that was off without Top Frame (switched off in System Settings) is left alone and never switched on again
/// here. `listed`: an allow-list is held that hides the picks the switches cannot.
fn plan(bar: &Bar, off: &HashSet<String>, ledger: &Ledger, listed: bool) -> Plan {
    let mut plan = Plan::default();
    let (mut gone, mut stay) = (HashSet::new(), HashSet::new());
    let mut strays = strays(bar, off, ledger);
    for (at, e) in bar.entries.iter().enumerate() {
        let mut add = strays.remove(&at).unwrap_or_default();
        let noted: Vec<&String> = ledger.off.iter().filter(|o| o.place == e.place).map(|o| &o.id).collect();
        let mine = !noted.is_empty();
        let tired = add.iter().any(|s| ledger.added.iter().filter(|a| *a == s.icon).count() >= TIMES);
        let named = if let Place::Bundle(id) = &e.place { off.get(id) } else { None };
        // An app is picked together with the helpers inside it: often theirs is the only icon.
        let picks: Vec<Option<&String>> =
            e.icons.iter().map(|i| i.id.as_ref().and_then(|id| off.get(id)).or(named.filter(|_| i.inside))).collect();
        let behind: Vec<&String> = picks.iter().flatten().copied().collect();
        let mut new: Vec<&String> = add.iter().filter_map(|s| off.get(s.id)).collect();
        let theirs = !e.allowed && !mine;
        if tired || theirs {
            stay.extend(new.drain(..));
            add.clear();
        }
        if theirs {
            gone.extend(behind);
            continue;
        }
        let alone = e.icons.iter().zip(&picks).all(|(i, pick)| pick.is_some() || !i.running) && new.len() == add.len();
        let hide = alone && !(behind.is_empty() && new.is_empty());
        if hide { &mut gone } else { &mut stay }.extend(behind.iter().chain(&new).copied());
        // A switch that cannot be used for a pick is not spoilt for the others.
        add.retain(|s| hide || s.hidden);
        if !mine && !hide && add.is_empty() {
            continue;
        }
        // Only a flip makes the menu bar look, and only one without new icons. So after icons were added, or when it is
        // not certain what shows, the switch goes the wrong way first and the right way with the next call.
        let half = ledger.half.contains(&e.place) || mine && e.allowed;
        // Under an allow-list the menu bar looks at once: the wrong way would take away the icons that are to stay.
        let at_once = listed && !hide && !add.is_empty();
        let first = !at_once && (!add.is_empty() || half && e.allowed != hide);
        let on = hide == first;
        if on != e.allowed || !add.is_empty() {
            plan.flips.push(Flip { place: e.place.clone(), on, add: add.iter().map(|s| s.icon.clone()).collect() });
        }
        if first {
            plan.half.push(e.place.clone());
            plan.left.soon = true;
        }
        let mut hidden: BTreeSet<&String> = if hide { behind.into_iter().chain(new).collect() } else { BTreeSet::new() };
        if first {
            hidden.extend(noted.into_iter().chain(add.iter().map(|s| s.id)));
        }
        plan.after.extend(hidden.into_iter().map(|id| Off { place: e.place.clone(), id: id.clone() }));
    }
    for id in off {
        if stay.contains(id) {
            plan.left.shared.push(id.clone());
            if ledger.off.iter().any(|o| o.id == *id) {
                plan.bare.push(id.clone());
            }
        } else if !gone.contains(id) {
            plan.left.unlisted.push(id.clone());
        }
    }
    plan
}

/// Switches off the apps in `off` and switches on again what was off because of Top Frame and is not in `off`.
/// Returns what of `off` the switches could not do. `cover` tells whether an allow-list hides these picks already. If it
/// is still to come, the switches wait for it (`Left::held`), or the icons would show until it is in place.
fn hold_in(list: &impl List, ledger: &mut Ledger, off: &HashSet<String>, cover: impl Fn(&[String]) -> Cover) -> Result<Left, String> {
    // Nothing to switch off and nothing to bring back: macOS is not asked at all.
    if off.is_empty() && ledger.off.is_empty() {
        return Ok(Left::default());
    }
    let mut bar = list.read()?;
    // A program that does not run now and was not seen yet either: the note knows whose it is.
    for e in bar.entries.iter_mut() {
        let known: Vec<Option<String>> = e.icons.iter().map(|i| i.id.clone()).collect();
        let unknown = |o: &&Off| o.place == e.place && !bar.running.contains_key(&o.id) && !known.contains(&Some(o.id.clone()));
        let mut noted = ledger.off.iter().filter(unknown).map(|o| o.id.clone());
        for icon in e.icons.iter_mut().filter(|i| i.id.is_none() && !i.running) {
            icon.id = noted.next();
        }
    }
    let mut todo = plan(&bar, off, ledger, false);
    // Not between two steps: a new allow-list would make the menu bar look at a switch that is the wrong way round.
    if !todo.bare.is_empty() && ledger.half.is_empty() {
        match cover(&todo.bare) {
            Cover::Later => return Ok(Left { soon: false, held: true, ..todo.left }),
            Cover::Held => todo = plan(&bar, off, ledger, true),
            Cover::Never => {}
        }
    }
    let Plan { mut flips, mut after, half, left, .. } = todo;
    // Noted before macOS is told: after a crash in between, nobody would know to switch the app on again. Without a
    // note (a full disk) nothing is switched off, but what comes back still does: that needs none.
    let new: Vec<Off> = after.iter().filter(|o| !ledger.off.contains(o)).cloned().collect();
    let mut noted = Ok(());
    if !new.is_empty() {
        let both = [ledger.off.clone(), new.clone()].concat();
        noted = ledger.write(&both);
        if noted.is_ok() {
            ledger.off = both;
        } else {
            flips.retain(|f| f.on);
            after.retain(|o| !new.contains(o));
        }
    }
    if !flips.is_empty() {
        ledger.added.extend(flips.iter().flat_map(|f| f.add.clone()));
        list.flip(&flips)?;
    }
    ledger.half = half;
    if after != ledger.off {
        // A note that names too much does no harm: an app that is on already is not switched.
        if let Err(e) = ledger.write(&after) {
            eprintln!("topframe: hide: {e}");
        }
        ledger.off = after;
    }
    noted?;
    Ok(left)
}

static LEDGER: Mutex<Ledger> = Mutex::new(Ledger { off: Vec::new(), file: None, added: Vec::new(), half: Vec::new() });

/// Reads what an earlier run left switched off (after a crash; quitting switches everything on). Call once at
/// start, before anything is hidden.
pub fn init(file: &Path) {
    *lock(&LEDGER) = Ledger::load(file);
}

/// See `hold_in`.
pub fn hold(off: &HashSet<String>, cover: impl Fn(&[String]) -> Cover) -> Result<Left, String> {
    hold_in(&imp::Os, &mut lock(&LEDGER), off, cover)
}

/// Switches on every app that is off because of Top Frame.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn release() -> Result<(), String> {
    if hold(&HashSet::new(), |_| Cover::Never)?.soon {
        std::thread::sleep(crate::hide::SETTLE);
        hold(&HashSet::new(), |_| Cover::Never)?;
    }
    Ok(())
}

/// Whether an app is off because of Top Frame.
pub fn holding() -> bool {
    !lock(&LEDGER).off.is_empty()
}

#[cfg(target_os = "macos")]
pub use imp::usable;
pub use imp::{ask, full_disk_access, gone_with_a_list, no_access};

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use block2::RcBlock;
    use core_foundation::{
        array::CFArray,
        base::{CFType, CFTypeRef, TCFType},
        boolean::CFBoolean,
        data::CFData,
        dictionary::{CFDictionary, CFMutableDictionary},
        propertylist::{create_data, create_with_data, kCFPropertyListMutableContainers, CFPropertyListFormat},
        string::{CFString, CFStringRef},
        url::CFURL,
    };
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSFloatingWindowLevel, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWorkspace};
    use objc2_foundation::{NSString, NSURL};
    use std::{
        ffi::{c_void, CStr},
        sync::OnceLock,
    };

    const DOMAIN: &str = "group.com.apple.controlcenter";
    const KEY: &str = "trackedApplications";
    const UNKNOWN: &str = "macOS's list of menu bar apps looks different than expected";

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFPreferencesCurrentUser: CFStringRef;
        static kCFPreferencesAnyHost: CFStringRef;
    }

    type CopyValue = unsafe extern "C" fn(CFStringRef, CFStringRef, CFStringRef, CFStringRef, CFStringRef) -> CFTypeRef;
    type SetValue = unsafe extern "C" fn(CFStringRef, CFTypeRef, CFStringRef, CFStringRef, CFStringRef, CFStringRef);
    type Synchronize = unsafe extern "C" fn(CFStringRef, CFStringRef, CFStringRef, CFStringRef) -> u8;

    /// The preference calls that take a group container; the public ones only reach `~/Library/Preferences`.
    /// Private, so they are looked up by name: a macOS without them loses this feature, not the app.
    fn calls() -> Option<(CopyValue, SetValue, Synchronize)> {
        static CALLS: OnceLock<Option<(CopyValue, SetValue, Synchronize)>> = OnceLock::new();
        *CALLS.get_or_init(|| {
            let find = |name: &CStr| {
                // SAFETY: a lookup by name among the loaded libraries.
                let p = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
                (!p.is_null()).then_some(p)
            };
            let (copy, set, sync) = (
                find(c"_CFPreferencesCopyValueWithContainer")?,
                find(c"_CFPreferencesSetValueWithContainer")?,
                find(c"_CFPreferencesSynchronizeWithContainer")?,
            );
            // SAFETY: the signatures of CFPreferencesCopyValue, SetValue and Synchronize plus the container path.
            unsafe {
                Some((
                    std::mem::transmute::<*mut c_void, CopyValue>(copy),
                    std::mem::transmute::<*mut c_void, SetValue>(set),
                    std::mem::transmute::<*mut c_void, Synchronize>(sync),
                ))
            }
        })
    }

    pub fn usable() -> bool {
        calls().is_some()
    }

    /// For the end-to-end test: behaves like a Mac that refuses. CI Macs run without that protection.
    fn refused() -> bool {
        std::env::var_os("TOPFRAME_NO_DISK_ACCESS").is_some()
    }

    /// Whether Top Frame has Full Disk Access. No call tells, so this opens a file that takes it.
    pub fn full_disk_access() -> bool {
        !refused() && std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok()
    }

    /// Whether macOS keeps its list from Top Frame. The file itself has to open: being able to read the list some other
    /// way does not mean that it can be changed. Only tried on macOS 27: older ones ask the user about it, and wait for
    /// the answer.
    pub fn no_access() -> bool {
        let open = || folder().is_ok_and(|f| std::fs::File::open(f.join(format!("{DOMAIN}.plist"))).is_ok());
        !full_disk_access() && !(crate::hide::supported() && !refused() && open() && raw().is_ok())
    }

    fn container() -> Result<PathBuf, String> {
        let home = crate::platform::proc::home().ok_or("no home folder")?;
        Ok(home.join("Library/Group Containers").join(DOMAIN))
    }

    /// The folder with the file that keeps the list.
    fn folder() -> Result<PathBuf, String> {
        Ok(container()?.join("Library/Preferences"))
    }

    fn group() -> Result<CFString, String> {
        Ok(CFString::new(&container()?.to_string_lossy()))
    }

    /// Asks for the list. macOS keeps the folder it is in from other apps and shows no question about it, but a folder
    /// that you choose in its own file panel is open to the app from then on. So the panel opens right there, and one
    /// click on Allow is all it takes. `then` gets the answer, `None` when the panel was cancelled. Main thread only.
    pub fn ask(then: impl Fn(Option<bool>) + 'static) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let folder = folder()?;
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseDirectories(true);
        panel.setCanChooseFiles(false);
        panel.setAllowsMultipleSelection(false);
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()))));
        // One short line: the panel grows as wide as its message.
        panel.setMessage(Some(&NSString::from_str("Click Allow, so Top Frame can use the switches in System Settings › Menu Bar.")));
        panel.setPrompt(Some(&NSString::from_str("Allow")));
        let done = RcBlock::new(move |response: NSModalResponse| {
            let allowed = !no_access();
            crate::app::debug(&format!("hide: the panel was closed, access: {allowed}"));
            then((allowed || response == NSModalResponseOK).then_some(allowed));
        });
        panel.beginWithCompletionHandler(&done);
        // Settings is another process of ours and in front: the panel must not open behind it.
        panel.setLevel(NSFloatingWindowLevel);
        #[allow(deprecated)] // `activate` alone waits for the app in front to give way.
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        panel.orderFrontRegardless();
        Ok(())
    }

    /// The list, in containers that can be changed, and the format it is stored in.
    fn raw() -> Result<(CFType, CFPropertyListFormat), String> {
        let (copy, _, synchronize) = calls().filter(|_| !refused()).ok_or("this macOS does not let its list of menu bar apps be read")?;
        let (domain, key, group) = (CFString::from_static_string(DOMAIN), CFString::from_static_string(KEY), group()?);
        // SAFETY: live strings and Apple's own constants; the value is ours under the create rule.
        let value = unsafe {
            let (user, host) = (kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
            synchronize(domain.as_concrete_TypeRef(), user, host, group.as_concrete_TypeRef());
            let value = copy(key.as_concrete_TypeRef(), domain.as_concrete_TypeRef(), user, host, group.as_concrete_TypeRef());
            if value.is_null() {
                // Top Frame's own icons are on the list, so it is never missing while there is something to hide.
                return Err("macOS's list of menu bar apps could not be read".into());
            }
            CFType::wrap_under_create_rule(value)
        };
        let data = value.downcast::<CFData>().ok_or(UNKNOWN)?;
        let (list, format) = create_with_data(data, kCFPropertyListMutableContainers).map_err(|e| e.description().to_string())?;
        // SAFETY: made for us just now.
        Ok((unsafe { CFType::wrap_under_create_rule(list) }, format))
    }

    fn get(node: &CFType, key: &'static str) -> Option<CFType> {
        let dict = node.downcast::<CFDictionary>()?;
        // SAFETY: re-typing a dictionary we just proved is one. Everything in a property list is a CF object.
        let dict = unsafe { CFDictionary::<CFString, CFType>::wrap_under_get_rule(dict.as_concrete_TypeRef()) };
        let value = dict.find(CFString::from_static_string(key))?;
        Some(value.clone())
    }

    fn items(node: &CFType) -> Option<Vec<CFType>> {
        let array = node.downcast::<CFArray>()?;
        // SAFETY: as in `get`; each item is retained.
        Some(array.iter().map(|p| unsafe { CFType::wrap_under_get_rule(*p) }).collect())
    }

    fn text(node: &CFType) -> Option<String> {
        Some(node.downcast::<CFString>()?.to_string())
    }

    fn place(node: &CFType) -> Option<Place> {
        if let Some(bundle) = get(node, "bundle") {
            return text(&get(&bundle, "_0")?).map(Place::Bundle);
        }
        let url = text(&get(&get(&get(node, "adhocBinary")?, "_0")?, "relative")?)?;
        Some(Place::Path(tauri::Url::parse(&url).ok()?.to_file_path().ok()?.to_str()?.to_owned()))
    }

    /// How the list writes a place, the counterpart of `place`.
    fn location(place: &Place) -> Option<CFType> {
        let dict = |key, value: CFType| CFDictionary::from_CFType_pairs(&[(CFString::from_static_string(key), value)]).as_CFType();
        Some(match place {
            Place::Bundle(id) => dict("bundle", dict("_0", CFString::new(id).as_CFType())),
            Place::Path(path) => {
                let url = CFURL::from_path(path, false)?.get_string();
                dict("adhocBinary", dict("_0", dict("relative", url.as_CFType())))
            }
        })
    }

    /// The apps of the list, each a dictionary with a switch. The locations between them are skipped.
    fn apps(list: &CFType) -> Result<Vec<CFType>, String> {
        let apps: Vec<CFType> = items(list).ok_or(UNKNOWN)?.into_iter().filter(|n| get(n, "isAllowed").is_some()).collect();
        if apps.is_empty() {
            return Err(UNKNOWN.into());
        }
        Ok(apps)
    }

    /// The name of the switch, whether it is on, and whose icons it is for.
    fn listed(app: &CFType) -> Option<(Place, bool, Vec<Place>)> {
        let icons = get(app, "menuItemLocations").as_ref().and_then(items).unwrap_or_default();
        Some((
            place(&get(app, "location")?)?,
            get(app, "isAllowed")?.downcast::<CFBoolean>()?.into(),
            icons.iter().filter_map(place).collect(),
        ))
    }

    fn running() -> Vec<Running> {
        crate::platform::proc::autorelease(|| {
            let apps = NSWorkspace::sharedWorkspace().runningApplications();
            apps.iter()
                .filter_map(|app| {
                    // SAFETY: a plain NSRunningApplication getter returning pid_t.
                    let path = crate::netapps::path_of(unsafe { objc2::msg_send![&*app, processIdentifier] })?;
                    let id = app.bundleIdentifier().map(|id| id.to_string());
                    let name =
                        app.localizedName().map(|n| n.to_string()).unwrap_or_else(|| path.rsplit('/').next().unwrap_or("").to_string());
                    Some((path, id, name))
                })
                .collect()
        })
    }

    pub struct Os;

    impl List for Os {
        fn read(&self) -> Result<Bar, String> {
            static SEEN: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
            let listed = apps(&raw()?.0)?.iter().filter_map(listed).collect();
            Ok(bar(listed, &running(), &mut lock(&SEEN)))
        }

        fn flip(&self, flips: &[Flip]) -> Result<(), String> {
            let (_, set, synchronize) = calls().ok_or("this macOS does not let its list of menu bar apps be changed")?;
            let (list, format) = raw()?;
            for app in apps(&list)? {
                let Some(at) = get(&app, "location").as_ref().and_then(place) else { continue };
                let Some(flip) = flips.iter().find(|f| f.place == at) else { continue };
                let icons = (!flip.add.is_empty()).then(|| {
                    let mut icons = get(&app, "menuItemLocations").as_ref().and_then(items).unwrap_or_default();
                    icons.extend(flip.add.iter().filter_map(location));
                    CFArray::from_CFTypes(&icons)
                });
                // SAFETY: `get` found keys in it, so it is a dictionary, and `raw` asked for ones that can be changed.
                let mut app = unsafe { CFMutableDictionary::<CFString, CFType>::wrap_under_get_rule(app.as_CFTypeRef() as *mut _) };
                app.set(CFString::from_static_string("isAllowed"), CFBoolean::from(flip.on).as_CFType());
                if let Some(icons) = icons {
                    app.set(CFString::from_static_string("menuItemLocations"), icons.as_CFType());
                }
            }
            let data = create_data(list.as_CFTypeRef(), format).map_err(|e| e.description().to_string())?;
            let (domain, key, group) = (CFString::from_static_string(DOMAIN), CFString::from_static_string(KEY), group()?);
            // SAFETY: as in `raw`; the value is copied by the call.
            let saved = unsafe {
                let (user, host) = (kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
                set(key.as_concrete_TypeRef(), data.as_CFTypeRef(), domain.as_concrete_TypeRef(), user, host, group.as_concrete_TypeRef());
                synchronize(domain.as_concrete_TypeRef(), user, host, group.as_concrete_TypeRef()) != 0
            };
            let now = self.read()?;
            let done = |f: &Flip, e: &Entry| e.allowed == f.on && f.add.iter().all(|add| e.icons.iter().any(|i| i.place == *add));
            let wrong = flips.iter().any(|f| now.entries.iter().any(|e| e.place == f.place && !done(f, e)));
            if !saved || wrong {
                return Err("macOS did not take the change to its list of menu bar apps".into());
            }
            Ok(())
        }
    }

    /// The running programs whose icons go as soon as an allow-list is held, whatever it says: (bundle id, name).
    pub fn gone_with_a_list() -> Vec<(Option<String>, String)> {
        let Ok(bar) = Os.read() else {
            // macOS keeps the list to itself. The ones it knows by path are still easy to tell, but not who has an icon.
            let by_path = |(path, id, _): Running| id.filter(|id| matches!(icon_of(&path, id), Place::Path(_)));
            let ids: Vec<String> = running().into_iter().filter_map(by_path).collect();
            return crate::hide::accessory_names(&ids).into_iter().map(|(id, name)| (Some(id), name)).collect();
        };
        let icons = bar.entries.iter().filter(|e| e.allowed).flat_map(|e| &e.icons);
        let programs: Vec<&String> = icons.filter_map(|i| if let Place::Path(path) = &i.place { Some(path) } else { None }).collect();
        running().into_iter().filter(|(path, ..)| programs.contains(&path)).map(|(_, id, name)| (id, name)).collect()
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub struct Os;
    impl List for Os {
        fn read(&self) -> Result<Bar, String> {
            Err("only macOS has a switch for each menu bar app".into())
        }
        fn flip(&self, _: &[Flip]) -> Result<(), String> {
            Err("only macOS has a switch for each menu bar app".into())
        }
    }
    pub fn gone_with_a_list() -> Vec<(Option<String>, String)> {
        vec![]
    }
    pub fn no_access() -> bool {
        true
    }
    pub fn full_disk_access() -> bool {
        false
    }
    pub fn ask(_: impl Fn(Option<bool>) + 'static) -> Result<(), String> {
        Err("only macOS has a switch for each menu bar app".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A Mac that files icons the way macOS 27.0.1 does, with its mistakes, and can fail like it.
    #[derive(Default)]
    struct Mac {
        listed: RefCell<Vec<(Place, bool, Vec<Place>)>>,
        /// The icons the menu bar keeps hidden.
        hidden: RefCell<HashSet<String>>,
        running: RefCell<Vec<Running>>,
        seen: RefCell<BTreeMap<String, String>>,
        unreadable: Cell<bool>,
        refuses: Cell<bool>,
        /// An allow-list is held.
        list_held: Cell<bool>,
        reads: Cell<usize>,
        writes: Cell<usize>,
    }

    impl List for Mac {
        fn read(&self) -> Result<Bar, String> {
            self.reads.set(self.reads.get() + 1);
            if self.unreadable.get() {
                return Err("unreadable".into());
            }
            Ok(bar(self.listed.borrow().clone(), &self.running.borrow(), &mut self.seen.borrow_mut()))
        }
        fn flip(&self, flips: &[Flip]) -> Result<(), String> {
            self.writes.set(self.writes.get() + 1);
            if self.refuses.get() {
                return Err("refused".into());
            }
            for (place, allowed, icons) in self.listed.borrow_mut().iter_mut() {
                if let Some(f) = flips.iter().find(|f| f.place == *place) {
                    if f.add.is_empty() && *allowed != f.on {
                        self.draw(icons, f.on);
                    }
                    *allowed = f.on;
                    icons.extend(f.add.clone());
                    if self.list_held.get() {
                        self.draw(icons, f.on);
                    }
                }
            }
            Ok(())
        }
    }

    fn program(folder: &str, id: &str) -> String {
        format!("{folder}/{id}.app/Contents/MacOS/{id}")
    }

    /// How macOS knows the icon of a program.
    fn icon(path: &str, id: Option<&str>) -> Place {
        id.map_or_else(|| Place::Path(path.into()), |id| icon_of(path, id))
    }

    impl Mac {
        fn draw(&self, icons: &[Place], on: bool) {
            for icon in icons.iter().map(|i| format!("{i:?}")) {
                if on {
                    self.hidden.borrow_mut().remove(&icon);
                } else {
                    self.hidden.borrow_mut().insert(icon);
                }
            }
        }
        /// Apps from /Applications, each with an icon.
        fn with(ids: &[&str]) -> Self {
            let mac = Self::default();
            ids.iter().for_each(|id| mac.start(&program("/Applications", id), Some(id)));
            mac
        }
        /// A program starts and shows its icon.
        fn start(&self, path: &str, id: Option<&str>) {
            self.start_from(id.map_or_else(|| Place::Path(path.into()), |id| Place::Bundle(id.into())), path, id);
        }
        /// The same, started by `by`.
        fn start_from(&self, by: Place, path: &str, id: Option<&str>) {
            self.running.borrow_mut().push((path.into(), id.map(Into::into), "name".into()));
            let (icon, mut listed) = (icon(path, id), self.listed.borrow_mut());
            let shown_as = icon.clone();
            let own = listed.iter().position(|(place, ..)| Some(place) == id.map(|id| Place::Bundle(id.into())).as_ref());
            if !listed.iter().any(|(.., icons)| icons.contains(&icon)) {
                match own.or_else(|| listed.iter().position(|(place, ..)| *place == by)) {
                    // The icon it misses under its own name is not added. Any other takes the place of what is there,
                    // and the switch goes on.
                    Some(at) if icon != listed[at].0 => listed[at] = (listed[at].0.clone(), true, vec![icon]),
                    Some(_) => {}
                    None => listed.push((by, true, vec![icon])),
                }
            }
            // An icon that appears follows its switch.
            let off = listed.iter().any(|(_, on, icons)| !on && icons.contains(&shown_as));
            self.draw(&[shown_as], !off);
        }
        /// macOS forgets the switch of a program it knows by path when that quits.
        fn quit(&self, path: &str) {
            self.running.borrow_mut().retain(|(p, ..)| p != path);
            self.listed.borrow_mut().retain(|(place, ..)| *place != Place::Path(path.into()));
        }
        /// The running programs whose icons show, by id or path.
        fn shown(&self) -> Vec<String> {
            let shows = |(path, id, _): &&Running| !self.hidden.borrow().contains(&format!("{:?}", icon(path, id.as_deref())));
            self.running.borrow().iter().filter(shows).map(|(path, id, _)| id.clone().unwrap_or_else(|| path.clone())).collect()
        }
        fn allow(&self, id: &str, on: bool) {
            for e in self.listed.borrow_mut().iter_mut().filter(|(place, ..)| *place == Place::Bundle(id.into())) {
                self.draw(&e.2, on);
                e.1 = on;
            }
        }
    }

    fn ids(list: &[&str]) -> HashSet<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// Hides exactly `off`, as `hide.rs` does it, and returns what the switches could not do, (not listed, shared).
    fn hide(mac: &Mac, ledger: &mut Ledger, off: &[&str]) -> (Vec<String>, Vec<String>) {
        let mut left = hold_in(mac, ledger, &ids(off), |_| Cover::Never).unwrap();
        if left.soon {
            left = hold_in(mac, ledger, &ids(off), |_| Cover::Never).unwrap();
        }
        assert!(!left.soon, "one more step is enough: {off:?} {:?} {:?} {:?}", mac.listed.borrow(), mac.running.borrow(), ledger.off);
        (left.unlisted, left.shared)
    }

    fn nothing() -> (Vec<String>, Vec<String>) {
        (vec![], vec![])
    }

    #[test]
    fn one_pick_hides_one_icon_and_no_other() {
        let mac = Mac::with(&["a", "b"]);
        mac.start("/opt/tool/c", None);
        mac.start(&program("/Users/x", "d"), Some("d"));
        let mut ledger = Ledger::default();
        assert_eq!(hide(&mac, &mut ledger, &["a"]), nothing());
        assert_eq!(mac.shown(), ["b", "/opt/tool/c", "d"], "only the pick went");
        assert_eq!(hide(&mac, &mut ledger, &["d"]), nothing());
        assert_eq!(mac.shown(), ["a", "b", "/opt/tool/c"], "an app outside Applications can be picked too, and a is back");
        assert_eq!(hide(&mac, &mut ledger, &[]), nothing());
        assert_eq!(mac.shown().len(), 4, "everything is back");
        assert!(ledger.off.is_empty());
    }

    #[test]
    fn an_app_that_was_moved_to_applications_is_hidden_too() {
        // It ran from the Downloads folder first, and macOS still has that path behind its switch.
        let mac = Mac::with(&["other"]);
        let old = program("/Users/x/Downloads", "moved");
        mac.start(&old, Some("moved"));
        mac.quit(&old);
        mac.start(&program("/Applications", "moved"), Some("moved"));
        mac.allow("moved", false);
        assert_eq!(mac.shown(), ["other", "moved"], "macOS's own switch does nothing");
        mac.allow("moved", true);
        let mut ledger = Ledger::default();
        assert_eq!(hide(&mac, &mut ledger, &["moved"]), nothing());
        assert_eq!(mac.shown(), ["other"]);
        assert_eq!(hide(&mac, &mut ledger, &[]), nothing());
        assert_eq!(mac.shown(), ["other", "moved"]);
        // Repaired once, for good.
        assert_eq!(hide(&mac, &mut ledger, &["moved"]), nothing());
        assert_eq!(mac.listed.borrow()[1].2, [Place::Path(old), Place::Bundle("moved".into())]);
        // The other way round, macOS notices by itself.
        mac.quit(&program("/Applications", "moved"));
        mac.start(&program("/Users/x", "moved"), Some("moved"));
        assert_eq!(hide(&mac, &mut ledger, &["moved"]), nothing());
        assert_eq!(mac.shown(), ["other"]);
    }

    #[test]
    fn an_icon_that_macos_keeps_moving_away_is_left_to_the_allow_list() {
        let mac = Mac::with(&["a"]);
        let mut ledger = Ledger::default();
        let lose = || mac.listed.borrow_mut()[0].2 = vec![Place::Path("/Users/x/a.app/Contents/MacOS/a".into())];
        for _ in 0..TIMES {
            lose();
            assert_eq!(hide(&mac, &mut ledger, &["a"]), nothing());
            assert!(mac.shown().is_empty());
        }
        lose();
        let writes = mac.writes.get();
        for _ in 0..3 {
            assert_eq!(hide(&mac, &mut ledger, &["a"]).1, ["a"]);
        }
        assert!(mac.writes.get() <= writes + 1, "switched on again at most, and nothing over and over");
        assert!(ledger.off.is_empty() && mac.listed.borrow()[0].1, "the switch is not left off");
    }

    /// Many days of apps that start, start each other, move and quit while the picks change.
    #[test]
    fn whatever_happens_only_picks_are_hidden_and_what_is_not_is_named() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % below as u64) as usize
        };
        let names = ["a", "b", "c", "d"];
        let folders = ["/Applications", "/Users/x", "/Users/x/other"];
        for day in 0..600 {
            let (mac, mut ledger, mut picks) = (Mac::default(), Ledger::default(), HashSet::new());
            let mut story = vec![];
            for _ in 0..40 {
                let name = names[random(names.len())];
                let running: Vec<(String, String)> =
                    mac.running.borrow().iter().map(|(p, id, _)| (p.clone(), id.clone().unwrap())).collect();
                let here = running.iter().find(|(_, id)| id == name);
                match (random(8), here) {
                    (0..=2, None) => {
                        let path = program(folders[random(folders.len())], name);
                        let by = running.get(random(running.len() * 2 + 1)).map(|(_, id)| id.clone());
                        story.push(format!("{path} starts, by {by:?}"));
                        mac.start_from(Place::Bundle(by.unwrap_or_else(|| name.into())), &path, Some(name));
                    }
                    (0..=2, Some((path, _))) => {
                        story.push(format!("{path} quits"));
                        mac.quit(path);
                    }
                    (3..=5, _) => {
                        story.push(format!("{name} is picked or not"));
                        if !picks.remove(name) {
                            picks.insert(name);
                        }
                    }
                    (6, _) => {
                        story.push("Top Frame crashes".into());
                        mac.seen.borrow_mut().clear();
                        ledger.added.clear();
                        ledger.half.clear();
                    }
                    _ => {}
                }
                let off: Vec<&str> = picks.iter().copied().collect();
                let (unlisted, shared) = hide(&mac, &mut ledger, &off);
                let shown = mac.shown();
                for (path, id, _) in mac.running.borrow().iter() {
                    let id = id.as_ref().unwrap();
                    let named = unlisted.contains(id) || shared.contains(id);
                    let right = if picks.contains(id.as_str()) { !shown.contains(id) || named } else { shown.contains(id) };
                    assert!(right, "day {day}: {path} is wrong, picks {picks:?}, shown {shown:?}, {:?}, {story:#?}", mac.listed.borrow());
                }
                let writes = mac.writes.get();
                hide(&mac, &mut ledger, &off);
                assert_eq!(mac.writes.get(), writes, "day {day}: nothing changed, but it wrote again: {story:#?}");
            }
            hide(&mac, &mut ledger, &[]);
            assert_eq!(mac.shown().len(), mac.running.borrow().len(), "day {day}: everything is back");
            assert!(ledger.off.is_empty() && mac.listed.borrow().iter().all(|e| e.1), "day {day}: {:?}", mac.listed.borrow());
        }
    }

    #[test]
    fn a_switch_that_would_take_another_icon_along_is_not_used() {
        // `agent` started `tool`: macOS files the icon of `tool` under `agent`, where the one of `agent` was.
        let mac = Mac::with(&["agent"]);
        mac.start_from(Place::Bundle("agent".into()), &program("/Applications", "tool"), Some("tool"));
        assert_eq!(mac.listed.borrow()[..], [(Place::Bundle("agent".into()), true, vec![Place::Bundle("tool".into())])]);
        let mut ledger = Ledger::default();
        assert_eq!(hide(&mac, &mut ledger, &["agent"]), (vec![], ids(&["agent"]).into_iter().collect()), "left to the allow-list");
        assert_eq!(mac.shown(), ["agent", "tool"], "tool was not picked");
        assert_eq!(hide(&mac, &mut ledger, &["tool"]), nothing());
        assert_eq!(mac.shown(), ["agent"], "the switch with the name of agent hides tool");
        assert_eq!(hide(&mac, &mut ledger, &["tool", "agent"]), nothing());
        assert!(mac.shown().is_empty());
        // Now both are behind it, so it cannot be used for one of them.
        assert_eq!(hide(&mac, &mut ledger, &["agent"]).1, ["agent"]);
        assert_eq!(mac.shown(), ["agent", "tool"]);
        // Until the other one quits. When that starts again, the switch goes on.
        let tool = program("/Applications", "tool");
        mac.quit(&tool);
        assert_eq!(hide(&mac, &mut ledger, &["agent"]), nothing());
        assert!(mac.shown().is_empty());
        mac.running.borrow_mut().push((tool, Some("tool".into()), "name".into()));
        assert!(mac.shown().is_empty(), "macOS hides it with agent");
        assert_eq!(hide(&mac, &mut ledger, &["agent"]).1, ["agent"]);
        assert_eq!(mac.shown(), ["agent", "tool"]);
        assert!(ledger.off.is_empty());
    }

    #[test]
    fn an_app_is_picked_together_with_its_helpers() {
        let mac = Mac::with(&["b"]);
        let helper = program("/Applications/main.app/Contents/Helpers", "main.helper");
        mac.running.borrow_mut().push((program("/Applications", "main"), Some("main".into()), "name".into()));
        mac.start_from(Place::Bundle("main".into()), &helper, Some("main.helper"));
        let mut ledger = Ledger::default();
        assert_eq!(hide(&mac, &mut ledger, &["main.helper"]), nothing());
        assert_eq!(mac.shown(), ["b", "main"]);
        for _ in 0..2 {
            assert_eq!(hide(&mac, &mut ledger, &["main"]), nothing());
            assert_eq!(mac.shown(), ["b"]);
            assert_eq!(hide(&mac, &mut ledger, &[]), nothing());
            assert_eq!(mac.shown(), ["b", "main", "main.helper"]);
        }
    }

    #[test]
    fn a_lost_icon_is_found_outside_applications_too() {
        let mac = Mac::with(&["b"]);
        let (old, new) = (program("/Users/x/old", "a"), program("/Users/x/new", "a"));
        mac.start(&old, Some("a"));
        mac.running.borrow_mut().last_mut().unwrap().0 = new.clone();
        let mut ledger = Ledger::default();
        assert_eq!(hide(&mac, &mut ledger, &["a"]), nothing());
        assert_eq!(mac.shown(), ["b"]);
        assert_eq!(mac.listed.borrow()[1].2, [Place::Path(old), Place::Path(new)]);
        hide(&mac, &mut ledger, &[]);
        assert_eq!(mac.shown(), ["b", "a"]);
    }

    #[test]
    fn a_hidden_app_that_starts_another_one_comes_back() {
        // The icon of the new one takes the place of the hidden one, which stays hidden and is behind no switch now.
        let agent = Place::Bundle("agent".into());
        for tool in ["/Applications", "/Users/x/target/debug"].map(|folder| program(folder, "tool")) {
            let mac = Mac::with(&["agent", "b"]);
            let mut ledger = Ledger::default();
            assert_eq!(hide(&mac, &mut ledger, &["agent"]), nothing());
            mac.start_from(agent.clone(), &tool, Some("tool"));
            assert_eq!(mac.shown(), ["b", "tool"], "macOS switches the entry on, and agent stays hidden");
            assert_eq!(hide(&mac, &mut ledger, &["agent"]).1, ["agent"], "the allow-list has to hide it from now on");
            assert_eq!(mac.shown(), ["agent", "b", "tool"], "tool was not picked");
            assert!(ledger.off.is_empty());
            // The same when Top Frame quits instead.
            let mac = Mac::with(&["agent", "b"]);
            hide(&mac, &mut ledger, &["agent"]);
            mac.start_from(agent.clone(), &tool, Some("tool"));
            assert_eq!(hide(&mac, &mut ledger, &[]), nothing());
            assert_eq!(mac.shown(), ["agent", "b", "tool"]);
        }
    }

    #[test]
    fn neither_icon_flickers_when_a_hidden_app_starts_another_one() {
        let (agent, tool) = (Place::Bundle("agent".into()), program("/Applications", "tool"));
        let mac = Mac::with(&["agent", "b"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["agent"]);
        mac.start_from(agent.clone(), &tool, Some("tool"));
        let writes = mac.writes.get();
        for _ in 0..2 {
            let left = hold_in(&mac, &mut ledger, &ids(&["agent"]), |bare| if bare == ["agent"] { Cover::Later } else { Cover::Never });
            let wait = Left { shared: vec!["agent".into()], held: true, ..Default::default() };
            assert_eq!(left, Ok(wait), "an allow-list has to hide agent first");
        }
        assert_eq!((mac.writes.get(), mac.shown()), (writes, vec!["b".to_string(), "tool".into()]), "nothing moved meanwhile");
        // Now the list is up, and it hides agent whatever its switch says. The tool has to show all the time.
        mac.list_held.set(true);
        let listed = Left { shared: vec!["agent".into()], ..Default::default() };
        assert_eq!(hold_in(&mac, &mut ledger, &ids(&["agent"]), |_| Cover::Held), Ok(listed), "one step");
        assert!(mac.shown().contains(&"tool".to_string()));
        assert_eq!(mac.listed.borrow()[0], (agent.clone(), true, vec![Place::Bundle("tool".into()), agent]));
        assert!(ledger.off.is_empty() && ledger.half.is_empty());
        // From here on the list alone hides it. Without the list both show, and nothing has to be switched for that.
        let writes = mac.writes.get();
        assert!(!hold_in(&mac, &mut ledger, &ids(&["agent"]), |_| Cover::Later).unwrap().held);
        mac.list_held.set(false);
        assert_eq!(hide(&mac, &mut ledger, &[]), nothing());
        assert_eq!((mac.writes.get(), mac.shown()), (writes, vec!["agent".to_string(), "b".into(), "tool".into()]));
        // The same when the other one starts behind a switch that is off already.
        mac.quit(&tool);
        hide(&mac, &mut ledger, &["agent"]);
        mac.running.borrow_mut().push((tool, Some("tool".into()), "name".into()));
        assert!(hold_in(&mac, &mut ledger, &ids(&["agent"]), |_| Cover::Later).unwrap().held);
        assert_eq!(hold_in(&mac, &mut ledger, &ids(&["agent"]), |_| Cover::Held).unwrap().shared, ["agent"]);
        assert!(mac.shown().contains(&"tool".to_string()));
    }

    #[test]
    fn an_app_switched_off_in_system_settings_stays_off() {
        let mac = Mac::with(&["theirs", "ours"]);
        mac.allow("theirs", false);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["theirs", "ours"]);
        assert_eq!(
            ledger.off.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
            ["ours"],
            "only what Top Frame switched off is its to undo"
        );
        hide(&mac, &mut ledger, &[]);
        assert_eq!(mac.shown(), ["ours"]);
    }

    #[test]
    fn nothing_is_asked_or_written_without_need() {
        let mac = Mac::with(&["a"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &[]);
        assert_eq!((mac.reads.get(), mac.writes.get()), (0, 0), "nothing picked: macOS is left alone");
        hide(&mac, &mut ledger, &["a"]);
        hide(&mac, &mut ledger, &["a"]);
        assert_eq!(mac.writes.get(), 1, "an icon that is off already is not switched again");
    }

    #[test]
    fn apps_macos_does_not_list_yet_are_named() {
        let mac = Mac::with(&["a"]);
        assert_eq!(hide(&mac, &mut Ledger::default(), &["later"]), (vec!["later".to_string()], vec![]));
        assert_eq!(mac.writes.get(), 0);
    }

    #[test]
    fn an_app_that_is_not_running_is_switched_off_for_its_next_start() {
        let mac = Mac::with(&["a", "b"]);
        let (a, d) = (program("/Applications", "a"), program("/Users/x", "d"));
        mac.start(&d, Some("d"));
        mac.quit(&a);
        mac.quit(&d);
        assert_eq!(hide(&mac, &mut Ledger::default(), &["a", "d"]), nothing());
        mac.start(&a, Some("a"));
        mac.start(&d, Some("d"));
        assert_eq!(mac.shown(), ["b"]);
    }

    #[test]
    fn a_crash_leaves_a_note_and_the_next_start_brings_the_icons_back() {
        let dir = std::env::temp_dir().join(format!("topframe-switches-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("off.json");
        let mac = Mac::with(&["a"]);
        // An app that macOS names by path altogether, started as a program.
        let b = program("/tmp", "b");
        mac.start_from(Place::Path(b.clone()), &b, Some("b"));
        hide(&mac, &mut Ledger::load(&file), &["a", "b"]);
        assert!(mac.shown().is_empty());
        // Top Frame is killed, and b quits without macOS noticing yet. The next run has never seen b.
        mac.running.borrow_mut().pop();
        mac.seen.borrow_mut().clear();
        let mut next = Ledger::load(&file);
        assert_eq!(next.off.len(), 2);
        assert_eq!(hide(&mac, &mut next, &["b"]), nothing(), "still known by the note");
        assert_eq!(mac.shown(), ["a"]);
        assert_eq!(mac.listed.borrow().iter().map(|e| e.1).collect::<Vec<_>>(), [true, false]);
        hide(&mac, &mut next, &[]);
        assert!(mac.listed.borrow().iter().all(|e| e.1));
        assert!(!file.exists(), "nothing is off, so nothing is noted");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_refused_change_is_an_error_and_is_not_forgotten() {
        let mac = Mac::with(&["a", "b"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["a"]);
        mac.refuses.set(true);
        assert!(hold_in(&mac, &mut ledger, &ids(&[]), |_| Cover::Never).is_err());
        assert_eq!(ledger.off.len(), 1, "a is still off, so it is still noted");
        assert!(hold_in(&mac, &mut ledger, &ids(&["a", "b"]), |_| Cover::Never).is_err());
        mac.refuses.set(false);
        hide(&mac, &mut ledger, &[]);
        assert_eq!(mac.shown(), ["a", "b"]);
        assert!(ledger.off.is_empty());
        mac.unreadable.set(true);
        assert!(hold_in(&mac, &mut ledger, &ids(&["a"]), |_| Cover::Never).is_err(), "the caller has to hide it another way");
    }

    #[test]
    fn without_a_note_nothing_goes_but_everything_comes_back() {
        let mac = Mac::with(&["a", "b"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["a"]);
        // From here on the note cannot be written: a full disk, a folder that is gone.
        ledger.file = Some(std::env::temp_dir().join("topframe-no-such-folder").join("off.json"));
        assert!(hold_in(&mac, &mut ledger, &ids(&["b"]), |_| Cover::Never).is_err(), "the caller has to know");
        assert_eq!(mac.shown(), ["a", "b"], "b was not switched off without a note, and a came back all the same");
        hide(&mac, &mut Ledger::default(), &["b"]);
        ledger.off = vec![Off { place: Place::Bundle("b".into()), id: "b".into() }];
        assert_eq!(hide(&mac, &mut ledger, &[]), nothing(), "bringing icons back needs no note");
        assert_eq!(mac.shown(), ["a", "b"]);
    }

    #[test]
    fn an_app_gone_from_the_list_is_forgotten() {
        let mac = Mac::with(&["a", "b"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["a", "b"]);
        mac.listed.borrow_mut().remove(0);
        hide(&mac, &mut ledger, &["a", "b"]);
        assert_eq!(ledger.off.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["b"]);
    }

    #[test]
    fn an_icon_switched_on_behind_our_back_goes_off_again_when_hiding_is_applied() {
        let mac = Mac::with(&["a"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["a"]);
        mac.allow("a", true);
        hide(&mac, &mut ledger, &["a"]);
        assert!(mac.shown().is_empty());
        assert_eq!(ledger.off.len(), 1);
    }
}
