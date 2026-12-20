//! Battery charge limit (AlDente's main feature) through macOS's own Manual Charge Limit.
//!
//! Recent Mac firmware dropped the SMC keys AlDente-style tools write (`CH0B`, `CH0C`, `CHTE`)
//! and macOS took the job over: System Settings › Battery › Charging can stop at 80-100%. The
//! limit lives in macOS's power daemon and the battery firmware enforces it, so it also holds
//! while the Mac sleeps or Top Frame is not running, and it needs no root helper.
//!
//! The private PowerUI framework is only loaded by `topframe --charge ...`, a short-lived
//! child process, so the menu bar process never maps it.

use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// This Mac and macOS support a charge limit.
    pub supported: bool,
    /// Current limit in percent; 100 = off.
    pub limit: u8,
    /// Limits macOS accepts, for example 80, 85, 90, 95, 100.
    pub limits: Vec<u8>,
}

#[cfg(target_os = "macos")]
mod mcl {
    use super::Info;
    use objc2::{
        msg_send,
        rc::{autoreleasepool, Allocated, Retained},
        runtime::{AnyClass, AnyObject, Bool},
    };
    use objc2_foundation::{NSArray, NSError, NSNumber, NSString};
    use std::ptr::null_mut;

    fn client() -> Option<Retained<AnyObject>> {
        // SAFETY: loading a system framework by absolute path; the handle is kept for the
        // (short) life of this process.
        let h = unsafe { libc::dlopen(c"/System/Library/PrivateFrameworks/PowerUI.framework/PowerUI".as_ptr(), libc::RTLD_NOW) };
        if h.is_null() {
            return None;
        }
        let cls = AnyClass::get(c"PowerUISmartChargeClient")?;
        let name = NSString::from_str("Top Frame");
        // SAFETY: `initWithClientName:` takes an NSString and returns an initialised client.
        unsafe {
            let a: Allocated<AnyObject> = msg_send![cls, alloc];
            msg_send![a, initWithClientName: &*name]
        }
    }

    fn err_text(e: *mut NSError) -> String {
        // SAFETY: an autoreleased NSError or null, read inside the caller's pool.
        unsafe { e.as_ref() }.map_or_else(|| "macOS refused the change".to_string(), |e| e.localizedDescription().to_string())
    }

    fn limit(c: &AnyObject) -> Result<u8, String> {
        let mut e: *mut NSError = null_mut();
        // SAFETY: `getMCLLimitWithError:` returns an unsigned char and takes an NSError**.
        let v: u8 = unsafe { msg_send![c, getMCLLimitWithError: &mut e as *mut *mut NSError] };
        if e.is_null() {
            Ok(v)
        } else {
            Err(err_text(e))
        }
    }

    /// Runs a `- (BOOL)...error:(NSError **)` call.
    fn call_bool(f: impl FnOnce(*mut *mut NSError) -> Bool) -> Result<(), String> {
        let mut e: *mut NSError = null_mut();
        if f(&mut e).as_bool() {
            Ok(())
        } else {
            Err(err_text(e))
        }
    }

    pub fn info() -> Result<Info, String> {
        autoreleasepool(|_| {
            let c = client().ok_or("this macOS has no charge limit (needs macOS 26.4 or later on a Mac laptop)")?;
            // SAFETY: plain BOOL getter.
            let supported: Bool = unsafe { msg_send![&*c, isMCLSupported] };
            if !supported.as_bool() {
                return Ok(Info::default());
            }
            let mut e: *mut NSError = null_mut();
            // SAFETY: returns an NSArray of NSNumbers (or nil) and takes an NSError**.
            let list: Option<Retained<NSArray<NSNumber>>> =
                unsafe { msg_send![&*c, availableChargeLimitsWithError: &mut e as *mut *mut NSError] };
            if !e.is_null() {
                return Err(err_text(e));
            }
            let mut limits: Vec<u8> = list.map(|l| l.iter().map(|n| n.as_u8()).collect()).unwrap_or_default();
            // Only a successful empty answer from macOS gets the usual steps; an error returned above.
            if limits.is_empty() {
                limits = vec![80, 85, 90, 95, 100];
            }
            Ok(Info { supported: true, limit: limit(&c)?, limits })
        })
    }

