//! Process, identity and file-mode helpers with one name per operation on every platform.
//!
//! Unix uses the libc calls the app always used. Windows has no signals, no process groups in the
//! POSIX sense and no owner or mode bits, so each helper says what it does there: a stop or
//! continue request fails (the caller already treats a failed signal as "not done"), a file mode
//! is a no-op because the per-user temp and app folders are private by their ACL, and a resource
//! limit is skipped. The docs say which sandbox guarantees hold on which platform.

use std::{
    fs::{Metadata, OpenOptions},
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    time::Duration,
};

#[cfg(unix)]
pub use libc::{SIGCONT, SIGKILL, SIGSTOP, SIGTERM, SIGUSR1};

// Windows has no signal numbers. These values only ever reach `kill` below, which maps them to
// the operations Windows has (terminate) or refuses the rest.
#[cfg(windows)]
pub const SIGTERM: i32 = 15;
#[cfg(windows)]
pub const SIGKILL: i32 = 9;
#[cfg(windows)]
pub const SIGSTOP: i32 = 19;
#[cfg(windows)]
pub const SIGCONT: i32 = 18;
#[cfg(windows)]
pub const SIGUSR1: i32 = 10;

/// Sends `sig` to `pid`. Returns 0 on success and -1 on failure, like `kill(2)`, so callers keep
/// their existing checks. On Windows only terminate (TERM and KILL) is possible.
#[cfg(unix)]
pub fn kill(pid: i32, sig: i32) -> i32 {
    // SAFETY: kill(2) has no memory preconditions; a stale pid fails with ESRCH.
    unsafe { libc::kill(pid, sig) }
}

#[cfg(windows)]
pub fn kill(pid: i32, sig: i32) -> i32 {
    if sig != SIGTERM && sig != SIGKILL {
        return -1;
    }
    match pid.try_into() {
        Ok(pid) if terminate_pid(pid) => 0,
        _ => -1,
    }
}

/// Terminates one process by id. Windows only; `TerminateProcess` through `taskkill`, so the
/// app needs no extra Win32 bindings for it.
#[cfg(windows)]
fn terminate_pid(pid: u32) -> bool {
    no_window(&mut Command::new("taskkill"))
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Sends `sig` to the process group led by `pid` (unix), or terminates the process tree (Windows).
pub fn kill_group(pid: u32, sig: i32) -> i32 {
    #[cfg(unix)]
    {
        // SAFETY: as in `kill`; a negative pid addresses the group.
        unsafe { libc::kill(-(pid as i32), sig) }
    }
    #[cfg(windows)]
    {
        let _ = sig;
        if terminate_pid(pid) {
            0
        } else {
            -1
        }
    }
}

/// Whether anything in the group led by `pid` is still alive (unix: signal 0 succeeds or the
/// group exists under another owner). Windows: false, see below.
pub fn group_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: signal 0 only checks that the group exists.
        unsafe { libc::kill(-(pid as i32), 0) == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
    }
    // Windows has no process groups here: the caller waits on the child itself, and `kill_group`
    // ends the whole tree when a timeout hits.
    #[cfg(windows)]
    {
        let _ = pid;
        false
    }
}

/// Lowers the scheduling priority of `pid` by `nice` (unix). Windows: returns -1 (not supported).
pub fn set_priority(pid: u32, nice: i32) -> i32 {
    #[cfg(unix)]
    {
        // SAFETY: setpriority(2) on a pid we spawned or were told to renice.
        unsafe { libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, nice) }
    }
    #[cfg(windows)]
    {
        let _ = (pid, nice);
        -1
    }
}

/// The real user id (unix). Windows has no uid (0 here); callers that compare owners use `owned_by_me`.
pub fn current_uid() -> u32 {
    #[cfg(unix)]
    {
        // SAFETY: getuid takes no arguments and cannot fail.
        unsafe { libc::getuid() }
    }
    #[cfg(windows)]
    {
        0
    }
}

/// Whether `meta` belongs to the user running this process. Windows: always true, because the
/// folders the app writes into are private to the user by their ACL.
pub fn owned_by_me(meta: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid takes no arguments and cannot fail.
        meta.uid() == unsafe { libc::geteuid() }
    }
    #[cfg(windows)]
    {
        let _ = meta;
        true
    }
}

/// Permission bits of `meta`. Windows has no group or world write bits to check, so it reports 0
/// (nothing is open to others that the mode can show).
pub fn mode_bits(meta: &Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode()
    }
    #[cfg(windows)]
    {
        let _ = meta;
        0
    }
}

/// Sets the permission bits of a file or folder (unix). Windows: no-op, the ACL already keeps it
/// to the user.
pub fn set_mode(path: impl AsRef<Path>, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(windows)]
    {
        let _ = (path, mode);
        Ok(())
    }
}

/// Sets the permission bits of an open file (unix). Windows: no-op, as for `set_mode`.
pub fn set_file_mode(file: &std::fs::File, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(mode))
    }
    #[cfg(windows)]
    {
        let _ = (file, mode);
        Ok(())
    }
}

