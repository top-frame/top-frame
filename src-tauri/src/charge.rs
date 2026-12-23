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
// macOS only accepts 80, 85, 90, 95 or 100, so 80 % is the floor: this layer can hold at
// 80-100 and ADD a one-off top-up, but it can never hold the pack below 80. The rules of that
// automation are pure functions here, away from the private framework, so they can be tested.

/// macOS's floor: no limit below this exists.
pub const MIN_LIMIT: u8 = 80;
/// Above this pack temperature (°C) charging is held or a top-up paused: charging a hot pack ages it.
pub const HOT_C: f32 = 35.0;
/// Go on below this. A little under the hot point, so a pack hovering at the boundary does not flap.
pub const COOL_C: f32 = 33.0;
/// Start the `charge_full_by` top-up this many minutes before its time (80 to 100 % takes about 45 min).
pub const TOPUP_LEAD_MIN: u32 = 45;
/// The lead of the `full_by` setting: two hours cover a pack from low to full on the adapter.
pub const FULL_LEAD_MIN: u32 = 120;

/// Whether a top-up for a `full_by` deadline should begin now. Both times are minutes after
/// midnight; the window is `lead` minutes wide and wraps past midnight (07:30 is 450). It is
/// never due once the deadline has passed, so a missed morning is not topped up late.
pub fn due(now: u32, full_by: u32, lead: u32) -> bool {
    let until = (full_by + 1440 - now % 1440) % 1440;
    until > 0 && until <= lead.min(1439)
}

/// Ready-made setups: `(value, label, smart, full_by minutes, hot_pause)`. Only convenience
/// combinations of the three settings, nothing the UI could not set by hand.
pub const PRESETS: &[(&str, &str, bool, u32, bool)] = &[
    ("hold", "Just hold at the limit", false, 7 * 60, true),
    ("morning", "Full by 07:00", true, 7 * 60, false),
    ("early", "Full by 05:30", true, 5 * 60 + 30, false),
    ("chill", "Full by 07:00, never while hot", true, 7 * 60, true),
];

/// The preset with this value as `(label, smart, full_by, hot_pause)`, or `None`.
pub fn preset(name: &str) -> Option<(&'static str, bool, u32, bool)> {
    PRESETS.iter().find(|p| p.0 == name).map(|p| (p.1, p.2, p.3, p.4))
}

/// What the automation remembers between checks. Kept in the app state so `charge_status` and the
/// drift watch can read it too.
#[derive(Clone, Debug, Default)]
pub struct Rt {
    /// Whether macOS offers a charge limit here; `None` until asked.
    pub supported: Option<bool>,
    /// The top-up of this approach to a "full by" time was started, so it starts once.
    pub fired: bool,
    /// A top-up has started and has not reached 100 %.
    pub topping: bool,
    /// It is paused because the pack was hot (`charge_hot_pause`).
    pub paused: bool,
    /// The limit is held at 80 % for a hot pack (`hot_pack_hold`), so the user's value is to be given back.
    pub held: bool,
    /// macOS's limit before the hold or top-up, for a user who never set one in Top Frame.
    pub back: u8,
    /// A command is running, or one failed and waits for `retry_at`.
    pub busy: bool,
    pub retry_at: Option<std::time::Instant>,
}

/// One look at the settings and the battery. Times are minutes after midnight.
#[derive(Clone, Copy)]
pub struct Look {
    pub now: u32,
    /// `charge_full_by` while `charge_smart` is on.
    pub smart: Option<u32>,
    /// `charge_hot_pause`: pause the smart top-up while the pack is hot.
    pub hot_pause: bool,
    /// The `full_by` setting.
    pub full_by: Option<u32>,
    /// `hot_pack_hold`: hold at 80 % while the pack is hot, top-up or not.
    pub hold_hot: bool,
    pub percent: f32,
    pub on_ac: bool,
    pub temp_c: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Charge to 100 % once.
    TopUp,
    /// Back to the user's limit, which ends the running top-up.
    Pause,
    /// Go on with the paused top-up.
    Resume,
    /// Hold at 80 %. This also ends a running top-up.
    Hold,
    /// Give the user's limit back, and go on with a top-up the hold interrupted.
    Release,
}