    /// Sets the limit (100 switches it off) and reads it back.
    pub fn set(to: u8) -> Result<Info, String> {
        autoreleasepool(|_| {
            let c = client().ok_or_else(|| "this macOS has no charge limit".to_string())?;
            // SAFETY: `setMCLLimit:error:` takes an unsigned char and an NSError**.
            call_bool(|e| unsafe { msg_send![&*c, setMCLLimit: to, error: e] })?;
            // SAFETY: `enableMCL:` / `disableMCL:` take an NSError** and return BOOL.
            if to < 100 {
                call_bool(|e| unsafe { msg_send![&*c, enableMCL: e] })?;
            } else {
                call_bool(|e| unsafe { msg_send![&*c, disableMCL: e] })?;
            }
            Ok::<(), String>(())
        })?;
        let mut now = info()?;
        for _ in 0..5 {
            if now.limit == to {
                return Ok(now);
            }
            std::thread::sleep(std::time::Duration::from_millis(120));
            now = info()?;
        }
        Err(format!("macOS kept the limit at {}%", now.limit))
    }

    /// Charges to 100% once (for a trip); macOS goes back to the limit afterwards.
    pub fn full_once() -> Result<Info, String> {
        autoreleasepool(|_| {
            let c = client().ok_or("this macOS has no charge limit")?;
            // SAFETY: `temporarilyOverrideMCLTargetSoC:error:` takes an unsigned char and an NSError**.
            call_bool(|e| unsafe { msg_send![&*c, temporarilyOverrideMCLTargetSoC: 100u8, error: e] })
        })?;
        info()
    }
}

/// `topframe --charge get|set <percent>|full`: prints the result as JSON. Exit code 1 on error.
#[cfg(target_os = "macos")]
pub fn child_main(args: &[String]) -> i32 {
    let res = match args.first().map(String::as_str) {
        Some("set") => match args.get(1).and_then(|s| s.parse::<u8>().ok()) {
            Some(p) if (80..=100).contains(&p) => mcl::set(p),
            _ => Err("use: --charge set <80-100>".into()),
        },
        Some("full") => mcl::full_once(),
        // Only an empty list or an explicit `get` reads; a typo must not look like success.
        None | Some("get") => mcl::info(),
        _ => Err("use: --charge get|set <80-100>|full".into()),
    };
    match res {
        Ok(i) => {
            println!("{}", serde_json::to_string(&i).unwrap_or_default());
            0
        }
        Err(e) => {
            println!("{}", serde_json::json!({ "error": e }));
            1
        }
    }
}

/// Runs `topframe --charge ...` and returns its answer.
pub fn run(args: &[&str]) -> Result<Info, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut a = vec!["--charge"];
    a.extend_from_slice(args);
    let out = crate::tools::run_timeout(&exe.to_string_lossy(), &a, 10).ok_or("the charge helper did not answer")?;
    parse(&out)
}

/// One step of the drift watch: `saved` is the limit Top Frame last set (0 = none), `told` the
/// macOS value already reported. Returns the new `told` and whether to send a notice now.
pub fn watch_step(saved: u32, reading: &Info, told: Option<u32>) -> (Option<u32>, bool) {
    if saved == 0 || !reading.supported || u32::from(reading.limit) == saved {
        return (None, false);
    }
    let now = Some(u32::from(reading.limit));
    (now, told != now)
}

/// Set while Top Frame holds the limit at 80% for a hot pack, so the drift watch does not report
/// that as a change made elsewhere.
pub static HOLDING: AtomicBool = AtomicBool::new(false);
/// Smart charging: hold above `HOT_C` on the adapter, give the limit back below `COOL_C`.
pub const HOT_C: f32 = 35.0;
pub const COOL_C: f32 = 33.0;
/// "Full by": start the top-up this many minutes before the time. A fixed lead, since macOS gives no
/// charge rate here, and two hours covers a pack from low to full on the adapter.
pub const FULL_LEAD_MIN: u32 = 120;

/// One decision of the hot-pack hold: `Some(true)` holds at 80%, `Some(false)` gives the user's
/// limit back, `None` changes nothing. Hysteresis: it holds at 35 °C and releases only below 33 °C.
pub fn hot_hold_step(enabled: bool, held: bool, temp_c: Option<f32>, on_ac: bool) -> Option<bool> {
    match (enabled, held, temp_c) {
        (false, true, _) => Some(false),
        (true, false, Some(t)) if on_ac && t > HOT_C => Some(true),
        (true, true, Some(t)) if t < COOL_C => Some(false),
        _ => None,
    }
}

/// One step of "full by". `minute` and `target` are minutes after midnight. Returns
/// `(charge to 100% now, fired)`: it fires once per approach, on the adapter, inside the lead, and
/// re-arms once the time is out of that window.
pub fn full_by_step(minute: u32, target: u32, fired: bool, on_ac: bool) -> (bool, bool) {
    let to = (target + 1440 - minute) % 1440;
    if to == 0 || to > FULL_LEAD_MIN {
        return (false, false);
    }
    if fired {
        return (false, true);
    }
    (on_ac, on_ac)
}

