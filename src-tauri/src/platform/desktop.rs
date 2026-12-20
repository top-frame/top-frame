//! Linux launcher icons. A launcher entry on Linux is a desktop entry id (`org.gnome.Calculator`):
//! its `<id>.desktop` file gives the `Name` and the `Icon`, and the icon is a PNG in the icon theme
//! (or pixmaps). SVG-only icons have no decoder here, so they give no icon.
#![cfg_attr(target_os = "macos", allow(dead_code))]

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The `Name` and `Icon` keys of the `[Desktop Entry]` group. Localized keys (`Name[de]`) and other
/// groups (`[Desktop Action ...]`) are skipped.
pub fn parse_desktop_entry(text: &str) -> (Option<String>, Option<String>) {
    let (mut name, mut icon) = (None, None);
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry {
            match line.split_once('=') {
                Some(("Name", v)) if name.is_none() => name = Some(v.trim().to_string()),
                Some(("Icon", v)) if icon.is_none() => icon = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }
    (name, icon)
}

/// Files that could hold icon `icon` at `px`, best first: the exact size, then the common launcher
/// sizes, in each icon-theme root, then pixmaps. An absolute `Icon=` path is the only candidate.
pub fn icon_candidates(icon: &str, px: usize, theme_roots: &[PathBuf]) -> Vec<PathBuf> {
    if icon.starts_with('/') {
        return vec![PathBuf::from(icon)];
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for size in [px, 64, 48, 128, 256] {
        for root in theme_roots {
            out.push(root.join("hicolor").join(format!("{size}x{size}")).join("apps").join(format!("{icon}.png")));
        }
    }
    out.push(PathBuf::from("/usr/share/pixmaps").join(format!("{icon}.png")));
    out
}

/// The bytes of `path` when they are a PNG.
fn read_png(path: &Path) -> Option<Vec<u8>> {
    let bytes = fs::read(path).ok()?;
    bytes.starts_with(b"\x89PNG").then_some(bytes)
}

/// The app's name and icon (PNG, about `px` square) for a desktop entry id, if it is installed.
pub fn app_icon(id: &str, px: usize) -> Option<(String, Vec<u8>)> {
    // The id names a file in the application folders: no paths, no parent folders.
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return None;
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut app_dirs: Vec<PathBuf> = home.iter().map(|h| h.join(".local/share/applications")).collect();
    app_dirs.extend(["/usr/share/applications", "/var/lib/flatpak/exports/share/applications"].map(PathBuf::from));
    let entry = app_dirs.iter().find_map(|d| fs::read_to_string(d.join(format!("{id}.desktop"))).ok())?;
    let (name, icon) = parse_desktop_entry(&entry);
    let mut roots: Vec<PathBuf> = home.iter().map(|h| h.join(".local/share/icons")).collect();
    roots.extend(["/usr/share/icons", "/var/lib/flatpak/exports/share/icons"].map(PathBuf::from));
    let png = icon_candidates(&icon?, px, &roots).iter().find_map(|p| read_png(p))?;
    Some((name.unwrap_or_else(|| id.to_string()), png))
}

#[cfg(test)]
mod tests {
    use super::{app_icon, icon_candidates, parse_desktop_entry};
    use std::{fs, path::PathBuf};

    #[test]
    fn reads_name_and_icon_from_the_entry_group_only() {
        let text = "[Desktop Entry]\nType=Application\nName=Calculator\nName[de]=Rechner\nIcon=org.gnome.Calculator\n\
                    [Desktop Action New]\nName=New window\nIcon=window-new\n";
        assert_eq!(parse_desktop_entry(text), (Some("Calculator".into()), Some("org.gnome.Calculator".into())));
        assert_eq!(parse_desktop_entry("[Desktop Action New]\nIcon=window-new\n"), (None, None));
    }

    #[test]
    fn icon_candidates_prefer_the_exact_size_then_the_launcher_sizes() {
        let roots = [PathBuf::from("/icons")];
        let got = icon_candidates("firefox", 36, &roots);
        assert_eq!(got[0], PathBuf::from("/icons/hicolor/36x36/apps/firefox.png"));
        assert_eq!(got[1], PathBuf::from("/icons/hicolor/64x64/apps/firefox.png"));
        assert_eq!(got[2], PathBuf::from("/icons/hicolor/48x48/apps/firefox.png"));
        assert_eq!(got.last().unwrap(), &PathBuf::from("/usr/share/pixmaps/firefox.png"));
        // An absolute path is the only candidate.
        assert_eq!(icon_candidates("/opt/app/icon.png", 36, &roots), vec![PathBuf::from("/opt/app/icon.png")]);
    }

    #[test]
    fn unsafe_or_unknown_ids_give_no_icon() {
        assert!(app_icon("", 32).is_none());
        assert!(app_icon("../../etc/passwd", 32).is_none());
        assert!(app_icon("a/b", 32).is_none());
        assert!(app_icon(".hidden", 32).is_none());
        assert!(app_icon("topframe.no-such-desktop-entry", 32).is_none());
    }

    #[test]
    fn only_png_bytes_are_an_icon() {
        let dir = std::env::temp_dir().join(format!("topframe-icon-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let svg = dir.join("svg.png");
        fs::write(&svg, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
        let png = dir.join("real.png");
        fs::write(&png, b"\x89PNG\r\n\x1a\nrest").unwrap();
        assert!(super::read_png(&svg).is_none());
        assert!(super::read_png(&png).is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
