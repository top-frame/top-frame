//! The process table on macOS, read through libproc and sysctl without spawning anything.

use super::{Proc, NO_TTY};
use std::{
    ffi::{c_char, CStr},
    time::{Duration, SystemTime},
};

/// Terminal output this recent counts as working (scans run every 5 s).
pub const TTY_FRESH: Duration = Duration::from_secs(8);

extern "C" {
    fn devname(dev: libc::dev_t, kind: libc::mode_t) -> *const c_char;
    fn mach_timebase_info(info: *mut [u32; 2]) -> i32;
}

fn cstr(b: &[c_char]) -> String {
    // SAFETY: both arrays are NUL-padded fixed buffers; `from_bytes_until_nul` stays inside.
    let bytes = unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<u8>(), b.len()) };
    CStr::from_bytes_until_nul(bytes).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Every process visible to this user: one `proc_listallpids` plus one `proc_pidinfo` each
/// (about a millisecond for 700 processes), instead of one `pgrep` child per app name.
pub fn scan() -> Vec<Proc> {
    let mut pids = vec![0i32; 4096];
    // SAFETY: the buffer holds `len` pids and the size passed is its size in bytes.
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * 4) as i32) };
    if n <= 0 {
        return vec![];
    }
    pids.truncate(n as usize);
    pids.into_iter()
        .filter(|&p| p > 0)
        .filter_map(|pid| {
            // SAFETY: zeroed POD out-struct of exactly the size passed.
            let mut bi: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
            let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
            let r = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut bi as *mut libc::proc_bsdinfo).cast(), size) };
            if r != size {
                return None;
            }
            let name = Some(cstr(&bi.pbi_name)).filter(|s| !s.is_empty()).unwrap_or_else(|| cstr(&bi.pbi_comm));
            Some(Proc { pid, ppid: bi.pbi_ppid as i32, name, tdev: bi.e_tdev })
        })
        .collect()
}

/// The script a `node`/`python` process runs: `argv[1]`, from `KERN_PROCARGS2`.
pub fn script_of(pid: i32) -> Option<String> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    // The size first. Given a buffer smaller than the arguments plus the environment, the kernel
    // fills it with the END of that area, so a process with a large environment would have its
    // script looked for among its variables.
    let mut len = 0usize;
    // SAFETY: valid MIB; a null buffer only asks for the size.
    if unsafe { libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) } != 0 {
        return None;
    }
    let mut buf = vec![0u8; len.clamp(4, 1 << 20)];
    len = buf.len();
    // SAFETY: valid MIB and a buffer of `len` bytes.
    let r = unsafe { libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
    if r != 0 || len < 4 {
        return None;
    }
    // argc, then the executable path, NUL padding, then argv[0], argv[1], ..., then the
    // environment: only the argc arguments count (a bare REPL has no script, not `PWD=...`).
    let argc = i32::from_ne_bytes(buf[..4].try_into().ok()?).max(0) as usize;
    let parts = buf[4..len].split(|&b| b == 0).filter(|s| !s.is_empty()).skip(1);
    parts.take(argc).skip(1).map(|a| String::from_utf8_lossy(a).into_owned()).find(|a| !a.starts_with('-'))
}

pub fn path_of(pid: i32) -> Option<String> {
    crate::netapps::path_of(pid)
}

fn timebase() -> (u64, u64) {
    static TB: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
    *TB.get_or_init(|| {
        let mut tb = [0u32; 2];
        // SAFETY: fills two u32s (numer, denom).
        unsafe { mach_timebase_info(&mut tb) };
        if tb[1] == 0 {
            (1, 1)
        } else {
            (u64::from(tb[0]), u64::from(tb[1]))
        }
    })
}

/// CPU time of a process plus that of its children it already reaped, in nanoseconds.
pub fn cpu_ns(pid: i32) -> Option<u64> {
    // SAFETY: zeroed POD out-struct of the V2 flavour's size.
    let mut ri: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, (&mut ri as *mut libc::rusage_info_v2).cast()) };
    if r != 0 {
        return None;
    }
    // On Apple silicon these are Mach ticks, not nanoseconds.
    let (n, d) = timebase();
    Some((ri.ri_user_time + ri.ri_system_time + ri.ri_child_user_time + ri.ri_child_system_time) * n / d)
}

/// When a terminal last got output: writing to a tty updates its modification time.
pub fn tty_written(tdev: u32) -> Option<SystemTime> {
    if tdev == NO_TTY || tdev == 0 {
        return None;
    }
    // SAFETY: devname returns a static buffer or NULL.
    let name = unsafe { devname(tdev as libc::dev_t, libc::S_IFCHR) };
    if name.is_null() {
        return None;
    }
    // SAFETY: non-null, NUL-terminated.
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    std::fs::metadata(format!("/dev/{name}")).and_then(|m| m.modified()).ok()
}