pub fn parse(out: &str) -> Result<Info, String> {
    let v: serde_json::Value = serde_json::from_str(out.trim()).map_err(|_| "the charge helper did not answer".to_string())?;
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        return Err(e.to_string());
    }
    serde_json::from_value(v).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------- smart charging
//
// macOS only accepts 80, 85, 90, 95 or 100, so 80 % is the floor: this layer can hold at
// 80-100 and ADD a one-off top-up, but it can never hold the pack below 80. The rules of that
// automation are pure functions here, away from the private framework, so they can be tested.

/// macOS's floor: no limit below this exists.
pub const MIN_LIMIT: u8 = 80;
/// Above this pack temperature (°C) a top-up is paused: fast-charging a hot pack ages it.
pub const HOT_PAUSE_C: f32 = 35.0;
/// Resume once the pack is below this. A little under the pause point, so a pack hovering at
/// the boundary does not flap between charging and not.
pub const HOT_RESUME_C: f32 = 33.0;
/// Start a top-up this many minutes before its deadline (an 80→100 % top-up takes about 45 min).
pub const TOPUP_LEAD_MIN: u32 = 45;

/// Whether a top-up for a `full_by` deadline should begin now. Both times are minutes after
/// midnight; the window is `lead` minutes wide and wraps past midnight (07:30 is 450). It is
/// never due once the deadline has passed, so a missed morning is not topped up late.
pub fn due(now: u32, full_by: u32, lead: u32) -> bool {
    let until = (full_by + 1440 - now % 1440) % 1440;
    until > 0 && until <= lead.min(1439)
}

/// What the hot-pack rule asks for on one check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heat {
    /// Leave the top-up as it is.
    Keep,
    /// Stop it: the pack is too warm.
    Pause,
    /// Let it run again: it has cooled.
    Resume,
}

/// A running top-up pauses at `HOT_PAUSE_C` and resumes below `HOT_RESUME_C`; `paused` says
/// whether the last check stopped it.
pub fn heat(paused: bool, temp_c: f32) -> Heat {
    match (paused, temp_c) {
        (true, t) if t < HOT_RESUME_C => Heat::Resume,
        (false, t) if t >= HOT_PAUSE_C => Heat::Pause,
        _ => Heat::Keep,
    }
}

/// Ready-made setups: `(value, label, smart, full_by minutes, hot_pause)`. Only convenience
/// combinations of the three settings, nothing the UI could not set by hand.
pub const PRESETS: &[(&str, &str, bool, u32, bool)] = &[
    ("hold", "Just hold at the limit", false, 7 * 60, true),
    ("morning", "Full by 07:00", true, 7 * 60, true),
    ("early", "Full by 05:30", true, 5 * 60 + 30, true),
    ("chill", "Full by 07:00, never while hot", true, 7 * 60, true),
];

/// The preset with this value as `(label, smart, full_by, hot_pause)`, or `None`.
pub fn preset(name: &str) -> Option<(&'static str, bool, u32, bool)> {
    PRESETS.iter().find(|p| p.0 == name).map(|p| (p.1, p.2, p.3, p.4))
}

/// What the automation remembers between checks, so a top-up starts once a day and a pause
/// survives the next tick. Kept in the app state so `charge_status` can report it too.
#[derive(Clone, Debug, PartialEq)]
pub struct Rt {
    /// Local date (`%Y-%m-%d`) of the top-up already started; `None` when none has run.
    pub day: Option<String>,
    /// A top-up has started and has not reached 100 %.
    pub topping: bool,
    /// It is paused because the pack was hot.
    pub paused: bool,
    /// The limit to fall back to while paused: re-asserting it cancels the one-off top-up.
    pub hold: u8,
}

