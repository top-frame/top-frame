//! The process table on Linux, read from `/proc`.

use super::{Proc, NO_TTY};
use std::{
    fs,
    time::{Duration, SystemTime},
};

/// Terminal output this recent counts as working (scans run every 5 s). The kernel moves a terminal's
/// modification time in steps of 8 seconds, so one that is written to all the time can look 8 s old.
pub const TTY_FRESH: Duration = Duration::from_secs(16);

/// The kernel cuts a process name to this many bytes.
const COMM_MAX: usize = 15;

/// The fields used of one `/proc/<pid>/stat`.
#[derive(Debug, PartialEq)]
struct Stat {
    comm: String,
    /// It ended, and only its parent has not taken note yet.
    zombie: bool,
    ppid: i32,
    tty: u32,
    /// Clock ticks: its own user and system time plus that of the children it already waited for.
    ticks: u64,
}

/// `pid (comm) state ppid pgrp session tty_nr tpgid flags minflt cminflt majflt cmajflt utime stime cutime cstime ...`.
/// The name can hold spaces and parentheses, so it ends at the last one.
fn parse_stat(text: &str) -> Option<Stat> {
    let (start, end) = (text.find('(')?, text.rfind(')')?);
    let f: Vec<&str> = text.get(end + 1..)?.split_whitespace().collect();
    let ticks = |i: usize| f.get(i)?.parse::<i64>().ok().map(|t| t.max(0) as u64);
    Some(Stat {
        comm: text.get(start + 1..end)?.to_string(),
        zombie: *f.first()? == "Z",
        ppid: f.get(1)?.parse().ok()?,
        tty: f.get(4)?.parse::<i32>().ok()? as u32,
        ticks: ticks(11)? + ticks(12)? + ticks(13)? + ticks(14)?,
    })
}

fn stat(pid: i32) -> Option<Stat> {
    // A name need not be UTF-8.
    parse_stat(&String::from_utf8_lossy(&fs::read(format!("/proc/{pid}/stat")).ok()?))
}

fn args(pid: i32) -> Vec<String> {
    let raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    raw.split(|&b| b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect()
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The full program name: the kernel's own copy is cut short, and Node names its main thread `MainThread`.
fn full_name(comm: &str, program: Option<&str>) -> String {
    match program.map(base) {
        Some(p) if comm == "MainThread" || comm.len() >= COMM_MAX && p.starts_with(comm) => p.to_string(),
        _ => comm.to_string(),
    }
}

/// Every running process in `/proc`.
pub fn scan() -> Vec<Proc> {
    let Ok(dir) = fs::read_dir("/proc") else { return vec![] };
    dir.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
        .filter_map(|pid| {
            let s = stat(pid).filter(|s| !s.zombie)?;
            let program = if s.comm.len() >= COMM_MAX || s.comm == "MainThread" { args(pid).into_iter().next() } else { None };
            let name = full_name(&s.comm, program.as_deref());
            Some(Proc { pid, ppid: s.ppid, name, tdev: if s.tty == 0 { NO_TTY } else { s.tty } })
        })
        .collect()
}

/// The script a `node`/`python` process runs: its first argument that is not an option.
pub fn script_of(pid: i32) -> Option<String> {
    args(pid).into_iter().skip(1).find(|a| !a.starts_with('-'))
}

pub fn path_of(pid: i32) -> Option<String> {
    fs::read_link(format!("/proc/{pid}/exe")).ok().map(|p| p.to_string_lossy().into_owned())
}

/// CPU time of a process plus that of its children it already reaped, in nanoseconds.
pub fn cpu_ns(pid: i32) -> Option<u64> {
    // SAFETY: sysconf reads a constant of the running system.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    Some(stat(pid)?.ticks * (1_000_000_000 / hz))
}

/// `/dev` path of a terminal's device number: pseudo terminals and the text consoles.
fn tty_path(dev: u32) -> Option<String> {
    let (major, minor) = (dev >> 8 & 0xfff, dev & 0xff | dev >> 12 & 0xfff00);
    match major {
        136..=143 => Some(format!("/dev/pts/{}", (major - 136) * 256 + minor)),
        4 if minor < 64 => Some(format!("/dev/tty{minor}")),
        _ => None,
    }
}

/// When a terminal last got output: writing to a tty updates its modification time.
pub fn tty_written(tdev: u32) -> Option<SystemTime> {
    if tdev == NO_TTY {
        return None;
    }
    fs::metadata(tty_path(tdev)?).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_lines_are_read_past_names_with_spaces_and_parentheses() {
        let line = "4242 (tmux: (x) y) S 77 4242 4242 34817 4250 4194304 900 5000 0 3 12 30 400 58 20 0 1 0 99 1 2 3";
        assert_eq!(parse_stat(line), Some(Stat { comm: "tmux: (x) y".into(), zombie: false, ppid: 77, tty: 34817, ticks: 500 }));
        assert!(parse_stat("7 (claude) Z 1 7 7 0 -1 4228108 1494 4836 0 0 0 1 5 2 20 0 1 0 97560 0").unwrap().zombie);
        assert_eq!(parse_stat("4242 (cut"), None);
        assert_eq!(parse_stat(""), None);
    }

    #[test]
    fn terminals_have_their_path() {
        assert_eq!(tty_path(34817).as_deref(), Some("/dev/pts/1"));
        assert_eq!(tty_path(136 << 8 | 0xff).as_deref(), Some("/dev/pts/255"));
        assert_eq!(tty_path(137 << 8 | 4).as_deref(), Some("/dev/pts/260"));
        assert_eq!(tty_path(4 << 8 | 2).as_deref(), Some("/dev/tty2"));
        assert_eq!(tty_path(4 << 8 | 64), None, "a serial port");
    }

    #[test]
    fn cut_names_are_completed_from_the_program() {
        assert_eq!(full_name("gnome-calculato", Some("/usr/bin/gnome-calculator")), "gnome-calculator");
        assert_eq!(full_name("MainThread", Some("node")), "node");
        assert_eq!(full_name("a-title-of-its-own", Some("/usr/bin/python3")), "a-title-of-its-own");
        assert_eq!(full_name("claude", Some("/usr/bin/node")), "claude");
        assert_eq!(full_name("gnome-calculato", None), "gnome-calculato");
    }

    /// A real terminal: a process on it is seen there, and writing to it moves its time.
    #[test]
    fn output_on_a_pseudo_terminal_is_noticed() {
        use std::process::{Command, Stdio};
        // `script` runs a command on a pseudo terminal of its own; not every machine has it.
        let Ok(mut child) = Command::new("script")
            .args(["-qec", "while :; do echo x; sleep 0.2; done", "/dev/null"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let root = child.id() as i32;
        let mut seen = None;
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            seen = scan().into_iter().find(|p| p.ppid == root && p.tdev != NO_TTY);
            if seen.is_some() {
                break;
            }
        }
        let age = seen.as_ref().and_then(|p| tty_written(p.tdev)).map(|t| t.elapsed().unwrap_or_default());
        let _ = child.kill();
        let _ = child.wait();
        assert!(age.is_some_and(|a| a < TTY_FRESH), "{seen:?} {age:?}");
    }
}
