//! Stats part: CPU, memory, GPU, disks, network, Wi-Fi, battery, sensors, Bluetooth, processes.
//!
//! Memory discipline: fixed-size ring buffers, selective sysinfo refreshes, and the heavy
//! parts (sensors, Wi-Fi, Bluetooth, process list) are only read while the UI is open.

use crate::{audio, btbatt, cycles, history, hotspot, mach, wifi::Wifi};
use serde::Serialize;
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use sysinfo::{
    Components, CpuRefreshKind, DiskRefreshKind, Disks, Gpus, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System,
};

use crate::iokit;

#[cfg(target_os = "macos")]
use crate::sensors::Reader as SensorReader;
#[cfg(not(target_os = "macos"))]
#[derive(Default)]
struct SensorReader(());
#[cfg(not(target_os = "macos"))]
impl SensorReader {
    fn read(&mut self, _: bool) -> Sensors {
        #[cfg(target_os = "linux")]
        let fans = crate::platform::hwmon::read_hwmon(std::path::Path::new("/sys/class/hwmon")).fans;
        #[cfg(not(target_os = "linux"))]
        let fans = Vec::new();
        Sensors { fans, ..Sensors::default() }
    }
    fn close(&mut self) {}
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Fan {
    pub rpm: f32,
    pub min: f32,
    pub max: f32,
}

/// One SMC or IOReport reading: (name, value) in watts, volts or amperes.
pub type Reading = (String, f32);

/// Fans, power rails and clocks (`sensors`), read only while shown.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Sensors {
    pub fans: Vec<Fan>,
    pub power: Vec<Reading>,
    pub voltage: Vec<Reading>,
    pub current: Vec<Reading>,
    /// Whole-Mac power draw (SMC "System Total"), watts.
    pub system_w: Option<f32>,
    /// Average clock per CPU cluster, MHz.
    pub cpu_mhz: Vec<Reading>,
    pub gpu_mhz: Option<f32>,
}

/// Samples kept per sparkline.
pub const HIST: usize = 90;

struct Ring {
    memory: [f32; HIST],
    times: [u64; HIST],
    next: usize,
    len: usize,
}

impl Default for Ring {
    fn default() -> Self {
        Self { memory: [0.0; HIST], times: [0; HIST], next: 0, len: 0 }
    }
}

impl Ring {
    fn push(&mut self, value: f32, when: u64) {
        self.memory[self.next] = value;
        self.times[self.next] = when;
        self.next = (self.next + 1) % HIST;
        self.len = (self.len + 1).min(HIST);
    }

    fn snapshot(&self, enabled: bool) -> Arc<[f32]> {
        if !enabled || self.len == 0 {
            return Arc::default();
        }
        let start = (self.next + HIST - self.len) % HIST;
        (0..self.len).map(|i| self.memory[(start + i) % HIST]).collect()
    }

    fn timestamps(&self, enabled: bool) -> Arc<[u64]> {
        if !enabled || self.len == 0 {
            return Arc::default();
        }
        let start = (self.next + HIST - self.len) % HIST;
        (0..self.len).map(|i| self.times[(start + i) % HIST]).collect()
    }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Iface {
    pub name: String,
    pub ips: Vec<String>,
    /// The interface's MTU (`ifa_data.ifi_mtu`), when the platform reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtu: Option<u32>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Temp {
    pub label: String,
    pub c: f32,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Vol {
    pub name: String,
    pub mount: String,
    pub used: u64,
    pub total: u64,
    pub removable: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct GpuDevice {
    pub name: Option<String>,
    pub usage: Option<f32>,
}

#[derive(Serialize, Clone, Default)]
pub struct Snapshot {
    pub host: String,
    pub os: String,
    pub uptime: u64,
    pub cpu: f32,
    pub cpu_user: f32,
    pub cpu_system: f32,
    pub cpu_idle: f32,
    /// Busy percent per logical core. Efficiency cores come first, then performance cores.
    pub cores: Vec<f32>,
    pub pcores: u32,
    pub ecores: u32,
    /// The names macOS gives these two groups, the faster one first. `None`: Performance and Efficiency.
    pub core_names: Option<&'static [String; 2]>,
    pub load: [f64; 3],
    pub cpu_hist: Arc<[f32]>,
    pub cpu_hist_times: Arc<[u64]>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub mem_app: u64,
    pub mem_wired: u64,
    pub mem_compressed: u64,
    pub mem_cached: u64,
    pub mem_free: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// 0 unknown, 1 normal, 2 warning, 3 critical.
    pub mem_pressure: u8,
    pub mem_hist: Arc<[f32]>,
    pub mem_hist_times: Arc<[u64]>,
    pub gpu: Option<f32>,
    pub gpu_name: Option<String>,
    pub gpu_hist: Arc<[f32]>,
    pub gpu_hist_times: Arc<[u64]>,
    pub disk_used: u64,
    pub disk_total: u64,
    pub disk_read: f64,
    pub disk_write: f64,
    /// Read and write bytes per second summed over every physical disk (macOS; `None` elsewhere).
    pub disk_read_all: Option<f64>,
    pub disk_write_all: Option<f64>,
    pub disks: Vec<Vol>,
    pub net_down: f64,
    pub net_up: f64,
    pub down_hist: Arc<[f32]>,
    pub down_hist_times: Arc<[u64]>,
    pub up_hist: Arc<[f32]>,
    pub up_hist_times: Arc<[u64]>,
    pub session_down: u64,
    pub session_up: u64,
    pub today_down: u64,
    pub today_up: u64,
    /// The monthly data plan, when one is set.
    pub plan: Option<crate::plan::Report>,
    /// Today's top apps by traffic (name, down, up); only while the dashboard is open.
    pub apps_today: Vec<(String, u64, u64)>,
    /// All apps' traffic today, so the dashboard can show what no app was seen for.
    pub apps_total: (u64, u64),
    pub ifaces: Vec<Iface>,
    pub wifi: Option<Wifi>,
    /// The phone Personal Hotspot the Mac's internet goes through, and what crossed it since it was seen.
    pub hotspot: Option<hotspot::Reading>,
    pub battery: Option<iokit::Battery>,
    /// Battery cycle count and modelled cycles saved on AC.
    pub cycles: Option<cycles::Report>,
    pub temps: Vec<Temp>,
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
    /// The hottest CPU-ish and GPU-ish sensor, with its label.
    pub cpu_temp_max: Option<Temp>,
    pub gpu_temp_max: Option<Temp>,
    /// Pages per second through the compressor and swap (macOS).
    pub paging: mach::Paging,
    /// Every GPU sysinfo reports; `gpu` above is the first of them.
    pub gpus: Vec<GpuDevice>,
    /// Download and upload bytes per second of each counted interface, by name.
    pub iface_rates: Vec<(String, f64, f64)>,
    /// "E" or "P" for each entry of `cores`. Empty when the cluster counts do not cover every core.
    pub core_clusters: Vec<&'static str>,
    /// Rated charger watts and the average draw, once the charger has been short for five minutes.
    pub charger_deficit: Option<(u32, f32)>,
    pub bluetooth: Vec<iokit::Device>,
    /// Bluetooth peripheral batteries for the `btbatt` module: `None` until the first read and
    /// whenever the module is off (`stats::Want::btbatt`).
    pub btbatt: Option<btbatt::Report>,
    /// Default audio output for the `audio` module: `None` when unavailable or off.
    pub audio: Option<audio::Output>,
    /// Fans, power, voltage, current, clocks.
    pub sensors: Option<Sensors>,
    /// `NSProcessInfo.thermalState`: 0 nominal .. 3 critical (2+ means macOS slows the Mac).
    pub thermal: u8,
    /// macOS Low Power Mode is on.
    pub low_power: bool,
    /// A VPN tunnel with an IPv4 address: (interface, address).
    pub vpn: Option<(String, String)>,
}

/// Bytes per second between two readings of (read, written) byte counters taken `secs` apart. A
/// counter that went back (a disk swapped out, or a reset) counts as no traffic.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn rate_between(prev: (u64, u64), cur: (u64, u64), secs: f64) -> (f64, f64) {
    let secs = secs.max(0.05);
    (cur.0.saturating_sub(prev.0) as f64 / secs, cur.1.saturating_sub(prev.1) as f64 / secs)
}

/// What the caller needs this tick. Anything not asked for is not read.
#[derive(Default)]
pub struct Want {
    pub gpu: bool,
    pub charts: [bool; 5],
    pub quiet: bool,
    pub battery: bool,
    /// Bluetooth peripheral battery levels for low-battery notifications.
    pub bluetooth: bool,
    pub temps: bool,
    /// Wi-Fi name, for the keep-awake network trigger.
    pub wifi: bool,
    /// UI is open: also read per-core load, interfaces, Wi-Fi, sensors and Bluetooth.
    pub detail: bool,
    /// Count traffic per app (`netapps`).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub net_apps: bool,
    /// Fans, power and clocks for a menu bar item (the dashboard reads them anyway).
    pub sensors: bool,
    /// Disk space for the Disk module or the free-space alert. Reading it asks macOS's
    /// purgeable-space service (CacheDelete), so it is skipped when nothing shows it.
    pub disk: bool,
    /// One disk I/O rate sample for the system DVR; does not read purgeable-space data.
    pub disk_io: bool,
    /// Network interfaces (and so the VPN state) for the VPN alert.
    pub ifaces: bool,
    /// Bluetooth peripheral batteries for the `btbatt` module; `btbatt_s` is its refresh.
    pub btbatt: bool,
    pub btbatt_s: u32,
    /// Default audio output for the `audio` module; `audio_s` is its refresh.
    pub audio: bool,
    pub audio_s: u32,
    /// Phone Personal Hotspot traffic and the Mac's drain while on it (the `hotspot` module).
    pub hotspot: bool,
    /// The monthly data plan. With one, traffic is counted in the quiet modes too.
    pub plan: crate::plan::DataPlan,
    /// An automation rule watches the network speed, so it is measured in the quiet modes too.
    pub traffic: bool,
    /// The Mac was on a phone's hotspot or a metered Wi-Fi at the last tick.
    pub metered: bool,
}

/// Seconds before a failed usage save is tried again.
const USAGE_RETRY_SECS: u64 = 30;

/// Whether the usage file is due a save: at once on a new day, at a failed save's retry time,
/// otherwise five minutes after the last successful save.
fn usage_save_due(new_day: bool, retry: Option<Instant>, saved: Instant, now: Instant) -> bool {
    new_day
        || match retry {
            Some(at) => now >= at,
            None => now.saturating_duration_since(saved).as_secs() >= 300,
        }
}

/// A reading that starts a program and takes a second or more. It is made on its own thread: a tick
/// takes the last answer and never waits for the next one.
struct Slow<T>(Arc<Mutex<SlowState<T>>>);

struct SlowState<T> {
    value: Option<T>,
    /// When the last reading ended.
    at: Option<Instant>,
    busy: bool,
}

impl<T> Default for Slow<T> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(SlowState { value: None, at: None, busy: false })))
    }
}

