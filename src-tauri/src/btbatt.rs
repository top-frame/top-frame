//! Bluetooth peripheral battery levels for the menu bar module and its popover, from
//! `system_profiler SPBluetoothDataType -json`. macOS only; nothing on other platforms.
//!
//! The probe is a ~1 s process, so it is run on the sampler thread at the module's own refresh
//! (default 60 s) and only while the module is shown or a window is open (`stats::Want::btbatt`).
//! Reading it writes nothing.
//!
//! This Mac's only paired peripherals are a 2.4 GHz dongle mouse and a disconnected pair of
//! AirPods, so a battery level cannot be captured here; the parser is written against the
//! keys `system_profiler` uses (`device_batteryLevel`, `device_batteryLevelMain`, `...Left`,
//! `...Right`, `...Case`) and takes the lowest one the device reports.

use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    /// Battery percent 0..=100, `None` when the device reports no battery at all.
    pub percent: Option<u32>,
    pub connected: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// The Bluetooth radio is on.
    pub on: bool,
    /// Connected devices first, then the paired ones that are not connected.
    pub devices: Vec<Device>,
}

impl Report {
    /// Lowest battery among connected devices that report one: the bar's default face.
    pub fn lowest(&self) -> Option<&Device> {
        self.devices.iter().filter(|d| d.connected && d.percent.is_some()).min_by_key(|d| d.percent)
    }

    /// The chosen device by exact name (even when it reports no battery, so "no battery" is
    /// honest), or the lowest connected one when `name` is empty or unknown.
    pub fn pick(&self, name: &str) -> Option<&Device> {
        if !name.is_empty() {
            if let Some(d) = self.devices.iter().find(|d| d.name == name) {
                return Some(d);
            }
        }
        self.lowest()
    }
}

/// A `device_batteryLevel*` value: `"86%"` or `86`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn battery_pct(v: &serde_json::Value) -> Option<u32> {
    let n = match v {
        serde_json::Value::Number(n) => n.as_u64()?,
        serde_json::Value::String(s) => s.trim().trim_end_matches('%').parse().ok()?,
        _ => return None,
    };
    (n <= 100).then_some(n as u32)
}

/// Devices in one `device_connected` / `device_not_connected` list (one single-key object each).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn list(entry: &serde_json::Value, key: &str, connected: bool, out: &mut Vec<Device>) {
    let Some(arr) = entry.get(key).and_then(|v| v.as_array()) else { return };
    for item in arr {
        let Some(props) = item.as_object().and_then(|o| o.iter().next()) else { continue };
        let (name, p) = props;
        let percent = p
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| k.starts_with("device_batteryLevel"))
            .filter_map(|(_, v)| battery_pct(v))
            .min();
        out.push(Device { name: name.clone(), percent, connected });
    }
}

/// Parses the JSON `system_profiler SPBluetoothDataType -json` prints. Unknown or missing fields
/// degrade to "no battery" / "radio off"; it never invents a value.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse(json: &str) -> Report {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Report::default() };
    let Some(entries) = v.get("SPBluetoothDataType").and_then(|v| v.as_array()) else { return Report::default() };
    let mut devices = Vec::new();
    let mut on = false;
    for e in entries {
        // `controller_state` is `attrib_on` / `attrib_off` (missing when the Mac has no radio).
        on |= e
            .get("controller_properties")
            .and_then(|c| c.get("controller_state"))
            .and_then(|s| s.as_str())
            .is_some_and(|s| s.ends_with("on"));
    }
    for e in entries {
        list(e, "device_connected", true, &mut devices);
    }
    for e in entries {
        list(e, "device_not_connected", false, &mut devices);
    }
    Report { on, devices }
}

/// One probe, time-bounded. `None` when `system_profiler` is missing, timed out or printed
/// something that is not the Bluetooth report.
#[cfg(target_os = "macos")]
pub fn read() -> Option<Report> {
    let out = crate::tools::run_timeout("/usr/sbin/system_profiler", &["SPBluetoothDataType", "-json"], 8)?;
    out.contains("SPBluetoothDataType").then(|| parse(&out))
}

