//! Whether the Linux desktop has a tray host: an owner of `org.kde.StatusNotifierWatcher` on the
//! session bus. GNOME ships without one, and its AppIndicator extension provides it. Without a host
//! the tray icon never shows, so the app has no visible entry point.

/// `gdbus call` prints `(true,)`; `dbus-send --print-reply` prints `boolean true`.
pub fn parse_name_has_owner(text: &str) -> Option<bool> {
    let t = text.trim();
    if t == "(true,)" || t.ends_with("boolean true") {
        Some(true)
    } else if t == "(false,)" || t.ends_with("boolean false") {
        Some(false)
    } else {
        None
    }
}

/// Asks the session bus. A yes stays; a no is asked again after half a minute, because at login the app can
/// start before the tray does. Neither tool on PATH, or no answer, counts as a host, so the behaviour stays
/// what it was.
#[cfg(target_os = "linux")]
pub fn host_present() -> bool {
    use std::{
        process::Command,
        sync::Mutex,
        time::{Duration, Instant},
    };
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, yes)) = *last {
        if yes || at.elapsed() < Duration::from_secs(30) {
            return yes;
        }
    }
    let yes = {
        let run = |tool: &str, args: &[&str]| {
            Command::new(tool)
                .args(args)
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let watcher = "org.kde.StatusNotifierWatcher";
        let gdbus = run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.freedesktop.DBus",
                "--object-path",
                "/org/freedesktop/DBus",
                "--method",
                "org.freedesktop.DBus.NameHasOwner",
                watcher,
            ],
        );
        let answer = gdbus
            .or_else(|| {
                run(
                    "dbus-send",
                    &[
                        "--session",
                        "--print-reply",
                        "--dest=org.freedesktop.DBus",
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus.NameHasOwner",
                        &format!("string:{watcher}"),
                    ],
                )
            })
            .as_deref()
            .and_then(parse_name_has_owner);
        answer.unwrap_or(true)
    };
    *last = Some((Instant::now(), yes));
    yes
}

#[cfg(test)]
mod tests {
    use super::parse_name_has_owner;

    #[test]
    fn both_tools_answers_are_read() {
        assert_eq!(parse_name_has_owner("(true,)\n"), Some(true));
        assert_eq!(parse_name_has_owner("(false,)\n"), Some(false));
        assert_eq!(
            parse_name_has_owner("method return time=1700000000.1 sender=:1.2 -> :1.3 reply_serial=2\n   boolean true\n"),
            Some(true)
        );
        assert_eq!(parse_name_has_owner("   boolean false\n"), Some(false));
    }

    #[test]
    fn anything_else_is_no_answer() {
        assert_eq!(parse_name_has_owner(""), None);
        assert_eq!(parse_name_has_owner("Error: The name is not activatable"), None);
    }
}