impl<T: Clone + PartialEq + Send + 'static> Slow<T> {
    /// The last answer. Starts the next reading once that one is `every` old, and wakes the calling
    /// thread when it brings something new. A reading that fails keeps the last answer.
    fn latest(&self, every: std::time::Duration, read: fn() -> Option<T>) -> Option<T> {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !s.busy && s.at.is_none_or(|at| at.elapsed() >= every) {
            let (state, caller) = (Arc::clone(&self.0), std::thread::current());
            let started = std::thread::Builder::new().name("bw-reader".into()).spawn(move || {
                let value = crate::platform::proc::autorelease(read);
                let news = {
                    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                    (s.at, s.busy) = (Some(Instant::now()), false);
                    let news = value.is_some() && s.value != value;
                    if news {
                        s.value = value;
                    }
                    news
                };
                if news {
                    caller.unpark();
                }
            });
            s.busy = started.is_ok();
        }
        s.value.clone()
    }
}

/// How long what a reading needs is kept while nothing asks for it: the recordings ask every ten seconds.
const KEEP_UNUSED: std::time::Duration = std::time::Duration::from_secs(60);

pub struct Sampler {
    sys: System,
    net_bytes: mach::NetBytes,
    net_quiet: bool,
    disks: Disks,
    gpus: Option<Gpus>,
    host: String,
    os: String,
    last: Instant,
    n: u64,
    cpu_h: Ring,
    mem_h: Ring,
    gpu_h: Ring,
    down_h: Ring,
    up_h: Ring,
    disk: (u64, u64),
    disk_io: (f64, f64),
    /// The startup disk's byte totals at the last look, and when that was. Without one there is no rate
    /// yet: the first totals are everything since the Mac started.
    disk_io_last: Option<((u64, u64), Instant)>,
    /// All physical disks: the last rate, and the last byte totals with when they were read.
    disk_all: Option<(f64, f64)>,
    disk_all_last: Option<((u64, u64), Instant)>,
    /// Whether the last battery reading was on the adapter, and the energy snapshot kept since it
    /// came off.
    /// Last memory read and when it was taken, for the paging rates.
    vm_prev: Option<(Instant, mach::Breakdown)>,
    deficit: iokit::Deficit,
    /// The previous tick read the details (dashboard open).
    detail: bool,
    vols: Vec<Vol>,
    ticks: Option<mach::Ticks>,
    /// Read every 5th detail tick; the ones between reuse it instead of showing none.
    bt: Vec<iokit::Device>,
    bt_at: Option<Instant>,
    /// The Bluetooth module's own reading.
    btbatt: Slow<btbatt::Report>,
    /// Default audio output and its last-read time.
    audio: Option<audio::Output>,
    audio_at: Option<Instant>,
    load: mach::CpuLoad,
    perf: (u32, u32),
    session: (u64, u64),
    usage: history::Usage,
    usage_path: PathBuf,
    /// Latest in-memory totals for a synchronous graceful-shutdown checkpoint.
    usage_checkpoint: Option<Arc<Mutex<history::Usage>>>,
    usage_saved: Instant,
    usage_published: Instant,
    /// Set after a failed save: the next attempt comes at this time instead of after five minutes.
    usage_retry: Option<Instant>,
    batt: Option<iokit::Battery>,
    cycles: cycles::Shared,
    temps: Vec<Temp>,
    /// Sensor list, kept between ticks: enumerating it is far dearer than refreshing it.
    comps: Option<Components>,
    /// When the temperatures were read, and when the sensor and GPU lists were last wanted.
    temps_at: Instant,
    comps_used: Instant,
    gpus_used: Instant,
    /// When the fan and power sensors were last wanted: opening them again costs several times one reading.
    sensors_used: Instant,
    /// Last Wi-Fi reading: about 4 ms each, for a name and signal that change slowly.
    wifi: Option<Wifi>,
    hotspot: hotspot::Tracker,
    sensors: SensorReader,
    /// The last sensor reading and whether it was taken with `detail`: one IOReport sample plus
    /// ~20 SMC round trips, so the dashboard's 1 s tick reuses it between refreshes.
    sensors_cache: Option<Sensors>,
    sensors_detail: bool,
    #[cfg(target_os = "macos")]
    net_apps: crate::netapps::Tracker,
    #[cfg(target_os = "macos")]
    net_apps_at: Option<Instant>,
    /// Interface bytes since the last per-app reading.
    #[cfg(target_os = "macos")]
    net_apps_bytes: u64,
    #[cfg(target_os = "macos")]
    quota_monitor: crate::netapps::QuotaMonitor,
}

#[cfg(target_os = "macos")]
fn mem_pressure() -> u8 {
    let mut v: libc::c_int = 0;
    let mut len = std::mem::size_of::<libc::c_int>();
    // SAFETY: valid NUL-terminated name and a correctly sized out buffer.
    let r = unsafe {
        libc::sysctlbyname(
            c"kern.memorystatus_vm_pressure_level".as_ptr(),
            (&mut v as *mut libc::c_int).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    match (r, v) {
        (0, 1) => 1,
        (0, 2) => 2,
        (0, 4) => 3,
        _ => 0,
    }
}
#[cfg(not(target_os = "macos"))]
fn mem_pressure() -> u8 {
    0
}

/// Interfaces that carry real traffic. Summing VPN/tunnel/bridge interfaces would count
/// the same bytes twice.
#[cfg(target_os = "macos")]
fn counts_for_traffic(name: &str) -> bool {
    name.starts_with("en") || name.starts_with("pdp_ip") || name.starts_with("eth") || name.starts_with("wl")
}

/// VPN and tunnel adapters. Traffic sent through one is counted again on the NIC that carries it.
#[cfg(any(test, not(target_os = "macos")))]
fn is_tunnel(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["tun", "tap", "wg", "tailscale", "ipsec", "wireguard"].iter().any(|p| lower.starts_with(p))
}

/// Every interface but loopback, the virtual bridges (Docker, WSL, Hyper-V switches) and VPN
/// tunnels, which would count the same bytes a second time.
#[cfg(not(target_os = "macos"))]
fn counts_for_traffic(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !(lower == "lo"
        || lower.contains("loopback")
        || lower.starts_with("docker")
        || lower.starts_with("veth")
        || lower.starts_with("br-")
        || lower.starts_with("virbr")
        || lower.contains("vethernet")
        || is_tunnel(name))
}

fn is_link_local(a: &std::net::IpAddr) -> bool {
    match a {
        std::net::IpAddr::V4(v) => v.is_link_local(),
        std::net::IpAddr::V6(v) => (v.segments()[0] & 0xffc0) == 0xfe80,
    }
}

/// Interfaces with an address worth showing, read with `getifaddrs`.
#[cfg(target_os = "macos")]
pub fn ifaces() -> Vec<Iface> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let mut out: Vec<Iface> = vec![];
    // Every interface's MTU, taken from whichever entry carries `if_data`.
    let mut mtus: Vec<(String, u32)> = vec![];
    let mut head = std::ptr::null_mut();
    // SAFETY: the list is only read until `freeifaddrs`; `sa_family` identifies each sockaddr,
    // and on macOS AF_LINK entries associate `ifa_data` with `libc::if_data`.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return out;
        }
        let mut p = head;
        while !p.is_null() {
            let a = &*p;
            p = a.ifa_next;
            if a.ifa_addr.is_null() {
                continue;
            }
            let family = (*a.ifa_addr).sa_family as libc::c_int;
            // `ifa_data` is only a `struct if_data` for AF_LINK entries. Read the typed MTU
            // field only after checking the address family; the IPv4/IPv6 entries may carry
            // unrelated data pointers (or none at all).
            if family == libc::AF_LINK && !a.ifa_data.is_null() {
                let data = &*a.ifa_data.cast::<libc::if_data>();
                let mtu = data.ifi_mtu;
                // Borrowed until kept: this loop runs every tick over every address entry.
                let iname = std::ffi::CStr::from_ptr(a.ifa_name).to_string_lossy();
                if mtu > 0 && mtu <= 65_535 && !mtus.iter().any(|(n, _)| n.as_str() == iname.as_ref()) {
                    mtus.push((iname.into_owned(), mtu));
                }
            }
            let ip = match family {
                libc::AF_INET => IpAddr::V4(Ipv4Addr::from(
                    std::ptr::read_unaligned(a.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr.to_ne_bytes(),
                )),
                libc::AF_INET6 => {
                    IpAddr::V6(Ipv6Addr::from(std::ptr::read_unaligned(a.ifa_addr.cast::<libc::sockaddr_in6>()).sin6_addr.s6_addr))
                }
                _ => continue,
            };
            if ip.is_loopback() || is_link_local(&ip) {
                continue;
            }
            let (name, ip) = (std::ffi::CStr::from_ptr(a.ifa_name).to_string_lossy(), ip.to_string());
            let mtu = mtus.iter().find(|(n, _)| n.as_str() == name.as_ref()).map(|(_, m)| *m);
            match out.iter_mut().find(|i| i.name == name) {
                Some(i) => {
                    if !i.ips.contains(&ip) {
                        i.ips.push(ip);
                    }
                    i.mtu = i.mtu.or(mtu);
                }
                None => out.push(Iface { name: name.into_owned(), ips: vec![ip], mtu }),
            }
        }
        // The AF_LINK entry can come after the address entry, so fill in what was not known yet.
        for i in out.iter_mut() {
            if i.mtu.is_none() {
                let found = mtus.iter().find(|(n, _)| n == &i.name).map(|(_, m)| *m);
                i.mtu = found;
            }
        }
        libc::freeifaddrs(head);
    }
    out
}