impl Default for Rt {
    fn default() -> Self {
        Self { day: None, topping: false, paused: false, hold: MIN_LIMIT }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_is_reported_once_per_change() {
        let at = |limit| Info { supported: true, limit, limits: vec![] };
        assert_eq!(watch_step(80, &at(80), None), (None, false), "in line: nothing to say");
        assert_eq!(watch_step(80, &at(100), None), (Some(100), true), "changed: notify once");
        assert_eq!(watch_step(80, &at(100), Some(100)), (Some(100), false), "same change: silent");
        assert_eq!(watch_step(80, &at(80), Some(100)), (None, false), "back in line");
        assert_eq!(watch_step(0, &at(100), None), (None, false), "never set: nothing to compare");
    }

    #[test]
    fn hot_pack_is_held_above_35_and_given_back_below_33() {
        // Holds only on the adapter, and only above 35 °C.
        assert_eq!(hot_hold_step(true, false, Some(35.5), true), Some(true));
        assert_eq!(hot_hold_step(true, false, Some(35.0), true), None, "35 exactly is not above it");
        assert_eq!(hot_hold_step(true, false, Some(40.0), false), None, "on battery: nothing to hold");
        // Hysteresis: between 33 and 35 nothing changes either way.
        assert_eq!(hot_hold_step(true, true, Some(34.0), true), None);
        assert_eq!(hot_hold_step(true, true, Some(32.9), false), Some(false));
        // No reading, or the feature off: a held limit goes back, an unheld one stays alone.
        assert_eq!(hot_hold_step(true, true, None, true), None);
        assert_eq!(hot_hold_step(false, true, Some(40.0), true), Some(false));
        assert_eq!(hot_hold_step(false, false, Some(40.0), true), None);
    }

    #[test]
    fn full_by_fires_once_inside_the_lead_on_the_adapter() {
        let target = 7 * 60 + 30; // 07:30
        let at = |h: u32, m: u32| h * 60 + m;
        // Outside the two hours: nothing, and the trigger is re-armed.
        assert_eq!(full_by_step(at(5, 0), target, true, true), (false, false));
        // Inside the window on the adapter: fires once, then stays quiet.
        assert_eq!(full_by_step(at(5, 40), target, false, true), (true, true));
        assert_eq!(full_by_step(at(6, 0), target, true, true), (false, true));
        // Not on the adapter: waits, and fires when plugged in during the window.
        assert_eq!(full_by_step(at(6, 0), target, false, false), (false, false));
        assert_eq!(full_by_step(at(6, 10), target, false, true), (true, true));
        // At or past the time: nothing.
        assert_eq!(full_by_step(target, target, false, true), (false, false));
        // A time after midnight still counts down across it.
        assert_eq!(full_by_step(at(23, 20), at(0, 30), false, true), (true, true));
    }

    #[test]
    fn answers_parse() {
        assert_eq!(parse(r#"{"supported":true,"limit":80,"limits":[80,100]}"#).unwrap().limit, 80);
        assert_eq!(parse(r#"{"error":"nope"}"#).unwrap_err(), "nope");
        assert!(parse("garbage").is_err());
    }

    /// Read-only: asks macOS for the current limit without changing it.
    #[cfg(target_os = "macos")]
    #[test]
    fn reading_the_limit_changes_nothing() {
        match mcl::info() {
            Ok(i) if i.supported => assert!((80..=100).contains(&i.limit) && !i.limits.is_empty(), "{i:?}"),
            other => eprintln!("no charge limit here: {other:?}"),
        }
    }

    #[test]
    fn a_top_up_starts_in_the_window_before_its_deadline() {
        // Full by 07:30 (450), 45 minutes of lead.
        assert!(!due(6 * 60, 450, TOPUP_LEAD_MIN)); // 06:00, too early
        assert!(!due(6 * 60 + 44, 450, TOPUP_LEAD_MIN)); // 06:44, the window opens the next minute
        assert!(due(6 * 60 + 45, 450, TOPUP_LEAD_MIN)); // 06:45, the first minute of it
        assert!(due(7 * 60 + 29, 450, TOPUP_LEAD_MIN)); // 07:29, still before the deadline
        assert!(!due(450, 450, TOPUP_LEAD_MIN)); // 07:30, starting now is too late
        assert!(!due(8 * 60, 450, TOPUP_LEAD_MIN)); // 08:00, the window has gone
    }

    #[test]
    fn the_window_wraps_past_midnight() {
        // Full by 00:30 (30), 45 minutes of lead: the window opens at 23:45 the night before.
        assert!(!due(23 * 60 + 44, 30, TOPUP_LEAD_MIN)); // 23:44, too early
        assert!(due(23 * 60 + 45, 30, TOPUP_LEAD_MIN)); // 23:45
        assert!(due(0, 30, TOPUP_LEAD_MIN)); // 00:00
        assert!(!due(30, 30, TOPUP_LEAD_MIN)); // 00:30, the deadline itself is too late
    }

    #[test]
    fn a_hot_pack_pauses_and_a_cool_one_resumes() {
        assert_eq!(heat(false, 34.0), Heat::Keep);
        assert_eq!(heat(false, HOT_PAUSE_C), Heat::Pause); // 35 °C exactly
        assert_eq!(heat(false, 36.5), Heat::Pause);
        assert_eq!(heat(true, 34.0), Heat::Keep); // above the resume point: still paused
        assert_eq!(heat(true, HOT_RESUME_C), Heat::Keep); // 33 °C is not below it
        assert_eq!(heat(true, 32.9), Heat::Resume);
    }

    #[test]
    fn presets_are_real_setups() {
        assert!(PRESETS.len() >= 3);
        for &(value, _, _, by, _) in PRESETS {
            assert!(by < 1440, "{value}");
        }
        assert_eq!(preset("hold").map(|p| p.1), Some(false));
        assert!(preset("churn").is_none());
    }
}
