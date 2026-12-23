//! Personal glance modules: F3 Next meeting, F4 Reminders, F5 Focus.
//!
//! Three opt-in menu bar modules that read personal data: the next calendar event, the reminders
//! due today, and the active Focus mode. Like every other module they are off until their id is in
//! `settings.bar`, and nothing at all is read until then (`app::personal_tick` starts a read only
//! while one of them is on the bar). A read runs on its own thread inside an autorelease pool, so a
//! missing tool or a denied permission is a normal, honest state — never a hang, never a dialog.
//!
//! Meetings and reminders come from EventKit (`objc2-event-kit`). Focus comes from
//! `~/Library/DoNotDisturb/DB/Assertions.json`, which needs Full Disk Access, with the old
//! `defaults -currentHost` key as a fallback. Probed on this Mac (2026-12-17, macOS 26):
//! `Assertions.json` fails with EPERM ("Operation not permitted") and the `defaults` domain is
//! missing, so Focus reports "needs Full Disk Access" rather than inventing a state.
//!
//! Parsing and summarising are pure functions over the values that were read, so the tests need no
//! EventKit, no bundle and no permission.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::time::{Duration, Instant};

use serde::Serialize;

/// Exact permission copy, one line per state, used by the popover. Kept here so the bar, the RPC
/// reply and the notes cannot drift apart.
pub const CALENDAR_MESSAGE: &str = "Calendar access not granted — open System Settings › Privacy & Security › Calendars";
pub const REMINDERS_MESSAGE: &str = "Reminders access not granted — open System Settings › Privacy & Security › Reminders";
pub const FOCUS_NEEDS_FDA: &str = "Focus status needs Full Disk Access";
/// Deep links into Privacy & Security, the same `x-apple.systempreferences:` scheme `wifi` uses.
pub const CALENDAR_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars";
pub const REMINDERS_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Reminders";

/// How long one background read may take before it is abandoned and reported as an error.
pub const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// How often an enabled module is re-read. Calendar data changes rarely; a minute keeps the bar
/// fresh after an event ends without waking the Mac up often.
pub const PROBE_EVERY: Duration = Duration::from_secs(60);

/// What the system allows for one source.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Never probed because the module is not on the bar.
    #[default]
    Off,
    Granted,
    /// Not decided yet, or the prompt was declined: the honest "open System Settings" path.
    NotGranted,
    Denied,
    /// There is no such source on this build (not macOS).
    #[allow(dead_code)]
    Unsupported,
}

impl Access {
    pub fn granted(self) -> bool {
        self == Access::Granted
    }
}

/// One calendar event, as read from EventKit.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Event {
    pub title: String,
    pub calendar: String,
    /// Unix seconds.
    pub start: i64,
    pub end: i64,
    /// A birthday, a holiday: on the list of the day, but never the next meeting.
    pub all_day: bool,
}

/// One reminder, as read from EventKit.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Reminder {
    pub title: String,
    pub list: String,
    /// Unix seconds; `None` when the reminder has no due date. One with a date but no time is due at the
    /// end of that day.
    pub due: Option<i64>,
}

/// F3: the next event and today's remaining events.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct MeetingView {
    pub access: Access,
    pub next: Option<Event>,
    /// Today's remaining events, soonest first.
    pub today: Vec<Event>,
    /// A non-permission failure (a timeout, a broken read) kept for the popover.
    pub error: Option<String>,
}

/// F4: overdue and due-today reminders.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RemindersView {
    pub access: Access,
    pub overdue: u32,
    pub due_today: u32,
    /// The overdue few, soonest first, for the popover.
    pub items: Vec<Reminder>,
    pub error: Option<String>,
}

/// F5: what the Focus probe found.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FocusState {
    /// Not probed yet, or the module is not on the bar.
    #[default]
    Unknown,
    /// Read and no Focus mode is on.
    Off,
    /// A Focus mode is on.
    Active,
    /// The source exists but cannot be read without Full Disk Access.
    NeedsFda,
    /// No such source on this build.
    #[allow(dead_code)]
    Unsupported,
}

/// F5: the active Focus mode.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct FocusView {
    pub state: FocusState,
    /// The mode name when known, e.g. "Work"; empty when only the moon is shown.
    pub name: String,
    /// Unix seconds when the Focus ends, when the assertion carries one.
    pub until: Option<i64>,
    /// The raw reason text when unreadable, e.g. "Operation not permitted".
    pub reason: String,
}

/// Everything the three modules show; one value in `AppState`, cloned into `bar::Ctx`.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct View {
    pub meeting: MeetingView,
    pub reminders: RemindersView,
    pub focus: FocusView,
}