/// Windows and Linux: names and addresses from sysinfo, filtered the way the macOS list is.
#[cfg(not(target_os = "macos"))]
pub fn ifaces() -> Vec<Iface> {
    let Ok(nets) = sysinfo::Networks::new_with_refreshed_list() else {
        return vec![];
    };
    nets.iter()
        .filter_map(|(name, d)| {
            let ips: Vec<String> =
                d.ip_networks().iter().map(|n| n.addr).filter(|a| !a.is_loopback() && !is_link_local(a)).map(|a| a.to_string()).collect();
            (!ips.is_empty()).then(|| Iface {
                name: name.to_string_lossy().into_owned(),
                ips,
                mtu: Some(d.mtu() as u32).filter(|m| *m > 0),
            })
        })
        .collect()
}

fn same_volume_mount(existing: &Vol, mount: &str) -> bool {
    existing.mount == mount
        || matches!(mount, "/" | "/System/Volumes/Data") && matches!(existing.mount.as_str(), "/" | "/System/Volumes/Data")
}

/// The startup volume's name as macOS reports it; "Macintosh HD" only when that name is empty.
#[cfg(any(target_os = "macos", test))]
fn startup_name(root: &str) -> String {
    if root.is_empty() {
        "Macintosh HD".to_string()
    } else {
        root.to_string()
    }
}

/// The disk the system starts from: the writable half of the macOS pair where there is one, `/`
/// elsewhere, and the system drive on Windows (`C:\\`).
fn startup_disk(disks: &Disks) -> Option<&sysinfo::Disk> {
    let at = |mount: &Path| disks.iter().find(|d| d.mount_point() == mount);
    if cfg!(windows) {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        return at(Path::new(&format!("{drive}\\"))).or_else(|| disks.iter().next());
    }
    at(Path::new("/System/Volumes/Data")).or_else(|| at(Path::new("/")))
}

/// What a volume is called off macOS. Linux names the device (`/dev/nvme0n1p2`), so the folder it is
/// mounted at says more; Windows gives the label, often empty and often the same for two drives.
#[cfg(any(not(target_os = "macos"), test))]
fn volume_name(label: &str, mount: &str, windows: bool) -> String {
    if windows {
        let drive = mount.trim_end_matches('\\');
        return if label.is_empty() { drive.to_string() } else { format!("{label} ({drive})") };
    }
    match mount.rsplit('/').find(|part| !part.is_empty()) {
        Some(folder) => folder.to_string(),
        None => "System".to_string(),
    }
}

/// The Linux boot partitions, and a device that is already listed: a btrfs system mounts one at `/`
/// and at `/home`, and a bind mount repeats the one it shows.
#[cfg(any(target_os = "linux", test))]
fn linux_plumbing(device: &str, mount: &str, listed: &[(String, String)]) -> bool {
    let boot = ["/boot", "/efi"].iter().any(|at| mount == *at || mount.strip_prefix(at).is_some_and(|rest| rest.starts_with('/')));
    boot || device.starts_with("/dev/") && listed.iter().any(|(d, m)| d == device && m != mount)
}

fn volumes(disks: &Disks) -> Vec<Vol> {
    let mut out: Vec<Vol> = vec![];
    #[cfg(target_os = "macos")]
    let root = disks.iter().find(|d| d.mount_point() == Path::new("/")).map(|d| d.name().to_string_lossy().into_owned());
    #[cfg(target_os = "macos")]
    let startup = startup_name(&root.unwrap_or_default());
    #[cfg(target_os = "linux")]
    let mut listed: Vec<(String, String)> =
        startup_disk(disks).map(|d| (d.name().to_string_lossy().into_owned(), "/".to_string())).into_iter().collect();
    for d in disks.iter() {
        let mount = d.mount_point().to_string_lossy().into_owned();
        // Hide the macOS system plumbing (VM, Preboot, snapshots, firmlinked duplicates of `/`).
        let plumbing = mount.starts_with("/System/Volumes/") && mount != "/System/Volumes/Data";
        if plumbing || mount.starts_with("/private") || d.total_space() == 0 {
            continue;
        }
        let label = d.name().to_string_lossy().into_owned();
        #[cfg(target_os = "linux")]
        {
            if linux_plumbing(&label, &mount, &listed) {
                continue;
            }
            listed.push((label.clone(), mount.clone()));
        }
        #[cfg(target_os = "macos")]
        let mut name = if mount == "/System/Volumes/Data" || mount == "/" { startup.clone() } else { label };
        #[cfg(not(target_os = "macos"))]
        let mut name = volume_name(&label, &mount, cfg!(windows));
        if name.is_empty() {
            name.clone_from(&mount);
        }
        // Mount paths distinguish two real volumes even when both are named "Untitled" and
        // report the same capacity. Only collapse duplicate reports of the same mount.
        if out.iter().any(|v| same_volume_mount(v, &mount)) {
            continue;
        }
        out.push(Vol {
            name,
            mount,
            used: d.total_space().saturating_sub(d.available_space()),
            total: d.total_space(),
            removable: d.is_removable(),
        });
    }
    out
}

impl Sampler {
    #[cfg(test)]
    pub fn new(usage_path: &Path) -> Self {
        Self::build(usage_path, None)
    }

    pub fn new_with_checkpoint(usage_path: &Path, checkpoint: Arc<Mutex<history::Usage>>) -> Self {
        Self::build(usage_path, Some(checkpoint))
    }

    fn publish_usage_checkpoint(&self) {
        if let Some(checkpoint) = &self.usage_checkpoint {
            *checkpoint.lock().unwrap_or_else(|e| e.into_inner()) = self.usage.clone();
        }
    }

