//! Bluetooth and wireless accessories on Linux: battery levels from `/sys/class/power_supply` and the names
//! of the connected devices from `bluetoothctl`. Windows has no reader yet.

use crate::iokit::{Accessory, Device};
use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

fn text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Every accessory battery under a sysfs `power_supply` root: the kernel marks a mouse, a keyboard or a
/// headset with the scope `Device`, and names it in `model_name`.
fn batteries(root: &Path) -> Vec<Device> {
    let Ok(dir) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<Device> = dir
        .flatten()
        .filter_map(|e| {
            let dir = e.path();
            if text(&dir.join("scope")).as_deref() != Some("Device") || text(&dir.join("online")).as_deref() == Some("0") {
                return None;
            }
            Some(Device {
                id: e.file_name().to_string_lossy().into_owned(),
                name: text(&dir.join("model_name"))?,
                percent: text(&dir.join("capacity"))?.parse::<u32>().ok()?.min(100),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    out
}

pub fn devices() -> Vec<Device> {
    batteries(Path::new("/sys/class/power_supply"))
}

/// `bluetoothctl devices Connected`: `Device AA:BB:CC:DD:EE:FF The name`, one per line, between whatever
/// else the tool prints.
fn parse_connected(out: &str) -> Vec<String> {
    let name = |line: &str| {
        let (address, name) = line.trim().strip_prefix("Device ")?.split_once(' ')?;
        (address.len() == 17 && address.matches(':').count() == 5).then(|| name.trim().to_string()).filter(|n| !n.is_empty())
    };
    out.lines().filter_map(name).collect()
}

/// The connected devices, asked at most four times a minute: the keep-awake trigger wants them on every
/// tick. Where the tool is missing or gets no answer (no Bluetooth service), once in five minutes.
pub fn connected() -> Vec<Accessory> {
    static LAST: Mutex<Option<(Instant, Option<Vec<String>>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let keep = |names: &Option<Vec<String>>| Duration::from_secs(if names.is_some() { 15 } else { 300 });
    if last.as_ref().is_none_or(|(at, names)| at.elapsed() >= keep(names)) {
        let names = crate::tools::run_ok("bluetoothctl", &["devices", "Connected"], 2).map(|out| parse_connected(&out));
        *last = Some((Instant::now(), names));
    }
    let names = last.as_ref().and_then(|(_, names)| names.clone()).unwrap_or_default();
    names.into_iter().map(|name| Accessory { name, percent: None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessory_batteries_are_read_and_the_laptop_is_not_one() {
        let root = std::env::temp_dir().join(format!("topframe-bt-{}", std::process::id()));
        let supply = |name: &str, files: &[(&str, &str)]| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for (file, value) in files {
                std::fs::write(dir.join(file), format!("{value}\n")).unwrap();
            }
        };
        supply("BAT0", &[("type", "Battery"), ("capacity", "80"), ("model_name", "DELL 1VX1H93")]);
        supply("hidpp_battery_0", &[("scope", "Device"), ("capacity", "55"), ("model_name", "MX Master 3"), ("online", "1")]);
        supply("hidpp_battery_1", &[("scope", "Device"), ("capacity", "50"), ("model_name", "Switched off"), ("online", "0")]);
        supply("hid-aa:bb:cc:dd:ee:ff-battery", &[("scope", "Device"), ("capacity", "90"), ("model_name", "Keyboard K380")]);
        supply("hid-no-level", &[("scope", "Device"), ("model_name", "Unknown level")]);
        let got: Vec<(String, u32)> = batteries(&root).into_iter().map(|d| (d.name, d.percent)).collect();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(got, [("Keyboard K380".to_string(), 90), ("MX Master 3".to_string(), 55)]);
        assert!(batteries(&root).is_empty());
    }

    #[test]
    fn connected_device_names() {
        let out = "Device AC:80:0A:11:22:33 WH-1000XM4\nDevice D4:F5:47:44:55:66 Pixel Buds Pro\n[NEW] Controller 00:11\nDevice bad\n";
        assert_eq!(parse_connected(out), ["WH-1000XM4", "Pixel Buds Pro"]);
        assert!(parse_connected("").is_empty());
        assert!(parse_connected("No default controller available\n").is_empty());
    }
}
