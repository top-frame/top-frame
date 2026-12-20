//! Tiny IORegistry reader for what sysinfo does not cover: battery details and the
//! battery level of Bluetooth HID devices. macOS only.

use core_foundation::{
    base::{kCFAllocatorDefault, CFType, TCFType},
    boolean::CFBoolean,
    dictionary::{CFDictionary, CFDictionaryRef},
    number::CFNumber,
    string::CFString,
};
use io_kit_sys::{
    types::io_registry_entry_t, IOIteratorNext, IOObjectRelease, IORegistryEntryCreateCFProperty, IOServiceGetMatchingServices,
    IOServiceMatching,
};
use serde::Serialize;
use std::ffi::CStr;

/// One registry entry's properties, or a dictionary nested in one.
pub enum Props {
    Dict(CFDictionary<CFString, CFType>),
    Entry(io_registry_entry_t),
}

impl Props {
    /// Reading a key from the entry costs about 5 us; copying the whole property table (what
    /// `IORegistryEntryCreateCFProperties` does) costs 300 us for a battery and we read 15 keys.
    fn get(&self, key: &'static str) -> Option<CFType> {
        let key = CFString::from_static_string(key);
        match self {
            Props::Dict(d) => d.find(key).map(|v| v.clone()),
            Props::Entry(svc) => {
                // SAFETY: `svc` is a live registry entry; a non-null result follows the create rule.
                let v = unsafe { IORegistryEntryCreateCFProperty(*svc, key.as_concrete_TypeRef(), kCFAllocatorDefault, 0) };
                // SAFETY: just checked non-null.
                (!v.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(v) })
            }
        }
    }
    pub fn int(&self, key: &'static str) -> Option<i64> {
        self.get(key)?.downcast::<CFNumber>()?.to_i64()
    }
    pub fn flag(&self, key: &'static str) -> Option<bool> {
        self.get(key)?.downcast::<CFBoolean>().map(bool::from)
    }
    pub fn dict(&self, key: &'static str) -> Option<Props> {
        let d = self.get(key)?.downcast::<CFDictionary>()?;
        // SAFETY: re-typing a dictionary we just proved is one; the get rule retains it.
        Some(Props::Dict(unsafe { CFDictionary::<CFString, CFType>::wrap_under_get_rule(d.as_concrete_TypeRef()) }))
    }
    pub fn text(&self, key: &'static str) -> Option<String> {
        self.get(key)?.downcast::<CFString>().map(|s| s.to_string())
    }
}

