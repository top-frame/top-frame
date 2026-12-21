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

pub fn parse(out: &str) -> Result<Info, String> {
    let v: serde_json::Value = serde_json::from_str(out.trim()).map_err(|_| "the charge helper did not answer".to_string())?;
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        return Err(e.to_string());
    }
    serde_json::from_value(v).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------- smart charging
//
// macOS only accepts 80, 85, 90, 95 or 100, so 80 % is the floor. Two things are automated on top of
// the user's limit: a top-up to 100 % that ends by a set time, and a hold at 80 % while the pack is
// hot. `step` is the one decision both share, away from the private framework, so it can be tested;
// the caller runs what it asks for.

/// macOS's floor: no limit below this exists.
pub const MIN_LIMIT: u8 = 80;
/// Hold above this pack temperature (°C): charging a hot pack ages it.
pub const HOT_C: f32 = 35.0;
/// Let go below this. A little under the hold point, so a pack hovering at the boundary does not flap.
pub const COOL_C: f32 = 33.0;
/// Start a top-up this many minutes before its time. macOS gives no charge rate here, and the last part
/// of a charge is the slow one: 80 to 100 % takes about an hour.
pub const TOPUP_LEAD_MIN: u32 = 90;

/// Whether a top-up for a `full_by` time should begin now. Both are minutes after midnight; the
/// window is `lead` minutes wide and wraps past midnight (07:30 is 450). It is never due once the
/// time has passed, so a missed morning is not topped up late.
pub fn due(now: u32, full_by: u32, lead: u32) -> bool {
    let until = (full_by + 1440 - now % 1440) % 1440;
    until > 0 && until <= lead.min(1439)
}

/// Ready-made setups: `(value, label, smart, full_by minutes, hold while hot)`. Only convenience
/// combinations of the three settings, nothing the UI could not set by hand.
pub const PRESETS: &[(&str, &str, bool, u32, bool)] = &[
    ("hold", "Just hold at the limit", false, 7 * 60, false),
    ("morning", "Full by 07:00", true, 7 * 60, false),
    ("early", "Full by 05:30", true, 5 * 60 + 30, false),
    ("chill", "Full by 07:00, never while hot", true, 7 * 60, true),
];

/// The preset with this value as `(label, smart, full_by, hold while hot)`, or `None`.
pub fn preset(name: &str) -> Option<(&'static str, bool, u32, bool)> {
    PRESETS.iter().find(|p| p.0 == name).map(|p| (p.1, p.2, p.3, p.4))
}

/// What the automation remembers between checks. Kept in the app state so `charge_status` and the
/// drift watch can read it too.
#[derive(Clone, Debug, Default)]
pub struct Rt {
    /// Whether macOS offers a charge limit here; `None` until asked.
    pub supported: Option<bool>,
    /// The date of the "full by" time already topped up for, so it starts once.
    pub day: Option<String>,
    /// A top-up has started and has not reached 100 %.
    pub topping: bool,
    /// The limit is held at 80 % for a hot pack, so the user's value is to be given back.
    pub held: bool,
    /// macOS's limit before the hold, for a user who never set one in Top Frame.
    pub back: u8,
    /// A command is running, or one failed and waits for `retry_at`.
    pub busy: bool,
    pub retry_at: Option<std::time::Instant>,
}

/// One look at the settings and the battery.
pub struct Look<'a> {
    pub smart: bool,
    pub hold_hot: bool,
    /// Minutes after midnight, now and for "full by", and the date that "full by" falls on.
    pub now: u32,
    pub full_by: u32,
    pub day: &'a str,
    pub percent: f32,
    pub on_ac: bool,
    pub temp_c: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Charge to 100 % once.
    TopUp,
    /// Hold at 80 %. This also ends a running top-up.
    Hold,
    /// Give the user's limit back, and go on with a top-up the hold interrupted.
    Release,
}

/// One decision. The hold wins over the top-up, and both act only at a change, so the child process
/// behind them runs a handful of times a day at most.
pub fn step(rt: &mut Rt, l: &Look) -> Option<Act> {
    // A top-up is over when the pack is full or the cable is out. Plugged in again before the time, it
    // starts again; switched off, it is forgotten.
    if !l.on_ac || !l.smart {
        (rt.topping, rt.day) = (false, None);
    } else if l.percent >= 99.5 {
        rt.topping = false;
    }
    if rt.held {
        return (!l.hold_hot || l.temp_c.is_some_and(|t| t < COOL_C)).then_some(Act::Release);
    }
    if l.hold_hot && l.on_ac && l.temp_c.is_some_and(|t| t > HOT_C) {
        return Some(Act::Hold);
    }
    let start = l.smart && l.on_ac && l.percent < 99.5 && rt.day.as_deref() != Some(l.day) && due(l.now, l.full_by, TOPUP_LEAD_MIN);
    start.then_some(Act::TopUp)
}

/// Runs `act`. `saved` is the limit the user set in Top Frame (0 = never). Returns the state after it.
pub fn perform(act: Act, rt: &Rt, saved: u32) -> Result<Info, String> {
    match act {
        Act::TopUp => run(&["full"]),
        Act::Hold => {
            let before = run(&["get"])?;
            run(&["set", &MIN_LIMIT.to_string()])?;
            Ok(before)
        }
        Act::Release => {
            // None saved: back to what macOS had. A hold found at start-up knows neither, so off.
            let to = if saved != 0 { saved } else { u32::from(if rt.back == 0 { 100 } else { rt.back }) };
            let info = run(&["set", &to.to_string()])?;
            if rt.topping {
                run(&["full"])?;
            }
            Ok(info)
        }
    }
}

