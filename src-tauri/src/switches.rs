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
//! own icon. So an icon that is missing behind the switch of its app is put there, and a switch is only used when it
//! takes no icon along that is to stay. What is left is for the allow-list.
//!
//! The switches outlive Top Frame, unlike an allow-list. So every app it switches off is written to a file
//! first, and switched on again when Top Frame quits or, after a crash, when it starts the next time.

use crate::ping::lock;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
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
    /// The app of that name runs, but its own icon is not among them.
    pub lost: bool,
    /// macOS knows that app by its bundle id, so its icon can be put among them.
    pub by_id: bool,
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
fn entries(listed: Vec<(Place, bool, Vec<Place>)>, running: &[Running], seen: &mut BTreeMap<String, String>) -> Vec<Entry> {
    seen.extend(running.iter().filter_map(|(path, id, _)| Some((path.clone(), id.clone()?))));
    let paths_of = |id: &str| running.iter().filter(move |(_, i, _)| i.as_deref() == Some(id)).map(|(path, ..)| path).collect::<Vec<_>>();
    let icon = |place: &Place, owner: &Place| {
        let owner = if let Place::Bundle(id) = owner { Some(id) } else { None };
        let (id, paths) = match place {
            Place::Bundle(id) => (Some(id.clone()), paths_of(id)),
            Place::Path(path) => {
                let here: Vec<&String> = running.iter().map(|(p, ..)| p).filter(|p| *p == path).collect();
                let id = seen.get(path).or(owner.filter(|_| here.is_empty()));
                // The app runs, but not from here: macOS kept the path of an older copy, and this is not its icon.
                (id.filter(|id| !here.is_empty() || paths_of(id).is_empty()).cloned(), here)
            }
        };
        let roots: Vec<&str> = owner.map(|id| paths_of(id)).unwrap_or_default().into_iter().filter_map(|p| bundle_of(p)).collect();
        let inside = id.as_ref() != owner && paths.iter().any(|p| roots.iter().any(|root| p.starts_with(root)));
        Icon { place: place.clone(), id, running: !paths.is_empty(), inside }
    };
    let entry = |(place, allowed, icons): (Place, bool, Vec<Place>)| {
        let icons = if icons.is_empty() { vec![place.clone()] } else { icons };
        let icons: Vec<Icon> = icons.iter().map(|i| icon(i, &place)).collect();
        let (lost, by_id) = match &place {
            Place::Bundle(id) => {
                let paths = paths_of(id);
                let known = |p: &&String| BY_ID.iter().any(|folder| p.starts_with(folder));
                (!paths.is_empty() && !icons.iter().any(|i| i.id.as_ref() == Some(id)), paths.iter().any(known))
            }
            Place::Path(_) => (false, false),
        };
        Entry { place, allowed, icons, lost, by_id }
    };
    listed.into_iter().map(entry).collect()
}

/// macOS knows the icon of an app in these folders by its bundle id, any other by the path of its program.
const BY_ID: [&str; 3] = ["/Applications/", "/Library/", "/System/"];

/// The app bundle the program at `path` is the main program of, with a slash at the end.
fn bundle_of(path: &str) -> Option<&str> {
    path.find(".app/Contents/MacOS/").map(|at| &path[..at + ".app/".len()])
}

/// A change to one switch.
#[derive(Clone, Debug, PartialEq)]
struct Flip {
    place: Place,
    on: bool,
    /// The app whose icon is put behind it (see `Entry::lost`). The menu bar looks at the icons behind a switch when
    /// that is flipped, but does not see one that is added in the same moment: `on` stays true, and it goes off next.
    add: Option<String>,
}

/// macOS's list of menu bar apps. The real one is `imp::Os`; tests use a fake.
trait List {
    fn read(&self) -> Result<Vec<Entry>, String>;
    fn flip(&self, flips: &[Flip]) -> Result<(), String>;
}

/// The apps Top Frame has switched off, and the file that remembers them.
#[derive(Default)]
struct Ledger {
    off: Vec<Off>,
    file: Option<PathBuf>,
    /// The apps whose icon was put behind their switch since start, once for each time.
    repaired: Vec<String>,
}

/// How often the icon of an app is put behind its switch before the allow-list has to do. macOS moves it away when the
/// app runs from another folder again; should it ever do so by itself, this ends the back and forth.
const REPAIRS: usize = 2;