/// Creates new files with `mode` on unix. Windows: the options are returned unchanged.
pub fn with_mode(options: &mut OpenOptions, mode: u32) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    #[cfg(windows)]
    let _ = mode;
    options
}

/// `CREATE_NO_WINDOW`: the GUI build has no console, so a console program it starts would open one.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Starts a console program (curl, PowerShell...) without a console window flashing up. Windows
/// only; a no-op on unix, where a child never opens a window by itself.
pub fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Starts `cmd` as the leader of its own process group, so the whole tree can be ended together.
pub fn own_group(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_PROCESS_GROUP: the child does not share our Ctrl+C group.
        cmd.creation_flags(0x0000_0200 | CREATE_NO_WINDOW);
    }
}

/// CPU seconds, open files and file size limits for a child (unix, applied before exec). Windows
/// has no rlimit: the child runs without these caps, and the caller's timeout still applies.
pub fn cap_resources(cmd: &mut Command, cpu_seconds: u64, max_file_bytes: u64, max_open_files: u64) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: runs between fork and exec and only calls async-signal-safe setrlimit.
        unsafe {
            cmd.pre_exec(move || {
                for (resource, value) in [
                    (libc::RLIMIT_CPU, cpu_seconds as libc::rlim_t),
                    (libc::RLIMIT_FSIZE, max_file_bytes as libc::rlim_t),
                    (libc::RLIMIT_NOFILE, max_open_files as libc::rlim_t),
                    (libc::RLIMIT_CORE, 0 as libc::rlim_t),
                ] {
                    let limit = libc::rlimit { rlim_cur: value, rlim_max: value };
                    if libc::setrlimit(resource, &limit) != 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        let _ = (cmd, cpu_seconds, max_file_bytes, max_open_files);
    }
}

/// The signal that ended a child, if any (unix). Windows exit codes have no signals.
pub fn exit_signal(status: &ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    }
    #[cfg(windows)]
    {
        let _ = status;
        None
    }
}

/// The parent process id (unix). Windows: 0, so the "parent went away" watchdog never fires and
/// the UI process relies on its window closing instead.
pub fn parent_pid() -> u32 {
    #[cfg(unix)]
    {
        // SAFETY: getppid has no preconditions.
        unsafe { libc::getppid() as u32 }
    }
    #[cfg(windows)]
    {
        0
    }
}

/// Connects this GUI-subsystem binary to the console it was started from, so `topframe status`
/// and the other command line output show up in a terminal on Windows.
#[cfg(windows)]
pub fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: plain call; fails harmlessly when there is no parent console.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// The real uid that owns process `pid`, where it can be read cheaply (Linux: `/proc`). Other
/// platforms return `None` and the caller falls back to what sysinfo reports.
pub fn process_owner(pid: u32) -> Option<u32> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        // `Uid:` lists real, effective, saved and filesystem ids; the first one is the owner.
        status.lines().find_map(|l| l.strip_prefix("Uid:")).and_then(|r| r.split_whitespace().next()?.parse().ok())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

/// Random bytes from the operating system.
pub fn random_bytes(buf: &mut [u8]) -> io::Result<()> {
    getrandom::fill(buf).map_err(|e| io::Error::other(e.to_string()))
}

/// Peak resident memory of this process in bytes, where the OS reports it cheaply (unix).
pub fn peak_rss() -> Option<u64> {
    #[cfg(unix)]
    {
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        // SAFETY: getrusage writes into the zeroed struct we pass.
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) } != 0 {
            return None;
        }
        // macOS reports bytes, Linux reports kilobytes.
        #[cfg(target_os = "macos")]
        return Some(usage.ru_maxrss as u64);
        #[cfg(not(target_os = "macos"))]
        return Some(usage.ru_maxrss as u64 * 1024);
    }
    #[cfg(windows)]
    {
        None
    }
}

/// Runs `f` inside an Objective-C autorelease pool on macOS, so the objects frameworks create on
/// this thread are freed when it ends. Elsewhere it just runs `f`.
pub fn autorelease<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(target_os = "macos")]
    return objc2::rc::autoreleasepool(|_| f());
    #[cfg(not(target_os = "macos"))]
    f()
}

/// What `f` answers, or `None` when that takes longer than `limit`. It runs on a thread of its own: for
/// calls into the system that can get stuck, made where waiting for one would freeze the app. A stuck
/// call keeps its thread.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn within<T: Send + 'static>(limit: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let run = move || drop(tx.send(autorelease(f)));
    std::thread::Builder::new().name("bw-within".into()).spawn(run).ok()?;
    rx.recv_timeout(limit).ok()
}

