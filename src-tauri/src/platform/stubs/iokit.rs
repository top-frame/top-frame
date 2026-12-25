//! Windows and Linux stand-in for `iokit` (the macOS IORegistry reader). Same types, so the shared
//! code compiles unchanged. The battery comes from the platform's own power API. Bluetooth devices
//! are read on Linux (see platform::bluetooth) and empty on Windows.
#![allow(dead_code)]

use serde::Serialize;

/// Same fields as the macOS reader fills. Values the platform does not report stay `None`.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Battery {
    pub percent: f32,
    pub charging: bool,
    pub plugged: bool,
    pub full: bool,
    pub cycles: Option<u32>,
    pub health: Option<f32>,
    pub temp_c: Option<f32>,
    pub adapter_watts: Option<u32>,
    pub watts: Option<f32>,
    pub minutes: Option<u32>,
    pub amperage_ma: Option<i32>,
    pub on_ac: bool,
    pub design_mah: Option<u32>,
    pub design_mv: Option<u32>,
    pub design_cycles: Option<u32>,
    pub acc_energy: Option<u64>,
    pub acc_power: Option<u64>,
    pub acc_count: Option<u64>,
    pub sys_mw: Option<u64>,
}

pub fn battery() -> Option<Battery> {
    crate::platform::power::battery()
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub percent: u32,
}

pub fn bluetooth() -> Vec<Device> {
    #[cfg(target_os = "linux")]
    return crate::platform::bluetooth::devices();
    #[cfg(not(target_os = "linux"))]
    Vec::new()
}

/// Same shape as the macOS reader's accessory: a connected audio device and its level, if any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accessory {
    pub name: String,
    pub percent: Option<u32>,
}

pub fn accessories() -> Vec<Accessory> {
    #[cfg(target_os = "linux")]
    return crate::platform::bluetooth::connected();
    #[cfg(not(target_os = "linux"))]
    Vec::new()
}

pub fn bluetooth_with_audio() -> Vec<Device> {
    bluetooth()
}

/// Whole-machine disk byte counters are an IOKit reading; elsewhere the startup-volume figures stand.
pub fn disk_totals() -> Option<(u64, u64)> {
    None
}

/// Charger-deficit tracking needs the adapter rating and system power, read on macOS only.
#[derive(Default)]
pub struct Deficit(());

impl Deficit {
    pub fn observe(&mut self, _now: u64, _rated: Option<u32>, _draw_w: Option<f32>) -> Option<(u32, f32)> {
        None
    }
}
