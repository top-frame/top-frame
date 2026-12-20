//! Energy use per process, from the kernel's billed-energy counter (`proc_pid_rusage` with
//! RUSAGE_INFO_V4: nanojoules each process has been billed since it started). Read on demand only:
//! the Battery page asks for a one-second measurement, and the sampler keeps one snapshot of every
//! process when the adapter comes off. macOS only; elsewhere `top` says it is unsupported.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::Serialize;
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::time::Duration;

/// Billed energy in nanojoules per process id, since each process started.
pub type Totals = HashMap<i32, u64>;

/// The totals taken when the adapter came off, and when (unix seconds).
#[derive(Clone, Debug, Default)]
pub struct Unplug {
    pub at: u64,
    pub totals: Totals,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Row {
    pub pid: i32,
    pub name: String,
    /// Percent of all the energy used in the window.
    pub share: f64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Report {
    /// Who used the energy during the last second, biggest first.
    pub top: Vec<Row>,
    /// Who used it since the adapter came off; `None` when it has not come off since launch.
    pub since_unplugged: Option<Vec<Row>>,
    pub unplugged_at: Option<u64>,
}

/// Energy used between two readings, per pid. A pid missing from `prev` counts in full only when
/// `new_counts` is set (its process started after `prev` was read). A counter that went back means
/// the pid was reused, so it counts as nothing.
pub fn deltas(prev: &Totals, cur: &Totals, new_counts: bool) -> Vec<(i32, u64)> {
    cur.iter()
        .map(|(&pid, &now)| {
            let used = match prev.get(&pid) {
                Some(&before) => now.saturating_sub(before),
                None if new_counts => now,
                None => 0,
            };
            (pid, used)
        })
        .collect()
}

/// The `take` biggest users as shares of all the energy in `deltas`, biggest first. Empty when
/// nothing used any energy.
pub fn rank(deltas: &[(i32, u64)], take: usize) -> Vec<(i32, f64)> {
    let total: u128 = deltas.iter().map(|d| u128::from(d.1)).sum();
    if total == 0 {
        return Vec::new();
    }
    let mut users: Vec<(i32, u64)> = deltas.iter().copied().filter(|d| d.1 > 0).collect();
    users.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    users.truncate(take);
    users.into_iter().map(|(pid, e)| (pid, 100.0 * e as f64 / total as f64)).collect()
}

/// Billed energy of every process this user can read.
#[cfg(target_os = "macos")]
pub fn totals() -> Totals {
    let mut out = Totals::new();
    // SAFETY: a null buffer asks only for the number of processes.
    let n = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if n <= 0 {
        return out;
    }
    // A few spare slots: processes can start between the two calls.
    let mut pids = vec![0i32; n as usize + 32];
    // SAFETY: the buffer holds `pids.len()` ints, and the size is given in bytes.
    let got = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * std::mem::size_of::<i32>()) as libc::c_int) };
    for &pid in pids.iter().take(got.max(0) as usize).filter(|&&p| p > 0) {
        if let Some(nj) = billed_energy(pid) {
            out.insert(pid, nj);
        }
    }
    out
}

#[cfg(not(target_os = "macos"))]
pub fn totals() -> Totals {
    Totals::new()
}

#[cfg(target_os = "macos")]
fn billed_energy(pid: i32) -> Option<u64> {
    let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    // SAFETY: the buffer is a `rusage_info_v4`, the struct the RUSAGE_INFO_V4 flavour fills.
    let r = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, &mut info as *mut _ as *mut libc::rusage_info_t) };
    (r == 0).then_some(info.ri_billed_energy)
}

#[cfg(target_os = "macos")]
fn process_name(pid: i32) -> String {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer and its length are passed together.
    let n = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n > 0 {
        String::from_utf8_lossy(&buf[..n as usize]).into_owned()
    } else {
        format!("pid {pid}")
    }
}

#[cfg(target_os = "macos")]
fn named(ranked: &[(i32, f64)]) -> Vec<Row> {
    ranked.iter().map(|&(pid, share)| Row { pid, name: process_name(pid), share }).collect()
}

/// Measures one second, then ranks the users. `unplug` is the snapshot from when the adapter came
/// off, if it has; the "since unplugged" list is measured against it.
#[cfg(target_os = "macos")]
pub fn top(unplug: Option<&Unplug>) -> Result<Report, String> {
    let first = totals();
    std::thread::sleep(Duration::from_secs(1));
    let second = totals();
    let top = named(&rank(&deltas(&first, &second, false), 10));
    let since_unplugged = unplug.map(|u| named(&rank(&deltas(&u.totals, &totals(), true), 10)));
    Ok(Report { top, since_unplugged, unplugged_at: unplug.map(|u| u.at) })
}

#[cfg(not(target_os = "macos"))]
pub fn top(_unplug: Option<&Unplug>) -> Result<Report, String> {
    Err(crate::platform::unsupported("energy attribution"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn totals_of(pairs: &[(i32, u64)]) -> Totals {
        pairs.iter().copied().collect()
    }

    #[test]
    fn deltas_count_new_processes_only_when_asked() {
        let prev = totals_of(&[(1, 100), (2, 50)]);
        let cur = totals_of(&[(1, 160), (2, 40), (3, 30)]);
        let mut a = deltas(&prev, &cur, false);
        a.sort();
        assert_eq!(a, vec![(1, 60), (2, 0), (3, 0)], "pid 2 went back (reused): nothing; pid 3 is new: nothing yet");
        let mut b = deltas(&prev, &cur, true);
        b.sort();
        assert_eq!(b, vec![(1, 60), (2, 0), (3, 30)], "a process that started after the snapshot counts in full");
    }

    #[test]
    fn ranking_gives_shares_of_all_energy_biggest_first() {
        let d = [(7, 100), (8, 300), (9, 0), (10, 600)];
        assert_eq!(rank(&d, 2), vec![(10, 60.0), (8, 30.0)]);
        assert_eq!(rank(&d, 10).len(), 3, "idle processes are left out");
        assert!(rank(&[(1, 0)], 10).is_empty(), "no energy at all ranks nothing");
    }

    /// Manual check on a Mac: `cargo test energy_this_mac -- --ignored --nocapture` (takes a second).
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn energy_this_mac() {
        let readable = totals().len();
        println!("{readable} processes report billed energy");
        for row in top(None).expect("measure").top {
            println!("{row:?}");
        }
    }
}
