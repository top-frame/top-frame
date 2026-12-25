//! Top Frame's own items that open a menu on a click: your Shortcuts by folder, the people with an account on this
//! Mac, and with `hide.reveal_as` "list" the hidden icons under the chevron. macOS wants the menu before the click, so the last list is shown and read again for the next time.

use crate::ping::lock;
use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Mutex,
};
use tauri::{
    menu::{IconMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Wry,
};

pub const SHORTCUTS: &str = "shortcuts";
pub const USERS: &str = "users";
/// The chevron when it lists the hidden icons instead of bringing them back.
const HIDDEN: &str = crate::bar::CHEVRON;
/// Menu id of a hidden icon: this and its icon id.
pub const ICON: &str = "hidden-icon:";
/// Menu ids: `run-shortcut:NAME`, `switch-user:SHORT NAME`, and `switch-user:` for the login window.
const RUN: &str = "run-shortcut:";
const SWITCH: &str = "switch-user:";
/// One menu shows no more than this; the rest is a click away in the Shortcuts app.
const MOST: usize = 200;

/// (title of the submenu or empty, [(id, title)]).
type Group = (String, Vec<(String, String)>);

static SHORTCUT_LIST: Mutex<Vec<Group>> = Mutex::new(Vec::new());
static USER_LIST: Mutex<Vec<Group>> = Mutex::new(Vec::new());

/// A hidden icon: id, name and picture (PNG).
#[derive(Clone, PartialEq)]
pub struct Hidden {
    pub id: String,
    pub name: String,
    pub png: Option<std::sync::Arc<[u8]>>,
    /// In Always Hidden: these sit in a submenu.
    pub always: bool,
}
static HIDDEN_LIST: Mutex<Vec<Hidden>> = Mutex::new(Vec::new());
static AS_LIST: AtomicBool = AtomicBool::new(false);

/// Whether the chevron opens the list (`hide.reveal_as`). Hiding, and so the chevron, is for macOS.
#[cfg(target_os = "macos")]
pub fn chevron_lists(on: bool) {
    AS_LIST.store(on, Relaxed);
}

pub fn has(module: &str) -> bool {
    matches!(module, SHORTCUTS | USERS) || module == HIDDEN && AS_LIST.load(Relaxed)
}

/// Pictures of apps, read once per run: a menu is made again each time the pointer comes near.
pub fn picture(bundle: &str) -> Option<std::sync::Arc<[u8]>> {
    static SEEN: Mutex<std::collections::BTreeMap<String, Option<std::sync::Arc<[u8]>>>> = Mutex::new(std::collections::BTreeMap::new());
    if let Some(p) = lock(&SEEN).get(bundle) {
        return p.clone();
    }
    let png = crate::extras::app_icon(bundle, 36).map(|(_, png)| png.into());
    lock(&SEEN).insert(bundle.to_string(), png.clone());
    png
}

fn hidden_menu(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let list = lock(&HIDDEN_LIST).clone();
    if list.is_empty() {
        menu.append(&MenuItem::with_id(app, "none", "Nothing is hidden", false, None::<&str>)?)?;
    }
    let row = |h: &Hidden| {
        let icon = h.png.as_ref().and_then(|p| tauri::image::Image::from_bytes(p).ok());
        IconMenuItem::with_id(app, format!("{ICON}{}", h.id), &h.name, true, icon, None::<&str>)
    };
    list.iter().filter(|h| !h.always).try_for_each(|h| menu.append(&row(h)?))?;
    if list.iter().any(|h| h.always) {
        let fold = Submenu::new(app, "Always Hidden", true)?;
        list.iter().filter(|h| h.always).try_for_each(|h| fold.append(&row(h)?))?;
        menu.append(&fold)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "hide", "Reveal on the Menu Bar", true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "reveal_all", "Reveal Everything", true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?)
}

/// The menu as last read. Main thread.
pub fn menu(app: &AppHandle, module: &str) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    if module == HIDDEN {
        hidden_menu(app, &menu)?;
        return Ok(menu);
    }
    let list = lock(if module == USERS { &USER_LIST } else { &SHORTCUT_LIST }).clone();
    for (title, items) in &list {
        let made = items.iter().map(|(id, t)| MenuItem::with_id(app, id, t, true, None::<&str>)).collect::<tauri::Result<Vec<_>>>()?;
        if title.is_empty() {
            made.iter().try_for_each(|i| menu.append(i))?;
        } else {
            let sub = Submenu::new(app, title, true)?;
            made.iter().try_for_each(|i| sub.append(i))?;
            menu.append(&sub)?;
        }
    }
    if !list.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    if module == USERS {
        menu.append(&MenuItem::with_id(app, SWITCH, "Login Window…", true, None::<&str>)?)?;
        menu.append(&MenuItem::with_id(app, "lock-screen", "Lock Screen", true, None::<&str>)?)?;
    } else {
        menu.append(&MenuItem::with_id(app, "folder-app:com.apple.shortcuts", "Open Shortcuts", true, None::<&str>)?)?;
    }
    Ok(menu)
}

/// Runs what a click in one of these menus stands for; false for any other id.
pub fn run(id: &str) -> bool {
    if let Some(name) = id.strip_prefix(RUN) {
        crate::extras::run_shortcut(name);
    } else if let Some(name) = id.strip_prefix(SWITCH) {
        crate::extras::switch_user(name);
    } else if id == "lock-screen" {
        crate::extras::lock_screen();
    } else {
        return false;
    }
    true
}

/// Takes the icons that are hidden now. True when that changes the menu.
pub fn hidden(list: Vec<Hidden>) -> bool {
    let mut old = lock(&HIDDEN_LIST);
    let differs = *old != list;
    *old = list;
    differs
}