/// The cached view and when it was last read, so the sampler never starts a read that is not due.
#[derive(Default)]
pub struct Cache {
    pub view: View,
    pub at: Option<Instant>,
    pub busy: bool,
}

impl Cache {
    /// True when a module is on the bar, a read is not in flight, and the last one is old enough.
    pub fn due(&self, enabled: bool, now: Instant) -> bool {
        enabled && !self.busy && self.at.is_none_or(|t| now.saturating_duration_since(t) >= PROBE_EVERY)
    }
}

// ---------------------------------------------------------------------------- pure helpers

/// Local midnight and the end of today as Unix seconds, from one clock read. `now` is in the
/// middle so a caller has a self-consistent triple.
pub fn day_bounds() -> (i64, i64, i64) {
    use chrono::{Local, TimeZone};
    let now = Local::now();
    let today = now.date_naive();
    // Calendar midnights, not +24 h: a DST day is 23 or 25 hours long (Astra F27/F23).
    let midnight = |d: chrono::NaiveDate| d.and_hms_opt(0, 0, 0).and_then(|m| Local.from_local_datetime(&m).earliest());
    let start = midnight(today);
    let end = midnight(today + chrono::Duration::days(1));
    (now.timestamp(), start.map_or(now.timestamp(), |s| s.timestamp()), end.map_or(now.timestamp(), |e| e.timestamp()))
}

/// The last second of the local day `at` falls on.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn end_of_day(at: i64) -> i64 {
    use chrono::{Local, TimeZone};
    let next = Local.timestamp_opt(at, 0).single().and_then(|t| t.date_naive().succ_opt()?.and_hms_opt(0, 0, 0));
    next.and_then(|m| Local.from_local_datetime(&m).earliest()).map_or(at, |m| m.timestamp() - 1)
}

/// Minutes to `start`, rounded up; 0 when it has already started.
pub fn minutes_until(start: i64, now: i64) -> i64 {
    let d = (start - now).max(0);
    (d + 59) / 60
}

/// A menu-bar-sized title: trimmed, at most 12 characters, uppercased, never empty.
pub fn short_title(s: &str) -> String {
    let t: String = s.trim().chars().take(12).collect();
    if t.is_empty() {
        "EVENT".into()
    } else {
        t.to_uppercase()
    }
}

/// (label, value) for the Next meeting item: the short title above the minutes to it.
pub fn meeting_bar(v: &MeetingView, now: i64) -> Option<(String, String)> {
    let e = v.next.as_ref()?;
    let value = match minutes_until(e.start, now) {
        0 => "now".to_string(),
        m @ 1..=99 => format!("{m}m"),
        m => format!("{}h", (m + 30) / 60),
    };
    Some((short_title(&e.title), value))
}

/// The bar value for reminders: `overdue/due-today`.
pub fn reminders_bar(v: &RemindersView) -> String {
    format!("{}/{due_today}", v.overdue, due_today = v.due_today)
}

/// Classifies reminders into (overdue, due-today, overdue-soonest-first). A reminder without a due
/// date is ignored.
pub fn classify_reminders(reminders: &[Reminder], now: i64, day_end: i64) -> (u32, u32, Vec<Reminder>) {
    let mut overdue = Vec::new();
    let mut due_today = 0;
    for r in reminders {
        let Some(due) = r.due else { continue };
        if due < now {
            overdue.push(r.clone());
        } else if due < day_end {
            due_today += 1;
        }
    }
    overdue.sort_by_key(|r| r.due);
    (overdue.len() as u32, due_today, overdue)
}

/// Picks the next meeting (an event with a time) and today's remaining events from a list of events.
pub fn summarize_meeting(events: &[Event], now: i64, day_end: i64) -> (Option<Event>, Vec<Event>) {
    let mut today: Vec<Event> = events.iter().filter(|e| e.end > now && e.start < day_end).cloned().collect();
    today.sort_by_key(|e| e.start);
    let next = today.iter().find(|e| !e.all_day).cloned();
    (next, today)
}

/// `CFAbsoluteTime` (seconds since 2001) to Unix seconds. A value past 1e9 is already Unix.
pub fn apple_time_to_unix(secs: f64) -> i64 {
    if secs >= 1_000_000_000.0 {
        secs as i64
    } else {
        (secs + 978_307_200.0) as i64
    }
}

/// A friendly name for a Focus mode identifier, e.g. `com.apple.donotdisturb.mode.work` -> "Work".
pub fn focus_name(identifier: &str) -> String {
    match identifier {
        "com.apple.donotdisturb.mode.default" => return "Do Not Disturb".into(),
        "com.apple.donotdisturb.mode.sleep" => return "Sleep".into(),
        "com.apple.donotdisturb.mode.driving" => return "Driving".into(),
        "com.apple.donotdisturb.mode.reduced" => return "Reduce Interruptions".into(),
        _ => {}
    }
    let last = identifier.rsplit('.').find(|s| !s.is_empty()).unwrap_or("");
    let mut c = last.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Focus".into())
}

