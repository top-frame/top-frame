//! External displays on Windows and Linux, for the "While an external display is connected" keep-awake
//! trigger and the rules (macOS asks CoreGraphics).
//!
//! Linux lists its connectors in `/sys/class/drm` (`card1-HDMI-A-1/status`). Windows gives the active
//! display paths and the kind of plug behind each one through `QueryDisplayConfig`.
#![cfg_attr(target_os = "macos", allow(dead_code))]

/// Whether a DRM connector (`eDP-1`, `HDMI-A-1`) can hold an external display: not a laptop's own panel,
/// and not the write-back unit, which is no display at all.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn external_connector(name: &str) -> bool {
    !["eDP", "LVDS", "DSI", "DPI", "Writeback"].iter().any(|own| name.starts_with(own))
}

/// Connected external displays under a `/sys/class/drm` root.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn count_in(root: &std::path::Path) -> usize {
    let Ok(dir) = std::fs::read_dir(root) else { return 0 };
    dir.flatten()
        .filter(|e| {
            let name = e.file_name();
            // `card1-HDMI-A-1`: the card, then its connector. `card1` alone is the graphics card.
            let connector = name.to_str().and_then(|n| n.strip_prefix("card")?.split_once('-')).map(|(_, c)| c.to_string());
            connector.is_some_and(|c| external_connector(&c))
                && std::fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "connected")
        })
        .count()
}

#[cfg(target_os = "linux")]
pub fn external() -> usize {
    count_in(std::path::Path::new("/sys/class/drm"))
}

#[cfg(windows)]
pub fn external() -> usize {
    use windows_sys::Win32::Devices::Display::{
        GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
        DISPLAYCONFIG_PATH_INFO, QDC_ONLY_ACTIVE_PATHS,
    };
    let (mut paths, mut modes) = (0u32, 0u32);
    // SAFETY: two out-params.
    if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) } != 0 {
        return 0;
    }
    // SAFETY: plain C structs for which all zeros is valid.
    let (mut path, mut mode): (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>) =
        unsafe { (vec![std::mem::zeroed(); paths as usize], vec![std::mem::zeroed(); modes as usize]) };
    // SAFETY: both buffers hold as many entries as the counts say; the call lowers the counts to what it wrote.
    let failed = unsafe {
        QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), std::ptr::null_mut())
    };
    if failed != 0 {
        return 0;
    }
    path.iter()
        .take(paths as usize)
        .filter(|p| {
            !matches!(
                p.targetInfo.outputTechnology,
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                    | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                    | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                    | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
            )
        })
        .count()
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn external() -> usize {
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_laptop_panel_is_not_an_external_display() {
        let root = std::env::temp_dir().join(format!("topframe-drm-{}", std::process::id()));
        for (connector, status) in [
            ("card1-eDP-1", "connected"),
            ("card1-HDMI-A-1", "connected"),
            ("card1-DP-1", "disconnected"),
            ("card0-DP-2", "connected"),
            ("card1-Writeback-1", "unknown"),
        ] {
            let dir = root.join(connector);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("status"), format!("{status}\n")).unwrap();
        }
        std::fs::create_dir_all(root.join("card1")).unwrap();
        std::fs::create_dir_all(root.join("renderD128")).unwrap();
        assert_eq!(super::count_in(&root), 2);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(super::count_in(&root), 0);
    }

    #[test]
    fn this_machine_answers() {
        assert!(super::external() < 64);
    }
}
