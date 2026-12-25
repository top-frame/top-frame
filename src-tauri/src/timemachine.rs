//! Time Machine: is a backup running, how far along, when the last one finished, and which
//! destinations are configured. Everything is read with `tmutil` (read-only: `status`,
//! `latestbackup`, `destinationinfo`) behind hard timeouts, off the sampler thread.
//!
//! `tmutil latestbackup` can fail (a destination that will not mount) or need Full Disk Access;
//! when it does this reports "unknown" rather than inventing a date. The parsers are pure
//! functions over trimmed real output so they are tested without running `tmutil`.
#![cfg_attr(not(target_os = "macos"), allow(dead_code, unused_imports))]

use crate::tools;
use serde::Serialize;
use std::time::Duration;

/// One configured backup destination.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Dest {
    pub name: String,
    /// `Local`, `Network`, `Disk` or whatever `tmutil` printed.
    pub kind: String,
    pub id: String,
    pub mount: String,
}

/// The last look at Time Machine. `error` is set only when `tmutil` itself could not be read.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub running: bool,
    pub phase: String,
    pub percent: Option<f64>,
    /// Unix time the most recent backup is stamped with, when `latestbackup` gave one.
    pub last: Option<u64>,
    pub destinations: Vec<Dest>,
    /// No destinations configured: Time Machine is switched off.
    pub off: bool,
    /// Why the reading is incomplete (Full Disk Access, or a destination that will not mount).
    pub error: Option<String>,
    /// When this reading was taken (Unix seconds).
    pub checked: u64,
}

impl Reading {
    /// Older than `hours` since the last backup, and not currently running. `hours == 0` never
    /// warns.
    pub fn stale(&self, now: u64, hours: u32) -> bool {
        hours > 0 && !self.running && self.last.is_some_and(|l| now.saturating_sub(l) > u64::from(hours) * 3600)
    }
}

/// A short age: `45s`, `12m`, `2h`, `3d`.
pub fn age_short(secs: u64) -> String {
    match secs {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3600),
        s => format!("{}d", s / 86_400),
    }
}

/// `Running`, `Percent` (fraction 0.42 or whole 42, `-1` means "not measurable") and `BackupPhase`
/// from `tmutil status`.
pub fn parse_status(text: &str) -> (bool, String, Option<f64>) {
    let val = |k: &str| {
        text.lines().find_map(|l| {
            l.trim()
                .strip_prefix(k)
                .and_then(|r| r.trim_start().strip_prefix('='))
                .map(|v| v.trim().trim_end_matches(';').trim_matches('"').to_string())
        })
    };
    let progress = |value: String| {
        let p = value.parse::<f64>().ok()?;
        if !p.is_finite() || p < 0.0 {
            return None;
        }
        // `Percent` is normally a fraction (0.42); a whole percentage is also seen, and -1 is the
        // documented "not measurable yet" sentinel.
        Some((if p <= 1.0 { p * 100.0 } else { p }).clamp(0.0, 100.0))
    };
    let percent = val("Percent").and_then(progress).or_else(|| val("FractionOfProgressBar").and_then(progress));
    (val("Running").is_some_and(|r| r == "1"), val("BackupPhase").unwrap_or_default(), percent)
}

/// Unix time of the `YYYY-MM-DD-HHMMSS` stamp in a `latestbackup` path (local time), or `None`
/// when the output carries no stamp.
pub fn parse_latest(text: &str) -> Option<u64> {
    for part in text.split('/') {
        let head: String = part.chars().take(17).collect();
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(&head, "%Y-%m-%d-%H%M%S") {
            if let Some(dt) = naive.and_local_timezone(chrono::Local).earliest() {
                return Some(dt.timestamp().max(0) as u64);
            }
        }
    }
    None
}

/// Destinations from `tmutil destinationinfo`. Blocks are `Name : ...` lines separated by a rule
/// of `=`; an empty list (or the "No destinations configured" line) gives none.
pub fn parse_destinations(text: &str) -> Vec<Dest> {
    let mut out: Vec<Dest> = Vec::new();
    let mut cur = Dest::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim().to_string();
        match k.trim() {
            "Name" => {
                if !cur.name.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                cur.name = v;
            }
            "Kind" => cur.kind = v,
            "ID" => cur.id = v,
            "Mount Point" => cur.mount = v,
            _ => {}
        }
    }
    if !cur.name.is_empty() {
        out.push(cur);
    }
    out
}