    fn build(usage_path: &Path, usage_checkpoint: Option<Arc<Mutex<history::Usage>>>) -> Self {
        let kind = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_usage())
            .with_memory(MemoryRefreshKind::nothing().with_ram().with_swap());
        let sys = System::new_with_specifics(kind).expect("sysinfo System");
        let disks = Disks::new().expect("sysinfo Disks");
        // Read once so the first tick counts from now, as sysinfo's own first read did.
        let mut net_bytes = mach::NetBytes::default();
        net_bytes.delta(counts_for_traffic);
        let usage = history::Usage::load(usage_path);
        if let Some(checkpoint) = usage_checkpoint.as_ref() {
            *checkpoint.lock().unwrap_or_else(|e| e.into_inner()) = usage.clone();
        }
        Self {
            sys,
            net_bytes,
            net_quiet: false,
            disks,
            gpus: None,
            host: System::host_name().unwrap_or_default(),
            os: System::long_os_version().unwrap_or_default(),
            last: Instant::now(),
            n: 0,
            cpu_h: Ring::default(),
            mem_h: Ring::default(),
            gpu_h: Ring::default(),
            down_h: Ring::default(),
            up_h: Ring::default(),
            disk: (0, 0),
            disk_io: (0.0, 0.0),
            disk_io_last: None,
            disk_all: None,
            disk_all_last: None,
            vm_prev: None,
            deficit: iokit::Deficit::default(),
            detail: false,
            vols: vec![],
            ticks: mach::cpu_ticks(),
            bt: Vec::new(),
            bt_at: None,
            btbatt: Slow::default(),
            audio: None,
            audio_at: None,
            load: mach::CpuLoad::default(),
            perf: mach::perf_cores(),
            session: (0, 0),
            usage,
            usage_path: usage_path.to_path_buf(),
            usage_checkpoint,
            usage_saved: Instant::now(),
            usage_published: Instant::now(),
            usage_retry: None,
            batt: None,
            cycles: cycles::Shared::new(usage_path.parent().unwrap_or(Path::new("."))),
            temps: vec![],
            comps: None,
            temps_at: Instant::now(),
            comps_used: Instant::now(),
            gpus_used: Instant::now(),
            sensors_used: Instant::now(),
            wifi: None,
            hotspot: hotspot::Tracker::default(),
            sensors: SensorReader::default(),
            sensors_cache: None,
            sensors_detail: false,
            #[cfg(target_os = "macos")]
            net_apps: crate::netapps::Tracker::default(),
            #[cfg(target_os = "macos")]
            net_apps_at: None,
            #[cfg(target_os = "macos")]
            net_apps_bytes: 0,
            #[cfg(target_os = "macos")]
            quota_monitor: crate::netapps::QuotaMonitor::at(usage_path.with_file_name("quota-alerts.json")),
        }
    }

    /// Current day's persisted per-app totals; absolute totals prevent repeated ticks from
    /// counting the same sampled bytes more than once and retain activity from startup time.
    #[cfg(target_os = "macos")]
    pub fn quota_alerts(&mut self, date: &str, limits: &std::collections::HashMap<String, u64>) -> Vec<crate::netapps::QuotaAlert> {
        if self.usage.date != date {
            return Vec::new();
        }
        self.quota_monitor.evaluate_totals(date, &self.usage.apps, limits)
    }

    /// Per-app network quotas need per-app byte counts, which only macOS reads so far.
    #[cfg(not(target_os = "macos"))]
    pub fn quota_alerts(&mut self, _date: &str, _limits: &std::collections::HashMap<String, u64>) -> Vec<crate::netapps::QuotaAlert> {
        Vec::new()
    }

    pub fn tick(&mut self, want: &Want) -> Arc<Snapshot> {
        let dt = self.last.elapsed().as_secs_f64().max(0.05);
        self.last = Instant::now();
        self.n += 1;

        let mem = mach::memory();
        let paging = mem
            .and_then(|m| {
                let now = Instant::now();
                self.vm_prev.replace((now, m)).map(|(at, prev)| mach::Paging::between(&prev, &m, (now - at).as_secs_f64()))
            })
            .unwrap_or_default();
        if mem.is_some() {
            self.sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_swap());
        } else {
            self.sys.refresh_memory();
        }

        // CPU from the Mach tick counters (total, user / system / idle, per core). sysinfo reads
        // the same counters again, so it only runs when they are not available yet.
        let mut from_ticks = false;
        if let Some(cur) = mach::cpu_ticks() {
            if let Some(prev) = &self.ticks {
                if prev.len() == cur.len() {
                    let l = mach::load_between(prev, &cur);
                    // No ticks between two reads (all zero): keep the last load, not "100% busy".
                    if l.user + l.system + l.idle > 0.0 {
                        self.load = l;
                    }
                    from_ticks = true;
                }
            }
            self.ticks = Some(cur);
        }
        if !from_ticks {
            self.sys.refresh_cpu_usage();
        }

        let uncounted = want.quiet && want.plan.gb == 0 && !want.traffic;
        let (down, up) = if uncounted {
            if !self.net_quiet {
                self.net_bytes = mach::NetBytes::default();
            }
            (0, 0)
        } else {
            self.net_bytes.delta(counts_for_traffic)
        };
        self.net_quiet = uncounted;
        self.session = (self.session.0 + down, self.session.1 + up);
        let new_day = self.usage.add(&history::local_date(history::unix_now()), down, up);
        self.usage.add_plan(want.plan, down + up, want.metered);
        #[cfg(target_os = "macos")]
        let mut usage_changed = new_day || down > 0 || up > 0;
        #[cfg(not(target_os = "macos"))]
        let usage_changed = new_day || down > 0 || up > 0;
        #[cfg(target_os = "macos")]
        {
            self.net_apps_bytes += down + up;
            // Every 5 s while traffic flows, else once a minute: connection counters are
            // cumulative, so a later reading still attributes the bytes, and an idle Mac spawns
            // almost nothing.
            let busy_every = if want.detail { 5 } else { 15 };
            let due = self.net_apps_at.is_none_or(|t| {
                let s = t.elapsed().as_secs();
                s >= 60 || s >= busy_every && self.net_apps_bytes >= 256 << 10
            });
            if want.net_apps && due {
                (self.net_apps_at, self.net_apps_bytes) = (Some(Instant::now()), 0);
                let apps = self.net_apps.sample();
                usage_changed |= !apps.is_empty();
                self.usage.add_apps(&apps);
            } else if !want.net_apps && self.net_apps_at.take().is_some() {
                // Off: the next start primes again instead of counting the gap.
                self.net_apps = crate::netapps::Tracker::default();
            }
        }
        // The checkpoint is only read when the app quits, so a deep copy every 15 s (not every tick
        // with traffic) is enough: at most 15 s of byte counts are missing from that final save.
        if usage_changed && (new_day || self.usage_published.elapsed().as_secs() >= 15) {
            self.publish_usage_checkpoint();
            self.usage_published = Instant::now();
        }
        if usage_save_due(new_day, self.usage_retry, self.usage_saved, Instant::now()) {
            match self.usage.save(&self.usage_path) {
                Ok(()) => (self.usage_saved, self.usage_retry) = (Instant::now(), None),
                Err(e) => {
                    eprintln!("usage: could not save {}: {e}; retrying shortly", self.usage_path.display());
                    self.usage_retry = Some(Instant::now() + std::time::Duration::from_secs(USAGE_RETRY_SECS));
                }
            }
        }
        let (down, up) = (down as f64 / dt, up as f64 / dt);

        // Free space costs about 25 ms (it asks macOS's purgeable-space service): when the dashboard
        // opens, then every 15 ticks while disk data is requested. The
        // dashboard's read / write rates are about 1 ms, so they are read every tick there.
        let space = (want.detail || want.disk) && (self.disk.1 == 0 || self.n % 15 == 1 || want.detail && !self.detail);
        if space || want.detail || want.disk_io {
            let kind = if space { DiskRefreshKind::nothing().with_storage() } else { DiskRefreshKind::nothing() };
            self.disks.refresh_specifics(true, kind.with_io_usage());
            if space {
                self.vols = volumes(&self.disks);
            }
            let now = Instant::now();
            if let Some(d) = startup_disk(&self.disks) {
                if space {
                    self.disk = (d.total_space().saturating_sub(d.available_space()), d.total_space());
                }
                let io = d.usage();
                let total = (io.total_read_bytes, io.total_written_bytes);
                self.disk_io =
                    self.disk_io_last.map_or((0.0, 0.0), |(prev, at)| rate_between(prev, total, now.duration_since(at).as_secs_f64()));
                self.disk_io_last = Some((total, now));
            }
            // Every block storage driver is one physical disk, so the sum counts each byte once.
            if let Some(total) = iokit::disk_totals() {
                if let Some((prev, at)) = self.disk_all_last {
                    self.disk_all = Some(rate_between(prev, total, now.duration_since(at).as_secs_f64()));
                }
                self.disk_all_last = Some((total, now));
            }
        } else if !want.disk {
            // Nothing reads the rates any more: the last ones must not stand there as if they were current.
            (self.disk_io, self.disk_all) = ((0.0, 0.0), None);
            // The recordings look once every ten seconds: their next rate needs these totals.
            let old = |last: &Option<((u64, u64), Instant)>| last.is_some_and(|(_, at)| at.elapsed() > KEEP_UNUSED);
            if old(&self.disk_io_last) || old(&self.disk_all_last) {
                (self.disk_io_last, self.disk_all_last) = (None, None);
            }
        }
        self.detail = want.detail;

        let (mut gpu, mut gpu_name) = (None, None);
        let mut gpus = Vec::new();
        if want.gpu || want.detail {
            if self.gpus.is_none() {
                self.gpus = Gpus::new_with_refreshed_list().ok();
            }
            self.gpus_used = Instant::now();
            if let Some(g) = self.gpus.as_mut() {
                g.refresh(false);
                gpus = g.iter().map(|d| GpuDevice { name: d.model().map(str::to_string), usage: d.usage() }).collect();
                if let Some(first) = gpus.first() {
                    gpu = first.usage;
                    gpu_name = first.name.clone();
                }
            }
        } else if self.gpus_used.elapsed() > KEEP_UNUSED {
            // Not shown anywhere: free the GPU list instead of keeping it after the UI closed.
            self.gpus = None;
        }

        let cpu = if from_ticks { (100.0 - self.load.idle).clamp(0.0, 100.0) } else { self.sys.global_cpu_usage() };
        let mem_total = self.sys.total_memory();
        // Activity Monitor's "Memory Used" when the Mach numbers are available.
        let mem_used = mem.map_or_else(|| self.sys.used_memory(), |m| m.used().min(mem_total));
        let when = history::unix_now_ms();
        self.cpu_h.push(cpu, when);
        self.mem_h.push(100.0 * mem_used as f32 / mem_total.max(1) as f32, when);
        self.down_h.push(down as f32, when);
        self.up_h.push(up as f32, when);
        if let Some(g) = gpu {
            self.gpu_h.push(g, when);
        }

        // Windows and Linux report what is in use, available and free, not Apple's kinds of memory.
        let m = mem.unwrap_or_else(|| {
            let available = mem_total.saturating_sub(mem_used);
            let free = self.sys.free_memory().min(available);
            mach::Breakdown { app: mem_used, cached: available - free, free, ..Default::default() }
        });
        let cpu_hist_times = self.cpu_h.timestamps(want.detail);
        let mut s = Snapshot {
            host: self.host.clone(),
            os: self.os.clone(),
            cpu,
            cpu_user: self.load.user,
            cpu_system: self.load.system,
            cpu_idle: self.load.idle,
            pcores: self.perf.0,
            ecores: self.perf.1,
            core_names: mach::core_names(),
            cpu_hist: self.cpu_h.snapshot(want.detail || want.charts[0]),
            cpu_hist_times,
            mem_used,
            mem_total,
            mem_app: m.app,
            mem_wired: m.wired,
            mem_compressed: m.compressed,
            mem_cached: m.cached,
            mem_free: m.free,
            swap_used: self.sys.used_swap(),
            swap_total: self.sys.total_swap(),
            mem_pressure: mem_pressure(),
            paging,
            mem_hist: self.mem_h.snapshot(want.detail || want.charts[1]),
            mem_hist_times: self.mem_h.timestamps(want.detail),
            gpu,
            gpu_name,
            gpus,
            gpu_hist: self.gpu_h.snapshot(want.detail || want.charts[2]),
            gpu_hist_times: self.gpu_h.timestamps(want.detail),
            disk_used: self.disk.0,
            disk_total: self.disk.1,
            disk_read: self.disk_io.0,
            disk_write: self.disk_io.1,
            disk_read_all: self.disk_all.map(|r| r.0),
            disk_write_all: self.disk_all.map(|r| r.1),
            net_down: down,
            net_up: up,
            iface_rates: if want.detail && !want.quiet {
                self.net_bytes.per_iface.iter().map(|(n, d, u)| (n.clone(), *d as f64 / dt, *u as f64 / dt)).collect()
            } else {
                Vec::new()
            },
            down_hist: self.down_h.snapshot(want.detail || want.charts[3]),
            down_hist_times: self.down_h.timestamps(want.detail),
            up_hist: self.up_h.snapshot(want.detail || want.charts[4]),
            up_hist_times: self.up_h.timestamps(want.detail),
            session_down: self.session.0,
            session_up: self.session.1,
            today_down: self.usage.down,
            today_up: self.usage.up,
            plan: crate::plan::report(want.plan, &self.usage),
            apps_today: if want.detail { history::top_apps(&self.usage.apps, 8) } else { vec![] },
            apps_total: if want.detail { self.usage.apps.values().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)) } else { (0, 0) },
            ..Snapshot::default()
        };

        let fresh_batt = want.battery || self.n % 30 == 1 || (want.detail && self.n % 3 == 1);
        if fresh_batt {
            self.batt = iokit::battery();
        }
        s.battery = self.batt.clone();
        if fresh_batt {
            if let Some(b) = self.batt.as_ref() {
                self.cycles.lock().observe(b, history::unix_now());
            }
        }
        s.cycles = self.cycles.lock().report(history::unix_now());
        if want.temps || want.detail {
            // About 45 ms (a round trip per sensor to the system's HID service) for values that
            // change slowly: every 5th tick, or after ten seconds when the ticks are far apart.
            let fresh = self.comps.is_none();
            if fresh {
                self.comps = Components::new_with_refreshed_list().ok();
            }
            let due = fresh || self.n % 5 == 1 || self.temps_at.elapsed().as_secs() >= 9;
            self.comps_used = Instant::now();
            if let Some(c) = self.comps.as_mut().filter(|_| due) {
                if !fresh && want.detail {
                    c.refresh(false);
                } else if !fresh {
                    // Only the dashboard lists every sensor; the bar and the alerts use these two groups.
                    c.iter_mut().filter(|c| is_cpu_sensor(c.label()) || is_gpu_sensor(c.label())).for_each(sysinfo::Component::refresh);
                }
                self.temps = read_temps(c);
                self.temps_at = Instant::now();
            }
            (s.cpu_temp, s.gpu_temp) = summarize_temps(&self.temps);
            (s.cpu_temp_max, s.gpu_temp_max) = hottest(&self.temps);
            // The whole list is only shown in a window.
            if want.detail {
                s.temps.clone_from(&self.temps);
            }
        } else if self.comps_used.elapsed() > KEEP_UNUSED {
            self.comps = None;
        }
        if want.sensors || want.detail {
            self.sensors_used = Instant::now();
            // One IOReport sample plus ~20 SMC round trips, for fans, rails and clocks that move
            // slowly: every 5th detail tick, the policy the temperatures above use. The dashboard
            // ticks at 1 s; the menu bar path ticks at `bar_interval_s` already and still reads
            // every time, and a detail change reads at once instead of waiting for the slot.
            let due = self.sensors_cache.is_none() || !want.detail || self.sensors_detail != want.detail || self.n % 5 == 1;
            if due {
                let reading = self.sensors.read(want.detail);
                self.sensors_cache = Some(reading);
                self.sensors_detail = want.detail;
            }
            s.sensors = self.sensors_cache.clone();
        } else {
            // The recordings ask every ten seconds: stay connected in between.
            if self.sensors_used.elapsed() > KEEP_UNUSED {
                self.sensors.close();
            }
            self.sensors_cache = None;
        }
        s.charger_deficit = self.deficit.observe(
            history::unix_now(),
            s.battery.as_ref().and_then(|b| b.adapter_watts),
            s.sensors.as_ref().and_then(|x| x.system_w),
        );
        if want.wifi || want.detail {
            // Every 3rd tick, or at once when nothing is cached yet (also while disconnected).
            if self.wifi.is_none() || self.n % 3 == 1 {
                self.wifi = crate::wifi::read();
            }
            s.wifi = self.wifi.clone();
        } else {
            self.wifi = None;
        }
        // One `getloadavg` and two property reads: cheap enough for every tick (load module, alerts).
        if let Ok(l) = System::load_average() {
            s.load = [l.one, l.five, l.fifteen];
        }
        // Unconditional for the same reason as `load`: the "time for a restart" alert reads it, and
        // the alert engine runs whether or not a window is open. Gated on `want.detail` it was always
        // 0 with the dashboard closed, so the notification never fired.
        s.uptime = System::uptime().unwrap_or(0);
        #[cfg(target_os = "macos")]
        {
            (s.thermal, s.low_power) = crate::system::thermal();
        }
        if want.detail || want.ifaces || want.hotspot {
            s.ifaces = ifaces();
            s.vpn = crate::system::vpn(&s.ifaces);
        }
        if want.hotspot {
            s.hotspot = self.hotspot.observe(history::unix_now(), &s.ifaces, &self.net_bytes.per_iface, dt, s.battery.as_ref());
        }
        if want.detail {
            s.cores =
                if self.load.cores.is_empty() { self.sys.cpus().iter().map(|c| c.usage()).collect() } else { self.load.cores.clone() };
            s.core_clusters = core_clusters(s.cores.len(), s.pcores, s.ecores);
        }
        // Volume list for the dashboard detail view, and for the background disk-forecast row
        // (which runs with no dashboard open — Astra F14/F13).
        if want.detail || want.disk {
            s.disks = self.vols.clone();
        }
        if want.detail || want.bluetooth {
            s.bluetooth = self.bt.clone();
        }
        let detail_bt_due = want.detail && self.n % 5 == 1;
        let alert_bt_due = want.bluetooth && self.bt_at.is_none_or(|at| at.elapsed() >= std::time::Duration::from_secs(30));
        if detail_bt_due || alert_bt_due {
            // Audio accessories cost a `system_profiler` run: read them only while the dashboard shows the list.
            self.bt = if want.detail { iokit::bluetooth_with_audio() } else { iokit::bluetooth() };
            self.bt_at = Some(Instant::now());
            s.bluetooth = self.bt.clone();
        }
        // Bluetooth module: its own probe (`system_profiler`, ~1 s) at the settings' refresh, on its
        // own thread. Nothing is read while the module is off.
        if want.btbatt {
            s.btbatt = self.btbatt.latest(std::time::Duration::from_secs(u64::from(want.btbatt_s.max(1))), btbatt::read);
        }
        // Audio output: a handful of CoreAudio property reads, on its own (short) refresh.
        if want.audio {
            let due = self.audio_at.is_none_or(|at| at.elapsed() >= std::time::Duration::from_secs(want.audio_s.max(1) as u64));
            if audio::take_changed() || due {
                if let Some(a) = audio::read() {
                    self.audio = Some(a);
                }
                self.audio_at = Some(Instant::now());
            }
            s.audio = self.audio.clone();
        }
        Arc::new(s)
    }
}

