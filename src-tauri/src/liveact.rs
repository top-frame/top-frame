//! Live Activities (a match, a delivery, a running Shortcut) sit next to the clock, and macOS takes them off the menu
//! bar as long as an app holds an allow-list (`hide.rs`). No allow-list can name them. macOS says in its log when one
//! starts and ends, also while it is not drawn, so `log stream` tells when the list has to be let go.
//!
//! Lines of MenuBarAgent, category `liveActivities`, macOS 27:
//! - start: `Create client element for Live Activity: 1A2B3C4D` (the first eight digits of the activity's id)
//! - end: `Releasing kept-alive live activity: 1A2B3C4D-…`

use std::{collections::BTreeMap, time::Duration};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const STARTS: &str = "Create client element for Live Activity: ";
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const ENDS: &str = "Releasing kept-alive live activity: ";
/// macOS ends every activity after eight hours at the latest.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const LONGEST: Duration = Duration::from_secs(8 * 3600);

/// Seconds without the log after it ended by itself. An account that may not read it ends at once, every time, and
/// starting programs over and over would cost more than the icons are worth.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const REST: u64 = 30 * 60;

/// Seconds the log is read on after nobody asked for it. Icons that show for a moment let go of the list and take it
/// again: starting over each time would search the last half hour, while reading on costs nothing that can be measured.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const LINGER: u64 = 10 * 60;

/// Whether the log is read now: `needed`, or `may` be again soon because it was at `last`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn keep_reading(needed: bool, may: bool, reads: bool, last: u64, now: u64) -> bool {
    needed || may && reads && now.saturating_sub(last) < LINGER
}

/// The activities that run, by short id, with the time each started (Unix seconds).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Default, Debug)]
struct Running {
    /// The MenuBarAgent process that named them: a new one names again what still runs.
    agent: i64,
    ids: BTreeMap<String, u64>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Running {
    fn read(&mut self, message: &str, agent: i64, now: u64) {
        if self.agent != agent {
            self.agent = agent;
            self.ids.clear();
        }
        let id = |text: &str| text.get(..8).filter(|id| id.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_ascii_uppercase);
        if let Some(id) = message.strip_prefix(STARTS).and_then(id) {
            self.ids.insert(id, now);
        } else if let Some(id) = message.strip_prefix(ENDS).and_then(id) {
            self.ids.remove(&id);
        }
    }

    fn any(&self, now: u64) -> bool {
        self.ids.values().any(|at| now.saturating_sub(*at) < LONGEST.as_secs())
    }
}

/// The message and the process of one line of `log … --style ndjson`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn entry(line: &str) -> Option<(String, i64)> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    Some((v["eventMessage"].as_str()?.to_string(), v["processID"].as_i64().unwrap_or(0)))
}