impl Ledger {
    fn load(file: &Path) -> Self {
        let off = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { off, file: Some(file.to_path_buf()), repaired: vec![] }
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

/// The picks the switches could not hide.
#[derive(Default, Debug, PartialEq)]
pub struct Left {
    /// macOS does not list them: it lists an app once that app has shown an icon.
    pub unlisted: Vec<String>,
    /// Their icon has no switch of its own: it shares one with an app that has to stay, or macOS has lost it.
    pub shared: Vec<String>,
    /// Their icon was just put behind their switch, which can go off in a moment.
    pub soon: Vec<String>,
}

/// What to do so that, of the switches Top Frame may touch, exactly those are off that take away nothing but picks.
#[derive(Default)]
struct Plan {
    flips: Vec<Flip>,
    /// What Top Frame has switched off then.
    after: Vec<Off>,
    left: Left,
}

/// An app that was off without Top Frame (switched off in System Settings) is left alone and never switched on again
/// here.
fn plan(entries: &[Entry], off: &HashSet<String>, Ledger { off: ours, repaired, .. }: &Ledger) -> Plan {
    let mut plan = Plan::default();
    let (mut gone, mut stay, mut soon) = (HashSet::new(), HashSet::new(), HashSet::new());
    for e in entries {
        let named = if let Place::Bundle(id) = &e.place { off.get(id) } else { None };
        let lost = named.filter(|_| e.lost);
        // An app is picked together with the helpers inside it: often theirs is the only icon.
        let picks: Vec<Option<&String>> =
            e.icons.iter().map(|i| i.id.as_ref().and_then(|id| off.get(id)).or(named.filter(|_| i.inside))).collect();
        let alone = e.icons.iter().zip(&picks).all(|(i, pick)| pick.is_some() || !i.running);
        let behind: Vec<&String> = picks.into_iter().flatten().chain(lost).collect();
        let mine = ours.iter().any(|o| o.place == e.place);
        let mut flip = |on, add: Option<&String>| plan.flips.push(Flip { place: e.place.clone(), on, add: add.cloned() });
        match (behind.first(), lost) {
            (Some(id), None) if alone => {
                if e.allowed {
                    flip(false, None);
                }
                if e.allowed || mine {
                    plan.after.push(Off { place: e.place.clone(), id: (*id).clone() });
                }
                gone.extend(behind);
            }
            (_, Some(id)) if alone && e.by_id && (e.allowed || mine) && repaired.iter().filter(|r| *r == id).count() < REPAIRS => {
                flip(true, Some(id));
                soon.extend(behind);
            }
            _ => {
                if mine && !e.allowed {
                    flip(true, None);
                }
                stay.extend(behind);
            }
        }
    }
    for id in off {
        if stay.contains(id) {
            plan.left.shared.push(id.clone());
        } else if soon.contains(id) {
            plan.left.soon.push(id.clone());
        } else if !gone.contains(id) {
            plan.left.unlisted.push(id.clone());
        }
    }
    plan
}

/// Switches off the apps in `off` and switches on again what was off because of Top Frame and is not in `off`.
/// Returns what of `off` the switches could not do.
fn hold_in(list: &impl List, ledger: &mut Ledger, off: &HashSet<String>) -> Result<Left, String> {
    // Nothing to switch off and nothing to bring back: macOS is not asked at all.
    if off.is_empty() && ledger.off.is_empty() {
        return Ok(Left::default());
    }
    let mut entries = list.read()?;
    for e in entries.iter_mut() {
        let noted = ledger.off.iter().find(|o| o.place == e.place).map(|o| &o.id);
        for icon in e.icons.iter_mut().filter(|i| i.id.is_none() && !i.running) {
            icon.id = noted.cloned();
        }
    }
    let Plan { mut flips, mut after, left } = plan(&entries, off, ledger);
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
        ledger.repaired.extend(flips.iter().filter_map(|f| f.add.clone()));
        list.flip(&flips)?;
    }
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

static LEDGER: Mutex<Ledger> = Mutex::new(Ledger { off: Vec::new(), file: None, repaired: Vec::new() });

/// Reads what an earlier run left switched off (after a crash; quitting switches everything on). Call once at
/// start, before anything is hidden.
pub fn init(file: &Path) {
    *lock(&LEDGER) = Ledger::load(file);
}

/// See `hold_in`.
pub fn hold(off: &HashSet<String>) -> Result<Left, String> {
    hold_in(&imp::Os, &mut lock(&LEDGER), off)
}

/// Switches on every app that is off because of Top Frame.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn release() -> Result<(), String> {
    hold(&HashSet::new()).map(|_| ())
}

/// Whether an app is off because of Top Frame.
pub fn holding() -> bool {
    !lock(&LEDGER).off.is_empty()
}

pub use imp::gone_with_a_list;
#[cfg(target_os = "macos")]
pub use imp::usable;

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use core_foundation::{
        array::CFArray,
        base::{CFType, CFTypeRef, TCFType},
        boolean::CFBoolean,
        data::CFData,
        dictionary::{CFDictionary, CFMutableDictionary},
        propertylist::{create_data, create_with_data, kCFPropertyListMutableContainers, CFPropertyListFormat},
        string::{CFString, CFStringRef},
    };
    use objc2_app_kit::NSWorkspace;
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