/// How often the newest backup and the destinations are asked for again while nothing changes:
/// `tmutil latestbackup` can wake or mount the backup disk, and a backup that ends is noticed at once.
pub const FULL_EVERY_S: u64 = 30 * 60;

/// Whether the destinations and the newest backup of `prev` still stand, now that `tmutil status` said
/// `now`: until a running backup has ended, or when something could not be read before.
fn still_stands(prev: &Reading, now: &Reading) -> bool {
    prev.error.is_none() && now.error.is_none() && (now.running || !prev.running)
}

/// Fills in the newest backup from the reading before when `tmutil` could not name it: an unplugged backup
/// disk does not undo the backup on it, and that is when an old one has to be noticed.
pub fn keep_last(r: &mut Reading, before: Option<&Reading>) {
    if let Some(p) = before.filter(|p| r.last.is_none() && !r.off && ids(p) == ids(r)) {
        r.last = p.last;
    }
}

fn ids(r: &Reading) -> Vec<&str> {
    r.destinations.iter().map(|d| d.id.as_str()).collect()
}

/// Read Time Machine. Each `tmutil` call is bounded; a missing reply is reported as unknown. With
/// `prev` (a recent reading) only the status is asked, unless a backup has ended since. Also says
/// whether everything was asked.
#[cfg(target_os = "macos")]
pub fn read(prev: Option<&Reading>) -> (Reading, bool) {
    let now = crate::history::unix_now();
    let mut r = Reading { checked: now, ..Reading::default() };

    if let Some(status) = tools::run_timeout("/usr/bin/tmutil", &["status"], 3) {
        (r.running, r.phase, r.percent) = parse_status(&status);
    } else {
        r.error = Some("Time Machine status is unavailable".into());
    }
    if let Some(prev) = prev.filter(|p| still_stands(p, &r)) {
        return (Reading { last: prev.last, destinations: prev.destinations.clone(), off: prev.off, ..r }, false);
    }

    // The "none configured" line is an error message on some macOS versions: look at both streams.
    match tools::run_ran("/usr/bin/tmutil", &["destinationinfo"], 3) {
        Some(out) if format!("{}{}", out.stdout, out.stderr).contains("No destinations configured") => r.off = true,
        Some(out) => r.destinations = parse_destinations(&out.stdout),
        None => r.error = Some("Time Machine destinations are unavailable (Full Disk Access?)".into()),
    }

    // `latestbackup` prints the stamp on stdout; on a destination that will not mount it writes an
    // error to stderr and nothing to stdout, which stays "unknown".
    if !r.off {
        r.last = tools::run_timeout("/usr/bin/tmutil", &["latestbackup"], 3).as_deref().and_then(parse_latest);
    }
    (r, true)
}

#[cfg(not(target_os = "macos"))]
pub fn read(_prev: Option<&Reading>) -> (Reading, bool) {
    let r = Reading {
        error: Some("Time Machine is not available on this platform".into()),
        checked: crate::history::unix_now(),
        ..Reading::default()
    };
    (r, true)
}

