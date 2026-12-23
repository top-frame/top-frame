//! Windows and Linux stand-in for `mach` (the macOS host counters). Returning `None` here makes the
//! sampler read CPU and memory from sysinfo, the same path it already uses when the Mach counters
//! are not there. Per-interface byte counts come from sysinfo's network list.
#![allow(dead_code)]

use sysinfo::Networks;

pub type Ticks = Vec<[u32; 4]>;

#[derive(Default, Clone, Debug)]
pub struct CpuLoad {
    pub user: f32,
    pub system: f32,
    pub idle: f32,
    pub cores: Vec<f32>,
}

pub fn load_between(_prev: &Ticks, _cur: &Ticks) -> CpuLoad {
    CpuLoad::default()
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Breakdown {
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub cached: u64,
    pub free: u64,
}

impl Breakdown {
    pub fn used(&self) -> u64 {
        self.app + self.wired + self.compressed
    }
}

pub fn cpu_ticks() -> Option<Ticks> {
    None
}

pub fn memory() -> Option<Breakdown> {
    None
}

pub fn perf_cores() -> (u32, u32) {
    (0, 0)
}

pub fn core_names() -> Option<&'static [String; 2]> {
    None
}

/// Bytes moved by the kept interfaces since the last call. The first call only primes the
/// counters, so traffic from before Top Frame started is not counted.
#[derive(Default)]
pub struct NetBytes {
    networks: Option<Networks>,
    prev: Option<(u64, u64)>,
    /// Per-interface split; not tracked off macOS, so always empty.
    pub per_iface: Vec<(String, u64, u64)>,
}

/// Pages per second through the compressor and swap; macOS only, so always zero here.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Paging {
    pub compress: f64,
    pub decompress: f64,
    pub swap_in: f64,
    pub swap_out: f64,
}

impl Paging {
    pub fn between(_: &Breakdown, _: &Breakdown, _: f64) -> Self {
        Self::default()
    }
}

impl NetBytes {
    pub fn delta(&mut self, keep: fn(&str) -> bool) -> (u64, u64) {
        if self.networks.is_none() {
            self.networks = Networks::new_with_refreshed_list().ok();
        }
        let Some(nets) = self.networks.as_mut() else { return (0, 0) };
        nets.refresh(false);
        let (mut rx, mut tx) = (0u64, 0u64);
        for (name, data) in nets.iter() {
            if keep(&name.to_string_lossy()) {
                rx += data.total_received();
                tx += data.total_transmitted();
            }
        }
        let out = match self.prev {
            Some((prx, ptx)) => (rx.saturating_sub(prx), tx.saturating_sub(ptx)),
            None => (0, 0),
        };
        self.prev = Some((rx, tx));
        out
    }
}