/// The average CPU temperature read now, for a caller outside the sampler. About 45 ms.
pub fn read_cpu_temp() -> Option<f32> {
    summarize_temps(&read_temps(&Components::new_with_refreshed_list().ok()?)).0
}

/// The fans read now, for a caller outside the sampler.
pub fn read_fans() -> Vec<Fan> {
    SensorReader::default().read(false).fans
}

fn read_temps(c: &Components) -> Vec<Temp> {
    let mut t: Vec<Temp> = c
        .iter()
        .filter_map(|c| c.temperature().map(|v| Temp { label: c.label().to_string(), c: v }))
        .filter(|t| t.c > 0.0 && t.c < 150.0)
        .collect();
    t.sort_by(|a, b| a.label.cmp(&b.label));
    t
}

fn contains_ascii_nocase(haystack: &str, needle: &[u8]) -> bool {
    haystack.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

/// Average of the CPU-ish and GPU-ish sensors (Apple Silicon names them `PMU tdie*`,
/// `*ACC*`, `GPU*`; Intel Macs say `CPU`/`GPU`).
pub fn summarize_temps(t: &[Temp]) -> (Option<f32>, Option<f32>) {
    let average = |is_it: fn(&str) -> bool| {
        let (sum, n) = t.iter().filter(|x| is_it(&x.label)).fold((0.0_f32, 0u32), |(s, n), x| (s + x.c, n + 1));
        (n > 0).then_some(sum / n as f32)
    };
    (average(is_cpu_sensor), average(is_gpu_sensor))
}

/// The hottest CPU-ish and GPU-ish sensor, by the same label rules as `summarize_temps`.
pub fn hottest(t: &[Temp]) -> (Option<Temp>, Option<Temp>) {
    let pick = |is_it: fn(&str) -> bool| t.iter().filter(|x| is_it(&x.label)).max_by(|a, b| a.c.total_cmp(&b.c)).cloned();
    (pick(is_cpu_sensor), pick(is_gpu_sensor))
}

fn is_gpu_sensor(label: &str) -> bool {
    contains_ascii_nocase(label, b"gpu")
}

fn is_cpu_sensor(label: &str) -> bool {
    // coretemp and k10temp are the Linux chip names (sysinfo labels a sensor "chip label").
    const NAMES: [&[u8]; 7] = [b"cpu", b"tdie", b"pacc", b"eacc", b"soc", b"coretemp", b"k10temp"];
    NAMES.iter().any(|name| contains_ascii_nocase(label, name))
}

/// "E" or "P" for each entry of `cores`, efficiency cores first (see `Snapshot::cores`). Empty when
/// the counts do not cover every core, as on Intel Macs.
pub fn core_clusters(cores: usize, pcores: u32, ecores: u32) -> Vec<&'static str> {
    if cores == 0 || pcores as usize + ecores as usize != cores {
        return Vec::new();
    }
    (0..cores).map(|i| if i < ecores as usize { "E" } else { "P" }).collect()
}