/// The Focus that is on, from the two files in `~/Library/DoNotDisturb/DB`. `Assertions.json` has a record
/// for a Focus that was switched on, `ModeConfigurations.json` the modes' names and the hours a Focus
/// comes on by itself. Tolerant by design: the end date lives in a couple of places depending on the macOS
/// version. `now` is Unix seconds.
pub fn parse_focus(assertions: &str, modes: &str, now: i64) -> FocusView {
    use serde_json::Value;
    let Ok(v) = serde_json::from_str::<Value>(assertions) else {
        return FocusView { state: FocusState::NeedsFda, reason: "Assertions.json is not valid JSON".into(), ..Default::default() };
    };
    let modes: Value = serde_json::from_str(modes).unwrap_or_default();
    let modes = &modes["data"][0]["modeConfigurations"];
    let active = |id: &str, until: Option<i64>| {
        // The name as System Settings shows it, also for a Focus the user made.
        let named = modes[id]["mode"]["name"].as_str().map(str::trim).filter(|n| !n.is_empty());
        FocusView { state: FocusState::Active, name: named.map_or_else(|| focus_name(id), str::to_string), until, reason: String::new() }
    };
    // `data` holds one store with a list of records, or (older) the records themselves. The store is there
    // when no Focus is on, so only what names a mode counts.
    let stores = v["data"].as_array().into_iter().flatten();
    let records = stores.flat_map(|it| match it["storeAssertionRecords"].as_array() {
        Some(records) => records.iter().collect::<Vec<_>>(),
        None => vec![it],
    });
    let mut best: Option<(&str, Option<i64>)> = None;
    for it in records {
        let details = &it["assertionDetails"];
        let id = details["assertionDetailsModeIdentifier"].as_str().or_else(|| it["assertionDetailsModeIdentifier"].as_str());
        let Some(id) = id.filter(|id| !id.is_empty()) else { continue };
        let end = it["assertionEndDate"].as_f64().or_else(|| details["assertionDetailsEndDate"].as_f64()).map(apple_time_to_unix);
        // An assertion without an end runs until it is turned off; one with a past end has ended.
        if end.is_none_or(|e| e > now) && best.is_none_or(|(_, b)| b.is_none() && end.is_some()) {
            best = Some((id, end));
        }
    }
    match best.map(|(id, until)| (id.to_string(), until)).or_else(|| scheduled_focus(modes, now)) {
        Some((id, until)) => active(&id, until),
        None => FocusView { state: FocusState::Off, ..Default::default() },
    }
}

/// The mode whose own hours cover `now`, and when they end.
fn scheduled_focus(modes: &serde_json::Value, now: i64) -> Option<(String, Option<i64>)> {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    let local = Local.timestamp_opt(now, 0).single()?;
    let (minute, today) = (i64::from(local.hour() * 60 + local.minute()), local.weekday().num_days_from_sunday());
    modes.as_object()?.iter().find_map(|(id, mode)| {
        mode["triggers"]["triggers"].as_array()?.iter().find_map(|t| {
            let at = |hour: &str, min: &str| Some(t[hour].as_i64()? * 60 + t[min].as_i64()?);
            let start = at("timePeriodStartTimeHour", "timePeriodStartTimeMinute")?;
            let end = at("timePeriodEndTimeHour", "timePeriodEndTimeMinute")?;
            // 2 is on. The days are bits, Sunday first; hours past midnight belong to the evening before.
            if t["enabledSetting"].as_i64() != Some(2) || start == end {
                return None;
            }
            let late = start > end && minute < end;
            let day = if late { (today + 6) % 7 } else { today };
            let inside = if start < end { (start..end).contains(&minute) } else { minute >= start || late };
            let on_day = t["timePeriodWeekdays"].as_i64().is_none_or(|days| days >> day & 1 == 1);
            (inside && on_day).then(|| (id.clone(), Some(now - now.rem_euclid(60) + (end - minute).rem_euclid(1440) * 60)))
        })
    })
}

