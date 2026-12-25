//! The process table on Windows, from one Toolhelp snapshot.

use super::{Proc, NO_TTY};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

/// Unused: Windows does not say when a console last got output (see `tty_written`).
pub const TTY_FRESH: Duration = Duration::ZERO;

/// Closed when it goes out of scope.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a valid handle this value owns, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// `Code.exe` as `Code`: the names people know, and the ones the agent list has.
fn program(file: &[u16]) -> String {
    let end = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    let name = String::from_utf16_lossy(&file[..end]);
    match name.len().checked_sub(4) {
        Some(n) if name.is_char_boundary(n) && name[n..].eq_ignore_ascii_case(".exe") => name[..n].to_string(),
        _ => name,
    }
}

/// Every process on this machine.
pub fn scan() -> Vec<Proc> {
    // SAFETY: no pointers; the handle is checked and then owned.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return vec![];
    }
    let snap = Handle(snap);
    // SAFETY: a plain C struct for which all zeros is valid; `dwSize` is set as the calls require.
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut out = vec![];
    // SAFETY: a live snapshot and an entry of the size it states.
    let mut more = unsafe { Process32FirstW(snap.0, &mut e) } != 0;
    while more {
        out.push(Proc { pid: e.th32ProcessID as i32, ppid: e.th32ParentProcessID as i32, name: program(&e.szExeFile), tdev: NO_TTY });
        // SAFETY: as above.
        more = unsafe { Process32NextW(snap.0, &mut e) } != 0;
    }
    out
}

/// One process as sysinfo reads it, for the two things the snapshot lacks.
fn details(pid: i32, what: sysinfo::ProcessRefreshKind) -> Option<sysinfo::System> {
    let mut sys = sysinfo::System::new().ok()?;
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[sysinfo::Pid::from_u32(pid as u32)]), false, what);
    Some(sys)
}

/// Windows paths with the separators the shared code splits at.
fn slashes(path: &std::ffi::OsStr) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The script a `node`/`python` process runs: its first argument that is not an option.
pub fn script_of(pid: i32) -> Option<String> {
    let sys = details(pid, sysinfo::ProcessRefreshKind::nothing().with_cmd(sysinfo::UpdateKind::Always))?;
    let p = sys.process(sysinfo::Pid::from_u32(pid as u32))?;
    p.cmd().iter().skip(1).map(|a| slashes(a)).find(|a| !a.starts_with('-'))
}

pub fn path_of(pid: i32) -> Option<String> {
    let sys = details(pid, sysinfo::ProcessRefreshKind::nothing().with_exe(sysinfo::UpdateKind::Always))?;
    sys.process(sysinfo::Pid::from_u32(pid as u32))?.exe().map(|p| slashes(p.as_os_str()))
}

/// CPU time of a process in nanoseconds. Windows does not add the time of children that ended.
pub fn cpu_ns(pid: i32) -> Option<u64> {
    // SAFETY: no pointers; a refusal is a null handle.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid as u32) };
    if h.is_null() {
        return None;
    }
    let h = Handle(h);
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut born, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: a live handle and four out-structs.
    if unsafe { GetProcessTimes(h.0, &mut born, &mut ended, &mut kernel, &mut user) } == 0 {
        return None;
    }
    // In steps of 100 ns.
    let t = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    Some((t(kernel) + t(user)) * 100)
}

/// Never known here: only the processor time tells whether an agent works.
pub fn tty_written(_tdev: u32) -> Option<SystemTime> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_names_lose_their_extension() {
        let w = |s: &str| s.encode_utf16().chain([0, 0]).collect::<Vec<u16>>();
        assert_eq!(program(&w("Code.exe")), "Code");
        assert_eq!(program(&w("claude.EXE")), "claude");
        assert_eq!(program(&w("System")), "System");
        assert_eq!(program(&w("2.1.3.exe")), "2.1.3");
        assert_eq!(program(&w("")), "");
    }

    #[test]
    fn this_process_has_a_path() {
        let path = path_of(std::process::id() as i32).expect("own path");
        assert!(path.contains('/') && !path.contains('\\'), "{path}");
    }
}