    fn container() -> Result<CFString, String> {
        let home = crate::platform::proc::home().ok_or("no home folder")?;
        Ok(CFString::new(&home.join("Library/Group Containers").join(DOMAIN).to_string_lossy()))
    }

    /// The list, in containers that can be changed, and the format it is stored in.
    fn raw() -> Result<(CFType, CFPropertyListFormat), String> {
        let (copy, _, synchronize) = calls().ok_or("this macOS does not let its list of menu bar apps be read")?;
        let (domain, key, group) = (CFString::from_static_string(DOMAIN), CFString::from_static_string(KEY), container()?);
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

    /// How the list names an app by its id.
    fn location(id: &str) -> CFType {
        let dict = |key, value: CFType| CFDictionary::from_CFType_pairs(&[(CFString::from_static_string(key), value)]).as_CFType();
        dict("bundle", dict("_0", CFString::new(id).as_CFType()))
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
        fn read(&self) -> Result<Vec<Entry>, String> {
            static SEEN: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
            let listed = apps(&raw()?.0)?.iter().filter_map(listed).collect();
            Ok(entries(listed, &running(), &mut lock(&SEEN)))
        }

        fn flip(&self, flips: &[Flip]) -> Result<(), String> {
            let (_, set, synchronize) = calls().ok_or("this macOS does not let its list of menu bar apps be changed")?;
            let (list, format) = raw()?;
            for app in apps(&list)? {
                let Some(at) = get(&app, "location").as_ref().and_then(place) else { continue };
                let Some(flip) = flips.iter().find(|f| f.place == at) else { continue };
                let icons = flip.add.as_ref().map(|id| {
                    let mut icons = get(&app, "menuItemLocations").as_ref().and_then(items).unwrap_or_default();
                    icons.push(location(id));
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
            let (domain, key, group) = (CFString::from_static_string(DOMAIN), CFString::from_static_string(KEY), container()?);
            // SAFETY: as in `raw`; the value is copied by the call.
            let saved = unsafe {
                let (user, host) = (kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
                set(key.as_concrete_TypeRef(), data.as_CFTypeRef(), domain.as_concrete_TypeRef(), user, host, group.as_concrete_TypeRef());
                synchronize(domain.as_concrete_TypeRef(), user, host, group.as_concrete_TypeRef()) != 0
            };
            let now = self.read()?;
            let done = |f: &Flip, e: &Entry| {
                e.allowed == f.on && f.add.as_ref().is_none_or(|id| e.icons.iter().any(|i| i.place == Place::Bundle(id.clone())))
            };
            let wrong = flips.iter().any(|f| now.iter().any(|e| e.place == f.place && !done(f, e)));
            if !saved || wrong {
                return Err("macOS did not take the change to its list of menu bar apps".into());
            }
            Ok(())
        }
    }

    /// The running programs whose icons go as soon as an allow-list is held, whatever it says: (bundle id, name).
    pub fn gone_with_a_list() -> Vec<(Option<String>, String)> {
        let Ok(entries) = Os.read() else { return vec![] };
        let icons = entries.iter().filter(|e| e.allowed).flat_map(|e| &e.icons);
        let programs: Vec<&String> = icons.filter_map(|i| if let Place::Path(path) = &i.place { Some(path) } else { None }).collect();
        running().into_iter().filter(|(path, ..)| programs.contains(&path)).map(|(_, id, name)| (id, name)).collect()
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub struct Os;
    impl List for Os {
        fn read(&self) -> Result<Vec<Entry>, String> {
            Err("only macOS has a switch for each menu bar app".into())
        }
        fn flip(&self, _: &[Flip]) -> Result<(), String> {
            Err("only macOS has a switch for each menu bar app".into())
        }
    }
    pub fn gone_with_a_list() -> Vec<(Option<String>, String)> {
        vec![]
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
        reads: Cell<usize>,
        writes: Cell<usize>,
    }

    impl List for Mac {
        fn read(&self) -> Result<Vec<Entry>, String> {
            self.reads.set(self.reads.get() + 1);
            if self.unreadable.get() {
                return Err("unreadable".into());
            }
            Ok(entries(self.listed.borrow().clone(), &self.running.borrow(), &mut self.seen.borrow_mut()))
        }
        fn flip(&self, flips: &[Flip]) -> Result<(), String> {
            self.writes.set(self.writes.get() + 1);
            if self.refuses.get() {
                return Err("refused".into());
            }
            for (place, allowed, icons) in self.listed.borrow_mut().iter_mut() {
                if let Some(f) = flips.iter().find(|f| f.place == *place) {
                    self.draw(icons, f.on);
                    *allowed = f.on;
                    icons.extend(f.add.clone().map(Place::Bundle));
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
        match id {
            Some(id) if BY_ID.iter().any(|folder| path.starts_with(folder)) => Place::Bundle(id.into()),
            _ => Place::Path(path.into()),
        }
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
            let own = listed.iter().position(|(place, ..)| Some(place) == id.map(|id| Place::Bundle(id.into())).as_ref());
            match own.or_else(|| listed.iter().position(|(place, ..)| *place == by)) {
                // The icon it finds missing under its own name is not added, any other takes the place of what is there.
                Some(at) if icon != listed[at].0 => listed[at].2 = vec![icon],
                Some(_) => {}
                None => listed.push((by, true, vec![icon])),
            }
            // An icon that appears is hidden when it is behind a switch that is off.
            listed.iter().for_each(|(_, on, icons)| {
                if !on {
                    self.draw(icons, false)
                }
            });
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
        let mut left = hold_in(mac, ledger, &ids(off)).unwrap();
        if !left.soon.is_empty() {
            left = hold_in(mac, ledger, &ids(off)).unwrap();
        }
        assert!(left.soon.is_empty(), "one repair is enough");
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
        for _ in 0..REPAIRS {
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
        assert!(ledger.off.is_empty());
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
    fn an_app_whose_icon_macos_lost_outside_applications_is_left_to_the_allow_list() {
        let mac = Mac::with(&["b"]);
        let (old, new) = (program("/Users/x/old", "a"), program("/Users/x/new", "a"));
        mac.start(&old, Some("a"));
        mac.running.borrow_mut().last_mut().unwrap().0 = new;
        assert_eq!(hide(&mac, &mut Ledger::default(), &["a"]).1, ["a"]);
        assert_eq!(mac.writes.get(), 0);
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
        assert!(hold_in(&mac, &mut ledger, &ids(&[])).is_err());
        assert_eq!(ledger.off.len(), 1, "a is still off, so it is still noted");
        assert!(hold_in(&mac, &mut ledger, &ids(&["a", "b"])).is_err());
        mac.refuses.set(false);
        hide(&mac, &mut ledger, &[]);
        assert_eq!(mac.shown(), ["a", "b"]);
        assert!(ledger.off.is_empty());
        mac.unreadable.set(true);
        assert!(hold_in(&mac, &mut ledger, &ids(&["a"])).is_err(), "the caller has to hide it another way");
    }

    #[test]
    fn without_a_note_nothing_goes_but_everything_comes_back() {
        let mac = Mac::with(&["a", "b"]);
        let mut ledger = Ledger::default();
        hide(&mac, &mut ledger, &["a"]);
        // From here on the note cannot be written: a full disk, a folder that is gone.
        ledger.file = Some(std::env::temp_dir().join("topframe-no-such-folder").join("off.json"));
        assert!(hold_in(&mac, &mut ledger, &ids(&["b"])).is_err(), "the caller has to know");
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