/// How long to wait between reads: often while a backup runs so the bar shows live progress.
pub fn poll_every(running: bool) -> Duration {
    Duration::from_secs(if running { 5 } else { 300 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real `tmutil status` on this Mac (not backing up).
    const STATUS_IDLE: &str =
        "Backup session status:\n{\n    ClientID = \"com.apple.backupd\";\n    Percent = \"-1\";\n    Running = 0;\n}";
    /// A running session (canned: the same shape with a fraction).
    const STATUS_RUNNING: &str = "Backup session status:\n{\n    BackupPhase = Copying;\n    Percent = \"0.42\";\n    Running = 1;\n}";
    /// Real `tmutil destinationinfo` on this Mac.
    const NO_DESTS: &str = "tmutil: No destinations configured.";
    /// Canned two-destination output in the documented shape.
    const DESTS: &str = "================================================\nName          : Time Capsule\nKind          : Network\nID            : 12345678-90AB-CDEF-1234-567890ABCDEF\nMount Point   : /Volumes/Time Capsule\n================================================\nName          : WD Passport\nKind          : Local\nID            : AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n";

    #[test]
    fn status_parses_running_phase_and_percent() {
        let (running, phase, pct) = parse_status(STATUS_RUNNING);
        assert!(running);
        assert_eq!(phase, "Copying");
        assert_eq!(pct, Some(42.0));
        let (running, phase, pct) = parse_status(STATUS_IDLE);
        assert!(!running);
        assert_eq!(phase, "");
        assert_eq!(pct, None, "-1 is not measurable");
        assert_eq!(parse_status("Percent = \"1\";").2, Some(100.0));
        assert_eq!(parse_status("Percent = \"42\";").2, Some(42.0));
    }

    #[test]
    fn an_unplugged_disk_does_not_forget_the_last_backup() {
        let disk = |id: &str| vec![Dest { id: id.into(), ..Dest::default() }];
        let before = Reading { last: Some(1000), destinations: disk("A"), ..Reading::default() };
        let after = |r: Reading| {
            let mut r = r;
            keep_last(&mut r, Some(&before));
            r.last
        };
        let r = Reading { destinations: disk("A"), ..Reading::default() };
        assert_eq!(after(r.clone()), Some(1000));
        assert_eq!(after(Reading { last: Some(2000), ..r.clone() }), Some(2000), "a newer answer counts");
        assert_eq!(after(Reading { destinations: disk("B"), ..r.clone() }), None, "another disk has its own backups");
        assert_eq!(after(Reading { off: true, destinations: vec![], ..r }), None);
    }

    #[test]
    fn the_newest_backup_is_asked_again_only_once_a_backup_ends() {
        let idle = Reading { last: Some(1), ..Reading::default() };
        let running = Reading { running: true, ..Reading::default() };
        assert!(still_stands(&idle, &idle) && still_stands(&idle, &running) && still_stands(&running, &running));
        assert!(!still_stands(&running, &idle), "it has just ended: there is a newer one");
        let failed = Reading { error: Some("no answer".into()), ..Reading::default() };
        assert!(!still_stands(&failed, &idle) && !still_stands(&idle, &failed));
    }

    #[test]
    fn latest_backup_reads_the_stamp_only() {
        assert!(parse_latest("/Volumes/Backup/Backups.backupdb/Mac/2026-12-16-193000").is_some());
        assert!(parse_latest("/Volumes/.timemachine/AAAA/2026-12-16-193000.backup").is_some());
        assert_eq!(parse_latest(""), None);
        assert_eq!(parse_latest("Failed to mount backup destination"), None);
    }

    #[test]
    fn destinations_parse_and_off_is_recognised() {
        assert!(parse_destinations(NO_DESTS).is_empty());
        let d = parse_destinations(DESTS);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].name, "Time Capsule");
        assert_eq!(d[0].kind, "Network");
        assert_eq!(d[0].mount, "/Volumes/Time Capsule");
        assert_eq!(d[1].name, "WD Passport");
    }

    #[test]
    fn age_and_stale_warning() {
        assert_eq!(age_short(45), "45s");
        assert_eq!(age_short(12 * 60), "12m");
        assert_eq!(age_short(2 * 3600 + 30), "2h");
        assert_eq!(age_short(3 * 86_400), "3d");
        let mut r = Reading { last: Some(0), ..Reading::default() };
        assert!(r.stale(25 * 3600, 24));
        assert!(!r.stale(23 * 3600, 24), "just under the limit");
        r.running = true;
        assert!(!r.stale(100 * 3600, 24), "running is never stale");
        r.running = false;
        assert!(!r.stale(100 * 3600, 0), "0 hours never warns");
    }

    #[test]
    fn unavailable_never_invents_a_date() {
        // The real failed latestbackup: an error on stderr, nothing on stdout.
        let failed = "";
        assert_eq!(parse_latest(failed), None);
        let r = Reading { error: Some("x".into()), off: false, ..Reading::default() };
        assert_eq!(r.last, None);
        assert!(!r.stale(10_000_000, 24), "unknown age cannot be stale");
    }
}
