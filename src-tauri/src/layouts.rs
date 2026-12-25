use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use tauri::AppHandle;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Folder {
    pub name: String,
    pub style: String,
    pub symbol: String,
    pub peek_ms: u32,
    pub apps: Vec<String>,
    /// Optional global shortcut that opens this folder's menu, e.g. `Ctrl+Alt+Cmd+KeyN`. Empty = none.
    /// `Settings::sanitize` clears one that is invalid or repeats a `HOTKEYS` or folder shortcut.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hotkey: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Snapshot {
    pub bar: Vec<String>,
    pub visible: Vec<String>,
    pub always_hidden: Vec<String>,
    /// The Hidden section; snapshots saved before 2.1 have none and leave it as it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Vec<String>>,
}

impl Snapshot {
    pub fn capture(cfg: &Settings) -> Self {
        Self {
            bar: cfg.bar.clone(),
            visible: cfg.hide.visible.clone(),
            always_hidden: cfg.hide.always_hidden.clone(),
            hidden: Some(cfg.hide.hidden.clone()),
        }
    }

    pub fn apply(&self, cfg: &mut Settings) {
        cfg.bar.clone_from(&self.bar);
        cfg.hide.visible.clone_from(&self.visible);
        cfg.hide.always_hidden.clone_from(&self.always_hidden);
        if let Some(hidden) = &self.hidden {
            cfg.hide.hidden.clone_from(hidden);
        }
    }