/// One decision for all four settings, so none undoes what another just asked for: the hold wins over
/// a top-up. It acts only at a change, so the child process behind it runs a handful of times a day.
pub fn step(rt: &mut Rt, l: &Look) -> Option<Act> {
    let due = l.smart.is_some_and(|t| due(l.now, t, TOPUP_LEAD_MIN)) || l.full_by.is_some_and(|t| due(l.now, t, FULL_LEAD_MIN));
    let full = l.percent >= 99.5;
    // A top-up is over when the pack is full, the cable is out or both times are switched off.
    if !l.on_ac || full || l.smart.or(l.full_by).is_none() {
        (rt.topping, rt.paused) = (false, false);
    }
    rt.fired &= due && l.on_ac;
    let cool = l.temp_c.is_some_and(|t| t < COOL_C);
    if rt.held {
        return (!l.hold_hot || cool).then_some(Act::Release);
    }
    if l.hold_hot && l.on_ac && l.temp_c.is_some_and(|t| t > HOT_C) {
        return Some(Act::Hold);
    }
    if rt.topping {
        let may_pause = l.hot_pause && l.smart.is_some();
        return if rt.paused {
            (!may_pause || cool).then_some(Act::Resume)
        } else {
            (may_pause && l.temp_c.is_some_and(|t| t >= HOT_C)).then_some(Act::Pause)
        };
    }
    (due && l.on_ac && !full && !rt.fired).then_some(Act::TopUp)
}

/// Runs `act`. `saved` is the limit the user set in Top Frame (0 = never).
pub fn perform(act: Act, rt: &Rt, saved: u32) -> Result<Info, String> {
    let give_back = || {
        // None saved: back to what macOS had. A hold found at start-up knows neither, so off.
        let to = if saved != 0 { saved } else { u32::from(if rt.back == 0 { 100 } else { rt.back }) };
        run(&["set", &to.to_string()])
    };
    match act {
        Act::TopUp | Act::Resume => run(&["full"]),
        Act::Pause => give_back(),
        Act::Hold => {
            let before = run(&["get"])?;
            run(&["set", &MIN_LIMIT.to_string()])?;
            Ok(before)
        }
        Act::Release => {
            let info = give_back()?;
            if rt.topping && !rt.paused {
                run(&["full"])?;
            }
            Ok(info)
        }
    }
}