#[cfg(target_os = "macos")]
pub use imp::{running, watch};

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        sync::{
            atomic::{AtomicU64, Ordering::Relaxed},
            Mutex,
        },
    };

    static STATE: Mutex<Running> = Mutex::new(Running { agent: 0, ids: BTreeMap::new() });
    static CHILD: Mutex<Option<Child>> = Mutex::new(None);
    /// Raised by every start and stop: a reader of an earlier one ends.
    static TURN: AtomicU64 = AtomicU64::new(0);
    /// When the log was last needed (Unix seconds).
    static NEEDED: AtomicU64 = AtomicU64::new(0);
    /// No new start before this (Unix seconds).
    static NOT_BEFORE: AtomicU64 = AtomicU64::new(0);

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether a Live Activity runs, as far as the log told since `watch` began.
    pub fn running() -> bool {
        lock(&STATE).any(crate::history::unix_now())
    }

    /// The last part marks the command as ours (see `end_orphans`) and is always true.
    fn predicate() -> String {
        format!(
            "process == \"MenuBarAgent\" AND category == \"liveActivities\" AND (eventMessage BEGINSWITH \"{STARTS}\" OR eventMessage BEGINSWITH \"{ENDS}\") AND eventMessage != \"topframe-live\""
        )
    }

    /// `log stream` outlives a Top Frame that was killed, until the next line it cannot deliver.
    fn end_orphans() {
        let _ = Command::new("/usr/bin/pkill").args(["-P", "1", "-f", "topframe-live"]).status();
    }

    /// Starts or stops reading the log: it is `needed`, or it `may` be needed again at any moment. `changed` is called
    /// when an activity starts or the last one ends. Reading macOS's log needs an administrator's account; without one
    /// nothing is known, and nothing else changes.
    pub fn watch(needed: bool, may: bool, changed: impl Fn() + Send + 'static) {
        let mut child = lock(&CHILD);
        let now = crate::history::unix_now();
        if needed {
            NEEDED.store(now, Relaxed);
        }
        let on = keep_reading(needed, may, child.is_some(), NEEDED.load(Relaxed), now);
        if on == child.is_some() || on && now < NOT_BEFORE.load(Relaxed) {
            return;
        }
        let turn = TURN.fetch_add(1, Relaxed) + 1;
        if let Some(mut c) = child.take() {
            let _ = c.kill();
            let _ = c.wait();
            *lock(&STATE) = Running::default();
            return;
        }
        end_orphans();
        let args = ["stream", "--style", "ndjson", "--predicate", &predicate()];
        let Ok(mut c) = Command::new("/usr/bin/log").args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        else {
            return;
        };
        let out = c.stdout.take();
        *child = Some(c);
        drop(child);
        let _ = std::thread::Builder::new().name("bw-live".into()).stack_size(256 << 10).spawn(move || {
            // One that runs already: only a recent start is looked up, because the log of a whole day takes minutes.
            let args = ["show", "--last", "30m", "--style", "ndjson", "--predicate", &predicate()];
            let before = Command::new("/usr/bin/nice").arg("/usr/bin/log").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output();
            let note = |line: &str| {
                let Some((message, agent)) = entry(line) else { return };
                let now = crate::history::unix_now();
                let mut state = lock(&STATE);
                let was = state.any(now);
                state.read(&message, agent, now);
                let is = state.any(now);
                drop(state);
                if was != is {
                    changed();
                }
            };
            if TURN.load(Relaxed) == turn {
                before.iter().for_each(|o| String::from_utf8_lossy(&o.stdout).lines().for_each(&note));
            }
            for line in out.into_iter().flat_map(|o| BufReader::new(o).lines()) {
                if TURN.load(Relaxed) != turn {
                    return;
                }
                if let Ok(l) = line {
                    note(&l);
                }
            }
            // The stream ended by itself: a later `watch` starts a new one.
            if TURN.load(Relaxed) == turn {
                NOT_BEFORE.store(crate::history::unix_now() + REST, Relaxed);
                if let Some(mut c) = lock(&CHILD).take() {
                    let _ = c.wait();
                }
            }
        });
    }
}

#[cfg(not(target_os = "macos"))]
pub fn running() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn watch(_: bool, _: bool, _: impl Fn() + Send + 'static) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_activity_runs_from_its_start_to_its_end() {
        let mut r = Running::default();
        r.read("Create client element for Live Activity: 1a2b3c4d", 90, 100);
        r.read("Received live activity descriptor states: []", 90, 100);
        assert!(r.any(200));
        r.read("Create client element for Live Activity: FFFF0000", 90, 150);
        r.read("Releasing kept-alive live activity: 1A2B3C4D-0000-4000-8000-000000000000", 90, 200);
        assert!(r.any(300), "another one still runs");
        assert!(!r.any(150 + LONGEST.as_secs()), "its end was never logged");
        r.read("Create client element for Live Activity: not an id", 91, 400);
        assert!(!r.any(400), "a new MenuBarAgent names again what runs");
        r.read("Create client element for Live Activity: 1", 91, 400);
        assert!(!r.any(400));
    }

    #[test]
    fn showing_the_icons_for_a_moment_does_not_start_the_log_over() {
        assert!(keep_reading(true, true, false, 0, 1000), "needed");
        assert!(keep_reading(false, true, true, 1000, 1000 + LINGER - 1), "shown for a moment");
        assert!(!keep_reading(false, true, true, 1000, 1000 + LINGER), "not needed for long");
        assert!(!keep_reading(false, true, false, 1000, 1001), "never started for nothing");
        assert!(!keep_reading(false, false, true, 1000, 1001), "switched off, or Top Frame quits");
    }

    #[test]
    fn log_lines_are_read_as_json() {
        let line = r#"{"processID":512,"eventMessage":"Create client element for Live Activity: 1A2B3C4D","category":"liveActivities"}"#;
        assert_eq!(entry(line), Some(("Create client element for Live Activity: 1A2B3C4D".into(), 512)));
        assert_eq!(entry("Filtering the log data using \"process == …\""), None);
    }
}
