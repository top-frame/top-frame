//! Mach host statistics: the CPU user/system/idle split per core and the memory breakdown
//! Activity Monitor shows (App, Wired, Compressed, Cached, Free). macOS only.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Breakdown {
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub cached: u64,
    pub free: u64,
    /// Cumulative page counters since boot, for `Paging::between`.
    pub compressions: u64,
    pub decompressions: u64,
    pub swap_ins: u64,
    pub swap_outs: u64,
}

impl Breakdown {
    /// "Memory Used" in Activity Monitor.
    pub fn used(&self) -> u64 {
        self.app + self.wired + self.compressed
    }
}

/// Pages per second moving through the compressor and swap.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Paging {
    pub compress: f64,
    pub decompress: f64,
    pub swap_in: f64,
    pub swap_out: f64,
}

impl Paging {
    /// Rates over `secs` between two reads. A counter that went down (a reset) or a gap too long to
    /// compare (the Mac slept, or the sampler paused) gives 0, not a spike.
    pub fn between(prev: &Breakdown, cur: &Breakdown, secs: f64) -> Self {
        if !(secs > 0.0 && secs <= 120.0) {
            return Self::default();
        }
        let rate = |p: u64, c: u64| if c < p { 0.0 } else { (c - p) as f64 / secs };
        Self {
            compress: rate(prev.compressions, cur.compressions),
            decompress: rate(prev.decompressions, cur.decompressions),
            swap_in: rate(prev.swap_ins, cur.swap_ins),
            swap_out: rate(prev.swap_outs, cur.swap_outs),
        }
    }
}

/// (user, system, idle, nice) ticks per logical core. The counters wrap at `u32`.
pub type Ticks = Vec<[u32; 4]>;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CpuLoad {
    pub user: f32,
    pub system: f32,
    pub idle: f32,
    /// Busy percent per logical core.
    pub cores: Vec<f32>,
}