/// Set by the dashboard's cancel button, read between folders by `large_folders`.
pub static FOLDER_SCAN_CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct FolderSize {
    pub path: String,
    pub bytes: u64,
}

/// What a folder walk found: the largest folders, the folders it could not read, and whether a
/// cancel stopped it early.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct FolderScan {
    pub folders: Vec<FolderSize>,
    pub unreadable: u64,
    pub cancelled: bool,
}

struct Walk<'a> {
    dev: Option<u64>,
    cancel: &'a AtomicBool,
    n: usize,
    /// Smallest on top, so the entry to drop is at hand.
    top: BinaryHeap<Reverse<(u64, PathBuf)>>,
    scan: FolderScan,
}

impl Walk<'_> {
    /// Bytes allocated under `dir`. Symbolic links and other volumes are not followed.
    fn dir(&mut self, dir: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(dir) else {
            self.scan.unreadable += 1;
            return 0;
        };
        let mut total = 0;
        for entry in entries.flatten() {
            if self.cancel.load(Ordering::Relaxed) {
                self.scan.cancelled = true;
                break;
            }
            // The type comes with the listing; `metadata` does not follow links either.
            if entry.file_type().is_ok_and(|t| t.is_symlink()) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                self.scan.unreadable += 1;
                continue;
            };
            if !meta.is_dir() {
                total += allocated(&meta);
            } else if self.dev.is_none_or(|d| Some(d) == volume(&meta)) {
                let path = entry.path();
                let size = self.dir(&path);
                total += size;
                self.keep(path, size);
            }
        }
        total
    }

    fn keep(&mut self, path: PathBuf, bytes: u64) {
        if self.top.len() < self.n {
            self.top.push(Reverse((bytes, path)));
        } else if self.top.peek().is_some_and(|Reverse((min, _))| bytes > *min) {
            self.top.pop();
            self.top.push(Reverse((bytes, path)));
        }
    }
}

/// A fan that reads 0 rpm while its known minimum is above zero has stopped rather than idled.
pub fn fans_stalled(fans: &[Fan]) -> bool {
    fans.iter().any(|f| f.rpm == 0.0 && f.min > 0.0)
}

/// Bytes the file takes on disk (its blocks); the plain length where blocks are not reported.
#[cfg(unix)]
fn allocated(m: &fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(m) * 512
}
#[cfg(not(unix))]
fn allocated(m: &fs::Metadata) -> u64 {
    m.len()
}

/// The volume a path is on; `None` (walk everything) where it is not reported.
#[cfg(unix)]
fn volume(m: &fs::Metadata) -> Option<u64> {
    Some(std::os::unix::fs::MetadataExt::dev(m))
}
#[cfg(not(unix))]
fn volume(_: &fs::Metadata) -> Option<u64> {
    None
}

/// The `n` largest folders under `root` by allocated size, from one walk. Only the folder's own
/// volume is walked, so mount points and firmlinks are skipped.
pub fn large_folders(root: &Path, n: usize, cancel: &AtomicBool) -> FolderScan {
    let dev = fs::metadata(root).ok().and_then(|m| volume(&m));
    let mut walk = Walk { dev, cancel, n, top: BinaryHeap::new(), scan: FolderScan::default() };
    walk.dir(root);
    let Walk { top, mut scan, .. } = walk;
    let mut folders: Vec<FolderSize> =
        top.into_iter().map(|Reverse((bytes, path))| FolderSize { path: path.to_string_lossy().into_owned(), bytes }).collect();
    folders.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    scan.folders = folders;
    scan
}

#[derive(Serialize, Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub parent_pid: Option<u32>,
    pub group_pid: u32,
    pub group_name: String,
    /// Process start time from sysinfo, paired with PID to detect PID reuse in history.
    pub start_secs: u64,
    pub cpu: f32,
    pub mem: u64,
    /// Disk bytes per second (read + write) since the previous refresh.
    pub io: f64,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct TopProcs {
    pub cpu: Vec<Proc>,
    pub mem: Vec<Proc>,
    pub disk: Vec<Proc>,
}

/// A process's physical footprint: the "Memory" column of Activity Monitor. Resident size
/// counts shared framework pages and reads several times too high for most apps. `None` for
/// processes of other users, which only root may inspect.
#[cfg(target_os = "macos")]
fn memory_of(p: &sysinfo::Process) -> Option<u64> {
    // SAFETY: zeroed POD out-struct of the size the V4 flavour writes.
    let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    let pid = p.pid().as_u32() as i32;
    let r = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, (&mut info as *mut libc::rusage_info_v4).cast()) };
    (r == 0).then_some(info.ri_phys_footprint)
}

/// Windows and Linux: the resident (working set) size.
#[cfg(not(target_os = "macos"))]
fn memory_of(p: &sysinfo::Process) -> Option<u64> {
    Some(p.memory())
}

/// Process table. Created on demand and dropped when the Processes tab closes: it is
/// the only part of the app whose memory grows with the machine's workload.
pub struct Procs {
    sys: System,
    last: Instant,
}

/// The numbers of one process, before the few that are shown get their names.
struct Usage<'a> {
    process: &'a sysinfo::Process,
    cpu: f32,
    mem: u64,
    io: f64,
}

/// What the table reads. On Linux sysinfo lists the threads of a process as rows of their own unless told not to.
fn table_kind() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing().with_cpu().with_disk_usage().without_tasks()
}

/// Linux cuts a process name at 15 bytes. The command line has the whole one, unless the process renamed itself.
#[cfg(any(target_os = "linux", test))]
fn whole_name(short: &str, cmdline: &[u8]) -> Option<String> {
    let program = cmdline.split(|b| *b == 0).next().map(String::from_utf8_lossy)?;
    let file = program.rsplit('/').next()?;
    (short.len() == 15 && file.starts_with(short)).then(|| file.to_string())
}

fn process_name(p: &sysinfo::Process) -> String {
    let name = p.name().to_string_lossy().into_owned();
    #[cfg(target_os = "linux")]
    if name.len() == 15 {
        let cmdline = fs::read(format!("/proc/{}/cmdline", p.pid())).unwrap_or_default();
        return whole_name(&name, &cmdline).unwrap_or(name);
    }
    name
}

impl Procs {
    pub fn new() -> Result<Self, String> {
        let mut p = Self { sys: System::new().map_err(|e| e.to_string())?, last: Instant::now() };
        // Prime once: the first real read then measures a delta, not each process's lifetime.
        p.sys.refresh_processes_specifics(ProcessesToUpdate::All, true, table_kind());
        Ok(p)
    }

    /// The `n` largest processes by CPU, by memory and by disk traffic.
    pub fn top(&mut self, n: usize) -> TopProcs {
        self.top_of(n, n)
    }

    /// Like `top`, with every process in the memory list: a memory trend needs each one each time.
    pub fn top_and_all_memory(&mut self, n: usize) -> TopProcs {
        self.top_of(n, usize::MAX)
    }

    fn top_of(&mut self, n: usize, n_mem: usize) -> TopProcs {
        let dt = self.last.elapsed().as_secs_f64().max(0.2);
        self.last = Instant::now();
        let kind = table_kind();
        #[cfg(not(target_os = "macos"))]
        let kind = kind.with_memory();
        self.sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        let all: Vec<Usage> = self
            .sys
            .processes()
            .values()
            .map(|p| {
                let io = p.disk_usage();
                Usage {
                    process: p,
                    cpu: p.cpu_usage(),
                    // Unmeasured rows stay at 0: ranked last, and never mixed with footprints.
                    mem: memory_of(p).unwrap_or(0),
                    io: (io.read_bytes + io.written_bytes) as f64 / dt,
                }
            })
            .collect();
        let named = |n: usize, key: &dyn Fn(&Usage) -> f64| top_by(&all, n, key).into_iter().map(|u| self.named(u)).collect();
        TopProcs { cpu: named(n, &|u| f64::from(u.cpu)), mem: named(n_mem, &|u| u.mem as f64), disk: named(n, &|u| u.io) }
    }

    /// The row as shown, with the app it belongs to: its topmost ancestor below launchd.
    fn named(&self, u: &Usage) -> Proc {
        let parent = |p: &sysinfo::Process| p.parent().filter(|pp| pp.as_u32() > 1 && *pp != p.pid()).and_then(|pp| self.sys.process(pp));
        let mut group = u.process;
        for _ in 0..32 {
            let Some(up) = parent(group) else { break };
            group = up;
        }
        Proc {
            pid: u.process.pid().as_u32(),
            name: process_name(u.process),
            parent_pid: u.process.parent().map(|pp| pp.as_u32()),
            group_pid: group.pid().as_u32(),
            group_name: process_name(group),
            start_secs: u.process.start_time(),
            cpu: u.cpu,
            mem: u.mem,
            io: u.io,
        }
    }
}