    fn sanitize(&mut self) {
        self.bar.retain(|b| crate::settings::valid_module(b));
        self.bar.truncate(24);
        self.visible.retain(|b| crate::settings::valid_bundle_id(b));
        self.visible.truncate(200);
        self.always_hidden.retain(|b| crate::settings::valid_bundle_id(b) && !self.visible.contains(b));
        self.always_hidden.truncate(200);
        if let Some(hidden) = &mut self.hidden {
            hidden.retain(|b| crate::settings::valid_bundle_id(b) && !self.visible.contains(b) && !self.always_hidden.contains(b));
            hidden.truncate(200);
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Layouts {
    pub folders: Vec<Folder>,
    pub snapshots: BTreeMap<String, Snapshot>,
    pub internal: String,
    pub external: String,
    /// Layouts that switch by themselves: the first whose condition holds wins, before the display's.
    pub auto: Vec<crate::when::LayoutRule>,
}

fn valid_name(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 32 && s.chars().all(|c| !c.is_control())
}

impl Layouts {
    pub fn sanitize(&mut self) {
        let mut names = HashSet::new();
        let mut bundle_ids = HashSet::new();
        self.folders.iter_mut().for_each(|f| f.name = f.name.trim().to_owned());
        self.folders.retain(|f| valid_name(&f.name) && names.insert(f.name.to_lowercase()));
        self.folders.truncate(12);
        for f in &mut self.folders {
            if !matches!(f.style.as_str(), "symbol" | "count" | "dot" | "pill") {
                f.style = "pill".into();
            }
            f.symbol = f.symbol.chars().filter(|c| !c.is_control()).take(3).collect();
            if f.peek_ms > 0 {
                f.peek_ms = f.peek_ms.clamp(150, 800);
            }
            f.apps.truncate(100);
            if !crate::settings::valid_hotkey(&f.hotkey) {
                f.hotkey.clear();
            }
            f.apps.retain(|a| crate::settings::valid_bundle_id(a) && bundle_ids.insert(a.clone()));
        }
        self.snapshots.retain(|name, _| valid_name(name));
        while self.snapshots.len() > 24 {
            // The settings page refuses a 25th snapshot; this only runs for files written by hand or elsewhere.
            if let Some((name, _)) = self.snapshots.pop_last() {
                eprintln!("layouts: snapshot \"{name}\" dropped; only 24 are kept");
            }
        }
        self.snapshots.values_mut().for_each(Snapshot::sanitize);
        for name in [&mut self.internal, &mut self.external] {
            if !self.snapshots.contains_key(name) {
                name.clear();
            }
        }
        crate::when::sanitize_rules(&mut self.auto, |name| self.snapshots.contains_key(name));
    }

    /// The layout in use and who picked it: `hand`, `rule`, `display`, or the saved settings (empty name). A name
    /// whose snapshot is gone counts as no pick.
    pub fn pick(&self, by_hand: Option<&str>, auto: &str, external: bool) -> (&str, &'static str) {
        let display = if external { &self.external } else { &self.internal };
        [(by_hand.unwrap_or(""), "hand"), (auto, "rule"), (display, "display")]
            .into_iter()
            .find_map(|(name, by)| self.snapshots.get_key_value(name).map(|(name, _)| (name.as_str(), by)))
            .unwrap_or_default()
    }

    pub fn has_rule(&self) -> bool {
        !self.external.is_empty() || !self.internal.is_empty()
    }
}

/// The menu bar folders: one status item per folder, with an app preview on hover. AppKit only.
#[cfg(target_os = "macos")]
mod tray {
    use super::*;
    use crate::{
        hide,
        widget::{self, Part},
    };
    use objc2::{rc::Retained, MainThreadMarker};
    use objc2_app_kit::{NSImage, NSImageView, NSPopover, NSPopoverBehavior, NSTextField, NSView, NSViewController};
    use objc2_foundation::{NSData, NSPoint, NSRect, NSRectEdge, NSSize, NSString};
    use tauri::{
        image::Image,
        menu::{IconMenuItem, Menu, MenuItem},
        tray::{TrayIcon, TrayIconBuilder, TrayIconEvent},
    };

    thread_local! {
        static TRAYS: std::cell::RefCell<Vec<TrayIcon>> = const { std::cell::RefCell::new(Vec::new()) };
        static PEEK: std::cell::RefCell<Option<(String, Retained<NSPopover>)>> = const { std::cell::RefCell::new(None) };
    }

    #[derive(Clone)]
    struct PreviewRow {
        title: String,
        png: Option<Vec<u8>>,
    }

    fn close_preview(id: Option<&str>) {
        PEEK.with(|state| {
            let mut state = state.borrow_mut();
            if state.as_ref().is_some_and(|(key, _)| id.is_none_or(|id| key == id)) {
                if let Some((_, popover)) = state.take() {
                    popover.close();
                }
            }
        });
    }

    fn show_preview(tray: &TrayIcon, rows: Vec<PreviewRow>) {
        let id = tray.id().as_ref().to_owned();
        let _ = tray.with_inner_tray_icon(move |tray| {
            let (Some(mtm), Some(item)) = (MainThreadMarker::new(), tray.ns_status_item()) else { return };
            let Some(button) = item.button(mtm) else { return };
            if button.window().is_none() {
                return;
            }
            close_preview(None);
            let size = NSSize::new(224.0, rows.len() as f64 * 25.0 + 14.0);
            let frame = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
            let view = NSView::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::new(0.0, 0.0), size));
            for (i, row) in rows.into_iter().enumerate() {
                let y = size.height - 29.0 - i as f64 * 25.0;
                if let Some(image) = row.png.and_then(|png| {
                    use objc2::AnyThread;
                    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&png))
                }) {
                    let icon = NSImageView::initWithFrame(mtm.alloc(), frame(10.0, y + 3.0, 16.0, 16.0));
                    icon.setImage(Some(&image));
                    view.addSubview(&icon);
                }
                let label = NSTextField::labelWithString(&NSString::from_str(&row.title), mtm);
                label.setFrame(frame(34.0, y, 182.0, 21.0));
                view.addSubview(&label);
            }
            let controller = NSViewController::new(mtm);
            controller.setView(&view);
            let panel = NSPopover::new(mtm);
            panel.setBehavior(NSPopoverBehavior::ApplicationDefined);
            panel.setAnimates(false);
            panel.setContentSize(size);
            panel.setContentViewController(Some(&controller));
            panel.showRelativeToRect_ofView_preferredEdge(button.bounds(), &button, NSRectEdge::MinY);
            PEEK.with(|state| *state.borrow_mut() = Some((id, panel)));
        });
    }

    /// The folders whose status item macOS has not placed (see `bar::unplaced_modules`). Main thread only.
    pub fn unplaced() -> Vec<String> {
        let missing = |t: &&TrayIcon| !crate::bar::tray_placed(t);
        TRAYS.with(|trays| trays.borrow().iter().filter(missing).map(|t| t.id().as_ref().to_owned()).collect())
    }

    /// Menu items represent apps by bundle id. No private status-item handles cross this boundary.
    pub fn sync_tray(app: &AppHandle, config: &Layouts, show: bool) -> tauri::Result<()> {
        TRAYS.with(|trays| {
            let mut trays = trays.borrow_mut();
            close_preview(None);
            for tray in trays.drain(..) {
                app.remove_tray_by_id(tray.id());
            }
            if !show {
                return Ok(());
            }
            let names = hide::running_apps(false);
            for (i, folder) in config.folders.iter().enumerate() {
                let menu = Menu::new(app)?;
                menu.append(&MenuItem::new(app, &folder.name, false, None::<&str>)?)?;
                let mut preview = Vec::new();
                for id in &folder.apps {
                    let title = names.iter().find(|a| a.id == *id).map_or_else(|| id.rsplit('.').next().unwrap_or(id), |a| a.name.as_str());
                    let id_menu = format!("folder-app:{id}");
                    let png = crate::extras::app_icon(id, 16).map(|(_, png)| png);
                    let icon = png.as_ref().and_then(|bytes| Image::from_bytes(bytes).ok());
                    menu.append(&IconMenuItem::with_id(app, id_menu, title, true, icon, None::<&str>)?)?;
                    if preview.len() < 8 {
                        preview.push(PreviewRow { title: title.to_owned(), png });
                    }
                }
                let part = match folder.style.as_str() {
                    "symbol" => Part::Value {
                        text: if folder.symbol.is_empty() { "▤".into() } else { folder.symbol.clone() },
                        reserve: "".into(),
                    },
                    "count" => Part::Value { text: folder.apps.len().to_string(), reserve: "00".into() },
                    "dot" => Part::Status { lat: if folder.apps.is_empty() { 5 } else { 0 }, loss: 0 },
                    _ => Part::Value { text: folder.name.clone(), reserve: "".into() },
                };
                let img = widget::compose(&[part]);
                let builder =
                    TrayIconBuilder::with_id(format!("folder-{i}")).menu(&menu).show_menu_on_left_click(true).tooltip(&folder.name);
                let icon = Image::new_owned(img.rgba, img.w, img.h);
                let builder = if img.template { builder.icon_templated(icon) } else { builder.icon(icon) };
                let delay = folder.peek_ms;
                let generation = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
                let tray = builder
                    .on_tray_icon_event(move |tray, event| {
                        use std::sync::atomic::Ordering::Relaxed;
                        if delay == 0 || preview.is_empty() {
                            return;
                        }
                        match event {
                            TrayIconEvent::Enter { .. } => {
                                let key = generation.fetch_add(1, Relaxed) + 1;
                                let generation = generation.clone();
                                let tray = tray.clone();
                                let preview = preview.clone();
                                tauri::async_runtime::spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_millis(delay.into())).await;
                                    if generation.load(Relaxed) == key {
                                        show_preview(&tray, preview);
                                    }
                                });
                            }
                            TrayIconEvent::Leave { .. } | TrayIconEvent::Click { .. } => {
                                generation.fetch_add(1, Relaxed);
                                close_preview(Some(tray.id().as_ref()));
                            }
                            _ => {}
                        }
                    })
                    .build(app)?;
                trays.push(tray);
            }
            Ok(())
        })
    }
}