/// Books the answer to `act`. A failed one is tried again after a minute.
pub fn done(rt: &mut Rt, act: Act, answer: &Result<Info, String>) {
    rt.busy = false;
    let Ok(info) = answer else {
        rt.retry_at = Some(std::time::Instant::now());
        return;
    };
    match act {
        // With the limit off the pack charges to 100 % anyway: nothing to watch.
        Act::TopUp => (rt.fired, rt.topping, rt.back) = (true, info.supported && info.limit < 100, info.limit),
        Act::Pause => rt.paused = true,
        Act::Resume => rt.paused = false,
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

    const BASE: Look = Look {
        now: 0,
        smart: Some(450), // 07:30, so its window opens at 06:45 (405)
        hot_pause: true,
        full_by: None,
        hold_hot: false,
        percent: 80.0,
        on_ac: true,
        temp_c: Some(30.0),
    };
    /// One step, with its command answered at `limit`.
    fn go(rt: &mut Rt, l: Look, limit: u8) -> Option<Act> {
        let act = step(rt, &l)?;
        done(rt, act, &Ok(Info { supported: true, limit, limits: vec![] }));
        Some(act)
    }

    #[test]
    fn a_top_up_starts_once_in_its_window_on_the_adapter() {
        let mut rt = Rt::default();
        assert_eq!(go(&mut rt, Look { now: 404, ..BASE }, 80), None, "too early");
        assert_eq!(go(&mut rt, Look { now: 406, on_ac: false, ..BASE }, 80), None, "on battery");
        assert_eq!(go(&mut rt, Look { now: 407, ..BASE }, 80), Some(Act::TopUp));
        assert_eq!(go(&mut rt, Look { now: 408, ..BASE }, 80), None, "once");
        assert_eq!(go(&mut rt, Look { now: 440, percent: 99.6, ..BASE }, 80), None);
        assert!(!rt.topping, "full");
        // Unplugged and plugged in again before the time: it runs again.
        assert_eq!(go(&mut rt, Look { now: 441, on_ac: false, ..BASE }, 80), None);
        assert_eq!(go(&mut rt, Look { now: 442, ..BASE }, 80), Some(Act::TopUp));
        // Switched off: nothing runs. The next day it starts again.
        assert_eq!(go(&mut rt, Look { now: 443, smart: None, ..BASE }, 80), None);
        assert!(!rt.topping);
        assert_eq!(go(&mut rt, Look { now: 500, ..BASE }, 80), None);
        // No limit to lift: asked once, then left alone.
        assert_eq!(go(&mut rt, Look { now: 407, ..BASE }, 100), Some(Act::TopUp));
        assert!(!rt.topping);
        assert_eq!(go(&mut rt, Look { now: 408, ..BASE }, 100), None);
    }

    #[test]
    fn the_full_by_setting_keeps_its_two_hours_and_shares_the_top_up() {
        let mut rt = Rt::default();
        let old = Look { smart: None, full_by: Some(450), ..BASE };
        assert_eq!(go(&mut rt, Look { now: 329, ..old }, 80), None);
        assert_eq!(go(&mut rt, Look { now: 330, ..old }, 80), Some(Act::TopUp));
        assert_eq!(go(&mut rt, Look { now: 340, temp_c: Some(40.0), ..old }, 80), None, "the pause belongs to the smart top-up");
        // Both times set: the second window finds the top-up running and does not start another.
        assert_eq!(go(&mut rt, Look { now: 406, full_by: Some(450), ..BASE }, 80), None);
    }

    #[test]
    fn a_running_top_up_pauses_while_hot() {
        let mut rt = Rt::default();
        let at = |t| Look { now: 410, temp_c: Some(t), ..BASE };
        assert_eq!(go(&mut rt, at(30.0), 80), Some(Act::TopUp));
        assert_eq!(go(&mut rt, at(34.0), 80), None);
        assert_eq!(go(&mut rt, at(35.0), 80), Some(Act::Pause));
        assert_eq!(go(&mut rt, at(33.0), 80), None, "still paused at 33");
        assert_eq!(go(&mut rt, at(32.9), 80), Some(Act::Resume));
        assert!(rt.topping && !rt.paused);
        assert_eq!(go(&mut rt, Look { hot_pause: false, ..at(40.0) }, 80), None, "the pause is a setting");
    }

    #[test]
    fn a_hot_pack_is_held_above_35_and_given_back_below_33() {
        let mut rt = Rt::default();
        let at = |t| Look { smart: None, hold_hot: true, temp_c: t, ..BASE };
        assert_eq!(go(&mut rt, at(Some(35.0)), 90), None, "35 exactly is not above it");
        assert_eq!(go(&mut rt, Look { on_ac: false, ..at(Some(40.0)) }, 90), None, "on battery: nothing to hold");
        assert_eq!(go(&mut rt, at(Some(35.5)), 90), Some(Act::Hold));
        assert_eq!((rt.held, rt.back), (true, 90), "macOS's own limit is remembered");
        assert_eq!(go(&mut rt, at(Some(34.0)), 80), None, "between the two nothing changes");
        assert_eq!(go(&mut rt, at(None), 80), None, "no reading");
        assert_eq!(go(&mut rt, Look { on_ac: false, ..at(Some(32.9)) }, 90), Some(Act::Release), "cooled, on battery too");
        // Switched off while it holds: the limit goes back at once.
        assert_eq!(go(&mut rt, at(Some(40.0)), 90), Some(Act::Hold));
        assert_eq!(go(&mut rt, Look { hold_hot: false, ..at(Some(40.0)) }, 90), Some(Act::Release));
    }

    /// Two engines used to answer a cooled pack: one resumed the top-up, the other set the limit and
    /// so cancelled it again.
    #[test]
    fn the_hold_and_the_top_up_do_not_undo_each_other() {
        let mut rt = Rt::default();
        let at = |t| Look { now: 410, hold_hot: true, temp_c: Some(t), ..BASE };
        assert_eq!(go(&mut rt, at(30.0), 80), Some(Act::TopUp));
        assert_eq!(go(&mut rt, at(36.0), 80), Some(Act::Hold));
        assert_eq!(go(&mut rt, at(36.0), 80), None, "one command, not a pause on top");
        assert_eq!(go(&mut rt, at(32.0), 80), Some(Act::Release), "which goes on with the top-up");
        assert!(rt.topping && !rt.held);
        assert_eq!(go(&mut rt, at(32.0), 80), None);
        let act = step(&mut rt, &at(36.0)).unwrap();
        done(&mut rt, act, &Err("no".into()));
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
    fn presets_are_real_setups() {
        assert!(PRESETS.len() >= 3);
        for (i, &(value, _, smart, by, hot)) in PRESETS.iter().enumerate() {
            assert!(by < 1440, "{value}");
            assert!(!PRESETS[..i].iter().any(|p| (p.2, p.3, p.4) == (smart, by, hot)), "{value} does the same as another one");
        }
        assert_eq!(preset("hold").map(|p| p.1), Some(false));
        assert!(preset("churn").is_none());
    }
}