/// The user's home folder: `HOME`, or `USERPROFILE` on Windows.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// Shows `path` in the file manager, selected where the platform can (Finder, Explorer).
pub fn reveal(path: &Path) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("/usr/bin/open").arg("-R").arg(path).status();
    #[cfg(windows)]
    let _ = Command::new("explorer").arg(format!("/select,{}", path.display())).status();
    #[cfg(target_os = "linux")]
    if let Some(dir) = path.parent() {
        let _ = Command::new("xdg-open").arg(dir).status();
    }
}

/// The program and its fixed arguments that open a link or a file with the user's default app.
/// None of them is a shell, so nothing in the address is interpreted.
const OPENER: (&str, &[&str]) = if cfg!(target_os = "macos") {
    ("/usr/bin/open", &[])
} else if cfg!(windows) {
    ("rundll32", &["url.dll,FileProtocolHandler"])
} else {
    ("xdg-open", &[])
};

/// Opens a link, a file or (macOS) a System Settings page with the default app. Waits for the opener,
/// which returns at once, because a child nobody waits for stays a zombie.
pub fn open(target: &str) -> io::Result<()> {
    let (program, args) = OPENER;
    no_window(&mut Command::new(program)).args(args).arg(target).status().map(|_| ())
}

/// `command` as the system's shell runs it: `/bin/sh -c`, or `cmd /C` on Windows.
pub fn shell(command: &str) -> Command {
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(command);
        cmd
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd");
        // As typed: `cmd` does not undo the quoting Rust adds to an argument.
        no_window(&mut cmd).arg("/C").raw_arg(command);
        cmd
    }
}

/// Programs that put their standard input on the clipboard, in the order they are tried.
const CLIPBOARD: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
    &[("/usr/bin/pbcopy", &[])]
} else if cfg!(windows) {
    &[("clip", &[])]
} else {
    // Wayland first: on a Wayland session `xclip` only reaches the X11 clipboard bridge.
    &[("wl-copy", &[]), ("xclip", &["-selection", "clipboard"]), ("xsel", &["--clipboard", "--input"])]
};

/// The bytes the clipboard program expects: Windows' `clip` reads UTF-16LE (anything else is taken as
/// the console's code page), the others read UTF-8.
fn clipboard_bytes(text: &str, utf16: bool) -> Vec<u8> {
    if utf16 {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    } else {
        text.as_bytes().to_vec()
    }
}

/// Puts `text` on the clipboard. False when no clipboard program is installed or all refused.
pub fn copy_text(text: &str) -> bool {
    use std::{io::Write, process::Stdio};
    let bytes = clipboard_bytes(text, cfg!(windows));
    CLIPBOARD.iter().any(|(program, args)| {
        // The Linux programs stay behind to serve the clipboard: they must not hold our streams open.
        let mut command = Command::new(program);
        // `pbcopy` reads its input in the locale's encoding, and an app started by Finder or at login has
        // no locale: "é" and "·" would arrive garbled.
        #[cfg(target_os = "macos")]
        command.env("LC_ALL", "en_US.UTF-8");
        let spawned = no_window(&mut command).args(*args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        let Ok(mut child) = spawned else { return false };
        let written = child.stdin.take().is_some_and(|mut i| i.write_all(&bytes).is_ok());
        child.wait().is_ok_and(|s| s.success()) && written
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_runs_a_whole_command_line() {
        let out = shell("echo one && echo two").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).split_whitespace().collect::<Vec<_>>(), ["one", "two"]);
    }

    #[test]
    fn random_bytes_fill_the_buffer() {
        let mut a = [0u8; 32];
        random_bytes(&mut a).unwrap();
        assert!(a.iter().any(|b| *b != 0));
    }

    #[test]
    fn a_stuck_call_is_given_up_after_its_limit() {
        assert_eq!(within(Duration::from_secs(20), || 7), Some(7));
        let (keep, stuck) = std::sync::mpsc::channel::<()>();
        let from = std::time::Instant::now();
        assert_eq!(within(Duration::from_millis(50), move || stuck.recv().is_ok()), None);
        assert!(from.elapsed() < Duration::from_secs(10));
        drop(keep);
    }

    #[test]
    fn the_clipboard_text_is_encoded_for_the_platforms_program() {
        assert_eq!(clipboard_bytes("é1", false), "é1".as_bytes());
        // Windows' `clip` reads UTF-16LE: é is 0x00E9, an emoji is a surrogate pair.
        assert_eq!(clipboard_bytes("é1", true), [0xE9, 0x00, 0x31, 0x00]);
        assert_eq!(clipboard_bytes("🔋", true).len(), 4);
        assert!(clipboard_bytes("", true).is_empty());
    }

    #[test]
    fn opening_never_goes_through_a_shell() {
        // `cmd /c start` or `sh -c` would interpret `&` and `$()` in an address.
        assert!(!["cmd", "sh", "/bin/sh", "powershell"].contains(&OPENER.0), "{}", OPENER.0);
    }

    #[test]
    fn killing_a_missing_pid_fails_like_kill() {
        // A pid this large is not used by any process on a normal system.
        assert_eq!(kill(0x7fff_fff0, SIGTERM), -1);
    }
}