/// Reads the list again in the background; `changed` runs when it differs from the one shown.
pub fn read(module: &str, changed: impl FnOnce() + Send + 'static) {
    static BUSY: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
    let users = module == USERS;
    let busy = &BUSY[usize::from(users)];
    if busy.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let new = if users { read_users() } else { read_shortcuts() };
        let old = if users { &USER_LIST } else { &SHORTCUT_LIST };
        // No answer keeps the last list.
        let differs = new.is_some_and(|new| {
            let mut old = lock(old);
            let differs = *old != new;
            *old = new;
            differs
        });
        busy.store(false, Relaxed);
        if differs {
            changed();
        }
    });
}

fn ask(program: &str, args: &[&str]) -> Option<String> {
    crate::tools::run_timeout(program, args, 10)
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && l.chars().count() <= 200).map(str::to_string).collect()
}

fn read_shortcuts() -> Option<Vec<Group>> {
    let all = lines(&ask("/usr/bin/shortcuts", &["list"])?);
    let folders = lines(&ask("/usr/bin/shortcuts", &["list", "--folders"]).unwrap_or_default());
    let named: Vec<(String, Vec<String>)> = folders
        .into_iter()
        .take(30)
        .filter_map(|f| {
            let inside = lines(&ask("/usr/bin/shortcuts", &["list", "--folder-name", &f])?);
            Some((f, inside))
        })
        .collect();
    Some(by_folder(all, named))
}

/// Folders first, then what is in none of them.
fn by_folder(all: Vec<String>, folders: Vec<(String, Vec<String>)>) -> Vec<Group> {
    let item = |n: &String| (format!("{RUN}{n}"), n.clone());
    let loose: Vec<_> = all.iter().filter(|n| !folders.iter().any(|(_, inside)| inside.contains(n))).take(MOST).map(item).collect();
    let mut out: Vec<Group> = folders
        .iter()
        .filter(|(_, inside)| !inside.is_empty())
        .map(|(f, inside)| (f.clone(), inside.iter().take(MOST).map(item).collect()))
        .collect();
    if !loose.is_empty() {
        out.push((String::new(), loose));
    }
    out
}

fn read_users() -> Option<Vec<Group>> {
    let ids = ask("/usr/bin/dscl", &[".", "-list", "/Users", "UniqueID"])?;
    let names = ask("/usr/bin/dscl", &[".", "-list", "/Users", "RealName"]).unwrap_or_default();
    Some(people(&ids, &names, &std::env::var("USER").unwrap_or_default()))
}

/// Accounts of people: macOS numbers them from 501, its own ones below 500 or with a leading underscore.
fn people(ids: &str, names: &str, me: &str) -> Vec<Group> {
    let pair = |l: &str| l.split_once(char::is_whitespace).map(|(a, b)| (a.to_string(), b.trim().to_string()));
    let names: Vec<(String, String)> = names.lines().filter_map(pair).collect();
    let mut all: Vec<(String, String)> = ids
        .lines()
        .filter_map(pair)
        .filter(|(short, id)| short != me && !short.starts_with('_') && id.parse::<u32>().is_ok_and(|n| (501..60_000).contains(&n)))
        .map(|(short, _)| {
            let real = names.iter().find(|(s, real)| *s == short && !real.is_empty()).map_or(short.clone(), |(_, r)| r.clone());
            (format!("{SWITCH}{short}"), real)
        })
        .collect();
    all.sort_by_key(|(_, name)| name.to_lowercase());
    if all.is_empty() {
        vec![]
    } else {
        vec![(String::new(), all)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_listed_by_folder() {
        let all = ["Focus", "Lights off", "Timer"].map(String::from).to_vec();
        let folders = vec![("Home".to_string(), vec!["Lights off".to_string()]), ("Empty".to_string(), vec![])];
        assert_eq!(
            by_folder(all, folders),
            [
                ("Home".to_string(), vec![("run-shortcut:Lights off".to_string(), "Lights off".to_string())]),
                (String::new(), vec![("run-shortcut:Focus".into(), "Focus".into()), ("run-shortcut:Timer".into(), "Timer".into())]),
            ]
        );
        assert!(by_folder(vec![], vec![]).is_empty());
    }

    #[test]
    fn only_people_are_offered_and_not_yourself() {
        let ids = "_spotlight  89\ndaemon  1\nnobody  -2\nada  501\nbo   502\nzoe 503\n";
        let names = "_spotlight  Spotlight\nada  Ada L\nbo Bo\n";
        assert_eq!(
            people(ids, names, "ada"),
            [(String::new(), vec![("switch-user:bo".to_string(), "Bo".to_string()), ("switch-user:zoe".to_string(), "zoe".to_string())])]
        );
        assert!(people("ada 501", "", "ada").is_empty(), "nobody else: only the login window is left");
    }

    #[test]
    fn other_menu_ids_are_left_alone() {
        assert!(!run("open") && !run("mode:gaming"));
        assert!(has("users") && has("shortcuts") && !has("lock"));
    }

    #[test]
    fn the_list_of_hidden_icons_is_renewed_only_when_it_changes() {
        let one = Hidden { id: "com.a".into(), name: "A".into(), png: None, always: false };
        assert!(hidden(vec![one.clone()]));
        assert!(!hidden(vec![one.clone()]), "the same again needs no new menu");
        assert!(hidden(vec![one.clone(), Hidden { id: "sys:6".into(), name: "Wi-Fi".into(), png: None, always: true }]));
        assert!(hidden(vec![]));
        assert!(!has(HIDDEN), "a click on the chevron reveals unless you chose the list");
    }
}