#[cfg(not(target_os = "macos"))]
pub fn read() -> Option<Report> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real: `system_profiler SPBluetoothDataType -json` on this Mac (trimmed). The radio is on,
    /// but every paired device is a 2.4 GHz dongle mouse or the disconnected AirPods: no battery
    /// is reported, so nothing is invented.
    const REAL_DISCONNECTED: &str = r#"{
      "SPBluetoothDataType" : [
        {
          "controller_properties" : {
            "controller_address" : "80:47:15:D1:78:54",
            "controller_chipset" : "Apple N1",
            "controller_state" : "attrib_on"
          },
          "device_not_connected" : [
            { "Model O 2 Wireless" : { "device_address" : "D1:27:33:02:A4:00", "device_minorType" : "Mouse" } },
            { "Model O 2 Wireless" : { "device_address" : "D1:27:33:02:A6:00", "device_minorType" : "Mouse" } },
            { "Samuel’s AirPods Pro - Find My" : { "device_address" : "20:52:1D:32:D2:35", "device_minorType" : "Headphones" } }
          ]
        }
      ]
    }"#;

    #[test]
    fn parses_the_real_disconnected_sample() {
        let r = parse(REAL_DISCONNECTED);
        assert!(r.on, "controller_state attrib_on");
        assert_eq!(r.devices.len(), 3);
        assert!(r.devices.iter().all(|d| !d.connected && d.percent.is_none()));
        assert_eq!(r.lowest(), None, "nothing connected reports a battery");
        assert!(r.pick("Model O 2 Wireless").is_some());
    }

    /// The shape `system_profiler` prints once a peripheral connects and reports a level (AirPods
    /// expose one per bud and the case); no connected peripheral existed on the dev Mac to capture
    /// it, so this fixture follows the documented `device_batteryLevel*` keys.
    const CONNECTED: &str = r#"{
      "SPBluetoothDataType" : [
        {
          "controller_properties" : { "controller_state" : "attrib_on" },
          "device_connected" : [
            { "Magic Keyboard" : { "device_batteryLevel" : "86%" } },
            { "AirPods Pro" : { "device_batteryLevelLeft" : "72%", "device_batteryLevelRight" : "74%", "device_batteryLevelCase" : "95%" } },
            { "No Battery Pad" : { "device_minorType" : "Tablet" } }
          ],
          "device_not_connected" : [ { "Old Mouse" : { "device_minorType" : "Mouse" } } ]
        }
      ]
    }"#;

    #[test]
    fn lowest_skips_devices_without_a_battery_and_picks_the_chosen_one() {
        let r = parse(CONNECTED);
        assert_eq!(r.devices.len(), 4);
        assert_eq!(r.lowest().map(|d| (d.name.as_str(), d.percent)), Some(("AirPods Pro", Some(72))));
        assert_eq!(r.pick("").and_then(|d| d.percent), Some(72), "empty = lowest");
        assert_eq!(r.pick("Unknown").and_then(|d| d.percent), Some(72), "unknown = lowest");
        // A chosen device shows its own level, even when absent: no silent fall back to another.
        assert_eq!(r.pick("Magic Keyboard").and_then(|d| d.percent), Some(86));
        assert_eq!(r.pick("No Battery Pad").and_then(|d| d.percent), None, "chosen device with no battery");
        assert_eq!(r.pick("Old Mouse").map(|d| d.connected), Some(false));
    }

    #[test]
    fn degrades_on_junk_and_absent_radio() {
        assert_eq!(parse("not json"), Report::default());
        assert_eq!(parse("{}"), Report::default());
        assert_eq!(parse(r#"{"SPBluetoothDataType":[]}"#), Report { on: false, devices: vec![] });
        let off = parse(r#"{"SPBluetoothDataType":[{"controller_properties":{"controller_state":"attrib_off"}}]}"#);
        assert!(!off.on && off.devices.is_empty());
        assert_eq!(battery_pct(&serde_json::json!("101%")), None, "out of range is no reading");
        assert_eq!(battery_pct(&serde_json::json!(55)), Some(55));
    }
}