/// Calls `f` with every registry entry of IOKit class `class`.
pub fn for_each(class: &CStr, mut f: impl FnMut(&Props)) {
    // SAFETY: plain IOKit calls; every object we obtain is released.
    unsafe {
        let matching = IOServiceMatching(class.as_ptr());
        if matching.is_null() {
            return;
        }
        let mut iter = 0;
        // Consumes the `matching` reference. 0 = default main port.
        if IOServiceGetMatchingServices(0, matching as CFDictionaryRef, &mut iter) != 0 {
            return;
        }
        loop {
            let svc = IOIteratorNext(iter);
            if svc == 0 {
                break;
            }
            f(&Props::Entry(svc));
            IOObjectRelease(svc);
        }
        IOObjectRelease(iter);
    }
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Battery {
    pub percent: f32,
    pub charging: bool,
    pub plugged: bool,
    pub full: bool,
    pub cycles: Option<u32>,
    /// Maximum capacity vs design capacity, percent.
    pub health: Option<f32>,
    pub temp_c: Option<f32>,
    /// Rated wattage of the connected charger.
    pub adapter_watts: Option<u32>,
    /// Absolute power flow in watts: `Voltage` times the current behind `amperage_ma`.
    pub watts: Option<f32>,
    pub minutes: Option<u32>,
    /// Battery current, mA. Positive = charging, negative = discharging.
    pub amperage_ma: Option<i32>,
    /// Plugged in AND not supplying the system from the battery (a charge-limited Mac can be
    /// "plugged in" while it deliberately discharges back to the limit).
    pub on_ac: bool,
    /// Pack capacities in mAh, and the rated cycle life when the pack reports it.
    pub design_mah: Option<u32>,
    /// The pack's rated voltage (`DesignVoltage`), millivolts. Absent on some Macs.
    pub design_mv: Option<u32>,
    pub design_cycles: Option<u32>,
    /// Controller energy counters: accumulated system energy (µWh), accumulated input power,
    /// and the batch count that says how much time those deltas cover.
    pub acc_energy: Option<u64>,
    pub acc_power: Option<u64>,
    pub acc_count: Option<u64>,
    /// Instantaneous system power in, mW.
    pub sys_mw: Option<u64>,
}

/// Bytes read and written since boot, summed over every block storage driver. Each driver is one
/// physical disk (an internal SSD, a USB drive, a Time Machine target), so no byte is counted twice.
/// `None` when no driver reports statistics.
pub fn disk_totals() -> Option<(u64, u64)> {
    let (mut read, mut written, mut disks) = (0u64, 0u64, 0u32);
    for_each(c"IOBlockStorageDriver", |d| {
        if let Some(st) = d.dict("Statistics") {
            read += st.int("Bytes (Read)").unwrap_or(0).max(0) as u64;
            written += st.int("Bytes (Write)").unwrap_or(0).max(0) as u64;
            disks += 1;
        }
    });
    (disks > 0).then_some((read, written))
}

pub const AC_DISCHARGE_MA: i32 = -100;
pub fn is_on_ac(plugged: bool, amperage_ma: i32) -> bool {
    plugged && amperage_ma > AC_DISCHARGE_MA
}

/// Seconds a charger must stay rated below the Mac's draw before the notice shows.
pub const DEFICIT_SECS: u64 = 300;

/// Tracks a charger rated below what the Mac draws, which drains the battery while plugged in.
#[derive(Default)]
pub struct Deficit {
    since: Option<u64>,
    sum_w: f64,
    n: u32,
}

impl Deficit {
    /// The rated watts and the average draw, once the deficit has lasted `DEFICIT_SECS`. An unknown
    /// rating or draw, or a draw within the rating, starts the count again.
    pub fn observe(&mut self, now: u64, rated: Option<u32>, draw_w: Option<f32>) -> Option<(u32, f32)> {
        let (Some(rated), Some(draw)) = (rated, draw_w) else {
            *self = Self::default();
            return None;
        };
        if draw <= rated as f32 {
            *self = Self::default();
            return None;
        }
        let since = *self.since.get_or_insert(now);
        self.sum_w += f64::from(draw);
        self.n += 1;
        (now.saturating_sub(since) >= DEFICIT_SECS).then(|| (rated, (self.sum_w / f64::from(self.n)) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deficit_needs_a_known_rating_and_a_sustained_draw() {
        let mut d = Deficit::default();
        assert_eq!(d.observe(0, None, Some(50.0)), None, "unknown wattage never shows");
        assert_eq!(d.observe(10, Some(30), Some(20.0)), None, "within the rating");
        assert_eq!(d.observe(100, Some(30), Some(45.0)), None);
        assert_eq!(d.observe(399, Some(30), Some(45.0)), None, "only 299 s below the rating");
        assert_eq!(d.observe(400, Some(30), Some(35.0)), Some((30, (125.0_f64 / 3.0) as f32)), "300 s, averaged over the run");
        assert_eq!(d.observe(401, Some(30), Some(20.0)), None, "back within the rating resets the run");
        assert_eq!(d.observe(402, None, Some(45.0)), None, "unknown wattage resets too");
        assert_eq!(d.observe(900, Some(30), Some(45.0)), None);
    }

    /// Manual check: `cargo test disk_totals_this_mac -- --ignored --nocapture`. Compare with Activity Monitor.
    #[test]
    #[ignore]
    fn disk_totals_this_mac() {
        let (read, written) = disk_totals().expect("no block storage driver with statistics");
        println!("read {read} bytes, written {written} bytes since boot");
    }

    #[test]
    fn ac_discharge_boundary_is_shared() {
        assert!(is_on_ac(true, -99));
        assert!(!is_on_ac(true, AC_DISCHARGE_MA));
        assert!(!is_on_ac(false, 500));
    }

    fn props(pairs: &[(&'static str, CFType)]) -> Props {
        let pairs: Vec<(CFString, CFType)> = pairs.iter().map(|(k, v)| (CFString::from_static_string(k), v.clone())).collect();
        Props::Dict(CFDictionary::from_CFType_pairs(&pairs))
    }
    fn num(v: i64) -> CFType {
        CFNumber::from(v).as_CFType()
    }
    fn flag(v: bool) -> CFType {
        CFBoolean::from(v).as_CFType()
    }
    fn nested(pairs: &[(&'static str, CFType)]) -> CFType {
        let Props::Dict(d) = props(pairs) else { unreachable!() };
        d.as_CFType()
    }

    #[test]
    fn battery_health_comes_from_the_nested_capacities() {
        let p = props(&[
            ("CurrentCapacity", num(50)),
            ("MaxCapacity", num(100)),
            ("BatteryData", nested(&[("DesignCapacity", num(5000)), ("AppleRawMaxCapacity", num(4500)), ("DesignVoltage", num(11400))])),
            ("TimeRemaining", num(65535)),
            ("Voltage", num(12000)),
            ("Amperage", num(-1000)),
            ("ExternalConnected", flag(false)),
        ]);
        let b = parse_battery(&p).unwrap();
        assert_eq!(b.percent, 50.0);
        assert_eq!(b.health, Some(90.0));
        assert_eq!(b.design_mah, Some(5000));
        assert_eq!(b.design_mv, Some(11400));
        assert_eq!(b.minutes, None, "65535 is the not-yet-known sentinel");
        assert_eq!(b.amperage_ma, Some(-1000));
        assert_eq!(b.watts, Some(12.0), "absolute value of 12 V times 1 A");
        assert!(!b.on_ac);
    }

    #[test]
    fn flat_battery_keys_and_instant_current_fallback() {
        let p = props(&[
            ("CurrentCapacity", num(80)),
            ("MaxCapacity", num(100)),
            ("DesignCapacity", num(6000)),
            ("AppleRawMaxCapacity", num(5400)),
            ("TimeRemaining", num(75)),
            ("Temperature", num(3050)),
            ("Voltage", num(12000)),
            ("InstantAmperage", num(0)),
            ("Amperage", num(500)),
            ("ExternalConnected", flag(true)),
            ("IsCharging", flag(true)),
        ]);
        let b = parse_battery(&p).unwrap();
        assert_eq!(b.health, Some(90.0));
        assert_eq!(b.minutes, Some(75));
        assert_eq!(b.temp_c, Some(30.5));
        assert_eq!(b.amperage_ma, Some(500), "a zero InstantAmperage falls back to Amperage");
        assert_eq!(b.watts, Some(6.0));
        assert!(b.on_ac && b.charging);
    }

    #[test]
    fn watts_and_milliamps_come_from_the_same_reading() {
        let p = props(&[("CurrentCapacity", num(50)), ("Voltage", num(12000)), ("InstantAmperage", num(-500)), ("Amperage", num(1000))]);
        let b = parse_battery(&p).unwrap();
        assert_eq!(b.amperage_ma, Some(-500));
        assert_eq!(b.watts, Some(6.0));
    }

    #[test]
    fn bluetooth_keeps_identically_named_devices_without_an_address() {
        let mut seen = vec![];
        assert!(is_new_device(&mut seen, None));
        assert!(is_new_device(&mut seen, None));
        assert!(is_new_device(&mut seen, Some("aa-bb".into())));
        assert!(!is_new_device(&mut seen, Some("aa-bb".into())), "the same address is one device");
    }
}

fn parse_battery(p: &Props) -> Option<Battery> {
    let cur = p.int("CurrentCapacity")?;
    let max = p.int("MaxCapacity").filter(|m| *m > 0).unwrap_or(100);
    // Capacities live in the nested `BatteryData` dictionary on Apple Silicon.
    let data = p.dict("BatteryData");
    let cap = |key: &'static str| data.as_ref().and_then(|d| d.int(key)).or_else(|| p.int(key)).filter(|v| *v > 0);
    let design = cap("DesignCapacity");
    // macOS "Maximum Capacity" is AppleRawMaxCapacity / DesignCapacity (Nominal reads ~2 pts high).
    let raw_max = cap("AppleRawMaxCapacity").or_else(|| cap("FullChargeCapacity")).or_else(|| cap("NominalChargeCapacity"));
    let minutes = p.int("TimeRemaining").filter(|m| (1..65535).contains(m)).map(|m| m as u32);
    // One current reading feeds both `amperage_ma` and `watts`, so they always describe the same flow.
    let amps = p.int("InstantAmperage").filter(|v| *v != 0).or_else(|| p.int("Amperage"));
    let ma = amps.unwrap_or(0) as i32;
    let watts = match (p.int("Voltage"), amps) {
        (Some(mv), Some(a)) => Some((mv as f64 * a as f64 / 1e6).abs() as f32),
        _ => None,
    };
    let tele = p.dict("PowerTelemetryData");
    let counter = |key: &'static str| tele.as_ref().and_then(|t| t.int(key)).and_then(|v| u64::try_from(v).ok());
    let plugged = p.flag("ExternalConnected").unwrap_or(false);
    Some(Battery {
        percent: (100.0 * cur as f32 / max as f32).clamp(0.0, 100.0),
        charging: p.flag("IsCharging").unwrap_or(false),
        plugged,
        full: p.flag("FullyCharged").unwrap_or(false),
        cycles: p.int("CycleCount").and_then(|c| u32::try_from(c).ok()),
        health: match (raw_max, design) {
            (Some(r), Some(d)) => Some((100.0 * r as f32 / d as f32).clamp(0.0, 100.0)),
            _ => None,
        },
        temp_c: p.int("Temperature").map(|t| t as f32 / 100.0).filter(|t| (-20.0..120.0).contains(t)),
        watts,
        adapter_watts: p.dict("AdapterDetails").and_then(|a| a.int("Watts")).and_then(|w| u32::try_from(w).ok()).filter(|w| *w > 0),
        minutes,
        amperage_ma: Some(ma),
        on_ac: is_on_ac(plugged, ma),
        design_mah: design.and_then(|v| u32::try_from(v).ok()),
        design_mv: data
            .as_ref()
            .and_then(|d| d.int("DesignVoltage"))
            .or_else(|| p.int("DesignVoltage"))
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v > 0),
        design_cycles: p.int("DesignCycleCount9C").and_then(|v| u32::try_from(v).ok()).filter(|v| *v > 0),
        acc_energy: counter("AccumulatedSystemEnergyConsumed"),
        acc_power: counter("AccumulatedSystemPowerIn"),
        acc_count: counter("SystemPowerInAccumulatorCount"),
        sys_mw: counter("SystemPowerIn"),
    })
}

pub fn battery() -> Option<Battery> {
    let mut out = None;
    for_each(c"AppleSmartBattery", |p| {
        if out.is_none() {
            out = parse_battery(p);
        }
    });
    out
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub name: String,
    pub percent: u32,
}

/// Whether a device with this Bluetooth address is new. Entries without an address are always
/// new: identical peripherals share a product name, so the name cannot tell them apart.
fn is_new_device(seen: &mut Vec<String>, address: Option<String>) -> bool {
    match address {
        Some(a) if seen.contains(&a) => false,
        Some(a) => {
            seen.push(a);
            true
        }
        None => true,
    }
}

/// Battery level of connected Apple/HID Bluetooth peripherals (keyboard, mouse, trackpad...).
pub fn bluetooth() -> Vec<Device> {
    let mut out: Vec<Device> = vec![];
    let mut seen = vec![];
    for_each(c"AppleDeviceManagementHIDEventService", |p| {
        let (Some(pct), Some(name)) = (p.int("BatteryPercent"), p.text("Product")) else { return };
        if (0..=100).contains(&pct) && is_new_device(&mut seen, p.text("DeviceAddress")) {
            out.push(Device { name, percent: pct as u32 });
        }
    });
    out
}