/// Books the answer to `act`. A failed one is tried again after a minute.
pub fn done(rt: &mut Rt, act: Act, day: &str, answer: &Result<Info, String>) {
    rt.busy = false;
    let Ok(info) = answer else {
        rt.retry_at = Some(std::time::Instant::now());
        return;
    };
    match act {
        // With the limit off the pack charges to 100 % anyway: nothing to watch.
        Act::TopUp => (rt.topping, rt.day) = (info.supported && info.limit < 100, Some(day.into())),
        Act::Hold => (rt.held, rt.back) = (true, info.limit),
        Act::Release => rt.held = false,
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

    fn look(now: u32, percent: f32, on_ac: bool, temp: f32) -> Look<'static> {
        Look { smart: true, hold_hot: true, now, full_by: 450, day: "2026-12-22", percent, on_ac, temp_c: Some(temp) }
    }
    fn info(limit: u8) -> Result<Info, String> {
        Ok(Info { supported: true, limit, limits: vec![] })
    }
    /// One step, with its command answered at `limit`.
    fn go(rt: &mut Rt, l: &Look, limit: u8) -> Option<Act> {
        let act = step(rt, l)?;
        done(rt, act, l.day, &info(limit));
        Some(act)
    }

    #[test]
    fn a_top_up_starts_once_in_its_window_on_the_adapter() {
        let mut rt = Rt::default();
        assert_eq!(go(&mut rt, &look(300, 80.0, true, 30.0), 80), None, "too early");
        assert_eq!(go(&mut rt, &look(400, 70.0, false, 30.0), 80), None, "on battery");
        assert_eq!(go(&mut rt, &look(401, 70.0, true, 30.0), 80), Some(Act::TopUp));
        assert!(rt.topping);
        assert_eq!(go(&mut rt, &look(402, 71.0, true, 30.0), 80), None, "once");
        assert_eq!(go(&mut rt, &look(449, 99.6, true, 30.0), 80), None);
        assert!(!rt.topping, "full");
        // Unplugged and plugged in again before the time: macOS dropped the override, so it runs again.
        assert_eq!(go(&mut rt, &look(410, 90.0, false, 30.0), 80), None);
        assert_eq!(go(&mut rt, &look(411, 90.0, true, 30.0), 80), Some(Act::TopUp));
        // Off: nothing runs and nothing is remembered.
        assert_eq!(go(&mut rt, &Look { smart: false, ..look(412, 90.0, true, 30.0) }, 80), None);
        assert!(!rt.topping && rt.day.is_none());
        // No limit to lift: asked once, then left alone.
        assert_eq!(go(&mut rt, &look(413, 90.0, true, 30.0), 100), Some(Act::TopUp));
        assert!(!rt.topping);
        assert_eq!(go(&mut rt, &look(414, 90.0, true, 30.0), 100), None);
    }

    #[test]
    fn a_hot_pack_is_held_above_35_and_given_back_below_33() {
        let mut rt = Rt::default();
        let hot = |t, on_ac| Look { smart: false, ..look(0, 70.0, on_ac, t) };
        assert_eq!(go(&mut rt, &hot(35.0, true), 90), None, "35 exactly is not above it");
        assert_eq!(go(&mut rt, &hot(40.0, false), 90), None, "on battery: nothing to hold");
        assert_eq!(go(&mut rt, &hot(35.5, true), 90), Some(Act::Hold), "works without a top-up time");
        assert_eq!((rt.held, rt.back), (true, 90), "macOS's own limit is remembered");
        assert_eq!(go(&mut rt, &hot(34.0, true), 80), None, "between the two nothing changes");
        assert_eq!(go(&mut rt, &Look { temp_c: None, ..hot(0.0, true) }, 80), None, "no reading");
        assert_eq!(go(&mut rt, &hot(32.9, false), 90), Some(Act::Release), "cooled, on battery too");
        assert!(!rt.held);
        // Switched off while it holds: the limit goes back at once.
        assert_eq!(go(&mut rt, &hot(40.0, true), 90), Some(Act::Hold));
        assert_eq!(go(&mut rt, &Look { hold_hot: false, ..hot(40.0, true) }, 90), Some(Act::Release));
    }

    #[test]
    fn a_hold_interrupts_a_top_up_and_a_failure_changes_nothing() {
        let mut rt = Rt::default();
        assert_eq!(go(&mut rt, &look(400, 85.0, true, 30.0), 80), Some(Act::TopUp));
        assert_eq!(go(&mut rt, &look(410, 90.0, true, 36.0), 80), Some(Act::Hold));
        assert!(rt.topping, "still wanted");
        assert_eq!(go(&mut rt, &look(430, 90.0, true, 32.0), 80), Some(Act::Release));
        assert!(rt.topping && !rt.held);
        let act = step(&mut rt, &look(431, 90.0, true, 36.0)).unwrap();
        done(&mut rt, act, "2026-12-22", &Err("no".into()));
        assert!(!rt.held && rt.retry_at.is_some(), "a hold macOS refused is not booked as one");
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
    fn the_window_ends_at_the_time_and_wraps_past_midnight() {
        // Full by 07:30 (450) with 90 minutes of lead: open from 06:00 until just before the time.
        assert!(!due(359, 450, TOPUP_LEAD_MIN));
        assert!(due(360, 450, TOPUP_LEAD_MIN) && due(449, 450, TOPUP_LEAD_MIN));
        assert!(!due(450, 450, TOPUP_LEAD_MIN), "starting now is too late");
        // Full by 00:30: open from 23:00 the night before.
        assert!(!due(22 * 60 + 59, 30, TOPUP_LEAD_MIN));
        assert!(due(23 * 60, 30, TOPUP_LEAD_MIN) && due(0, 30, TOPUP_LEAD_MIN));
        assert!(!due(30, 30, TOPUP_LEAD_MIN));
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
