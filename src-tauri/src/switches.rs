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
//! documented, so only an `isAllowed` that is already there is ever changed, and a list that looks different is
//! left alone.
//!
//! The switches outlive Top Frame, unlike an allow-list. So every app it switches off is written to a file
//! first, and switched on again when Top Frame quits or, after a crash, when it starts the next time.

use crate::ping::lock;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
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

/// One app of macOS's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub place: Place,
    /// Its bundle id. For an app macOS names by path it is known once the app was seen running.
    pub id: Option<String>,
    pub allowed: bool,
    /// Its programs whose icons macOS knows by path: no allow-list keeps those.
    pub programs: Vec<String>,
}

/// An app Top Frame switched off.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Off {
    place: Place,
    id: String,
}

/// macOS's list of menu bar apps. The real one is `imp::Os`; tests use a fake.
trait List {
    fn read(&self) -> Result<Vec<Entry>, String>;
    /// Puts the switches of these apps on or off.
    fn flip(&self, flips: &[(Place, bool)]) -> Result<(), String>;
}

/// The apps Top Frame has switched off, and the file that remembers them.
#[derive(Default)]
struct Ledger {
    off: Vec<Off>,
    file: Option<PathBuf>,
}

impl Ledger {
    fn load(file: &Path) -> Self {
        let off = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { off, file: Some(file.to_path_buf()) }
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

/// What to flip so that, of the apps Top Frame may touch, exactly those in `off` are off, and which apps it has
/// switched off then. An app that was off without Top Frame (switched off in System Settings) is left alone and
/// never switched on again here.
fn plan(entries: &[Entry], off: &HashSet<String>, ours: &[Off]) -> (Vec<(Place, bool)>, Vec<Off>) {
    let (mut flips, mut after) = (vec![], vec![]);
    for e in entries {
        let mine = ours.iter().any(|o| o.place == e.place);
        match e.id.as_ref().filter(|id| off.contains(*id)) {
            Some(id) => {
                if e.allowed {
                    flips.push((e.place.clone(), false));
                }
                if e.allowed || mine {
                    after.push(Off { place: e.place.clone(), id: id.clone() });
                }
            }
            None if mine && !e.allowed => flips.push((e.place.clone(), true)),
            None => {}
        }
    }
    (flips, after)
}

/// Switches off the apps in `off` and switches on again what was off because of Top Frame and is not in `off`.
/// Returns the ids of `off` that macOS does not list: it lists an app once that app has shown an icon.
fn hold_in(list: &impl List, ledger: &mut Ledger, off: &HashSet<String>) -> Result<Vec<String>, String> {
    // Nothing to switch off and nothing to bring back: macOS is not asked at all.
    if off.is_empty() && ledger.off.is_empty() {
        return Ok(vec![]);
    }
    let mut entries = list.read()?;
    for e in entries.iter_mut().filter(|e| e.id.is_none()) {
        e.id = ledger.off.iter().find(|o| o.place == e.place).map(|o| o.id.clone());
    }
    let (mut flips, mut after) = plan(&entries, off, &ledger.off);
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
            flips.retain(|(_, on)| *on);
            after.retain(|o| !new.contains(o));
        }
    }
    if !flips.is_empty() {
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
    Ok(off.iter().filter(|id| !entries.iter().any(|e| e.id.as_ref() == Some(id))).cloned().collect())
}

static LEDGER: Mutex<Ledger> = Mutex::new(Ledger { off: Vec::new(), file: None });

/// Reads what an earlier run left switched off (after a crash; quitting switches everything on). Call once at
/// start, before anything is hidden.
pub fn init(file: &Path) {
    *lock(&LEDGER) = Ledger::load(file);
}

/// See `hold_in`.
pub fn hold(off: &HashSet<String>) -> Result<Vec<String>, String> {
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
        collections::BTreeMap,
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

    /// The apps of the list, each a dictionary with a switch. The locations between them are skipped.
    fn apps(list: &CFType) -> Result<Vec<CFType>, String> {
        let apps: Vec<CFType> = items(list).ok_or(UNKNOWN)?.into_iter().filter(|n| get(n, "isAllowed").is_some()).collect();
        if apps.is_empty() {
            return Err(UNKNOWN.into());
        }
        Ok(apps)
    }

    fn entry(app: &CFType) -> Option<Entry> {
        let place = place(&get(app, "location")?)?;
        let programs = get(app, "menuItemLocations").as_ref().and_then(items).unwrap_or_default();
        Some(Entry {
            id: match &place {
                Place::Bundle(id) => Some(id.clone()),
                Place::Path(_) => None,
            },
            allowed: get(app, "isAllowed")?.downcast::<CFBoolean>()?.into(),
            programs: programs.iter().filter_map(self::place).filter_map(|p| if let Place::Path(p) = p { Some(p) } else { None }).collect(),
            place,
        })
    }

    /// (path of the program, bundle id, name) of the running apps.
    fn running() -> Vec<(String, Option<String>, String)> {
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
            /// Bundle ids by the path of the program, for apps seen running since start.
            static SEEN: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
            let mut entries: Vec<Entry> = apps(&raw()?.0)?.iter().filter_map(entry).collect();
            if entries.iter().any(|e| e.id.is_none()) {
                let mut seen = lock(&SEEN);
                seen.extend(running().into_iter().filter_map(|(path, id, _)| Some((path, id?))));
                for e in entries.iter_mut() {
                    if let (None, Place::Path(path)) = (&e.id, &e.place) {
                        e.id = seen.get(path).cloned();
                    }
                }
            }
            Ok(entries)
        }

        fn flip(&self, flips: &[(Place, bool)]) -> Result<(), String> {
            let (_, set, synchronize) = calls().ok_or("this macOS does not let its list of menu bar apps be changed")?;
            let (list, format) = raw()?;
            for app in apps(&list)? {
                let Some(at) = get(&app, "location").as_ref().and_then(place) else { continue };
                let Some((_, on)) = flips.iter().find(|(place, _)| *place == at) else { continue };
                // SAFETY: `get` found keys in it, so it is a dictionary, and `raw` asked for ones that can be changed.
                let mut app = unsafe { CFMutableDictionary::<CFString, CFType>::wrap_under_get_rule(app.as_CFTypeRef() as *mut _) };
                app.set(CFString::from_static_string("isAllowed"), CFBoolean::from(*on).as_CFType());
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
            let wrong = flips.iter().any(|(place, on)| now.iter().any(|e| e.place == *place && e.allowed != *on));
            if !saved || wrong {
                return Err("macOS did not take the change to its list of menu bar apps".into());
            }
            Ok(())
        }
    }

    /// The running programs whose icons go as soon as an allow-list is held, whatever it says: (bundle id, name).
    pub fn gone_with_a_list() -> Vec<(Option<String>, String)> {
        let Ok(entries) = Os.read() else { return vec![] };
        let programs: Vec<&String> = entries.iter().filter(|e| e.allowed).flat_map(|e| &e.programs).collect();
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
        fn flip(&self, _: &[(Place, bool)]) -> Result<(), String> {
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

    /// A list that works like macOS's, and can fail like it.
    #[derive(Default)]
    struct Fake {
        entries: RefCell<Vec<Entry>>,
        unreadable: Cell<bool>,
        refuses: Cell<bool>,
        reads: Cell<usize>,
        writes: Cell<usize>,
    }

    impl List for Fake {
        fn read(&self) -> Result<Vec<Entry>, String> {
            self.reads.set(self.reads.get() + 1);
            if self.unreadable.get() {
                return Err("unreadable".into());
            }
            Ok(self.entries.borrow().clone())
        }
        fn flip(&self, flips: &[(Place, bool)]) -> Result<(), String> {
            self.writes.set(self.writes.get() + 1);
            if self.refuses.get() {
                return Err("refused".into());
            }
            for e in self.entries.borrow_mut().iter_mut() {
                if let Some((_, on)) = flips.iter().find(|(p, _)| *p == e.place) {
                    e.allowed = *on;
                }
            }
            Ok(())
        }
    }

    fn by_id(id: &str) -> Entry {
        Entry { place: Place::Bundle(id.into()), id: Some(id.into()), allowed: true, programs: vec![] }
    }

    fn by_path(path: &str, id: Option<&str>) -> Entry {
        Entry { place: Place::Path(path.into()), id: id.map(Into::into), allowed: true, programs: vec![path.into()] }
    }

    fn mac(entries: Vec<Entry>) -> Fake {
        Fake { entries: RefCell::new(entries), ..Fake::default() }
    }

    fn ids(list: &[&str]) -> HashSet<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// The names of the apps whose icons show, in list order.
    fn shown(mac: &Fake) -> Vec<String> {
        let entries = mac.entries.borrow();
        entries.iter().filter(|e| e.allowed).map(|e| e.id.clone().unwrap_or_else(|| format!("{:?}", e.place))).collect()
    }

    #[test]
    fn one_pick_hides_one_icon_and_no_other() {
        let mac = mac(vec![by_id("a"), by_id("b"), by_path("/opt/tool/c", None), by_path("/Users/x/D.app/Contents/MacOS/D", Some("d"))]);
        let mut ledger = Ledger::default();
        assert_eq!(hold_in(&mac, &mut ledger, &ids(&["a"])), Ok(vec![]));
        assert_eq!(shown(&mac), ["b", "Path(\"/opt/tool/c\")", "d"], "only the pick went");
        assert_eq!(hold_in(&mac, &mut ledger, &ids(&["d"])), Ok(vec![]));
        assert_eq!(shown(&mac), ["a", "b", "Path(\"/opt/tool/c\")"], "an app outside Applications can be picked too, and a is back");
        assert_eq!(hold_in(&mac, &mut ledger, &ids(&[])), Ok(vec![]));
        assert_eq!(shown(&mac).len(), 4, "everything is back");
        assert!(ledger.off.is_empty());
    }

    #[test]
    fn an_app_switched_off_in_system_settings_stays_off() {
        let mut off = by_id("theirs");
        off.allowed = false;
        let mac = mac(vec![off, by_id("ours")]);
        let mut ledger = Ledger::default();
        hold_in(&mac, &mut ledger, &ids(&["theirs", "ours"])).unwrap();
        assert_eq!(
            ledger.off.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
            ["ours"],
            "only what Top Frame switched off is its to undo"
        );
        hold_in(&mac, &mut ledger, &ids(&[])).unwrap();
        assert_eq!(shown(&mac), ["ours"]);
    }

    #[test]
    fn nothing_is_asked_or_written_without_need() {
        let mac = mac(vec![by_id("a")]);
        let mut ledger = Ledger::default();
        hold_in(&mac, &mut ledger, &ids(&[])).unwrap();
        assert_eq!((mac.reads.get(), mac.writes.get()), (0, 0), "nothing picked: macOS is left alone");
        hold_in(&mac, &mut ledger, &ids(&["a"])).unwrap();
        hold_in(&mac, &mut ledger, &ids(&["a"])).unwrap();
        assert_eq!(mac.writes.get(), 1, "an icon that is off already is not switched again");
    }

    #[test]
    fn apps_macos_does_not_list_yet_are_named() {
        let mac = mac(vec![by_id("a")]);
        assert_eq!(hold_in(&mac, &mut Ledger::default(), &ids(&["later"])), Ok(vec!["later".to_string()]));
        assert_eq!(mac.writes.get(), 0);
    }

    #[test]
    fn a_crash_leaves_a_note_and_the_next_start_brings_the_icons_back() {
        let dir = std::env::temp_dir().join(format!("topframe-switches-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("off.json");
        let mac = mac(vec![by_id("a"), by_path("/tmp/B.app/Contents/MacOS/B", Some("b"))]);
        hold_in(&mac, &mut Ledger::load(&file), &ids(&["a", "b"])).unwrap();
        assert!(shown(&mac).is_empty());
        // Top Frame is killed. The next run does not know B: it is named by path and does not run now.
        mac.entries.borrow_mut()[1].id = None;
        let mut next = Ledger::load(&file);
        assert_eq!(next.off.len(), 2);
        assert_eq!(hold_in(&mac, &mut next, &ids(&["b"])), Ok(vec![]), "still known by the note");
        assert_eq!(shown(&mac), ["a"]);
        hold_in(&mac, &mut next, &ids(&[])).unwrap();
        assert_eq!(shown(&mac).len(), 2);
        assert!(!file.exists(), "nothing is off, so nothing is noted");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_refused_change_is_an_error_and_is_not_forgotten() {
        let mac = mac(vec![by_id("a"), by_id("b")]);
        let mut ledger = Ledger::default();
        hold_in(&mac, &mut ledger, &ids(&["a"])).unwrap();
        mac.refuses.set(true);
        assert!(hold_in(&mac, &mut ledger, &ids(&[])).is_err());
        assert_eq!(ledger.off.len(), 1, "a is still off, so it is still noted");
        assert!(hold_in(&mac, &mut ledger, &ids(&["a", "b"])).is_err());
        mac.refuses.set(false);
        hold_in(&mac, &mut ledger, &ids(&[])).unwrap();
        assert_eq!(shown(&mac), ["a", "b"]);
        assert!(ledger.off.is_empty());
        mac.unreadable.set(true);
        assert!(hold_in(&mac, &mut ledger, &ids(&["a"])).is_err(), "the caller has to hide it another way");
    }

    #[test]
    fn without_a_note_nothing_goes_but_everything_comes_back() {
        let mac = mac(vec![by_id("a"), by_id("b")]);
        let mut ledger = Ledger::default();
        hold_in(&mac, &mut ledger, &ids(&["a"])).unwrap();
        // From here on the note cannot be written: a full disk, a folder that is gone.
        ledger.file = Some(std::env::temp_dir().join("topframe-no-such-folder").join("off.json"));
        assert!(hold_in(&mac, &mut ledger, &ids(&["b"])).is_err(), "the caller has to know");
        assert_eq!(shown(&mac), ["a", "b"], "b was not switched off without a note, and a came back all the same");
        hold_in(&mac, &mut Ledger { file: None, ..Ledger::default() }, &ids(&["b"])).unwrap();
        ledger.off = vec![Off { place: Place::Bundle("b".into()), id: "b".into() }];
        assert_eq!(hold_in(&mac, &mut ledger, &ids(&[])), Ok(vec![]), "bringing icons back needs no note");
        assert_eq!(shown(&mac), ["a", "b"]);
    }

    #[test]
    fn an_app_gone_from_the_list_is_forgotten() {
        let mac = mac(vec![by_id("a"), by_id("b")]);
        let mut ledger = Ledger::default();
        hold_in(&mac, &mut ledger, &ids(&["a", "b"])).unwrap();
        mac.entries.borrow_mut().remove(0);
        hold_in(&mac, &mut ledger, &ids(&["a", "b"])).unwrap();
        assert_eq!(ledger.off.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["b"]);
    }

    #[test]
    fn an_icon_switched_on_behind_our_back_goes_off_again_when_hiding_is_applied() {
        let mac = mac(vec![by_id("a")]);
        let mut ledger = Ledger::default();
        hold_in(&mac, &mut ledger, &ids(&["a"])).unwrap();
        mac.entries.borrow_mut()[0].allowed = true;
        hold_in(&mac, &mut ledger, &ids(&["a"])).unwrap();
        assert!(shown(&mac).is_empty());
        assert_eq!(ledger.off.len(), 1);
    }
}
