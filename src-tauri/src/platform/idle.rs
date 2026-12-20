//! Seconds since the last keyboard or mouse input on Windows and Linux (macOS reads CoreGraphics).
//!
//! Windows asks `GetLastInputInfo`. Linux asks logind through `loginctl show-session`, which reports
//! `IdleHint` and `IdleSinceHint` when the desktop sets them; the process runs at most once per
//! `TTL`. Where neither source exists the answer is 0, so breaks never auto-reset there.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

/// The realtime microseconds when the session went idle, from `loginctl show-session -p IdleHint
/// -p IdleSinceHint`. None when the session is not idle or the desktop does not report it.
pub fn parse_idle_since(text: &str) -> Option<u64> {
    let mut hinted = false;
    let mut since = None;
    for line in text.lines() {
        match line.split_once('=') {
            Some(("IdleHint", v)) => hinted = v.trim() == "yes",
            Some(("IdleSinceHint", v)) => since = v.trim().parse::<u64>().ok(),
            _ => {}
        }
    }
    if hinted {
        since.filter(|s| *s > 0)
    } else {
        None
    }
}

/// Seconds idle at `now_us` (realtime microseconds): 0 when the idle start is unknown.
pub fn idle_secs_at(since_us: Option<u64>, now_us: u64) -> f64 {
    since_us.map_or(0.0, |s| now_us.saturating_sub(s) as f64 / 1_000_000.0)
}

#[cfg(target_os = "linux")]
const TTL: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(target_os = "linux")]
pub fn idle_secs() -> f64 {
    use std::{sync::Mutex, time::Instant};
    // The idle start from the last `loginctl` run, and when that run happened.
    static CACHE: Mutex<Option<(Instant, Option<u64>)>> = Mutex::new(None);
    let now_us = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let fresh = cache.as_ref().is_some_and(|(at, _)| at.elapsed() < TTL);
    if !fresh {
        let since = std::env::var("XDG_SESSION_ID").ok().filter(|id| !id.is_empty()).and_then(|id| {
            let out = std::process::Command::new("loginctl")
                .args(["show-session", &id, "-p", "IdleHint", "-p", "IdleSinceHint"])
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .ok()?;
            parse_idle_since(&String::from_utf8_lossy(&out.stdout))
        });
        // Failures are cached too, so a missing loginctl is asked about once per TTL, not per tick.
        *cache = Some((Instant::now(), since));
    }
    idle_secs_at(cache.as_ref().and_then(|(_, s)| *s), now_us)
}

#[cfg(windows)]
pub fn idle_secs() -> f64 {
    use windows_sys::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `cbSize` is the size the call expects; the call writes only `dwTime`.
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0.0;
    }
    // SAFETY: plain read of the tick counter. Both values are milliseconds in 32 bits, so the
    // wrapping difference is right across the 49-day wrap.
    let now = unsafe { GetTickCount() };
    f64::from(now.wrapping_sub(info.dwTime)) / 1000.0
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn idle_secs() -> f64 {
    0.0
}

#[cfg(test)]
mod tests {
    use super::{idle_secs_at, parse_idle_since};

    #[test]
    fn an_idle_session_reports_when_the_idle_began() {
        let text = "IdleHint=yes\nIdleSinceHint=1000000\n";
        assert_eq!(parse_idle_since(text), Some(1_000_000));
        assert_eq!(idle_secs_at(parse_idle_since(text), 6_000_000), 5.0);
        // The keys come in either order.
        assert_eq!(parse_idle_since("IdleSinceHint=42\nIdleHint=yes\n"), Some(42));
    }

    #[test]
    fn an_active_or_unreported_session_is_not_idle() {
        assert_eq!(parse_idle_since("IdleHint=no\nIdleSinceHint=1000000\n"), None);
        assert_eq!(parse_idle_since("IdleHint=yes\nIdleSinceHint=0\n"), None);
        assert_eq!(parse_idle_since("IdleHint=yes\n"), None);
        assert_eq!(parse_idle_since(""), None);
        assert_eq!(idle_secs_at(None, 6_000_000), 0.0);
    }
}