#[cfg(target_os = "macos")]
pub use tray::{sync_tray, unplaced};

#[cfg(not(target_os = "macos"))]
pub fn unplaced() -> Vec<String> {
    vec![]
}

/// Windows and Linux: folders are a macOS menu bar feature for now, so none are shown.
#[cfg(not(target_os = "macos"))]
pub fn sync_tray(_app: &AppHandle, _config: &Layouts, _show: bool) -> tauri::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_folder_per_app_and_snapshot_preserves_settings() {
        let mut cfg = Settings::default();
        let snapshot = Snapshot::capture(&cfg);
        cfg.bar.clear();
        cfg.layouts.folders = ["One", "Two"]
            .into_iter()
            .map(|name| Folder { name: name.into(), apps: vec!["com.apple.Safari".into()], ..Folder::default() })
            .collect();
        cfg.layouts.sanitize();
        assert!(cfg.layouts.folders[1].apps.is_empty());
        snapshot.apply(&mut cfg);
        assert!(!cfg.bar.is_empty());
        assert_eq!(cfg.layouts.folders.len(), 2);
    }

    #[test]
    fn the_snapshot_cap_drops_the_last_name_and_its_display_rule_follows() {
        let mut layouts = Layouts::default();
        for n in 0..25 {
            layouts.snapshots.insert(format!("n{n:02}"), Snapshot::default());
        }
        layouts.internal = "n00".into();
        layouts.external = "n24".into();
        layouts.sanitize();
        assert_eq!(layouts.snapshots.len(), 24);
        assert!(!layouts.snapshots.contains_key("n24"));
        // The kept rule survives; the rule that pointed at the dropped snapshot is cleared.
        assert_eq!(layouts.internal, "n00");
        assert!(layouts.external.is_empty());
    }

    #[test]
    fn the_hand_wins_over_a_rule_and_a_rule_over_the_display() {
        let mut l = Layouts { internal: "Mac".into(), external: "Desk".into(), ..Layouts::default() };
        for name in ["Mac", "Desk", "Work"] {
            l.snapshots.insert(name.into(), Snapshot::default());
        }
        assert_eq!(l.pick(Some("Mac"), "Work", true), ("Mac", "hand"));
        assert_eq!(l.pick(None, "Work", true), ("Work", "rule"));
        assert_eq!(l.pick(None, "", true), ("Desk", "display"));
        assert_eq!(l.pick(None, "", false), ("Mac", "display"));
        assert_eq!(l.pick(Some("Deleted"), "Deleted too", false), ("Mac", "display"), "a layout that is gone is no pick");
        assert_eq!(Layouts::default().pick(None, "", false), ("", ""));
    }

    #[test]
    fn a_rule_goes_with_its_layout() {
        let rule = |layout: &str| crate::when::LayoutRule { layout: layout.into(), ..Default::default() };
        let mut l = Layouts { auto: vec![rule("Work"), rule("Gone")], ..Layouts::default() };
        l.snapshots.insert("Work".into(), Snapshot::default());
        l.sanitize();
        assert_eq!(l.auto, [rule("Work")]);
    }
}