/// The `n` rows with the largest `key`, largest first.
fn top_by<'a, T>(all: &'a [T], n: usize, key: &dyn Fn(&T) -> f64) -> Vec<&'a T> {
    if n == 0 || all.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<&T> = all.iter().collect();
    let cmp = |a: &&T, b: &&T| key(b).total_cmp(&key(a));
    if rows.len() > n {
        rows.select_nth_unstable_by(n - 1, cmp);
        rows.truncate(n);
    }
    rows.sort_unstable_by(cmp);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_rates_are_bytes_per_second_and_a_reset_counts_as_idle() {
        assert_eq!(rate_between((100, 50), (1100, 250), 2.0), (500.0, 100.0));
        // A counter that went back (disk swapped or reset) is no traffic, not a huge negative.
        assert_eq!(rate_between((900, 900), (10, 1000), 1.0), (0.0, 100.0));
        // A zero gap cannot divide by zero.
        assert!(rate_between((0, 0), (10, 10), 0.0).0.is_finite());
    }

    #[test]
    fn volume_dedup_uses_mount_identity_but_collapses_the_mac_data_volume_alias() {
        let volume = |name: &str, mount: &str, total| Vol { name: name.into(), mount: mount.into(), total, ..Vol::default() };
        assert!(same_volume_mount(&volume("Untitled", "/Volumes/A", 1_000), "/Volumes/A"));
        assert!(!same_volume_mount(&volume("Untitled", "/Volumes/A", 1_000), "/Volumes/B"));
        assert!(same_volume_mount(&volume("Macintosh HD", "/", 1_000), "/System/Volumes/Data"));
        assert!(same_volume_mount(&volume("Macintosh HD", "/System/Volumes/Data", 1_000), "/"));
    }

    #[test]
    fn ring_keeps_latest() {
        let mut r = Ring::default();
        (0..HIST + 10).for_each(|i| r.push(i as f32, i as u64));
        let v = r.snapshot(true);
        assert_eq!(v.len(), HIST);
        assert_eq!(v[0], 10.0);
        assert_eq!(r.timestamps(true)[0], 10);
        assert_eq!(*v.last().unwrap(), (HIST + 9) as f32);
    }

    // Interface names are macOS's (en0, utun3, bridge0): the other platforms have their own.
    #[cfg(target_os = "macos")]
    #[test]
    fn traffic_interfaces() {
        assert!(counts_for_traffic("en0"));
        assert!(!counts_for_traffic("utun3"));
        assert!(!counts_for_traffic("lo0"));
        assert!(!counts_for_traffic("bridge0"));
    }

    #[test]
    fn tunnels_are_not_counted_twice() {
        for name in ["tun0", "wg0", "tailscale0", "tap0", "TAP-Windows Adapter V9", "ipsec0"] {
            assert!(is_tunnel(name), "{name}");
        }
        assert!(!is_tunnel("eth0"));
        assert!(!is_tunnel("wlan0"));
    }

    #[test]
    fn renamed_startup_volume_keeps_its_name() {
        assert_eq!(startup_name("Work SSD"), "Work SSD");
        assert_eq!(startup_name(""), "Macintosh HD");
    }

    #[test]
    fn a_name_linux_cut_short_is_restored() {
        let whole = |short: &str, line: &[u8]| whole_name(short, line);
        assert_eq!(whole("WebKitWebProces", b"/usr/lib/webkit/WebKitWebProcess\x007\x00").as_deref(), Some("WebKitWebProcess"));
        assert_eq!(whole("bash", b"/bin/bash\x00"), None);
        assert_eq!(whole("a-renamed-threa", b"/usr/bin/python3\x00x.py\x00"), None);
        assert_eq!(whole("kworker/0:1-eve", b""), None);
    }

    /// Threads share their process's memory: listed as rows, they filled the memory list with one program.
    #[test]
    fn threads_are_not_listed_as_processes() {
        let (stop, wait) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("not-a-process".into())
            .spawn(move || {
                let _ = wait.recv();
            })
            .expect("thread");
        let top = Procs::new().expect("sysinfo").top_and_all_memory(5);
        drop(stop);
        let _ = thread.join();
        assert!(top.mem.iter().any(|p| p.pid == std::process::id()));
        assert!(top.mem.iter().all(|p| p.name != "not-a-process"));
    }

    #[test]
    fn volumes_off_macos_are_named_after_their_folder_or_drive() {
        assert_eq!(volume_name("/dev/nvme0n1p2", "/", false), "System");
        assert_eq!(volume_name("/dev/sdb1", "/media/ada/Backup", false), "Backup");
        assert_eq!(volume_name("nas:/export/films", "/mnt/films/", false), "films");
        assert_eq!(volume_name("Windows", "C:\\", true), "Windows (C:)");
        assert_eq!(volume_name("", "D:\\", true), "D:");
    }

    #[test]
    fn boot_partitions_and_repeated_devices_are_not_listed() {
        let listed = [("/dev/nvme0n1p3".to_string(), "/".to_string())];
        for (device, mount) in
            [("/dev/nvme0n1p1", "/boot/efi"), ("/dev/nvme0n1p2", "/boot"), ("/dev/nvme0n1p1", "/efi"), ("/dev/nvme0n1p3", "/home")]
        {
            assert!(linux_plumbing(device, mount, &listed), "{mount}");
        }
        for (device, mount) in
            [("/dev/nvme0n1p3", "/"), ("/dev/sdb1", "/media/ada/boot"), ("tank/data", "/tank"), ("/dev/sda1", "/bootcamp")]
        {
            assert!(!linux_plumbing(device, mount, &listed), "{mount}");
        }
    }

    #[test]
    fn usage_save_retries_soon_after_a_failure() {
        let now = Instant::now();
        let ago = |s: u64| now.checked_sub(std::time::Duration::from_secs(s)).unwrap_or(now);
        assert!(!usage_save_due(false, None, ago(10), now));
        assert!(usage_save_due(false, None, ago(301), now));
        assert!(usage_save_due(true, None, now, now), "a new day saves at once");
        let retry = Some(now + std::time::Duration::from_secs(USAGE_RETRY_SECS));
        assert!(!usage_save_due(false, retry, ago(301), now), "a failure waits for its retry time");
        assert!(usage_save_due(false, retry, ago(301), now + std::time::Duration::from_secs(USAGE_RETRY_SECS)));
    }

    #[test]
    fn unmeasured_memory_ranks_after_measured_rows() {
        let all = [("root daemon", 0u64), ("Safari", 500 << 20), ("Mail", 200 << 20)];
        let names = |n: usize| top_by(&all, n, &|p| p.1 as f64).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(names(3), ["Safari", "Mail", "root daemon"]);
        assert_eq!(names(2), ["Safari", "Mail"]);
        assert!(names(0).is_empty());
    }

    #[test]
    fn this_process_is_in_the_table_with_its_memory_and_its_app() {
        let mut procs = Procs::new().unwrap();
        let top = procs.top_and_all_memory(1);
        assert_eq!((top.cpu.len(), top.disk.len()), (1, 1));
        let me = top.mem.iter().find(|p| p.pid == std::process::id()).expect("every process is in the memory list");
        assert!(me.mem > 1 << 20 && me.start_secs > 0 && !me.name.is_empty() && !me.group_name.is_empty());
        assert!(top.mem.windows(2).all(|w| w[0].mem >= w[1].mem));
    }

    #[test]
    fn a_slow_reading_never_blocks_and_wakes_its_caller() {
        fn read() -> Option<u32> {
            Some(7)
        }
        let slow = Slow::default();
        let hour = std::time::Duration::from_secs(3600);
        assert_eq!(slow.latest(hour, read), None, "the first answer is still on its way");
        std::thread::park_timeout(std::time::Duration::from_secs(20));
        assert_eq!(slow.latest(hour, read), Some(7), "the reader woke this thread once it had one");
    }

    #[test]
    fn the_first_disk_rate_is_not_everything_since_start_up() {
        let dir = std::env::temp_dir().join(format!("topframe-diskrate-{}", std::process::id()));
        let mut s = Sampler::new(&dir.join("usage.json"));
        let first = s.tick(&Want { disk_io: true, quiet: true, ..Want::default() });
        assert_eq!((first.disk_read, first.disk_write), (0.0, 0.0));
    }

    #[test]
    fn recordings_get_a_disk_rate_although_the_ticks_between_do_not_look() {
        let dir = std::env::temp_dir().join(format!("topframe-diskgap-{}", std::process::id()));
        let mut s = Sampler::new(&dir.join("usage.json"));
        s.disk_io_last = Some(((1, 1), Instant::now()));
        s.tick(&Want { quiet: true, ..Want::default() });
        assert!(s.disk_io_last.is_some());
    }

    #[test]
    fn temperature_summary() {
        let t = |l: &str, c| Temp { label: l.into(), c };
        let (cpu, gpu) = summarize_temps(&[t("PMU tdie1", 50.0), t("PMU tdie2", 60.0), t("GPU MTR Temp Sensor1", 40.0), t("NAND", 30.0)]);
        assert_eq!(cpu, Some(55.0));
        assert_eq!(gpu, Some(40.0));
        assert_eq!(summarize_temps(&[]), (None, None));
        let (hot_cpu, hot_gpu) = hottest(&[t("PMU tdie1", 50.0), t("PMU tdie2", 60.0), t("GPU MTR Temp Sensor1", 40.0)]);
        assert_eq!(hot_cpu.map(|x| (x.label, x.c)), Some(("PMU tdie2".into(), 60.0)), "the hottest CPU sensor, not the average");
        assert_eq!(hot_gpu.map(|x| x.c), Some(40.0));
    }

    #[test]
    fn cores_are_labelled_by_cluster() {
        assert_eq!(core_clusters(6, 4, 2), ["E", "E", "P", "P", "P", "P"]);
        assert!(core_clusters(8, 0, 0).is_empty(), "Intel Macs keep the plain layout");
        assert!(core_clusters(5, 4, 2).is_empty(), "counts that do not cover every core label nothing");
    }

    #[cfg(unix)] // symlinks need privileges on Windows
    #[test]
    fn folder_walk_ranks_folders_and_skips_links() {
        let root = std::env::temp_dir().join(format!("topframe-folders-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::create_dir_all(root.join("c")).unwrap();
        fs::write(root.join("a/x"), vec![0u8; 1 << 20]).unwrap();
        fs::write(root.join("a/b/y"), vec![0u8; 2 << 20]).unwrap();
        fs::write(root.join("c/z"), vec![0u8; 4 << 20]).unwrap();
        std::os::unix::fs::symlink(root.join("c"), root.join("a/link")).unwrap();
        let scan = large_folders(&root, 2, &AtomicBool::new(false));
        let names: Vec<&str> = scan.folders.iter().map(|f| f.path.rsplit('/').next().unwrap()).collect();
        assert_eq!(names, ["c", "a"], "the two largest, a before b, and the link is not followed");
        assert_eq!(scan.folders.iter().map(|f| f.bytes).collect::<Vec<_>>(), [4 << 20, 3 << 20]);
        assert_eq!((scan.unreadable, scan.cancelled), (0, false));
        let stopped = large_folders(&root, 2, &AtomicBool::new(true));
        assert!(stopped.cancelled && stopped.folders.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    /// Same interfaces and addresses sysinfo lists (order aside).
    #[cfg(target_os = "macos")]
    #[test]
    fn ifaces_report_mtu() {
        // A utun tunnel reports its MTU only on the AF_LINK entry, so a per-address read leaves it
        // empty; this fails loudly if that comes back.
        let list = ifaces();
        assert!(!list.is_empty(), "no interfaces");
        for i in &list {
            let m = i.mtu.unwrap_or_else(|| panic!("{} has no MTU", i.name));
            assert!((576..=65_535).contains(&m), "{} MTU {m} is out of range", i.name);
        }
        if let Some(e) = list.iter().find(|i| i.name.starts_with("en")) {
            assert_eq!(e.mtu, Some(1500), "{} should be a 1500-byte MTU", e.name);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn ifaces_match_sysinfo() {
        let nets = sysinfo::Networks::new_with_refreshed_list().unwrap();
        let mut theirs: Vec<(String, Vec<String>)> = nets
            .iter()
            .filter_map(|(n, d)| {
                let mut ips: Vec<String> = d
                    .ip_networks()
                    .iter()
                    .map(|n| n.addr)
                    .filter(|a| !a.is_loopback() && !is_link_local(a))
                    .map(|a| a.to_string())
                    .collect();
                ips.sort();
                (!ips.is_empty()).then(|| (n.to_string_lossy().into_owned(), ips))
            })
            .collect();
        let mut mine: Vec<(String, Vec<String>)> = ifaces()
            .into_iter()
            .map(|i| {
                let mut ips = i.ips;
                ips.sort();
                (i.name, ips)
            })
            .collect();
        theirs.sort();
        mine.sort();
        assert_eq!(mine, theirs);
    }

    #[test]
    fn usage_checkpoint_includes_unflushed_totals_and_app_bytes() {
        let path = std::env::temp_dir().join(format!("topframe-usage-checkpoint-{}.json", std::process::id()));
        let checkpoint = Arc::new(Mutex::new(history::Usage::default()));
        let mut sampler = Sampler::new_with_checkpoint(&path, Arc::clone(&checkpoint));
        let today = history::local_date(history::unix_now());
        sampler.usage.add(&today, 123, 45);
        sampler.usage.add_apps(&[("Safari".into(), 100, 20)]);
        sampler.publish_usage_checkpoint();
        let shared = checkpoint.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!((shared.date.as_str(), shared.down, shared.up), (today.as_str(), 123, 45));
        assert_eq!(shared.apps.get("Safari"), Some(&(100, 20)));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sampler_smoke() {
        let path = std::env::temp_dir().join(format!("topframe-usage-{}.json", std::process::id()));
        let mut s = Sampler::new(&path);
        let want = Want { temps: true, detail: true, ..Want::default() };
        s.tick(&want);
        std::thread::sleep(std::time::Duration::from_millis(250));
        let snap = s.tick(&want);
        assert!(snap.mem_total > 0 && snap.mem_used <= snap.mem_total);
        // An empty split would show as "0.0 GB available" on the Memory card.
        assert!(snap.mem_app > 0 && snap.mem_free + snap.mem_cached > 0);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(snap.mem_app + snap.mem_cached + snap.mem_free, snap.mem_total);
        assert!(snap.cpu >= 0.0);
        assert!(!snap.cores.is_empty());
        // The user / system / idle split comes from the Mach ticks: macOS only.
        #[cfg(target_os = "macos")]
        assert!((snap.cpu_user + snap.cpu_system + snap.cpu_idle - 100.0).abs() < 1.0);
        assert!(!snap.disks.is_empty(), "no volumes");
        // The second detail tick reuses the cached sensor reading; it must still be there.
        assert!(snap.sensors.is_some(), "sensors missing from a detail tick");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    #[ignore]
    fn bench_parts() {
        fn t<R>(name: &str, mut f: impl FnMut() -> R) {
            (0..10).for_each(|_| _ = std::hint::black_box(f()));
            let t0 = Instant::now();
            (0..100).for_each(|_| _ = std::hint::black_box(f()));
            println!("part {name}: {:.3} ms", t0.elapsed().as_secs_f64() * 10.0);
        }
        let mut s = Sampler::new(&std::env::temp_dir().join("bw-parts.json"));
        t("cpu_ticks", mach::cpu_ticks);
        t("mach memory", || {
            std::hint::black_box(mach::memory());
        });
        t("mem_pressure", || {
            std::hint::black_box(mem_pressure());
        });
        t("sys refresh_memory", || s.sys.refresh_memory());
        t("ifaces", ifaces);
        t("disks io", || s.disks.refresh_specifics(true, DiskRefreshKind::nothing().with_io_usage()));
        t("battery", iokit::battery);
        t("bluetooth", iokit::bluetooth);
        t("wifi", crate::wifi::read);
        let mut r = SensorReader::default();
        t("sensors detail", || r.read(true));
        let mut c = Components::new_with_refreshed_list().unwrap();
        t("components refresh", || c.refresh(false));
        t("cpu and gpu sensors refresh", || {
            c.iter_mut().filter(|c| is_cpu_sensor(c.label()) || is_gpu_sensor(c.label())).for_each(sysinfo::Component::refresh);
        });
        t("system uptime/load", || (System::uptime(), System::load_average()));
        let mut g = Gpus::new_with_refreshed_list().unwrap();
        t("gpu refresh", || g.refresh(false));
        t("tick bare", || s.tick(&Want::default()));
    }

    /// The "time for a restart" alert reads `uptime` from the alert engine, which runs on every
    /// tick whether or not a window is open — so `tick` must fill it without `want.detail`.
    #[test]
    fn uptime_is_reported_with_the_dashboard_closed() {
        let path = std::env::temp_dir().join(format!("topframe-uptime-{}.json", std::process::id()));
        let mut s = Sampler::new(&path);
        let bar = Want { battery: true, ..Want::default() };
        assert!(s.tick(&bar).uptime > 0);
        let _ = std::fs::remove_file(path);
    }

    /// `btbatt` and `audio` are off by default: a plain tick must not probe for them, so the
    /// snapshot stays empty instead of showing a stale or invented value.
    #[test]
    fn disabled_modules_read_nothing() {
        let path = std::env::temp_dir().join(format!("topframe-off-{}.json", std::process::id()));
        let mut s = Sampler::new(&path);
        let snap = s.tick(&Want::default());
        assert!(snap.btbatt.is_none(), "btbatt off must read nothing");
        assert!(snap.audio.is_none(), "audio off must read nothing");
        let _ = std::fs::remove_file(path);
    }

    /// `cargo test -- --ignored --nocapture bench_tick`: per-call time of `tick` for the menu bar
    /// (no detail) and for the dashboard (detail).
    #[test]
    #[ignore]
    fn bench_tick() {
        let path = std::env::temp_dir().join(format!("topframe-bench-{}.json", std::process::id()));
        let mut s = Sampler::new(&path);
        let bar = Want { battery: true, ..Want::default() };
        let dash = Want { battery: true, detail: true, ..Want::default() };
        for (name, want) in [("menu bar", &bar), ("dashboard", &dash)] {
            (0..40).for_each(|_| drop(s.tick(want)));
            let mut t: Vec<f64> = (0..300)
                .map(|_| {
                    let t0 = Instant::now();
                    std::hint::black_box(s.tick(want));
                    t0.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            t.sort_by(f64::total_cmp);
            println!("tick {name}: mean {:.3} ms, median {:.3} ms", t.iter().sum::<f64>() / t.len() as f64, t[t.len() / 2]);
        }
        let _ = std::fs::remove_file(path);
    }

    /// `cargo test -- --ignored --nocapture sensors` prints what this Mac reports.
    #[test]
    #[ignore]
    fn print_sensors() {
        let t = Components::new_with_refreshed_list().map(|c| read_temps(&c)).unwrap_or_default();
        t.iter().for_each(|x| println!("{:>28} {:.1}", x.label, x.c));
        println!("summary: {:?}", summarize_temps(&t));
        let w = crate::wifi::read();
        println!("wifi: {w:?}");
        println!("battery: {:?}", crate::iokit::battery());
        println!("bluetooth: {:?}", crate::iokit::bluetooth());
        println!("perf cores: {:?}", mach::perf_cores());
    }
}