/// Parses the `defaults -currentHost read com.apple.notificationcenterui doNotDisturb` value.
pub fn parse_defaults_dnd(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// The local `HH:MM` a Focus assertion ends, for the tooltip, or `None` when it has no end.
pub fn until_hhmm(until: Option<i64>) -> Option<String> {
    use chrono::{Local, TimeZone};
    until.and_then(|t| Local.timestamp_opt(t, 0).single()).map(|d| d.format("%H:%M").to_string())
}

/// The honest line for an EventKit access state; a granted probe shows its data, not a message.
pub fn probe_message(access: Access, denied: &str) -> String {
    match access {
        Access::Granted | Access::Off => String::new(),
        Access::NotGranted | Access::Denied => denied.into(),
        Access::Unsupported => "Not available on this platform".into(),
    }
}

/// The honest line for a Focus state.
pub fn focus_message(state: FocusState) -> String {
    match state {
        FocusState::Active | FocusState::Off => String::new(),
        FocusState::NeedsFda => FOCUS_NEEDS_FDA.into(),
        FocusState::Unsupported => "Not available on this platform".into(),
        FocusState::Unknown => "Focus is not read".into(),
    }
}

// ---------------------------------------------------------------------------- reads (macOS)

/// The permission state for one EventKit entity.
#[cfg(target_os = "macos")]
fn access_of(entity: objc2_event_kit::EKEntityType) -> Access {
    use objc2_event_kit::{EKAuthorizationStatus as S, EKEventStore};
    // SAFETY: a documented class method with no arguments.
    let s = unsafe { EKEventStore::authorizationStatusForEntityType(entity) };
    if s == S::FullAccess {
        Access::Granted
    } else if s == S::Denied || s == S::Restricted {
        Access::Denied
    } else {
        // NotDetermined, or write-only (which carries no read access).
        Access::NotGranted
    }
}

#[cfg(target_os = "macos")]
fn event_of(e: &objc2_event_kit::EKEvent) -> Event {
    // SAFETY: plain property reads on an EKEvent returned by EventKit.
    unsafe {
        let calendar = e.calendar().map(|c| c.title().to_string()).unwrap_or_default();
        Event {
            title: e.title().to_string(),
            calendar,
            start: e.startDate().timeIntervalSince1970() as i64,
            end: e.endDate().timeIntervalSince1970() as i64,
            all_day: e.isAllDay(),
        }
    }
}

#[cfg(target_os = "macos")]
fn reminder_of(r: &objc2_event_kit::EKReminder) -> Reminder {
    use objc2_foundation::{NSCalendar, NSDateComponentUndefined};
    // SAFETY: plain property reads on an EKReminder returned by EventKit.
    unsafe {
        let due = r.dueDateComponents().and_then(|c| {
            let at = NSCalendar::currentCalendar().dateFromComponents(&c)?.timeIntervalSince1970() as i64;
            Some(if c.hour() == NSDateComponentUndefined { end_of_day(at) } else { at })
        });
        let list = r.calendar().map(|c| c.title().to_string()).unwrap_or_default();
        Reminder { title: r.title().to_string(), list, due }
    }
}

/// Reads today's events, starting an hour back so a running event still counts as "next".
#[cfg(target_os = "macos")]
fn read_events(now: i64, day_end: i64) -> MeetingView {
    use objc2_event_kit::{EKEntityType, EKEventStore};
    use objc2_foundation::NSDate;

    let access = access_of(EKEntityType::Event);
    if !access.granted() {
        return MeetingView { access, ..Default::default() };
    }
    crate::platform::proc::autorelease(|| {
        // SAFETY: the store and predicate live on this thread only.
        unsafe {
            let store = EKEventStore::new();
            let from = NSDate::dateWithTimeIntervalSince1970((now - 3600) as f64);
            let end = NSDate::dateWithTimeIntervalSince1970(day_end as f64);
            let predicate = store.predicateForEventsWithStartDate_endDate_calendars(&from, &end, None);
            let array = store.eventsMatchingPredicate(&predicate);
            let events: Vec<Event> = (0..array.count()).map(|i| event_of(&array.objectAtIndex(i))).collect();
            let (next, today) = summarize_meeting(&events, now, day_end);
            MeetingView { access: Access::Granted, next, today, error: None }
        }
    })
}

/// Reads the incomplete reminders due up to the end of today (overdue and due today).
#[cfg(target_os = "macos")]
fn read_reminders(now: i64, day_end: i64) -> RemindersView {
    use block2::RcBlock;
    use objc2_event_kit::{EKEntityType, EKEventStore, EKReminder};
    use objc2_foundation::{NSArray, NSDate, NSRunLoop};
    use std::sync::{Arc, Condvar, Mutex};

    let access = access_of(EKEntityType::Reminder);
    if !access.granted() {
        return RemindersView { access, ..Default::default() };
    }
    crate::platform::proc::autorelease(|| {
        // EventKit calls back on a queue of its own, possibly after the deadline below.
        let found: Arc<(Mutex<Option<Vec<Reminder>>>, Condvar)> = Arc::default();
        let sink = Arc::clone(&found);
        let slot = |m: &Mutex<Option<Vec<Reminder>>>| m.lock().unwrap_or_else(|e| e.into_inner()).take();
        let mut taken = None;
        // SAFETY: the store and predicate live on this thread; the block owns what it touches.
        unsafe {
            let store = EKEventStore::new();
            let end = NSDate::dateWithTimeIntervalSince1970(day_end as f64);
            let predicate = store.predicateForIncompleteRemindersWithDueDateStarting_ending_calendars(None, Some(&end), None);
            let block: RcBlock<dyn Fn(*mut NSArray<EKReminder>)> = RcBlock::new(move |array: *mut NSArray<EKReminder>| {
                let mut out = Vec::new();
                if let Some(array) = array.as_ref() {
                    out.extend((0..array.count()).map(|i| reminder_of(&array.objectAtIndex(i))));
                }
                *sink.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(out);
                sink.1.notify_one();
            });
            store.fetchRemindersMatchingPredicate_completion(&predicate, &block);
            let deadline = Instant::now() + READ_TIMEOUT;
            while taken.is_none() && Instant::now() < deadline {
                // This thread's run loop gets a turn too, in case the answer comes through it. With
                // nothing to do it returns at once, so the waiting is done on the condition.
                NSRunLoop::currentRunLoop().runUntilDate(&NSDate::now());
                let guard = found.0.lock().unwrap_or_else(|e| e.into_inner());
                if guard.is_none() {
                    drop(found.1.wait_timeout(guard, Duration::from_millis(100)));
                } else {
                    drop(guard);
                }
                taken = slot(&found.0);
            }
        }
        match taken {
            Some(list) => {
                let (overdue, due_today, items) = classify_reminders(&list, now, day_end);
                RemindersView { access: Access::Granted, overdue, due_today, items, error: None }
            }
            None => RemindersView { access: Access::Granted, error: Some("EventKit reminder read timed out".into()), ..Default::default() },
        }
    })
}
/// Asks the system for EventKit access. The prompt is owned by the system; the completion result is
/// ignored because the next probe reads the real status.
pub fn request(entity_is_event: bool) {
    #[cfg(target_os = "macos")]
    {
        use block2::RcBlock;
        use objc2::runtime::Bool;
        use objc2_event_kit::EKEventStore;
        use objc2_foundation::NSError;

        crate::platform::proc::autorelease(|| {
            // SAFETY: the store and block live for the call; the prompt is owned by the system.
            unsafe {
                let store = EKEventStore::new();
                let done: RcBlock<dyn Fn(Bool, *mut NSError)> = RcBlock::new(|_granted: Bool, _err: *mut NSError| {});
                let ptr = RcBlock::as_ptr(&done);
                if entity_is_event {
                    store.requestFullAccessToEventsWithCompletion(ptr);
                } else {
                    store.requestFullAccessToRemindersWithCompletion(ptr);
                }
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = entity_is_event;
}

/// Reads the active Focus mode. `Assertions.json` needs Full Disk Access; a permission error is
/// reported honestly instead of guessing.
#[cfg(target_os = "macos")]
fn read_focus(now: i64) -> FocusView {
    let Some(home) = crate::platform::proc::home() else {
        return FocusView { state: FocusState::NeedsFda, reason: "no home directory".into(), ..Default::default() };
    };
    let db = home.join("Library/DoNotDisturb/DB");
    match std::fs::read_to_string(db.join("Assertions.json")) {
        Ok(text) => parse_focus(&text, &std::fs::read_to_string(db.join("ModeConfigurations.json")).unwrap_or_default(), now),
        // EPERM here is the common case: the file needs Full Disk Access. Report it, do not guess.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            FocusView { state: FocusState::NeedsFda, reason: e.to_string(), ..Default::default() }
        }
        Err(e) => match defaults_dnd() {
            Some(on) => FocusView {
                state: if on { FocusState::Active } else { FocusState::Off },
                name: if on { "Focus".into() } else { String::new() },
                until: None,
                reason: String::new(),
            },
            None => FocusView { state: FocusState::NeedsFda, reason: e.to_string(), ..Default::default() },
        },
    }
}

/// Runs `defaults -currentHost read com.apple.notificationcenterui doNotDisturb` with a timeout.
#[cfg(target_os = "macos")]
fn defaults_dnd() -> Option<bool> {
    use std::io::Read;
    let mut child = std::process::Command::new("/usr/bin/defaults")
        .args(["-currentHost", "read", "com.apple.notificationcenterui", "doNotDisturb"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + READ_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            Ok(None) => {
                let _ = child.kill();
                return None;
            }
            Err(_) => return None,
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    parse_defaults_dnd(&out)
}

/// Reads what the three modules show. A module that is not on the bar is never touched. Runs on its
/// own thread; the caller bounds the whole thing by `READ_TIMEOUT` per call.
pub fn read(meeting: bool, reminders: bool, focus: bool, now: i64, day_end: i64) -> View {
    #[cfg(target_os = "macos")]
    {
        View {
            meeting: if meeting { read_events(now, day_end) } else { MeetingView { access: Access::Off, ..Default::default() } },
            reminders: if reminders { read_reminders(now, day_end) } else { RemindersView { access: Access::Off, ..Default::default() } },
            focus: if focus { read_focus(now) } else { FocusView::default() },
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (now, day_end);
        View {
            meeting: if meeting {
                MeetingView { access: Access::Unsupported, ..Default::default() }
            } else {
                MeetingView { access: Access::Off, ..Default::default() }
            },
            reminders: if reminders {
                RemindersView { access: Access::Unsupported, ..Default::default() }
            } else {
                RemindersView { access: Access::Off, ..Default::default() }
            },
            focus: if focus { FocusView { state: FocusState::Unsupported, ..Default::default() } } else { FocusView::default() },
        }
    }
}

// ---------------------------------------------------------------------------- popover report

impl View {
    /// The payload the dashboard's popover reads: per module the state, the exact copy and the
    /// settings link. `enabled` mirrors whether the module id is on the bar.
    pub fn report(&self, meeting: bool, reminders: bool, focus: bool, now: i64) -> serde_json::Value {
        let m = if meeting {
            serde_json::json!({
                "enabled": true, "access": self.meeting.access,
                "message": probe_message(self.meeting.access, CALENDAR_MESSAGE),
                "settings_url": CALENDAR_SETTINGS, "error": self.meeting.error,
                "next": self.meeting.next, "today": self.meeting.today, "now": now,
            })
        } else {
            serde_json::json!({"enabled": false, "access": "off", "message": "Next meeting is off", "settings_url": CALENDAR_SETTINGS, "next": null, "today": []})
        };
        let r = if reminders {
            serde_json::json!({
                "enabled": true, "access": self.reminders.access,
                "message": probe_message(self.reminders.access, REMINDERS_MESSAGE),
                "settings_url": REMINDERS_SETTINGS, "error": self.reminders.error,
                "overdue": self.reminders.overdue, "due_today": self.reminders.due_today, "items": self.reminders.items,
            })
        } else {
            serde_json::json!({"enabled": false, "access": "off", "message": "Reminders are off", "settings_url": REMINDERS_SETTINGS, "overdue": 0, "due_today": 0, "items": []})
        };
        let f = if focus {
            serde_json::json!({
                "enabled": true, "state": self.focus.state, "name": self.focus.name, "until": self.focus.until,
                "reason": self.focus.reason, "message": focus_message(self.focus.state),
            })
        } else {
            serde_json::json!({"enabled": false, "state": "unknown", "message": "Focus is off"})
        };
        serde_json::json!({"meeting": m, "reminders": r, "focus": f})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(title: &str, start: i64, end: i64) -> Event {
        Event { title: title.into(), calendar: "Work".into(), start, end, all_day: false }
    }

    #[test]
    fn an_all_day_event_is_no_meeting() {
        let holiday = Event { all_day: true, ..ev("Holiday", 0, 5000) };
        let (next, today) = summarize_meeting(&[holiday.clone(), ev("Later", 2000, 2600)], 1000, 5000);
        assert_eq!(next.unwrap().title, "Later");
        assert_eq!(today.len(), 2, "it is still on the list of the day");
        assert_eq!(summarize_meeting(&[holiday], 1000, 5000).0, None);
    }

    #[test]
    fn a_reminder_without_a_time_is_due_until_the_day_ends() {
        let (now, start, day_end) = day_bounds();
        assert_eq!(end_of_day(start), day_end - 1);
        let dated = |due| Reminder { title: "Pay rent".into(), due: Some(end_of_day(due)), ..Default::default() };
        let (overdue, due_today, _) = classify_reminders(&[dated(start), dated(start - 3600)], now, day_end);
        assert_eq!((overdue, due_today), (1, 1), "today's is due today, yesterday's is overdue");
    }

    #[test]
    fn meeting_picks_the_next_and_todays_remaining() {
        // now = 1000, day ends at 5000.
        let events = vec![ev("Past", 0, 500), ev("Now", 900, 1200), ev("Later", 2000, 2600), ev("Tomorrow", 6000, 6100)];
        let (next, today) = summarize_meeting(&events, 1000, 5000);
        assert_eq!(next.unwrap().title, "Now", "an in-progress event is the next one");
        assert_eq!(today.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Now", "Later"]);
        assert_eq!(minutes_until(2000, 1000), 17);
        assert_eq!(minutes_until(1000, 1000), 0);
        assert_eq!(short_title("  stand-up  "), "STAND-UP");
        assert_eq!(short_title(""), "EVENT");
    }

    #[test]
    fn meeting_bar_shows_minutes_and_short_title() {
        let v = MeetingView { access: Access::Granted, next: Some(ev("Standup", 1000 + 12 * 60, 1000 + 1800)), ..Default::default() };
        assert_eq!(meeting_bar(&v, 1000), Some(("STANDUP".into(), "12m".into())));
        assert_eq!(meeting_bar(&v, 1000 - 5 * 3600), Some(("STANDUP".into(), "5h".into())), "hours fit where minutes would not");
        let started = MeetingView { access: Access::Granted, next: Some(ev("Call", 900, 1200)), ..Default::default() };
        assert_eq!(meeting_bar(&started, 1000), Some(("CALL".into(), "now".into())));
        assert_eq!(meeting_bar(&MeetingView::default(), 1000), None, "no event, nothing to show");
    }

    #[test]
    fn reminders_split_overdue_and_due_today() {
        let r = |due| Reminder { title: "Pay rent".into(), list: "Home".into(), due: Some(due) };
        let list = vec![r(500), r(900), r(1500), Reminder { title: "No due".into(), ..Default::default() }];
        // now = 1000, today ends at 2000.
        let (overdue, due_today, few) = classify_reminders(&list, 1000, 2000);
        assert_eq!((overdue, due_today), (2, 1), "two overdue, one later today; no-due is ignored");
        assert_eq!(few.iter().map(|r| r.due.unwrap()).collect::<Vec<_>>(), [500, 900]);
        let v = RemindersView { overdue, due_today, ..Default::default() };
        assert_eq!(reminders_bar(&v), "2/1");
    }

    #[test]
    fn denied_access_has_the_exact_copy() {
        assert_eq!(probe_message(Access::NotGranted, CALENDAR_MESSAGE), CALENDAR_MESSAGE);
        assert_eq!(probe_message(Access::Denied, REMINDERS_MESSAGE), REMINDERS_MESSAGE);
        assert_eq!(probe_message(Access::Granted, CALENDAR_MESSAGE), "");
        assert_eq!(probe_message(Access::Unsupported, CALENDAR_MESSAGE), "Not available on this platform");
        assert_eq!(focus_message(FocusState::NeedsFda), FOCUS_NEEDS_FDA);
        assert_eq!(focus_message(FocusState::Active), "");
    }

    /// A module that is off reads nothing: every view keeps its default (off) state, and the
    /// popover says so instead of showing a stale or invented value.
    #[test]
    fn a_disabled_module_does_nothing() {
        let v = read(false, false, false, 1000, 2000);
        assert_eq!(v, View::default());
        assert_eq!(v.meeting.access, Access::Off);
        assert_eq!(v.reminders.access, Access::Off);
        assert_eq!(v.focus.state, FocusState::Unknown);
        let report = v.report(false, false, false, 1000);
        assert_eq!(report["meeting"]["enabled"], serde_json::json!(false));
        assert_eq!(report["focus"]["message"], serde_json::json!("Focus is off"));
    }

    #[test]
    fn cache_only_reads_when_due() {
        let mut c = Cache::default();
        let t0 = Instant::now();
        assert!(c.due(true, t0), "first read is due");
        assert!(!c.due(false, t0), "a module that is off is never due");
        c.busy = true;
        assert!(!c.due(true, t0), "a read in flight is not started twice");
        c.busy = false;
        c.at = Some(t0);
        assert!(!c.due(true, t0 + Duration::from_secs(1)));
        assert!(c.due(true, t0 + PROBE_EVERY));
    }

    /// Real probe output from this Mac: `Assertions.json` is not readable without Full Disk Access.
    #[cfg(unix)]
    #[test]
    fn focus_reports_needs_fda_for_a_permission_error() {
        let e = std::io::Error::from_raw_os_error(libc::EPERM);
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(e.to_string().contains("Operation not permitted"), "real errno text: {e}");
        let v = FocusView { state: FocusState::NeedsFda, reason: e.to_string(), ..Default::default() };
        assert_eq!(focus_message(v.state), "Focus status needs Full Disk Access");
        let view = View { focus: v, ..Default::default() };
        assert_eq!(view.report(false, false, true, 0)["focus"]["message"], FOCUS_NEEDS_FDA);
    }

    /// Real probe output: `defaults -currentHost read ... doNotDisturb` reports the domain missing.
    #[test]
    fn defaults_fallback_only_accepts_a_real_value() {
        assert_eq!(parse_defaults_dnd("1\n"), Some(true));
        assert_eq!(parse_defaults_dnd("0"), Some(false));
        assert_eq!(parse_defaults_dnd("Error: Domain 'com.apple.notificationcenterui' not found.\n"), None);
    }

    /// A representative `Assertions.json` (documented format; the real file is TCC-protected here).
    #[test]
    fn assertions_parse_an_active_focus_and_its_end_time() {
        let sample = r#"{
          "data" : [
            {
              "assertionDetails" : { "assertionDetailsModeIdentifier" : "com.apple.donotdisturb.mode.work" },
              "assertionDetailsModeIdentifier" : "com.apple.donotdisturb.mode.work",
              "assertionStartDate" : 778900000.0,
              "assertionEndDate" : 779000000.0,
              "assertionUUID" : "AB12"
            }
          ]
        }"#;
        let now = apple_time_to_unix(778900000.0);
        let parse_assertions = |text: &str, now: i64| parse_focus(text, "", now);
        let v = parse_assertions(sample, now);
        assert_eq!(v.state, FocusState::Active);
        assert_eq!(v.name, "Work");
        assert_eq!(v.until, Some(apple_time_to_unix(779000000.0)));
        assert_eq!(parse_assertions(r#"{"data":[]}"#, now).state, FocusState::Off);
        // A past end date means the Focus already ended.
        assert_eq!(parse_assertions(sample, apple_time_to_unix(779100000.0)).state, FocusState::Off);
        assert_eq!(focus_name("com.apple.donotdisturb.mode.work"), "Work");
        assert_eq!(focus_name("com.apple.donotdisturb.mode.default"), "Do Not Disturb");
        assert_eq!(focus_name("com.apple.focus.reading"), "Reading");
    }

    /// The form of current macOS versions: one store, whose list of records is there only while a Focus
    /// that was switched on is active.
    #[test]
    fn assertions_in_a_store_name_the_focus_by_its_own_name() {
        let store = |records: &str| format!(r#"{{"data":[{{{records}"storeInvalidationRecords":[]}}],"header":{{"version":2}}}}"#);
        let on = store(
            r#""storeAssertionRecords":[{"assertionDetails":{"assertionDetailsModeIdentifier":"com.apple.focus.mode.7A"},"assertionStartDateTimestamp":778900000.0}],"#,
        );
        let modes = r#"{"data":[{"modeConfigurations":{"com.apple.focus.mode.7A":{"mode":{"name":"Deep work"}}}}]}"#;
        let v = parse_focus(&on, modes, 0);
        assert_eq!((v.state, v.name.as_str(), v.until), (FocusState::Active, "Deep work", None));
        assert_eq!(parse_focus(&store(""), modes, 0).state, FocusState::Off, "a store without records is no Focus");
        assert_eq!(parse_focus(&store(r#""storeAssertionRecords":[],"#), modes, 0).state, FocusState::Off);
    }

    #[test]
    fn a_focus_can_come_on_by_its_schedule() {
        use chrono::{Local, TimeZone};
        // Wednesday 6 January 2027.
        let at = |d, h, m| Local.with_ymd_and_hms(2027, 1, d, h, m, 0).unwrap().timestamp();
        let modes = |from: i64, to: i64, days: i64, on: i64| {
            serde_json::json!({"data": [{"modeConfigurations": {"com.apple.sleep": {"mode": {"name": "Night"}, "triggers": {"triggers": [{
                "enabledSetting": on, "timePeriodStartTimeHour": from, "timePeriodStartTimeMinute": 30,
                "timePeriodEndTimeHour": to, "timePeriodEndTimeMinute": 0, "timePeriodWeekdays": days,
            }]}}}}]})
            .to_string()
        };
        let read = |modes: &str, now| parse_focus(r#"{"data":[{}]}"#, modes, now);
        let office = modes(9, 17, 0b0111110, 2);
        assert_eq!((read(&office, at(6, 10, 0)).name.as_str(), read(&office, at(6, 10, 0)).until), ("Night", Some(at(6, 17, 0))));
        assert_eq!(read(&office, at(6, 9, 0)).state, FocusState::Off, "it starts at half past");
        assert_eq!(read(&office, at(9, 10, 0)).state, FocusState::Off, "not on a Saturday");
        assert_eq!(read(&modes(9, 17, 0b0111110, 1), at(6, 10, 0)).state, FocusState::Off, "the schedule is off");
        // Wednesday evening into Thursday morning.
        let night = modes(22, 6, 0b0001000, 2);
        assert_eq!(read(&night, at(6, 23, 0)).until, Some(at(7, 6, 0)));
        assert_eq!(read(&night, at(7, 5, 0)).state, FocusState::Active, "still Wednesday's night");
        assert_eq!(read(&night, at(6, 5, 0)).state, FocusState::Off, "Tuesday's night is not on the list");
    }
}