/// Percentages over the interval between two tick snapshots.
pub fn load_between(prev: &Ticks, cur: &Ticks) -> CpuLoad {
    let (mut user, mut system, mut idle, mut total) = (0u64, 0u64, 0u64, 0u64);
    let mut cores = Vec::with_capacity(cur.len());
    for (p, c) in prev.iter().zip(cur) {
        let d: Vec<u64> = (0..4).map(|i| c[i].wrapping_sub(p[i]) as u64).collect();
        let t: u64 = d.iter().sum();
        cores.push(if t == 0 { 0.0 } else { 100.0 * (d[0] + d[1] + d[3]) as f32 / t as f32 });
        user += d[0] + d[3];
        system += d[1];
        idle += d[2];
        total += t;
    }
    let pct = |n: u64| if total == 0 { 0.0 } else { 100.0 * n as f32 / total as f32 };
    CpuLoad { user: pct(user), system: pct(system), idle: pct(idle), cores }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::sync::OnceLock;

    fn host() -> libc::mach_port_t {
        // One send right for the whole process: mach_host_self() adds a reference per call.
        static HOST: OnceLock<libc::mach_port_t> = OnceLock::new();
        // SAFETY: plain mach call without arguments.
        #[allow(deprecated)] // libc's own mach bindings are all this module needs
        *HOST.get_or_init(|| unsafe { libc::mach_host_self() })
    }

    /// Byte counters of the interfaces `keep` accepts, read with one `NET_RT_IFLIST2` sysctl.
    /// sysinfo reads the same table, then one more sysctl per interface (tunnels included) and
    /// `getifaddrs` for addresses nobody asks for between dashboard visits: about 1 ms against
    /// 0.1 ms here.
    #[derive(Default)]
    pub struct NetBytes {
        buf: Vec<u8>,
        /// Interface index to (counted, bytes in, bytes out at the previous read, name). macOS never
        /// reuses an index while it is up, so each name is looked up once.
        seen: std::collections::HashMap<u16, (bool, u64, u64, String)>,
        live: Vec<u16>,
        /// (name, received, sent) of each counted interface in the last `delta` call.
        pub per_iface: Vec<(String, u64, u64)>,
    }

    impl NetBytes {
        /// (received, sent) since the previous call; 0 for an interface seen the first time.
        pub fn delta(&mut self, keep: fn(&str) -> bool) -> (u64, u64) {
            self.per_iface.clear();
            // SAFETY: `sysctl` writes at most `len` bytes into `buf` (null only asks for the size).
            let iflist = |buf: *mut u8, len: &mut usize| unsafe {
                let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
                libc::sysctl(mib.as_mut_ptr(), mib.len() as _, buf.cast(), len, std::ptr::null_mut(), 0) == 0
            };
            let mut len = self.buf.len();
            if !iflist(self.buf.as_mut_ptr(), &mut len) {
                // Too small (or empty on the first call): ask for the size, with room to grow.
                let asked = iflist(std::ptr::null_mut(), &mut len);
                self.buf.resize(len + len / 4 + 256, 0);
                len = self.buf.len();
                if !asked || !iflist(self.buf.as_mut_ptr(), &mut len) {
                    return (0, 0);
                }
            }
            let (mut down, mut up, mut at) = (0u64, 0u64, 0usize);
            self.live.clear();
            while at + std::mem::size_of::<libc::if_msghdr>() <= len {
                // SAFETY: the kernel wrote whole messages; reads stay inside `len` and are unaligned-safe.
                let h: libc::if_msghdr = unsafe { std::ptr::read_unaligned(self.buf.as_ptr().add(at).cast()) };
                let next = at + (h.ifm_msglen as usize).max(1);
                if h.ifm_type == libc::RTM_IFINFO2 as u8 && next <= len && h.ifm_msglen as usize >= std::mem::size_of::<libc::if_msghdr2>()
                {
                    // SAFETY: the length check above covers the whole struct.
                    let m: libc::if_msghdr2 = unsafe { std::ptr::read_unaligned(self.buf.as_ptr().add(at).cast()) };
                    let (idx, rx, tx) = (m.ifm_index, m.ifm_data.ifi_ibytes, m.ifm_data.ifi_obytes);
                    let e = self.seen.entry(idx).or_insert_with(|| {
                        let mut name = [0 as libc::c_char; libc::IF_NAMESIZE];
                        // SAFETY: `name` is IF_NAMESIZE bytes, as if_indextoname requires.
                        let p = unsafe { libc::if_indextoname(idx as _, name.as_mut_ptr()) };
                        // SAFETY: on success `p` is the NUL-terminated `name`.
                        let text = if p.is_null() { None } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_str().ok() };
                        let counted = text.is_some_and(keep);
                        (counted, rx, tx, text.unwrap_or_default().to_string())
                    });
                    if e.0 {
                        let (dr, dt) = (rx.saturating_sub(e.1), tx.saturating_sub(e.2));
                        down += dr;
                        up += dt;
                        self.per_iface.push((e.3.clone(), dr, dt));
                    }
                    (e.1, e.2) = (rx, tx);
                    self.live.push(idx);
                }
                at = next;
            }
            if self.live.len() != self.seen.len() {
                self.seen.retain(|i, _| self.live.contains(i));
            }
            (down, up)
        }
    }

    pub fn cpu_ticks() -> Option<Ticks> {
        let mut count: libc::natural_t = 0;
        let mut info: libc::processor_info_array_t = std::ptr::null_mut();
        let mut info_count: libc::mach_msg_type_number_t = 0;
        // SAFETY: standard mach call; the returned array is released with vm_deallocate below.
        unsafe {
            let r = libc::host_processor_info(host(), libc::PROCESSOR_CPU_LOAD_INFO, &mut count, &mut info, &mut info_count);
            if r != 0 || info.is_null() {
                return None;
            }
            let raw = std::slice::from_raw_parts(info as *const u32, info_count as usize);
            let ticks = raw.as_chunks::<4>().0.to_vec();
            #[allow(deprecated)]
            let task = libc::mach_task_self();
            libc::vm_deallocate(
                task,
                info as libc::vm_address_t,
                info_count as libc::vm_size_t * std::mem::size_of::<i32>() as libc::vm_size_t,
            );
            Some(ticks)
        }
    }

    pub fn memory() -> Option<Breakdown> {
        // Only the first part, which every macOS knows and which holds all that is read here. Asked for the whole struct of a
        // newer macOS, an older one writes an error into its log each time.
        const COUNT: usize = std::mem::offset_of!(libc::vm_statistics64, swapped_count) / size_of::<libc::integer_t>();
        // SAFETY: zeroed POD struct, whose first part the kernel fills; count is smaller than the struct.
        let mut vm: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
        let mut count = COUNT as libc::mach_msg_type_number_t;
        let r =
            unsafe { libc::host_statistics64(host(), libc::HOST_VM_INFO64, (&mut vm as *mut libc::vm_statistics64).cast(), &mut count) };
        if r != 0 {
            return None;
        }
        // SAFETY: sysconf has no preconditions.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
        let (internal, purgeable) = (vm.internal_page_count as u64, vm.purgeable_count as u64);
        Some(Breakdown {
            app: internal.saturating_sub(purgeable) * page,
            wired: vm.wire_count as u64 * page,
            compressed: vm.compressor_page_count as u64 * page,
            cached: (vm.external_page_count as u64 + purgeable) * page,
            free: vm.free_count as u64 * page,
            compressions: vm.compressions,
            decompressions: vm.decompressions,
            swap_ins: vm.swapins,
            swap_outs: vm.swapouts,
        })
    }

    /// (performance cores, efficiency cores); `(0, 0)` on Intel Macs.
    pub fn perf_cores() -> (u32, u32) {
        let read = |name: &std::ffi::CStr| -> u32 {
            let mut v: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>();
            // SAFETY: valid NUL-terminated name and a correctly sized out buffer.
            let r = unsafe { libc::sysctlbyname(name.as_ptr(), (&mut v as *mut libc::c_int).cast(), &mut len, std::ptr::null_mut(), 0) };
            if r == 0 {
                v.max(0) as u32
            } else {
                0
            }
        };
        (read(c"hw.perflevel0.logicalcpu"), read(c"hw.perflevel1.logicalcpu"))
    }

    /// What macOS calls these two groups: "Performance" and "Efficiency", or "Super" and "Performance"
    /// on the M5 Pro and Max. `None` on Intel Macs.
    pub fn core_names() -> Option<&'static [String; 2]> {
        static NAMES: std::sync::OnceLock<Option<[String; 2]>> = std::sync::OnceLock::new();
        let read = |name: &std::ffi::CStr| -> Option<String> {
            let mut text = [0u8; 64];
            let mut len = text.len();
            // SAFETY: a valid NUL-terminated name, and an out buffer of the length that is passed.
            let r = unsafe { libc::sysctlbyname(name.as_ptr(), text.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
            let text = std::ffi::CStr::from_bytes_until_nul(&text).ok()?.to_str().ok()?.trim();
            (r == 0 && !text.is_empty()).then(|| text.to_string())
        };
        NAMES.get_or_init(|| Some([read(c"hw.perflevel0.name")?, read(c"hw.perflevel1.name")?])).as_ref()
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    #[derive(Default)]
    pub struct NetBytes {
        pub per_iface: Vec<(String, u64, u64)>,
    }
    impl NetBytes {
        pub fn delta(&mut self, _: fn(&str) -> bool) -> (u64, u64) {
            self.per_iface.clear();
            (0, 0)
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
}

pub use imp::{core_names, cpu_ticks, memory, perf_cores, NetBytes};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_split_and_wraparound() {
        let prev = vec![[0, 0, 0, 0], [0, 0, 0, 0]];
        let cur = vec![[50, 50, 0, 0], [0, 0, 100, 0]];
        let l = load_between(&prev, &cur);
        assert_eq!((l.user, l.system, l.idle), (25.0, 25.0, 50.0));
        assert_eq!(l.cores, vec![100.0, 0.0]);
        // counters that wrapped between samples still give a sane delta
        let prev = vec![[u32::MAX - 9, 0, 0, 0]];
        let cur = vec![[10, 0, 20, 0]];
        let l = load_between(&prev, &cur);
        assert_eq!(l.cores, vec![50.0]); // 20 busy of 40 total
        assert_eq!(load_between(&vec![[1, 1, 1, 1]], &vec![[1, 1, 1, 1]]).idle, 0.0);
    }

    #[test]
    fn paging_rates_skip_resets_and_long_gaps() {
        let at = |compressions, swap_outs| Breakdown { compressions, swap_outs, ..Breakdown::default() };
        let r = Paging::between(&at(100, 10), &at(300, 40), 2.0);
        assert_eq!((r.compress, r.swap_out, r.swap_in), (100.0, 15.0, 0.0));
        assert_eq!(Paging::between(&at(500, 0), &at(20, 0), 1.0).compress, 0.0, "a counter reset is no spike");
        assert_eq!(Paging::between(&at(0, 0), &at(9_000, 0), 3600.0), Paging::default(), "a sleep gap is not compared");
        assert_eq!(Paging::between(&at(0, 0), &at(9, 0), 0.0), Paging::default());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_host_numbers_are_plausible() {
        let a = cpu_ticks().expect("cpu ticks");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let b = cpu_ticks().expect("cpu ticks");
        let l = load_between(&a, &b);
        assert!(!l.cores.is_empty());
        assert!((l.user + l.system + l.idle - 100.0).abs() < 0.5, "{l:?}");
        let m = memory().expect("memory");
        assert!(m.used() > 0 && m.free > 0 && m.wired > 0, "{m:?}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn net_bytes_count_loopback_traffic() {
        let mut n = NetBytes::default();
        let sys = || sysinfo::Networks::new_with_refreshed_list().unwrap();
        let (mut nets, keep): (_, fn(&str) -> bool) = (sys(), |n| n == "lo0");
        n.delta(|n| n == "lo0");
        let (a, b) = (std::net::UdpSocket::bind("127.0.0.1:0").unwrap(), std::net::UdpSocket::bind("127.0.0.1:0").unwrap());
        for _ in 0..100 {
            a.send_to(&[0u8; 1000], b.local_addr().unwrap()).unwrap();
        }
        let (down, up) = n.delta(|n| n == "lo0");
        nets.refresh(true);
        let theirs: u64 = nets.iter().filter(|(k, _)| keep(&k.to_string_lossy())).map(|(_, d)| d.total_received()).sum();
        assert!(down >= 100_000 && up >= 100_000, "{down} {up}");
        assert!(theirs >= down, "sysinfo total {theirs}");
        let per_iface: u64 = n.per_iface.iter().map(|(_, d, _)| d).sum();
        assert_eq!(per_iface, down, "the per-interface rows add up to the total");
    }
}
