//! Focus / energy profiles (#293): one click flips several system settings at once.
//!
//! Every knob a profile changes is recorded with the value it had before, so the next profile — or
//! Restore — puts the machine back exactly as it was found. The decision logic is pure: it talks to
//! a [`System`] trait, so the tests run without touching `pmset` or asking for a password.

use serde::{Deserialize, Serialize};

/// A system toggle a profile can set. `on` always means "the feature is enabled".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Knob {
    /// macOS Low Power Mode, through the existing power helper.
    LowPower,
    /// Spotlight indexing on the data volume.
    Spotlight,
    /// Time Machine's automatic backups.
    TimeMachine,
    /// Do Not Disturb, i.e. notifications muted.
    Mute,
}

impl Knob {
    /// True for knobs that open macOS's administrator dialog. Automatic switching stays away from
    /// these: a cable moving must never ask for a password.
    pub fn needs_admin(self) -> bool {
        matches!(self, Self::Spotlight | Self::TimeMachine)
    }
}

/// The three one-click states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Performance,
    Silent,
    Battery,
}

impl Profile {
    pub const ALL: [Self; 3] = [Self::Performance, Self::Silent, Self::Battery];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "performance" => Some(Self::Performance),
            "silent" | "quiet" => Some(Self::Silent),
            "battery" | "battery_saver" | "battery-saver" => Some(Self::Battery),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Performance => "Performance",
            Self::Silent => "Silent",
            Self::Battery => "Battery",
        }
    }

    /// What the profile wants, in apply order. `true` = the feature stays on.
    pub fn knobs(self) -> &'static [(Knob, bool)] {
        use Knob::*;
        match self {
            // Everything that competes for CPU, disk and the network goes quiet.
            Self::Performance => &[(LowPower, false), (Spotlight, false), (TimeMachine, false), (Mute, false)],
            // Cooler and quieter: less background work, and notifications muted.
            Self::Silent => &[(LowPower, true), (Mute, true)],
            // Low Power Mode alone: the only profile an automatic switch applies in full below.
            Self::Battery => &[(LowPower, true)],
        }
    }

    /// The part of the profile an automatic switch may touch (no password prompt).
    fn automatic(self) -> impl Iterator<Item = (Knob, bool)> {
        self.knobs().iter().copied().filter(|(knob, _)| !knob.needs_admin())
    }
}

/// The profile an automatic switch picks from the power source: Performance on the adapter,
/// Battery on battery.
pub fn auto_target(on_ac: bool) -> Profile {
    if on_ac {
        Profile::Performance
    } else {
        Profile::Battery
    }
}

/// One knob a profile changed: what it was before, so it can be put back.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Change {
    pub knob: Knob,
    pub was: bool,
}

/// What an apply, a switch or a restore did.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outcome {
    /// The profile now in effect, or `None` after a restore.
    pub profile: Option<Profile>,
    /// Knobs the system refused to change (a dismissed password dialog, say).
    pub failed: Vec<Knob>,
}

/// Reads and writes the machine's toggles. The real one is [`Os`]; tests use a fake, so the
/// decision logic runs without `pmset` or a password dialog.
pub trait System {
    /// The value now, or `None` when it cannot be read (the knob is then left alone).
    fn get(&self, knob: Knob) -> Option<bool>;
    /// Sets it; `false` when the change did not take.
    fn set(&self, knob: Knob, on: bool) -> bool;
}

/// The knobs that differ from `want`, as (knob, value now, value wanted).
fn changes(sys: &impl System, want: &[(Knob, bool)]) -> Vec<(Knob, bool, bool)> {
    want.iter().filter_map(|(knob, value)| sys.get(*knob).filter(|now| now != value).map(|now| (*knob, now, *value))).collect()
}

/// Applies `want`, recording the prior value of every knob that actually changed.
fn apply_list(sys: &impl System, want: &[(Knob, bool)]) -> (Vec<Change>, Vec<Knob>) {
    let mut applied = Vec::new();
    let mut failed = Vec::new();
    for (knob, was, value) in changes(sys, want) {
        if sys.set(knob, value) {
            applied.push(Change { knob, was });
        } else {
            failed.push(knob);
        }
    }
    (applied, failed)
}

/// The profile state: the hand-picked choice, the profile in effect and what it changed.
#[derive(Default)]
pub struct Rt {
    /// The profile picked by hand; `None` lets automatic switching decide.
    pub manual: Option<Profile>,
    active: Option<Profile>,
    applied: Vec<Change>,
}

impl Rt {
    /// Picks `profile` by hand: the previous profile's changes go back first.
    pub fn select(&mut self, sys: &impl System, profile: Profile) -> Outcome {
        self.manual = Some(profile);
        self.switch(sys, Some(profile), true)
    }

    /// Puts everything back and clears the hand-picked choice.
    pub fn restore(&mut self, sys: &impl System) -> Outcome {
        self.manual = None;
        self.switch(sys, None, true)
    }

    /// On quit, put back everything a profile changed (#B1): without this, quitting with a profile
    /// applied leaves Spotlight and Time Machine paused, and the user has no Restore button left
    /// because the app is gone. The hand-picked choice is cleared too — a quit is not a switch.
    /// Restores the whole recorded set, admin knobs included; the same knobs were set with a prompt
    /// when the profile was applied, so putting them back asks at most once, at quit.
    pub fn restore_on_quit(&mut self, sys: &impl System) -> Outcome {
        self.restore(sys)
    }

    /// Follows the power source while nothing is picked by hand. Returns `Some` only when the
    /// profile in effect changed, so the sampler reacts to real switches only.
    pub fn observe(&mut self, sys: &impl System, auto: bool, on_ac: bool) -> Option<Outcome> {
        if self.manual.is_some() {
            return None;
        }
        let want = auto.then(|| auto_target(on_ac));
        (self.active != want).then(|| self.switch(sys, want, false))
    }

    /// Switches to `to` (or back to nothing). `manual` decides whether password knobs take part.
    fn switch(&mut self, sys: &impl System, to: Option<Profile>, manual: bool) -> Outcome {
        // Put back everything recorded; a knob that could not be restored stays on the list with
        // its original value, so a retry (or quit) still knows about it (Astra A1 F11 / A2 F6).
        let mut failed = Vec::new();
        let mut still = Vec::new();
        for change in self.applied.iter().rev() {
            // A restore whose password dialog was dismissed left this one behind. It waits for the next
            // switch by hand: the automatic one must never open that dialog.
            if !manual && change.knob.needs_admin() {
                still.push(*change);
                continue;
            }
            if !sys.set(change.knob, change.was) {
                failed.push(change.knob);
                still.push(*change);
            }
        }
        still.reverse();
        self.applied = still;
        self.active = to;
        if let Some(profile) = to {
            let want: Vec<(Knob, bool)> = if manual { profile.knobs().to_vec() } else { profile.automatic().collect() };
            let (applied, mut more) = apply_list(sys, &want);
            self.applied.extend(applied);
            failed.append(&mut more);
        }
        Outcome { profile: to, failed }
    }

    pub fn status(&self, auto: bool) -> Status {
        Status { manual: self.manual, active: self.active, applied: self.applied.clone(), auto, available: Profile::ALL.to_vec() }
    }
}

/// The whole profile state, as the RPC returns it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub manual: Option<Profile>,
    pub active: Option<Profile>,
    /// The changes currently held, each with the value its knob had before.
    pub applied: Vec<Change>,
    pub auto: bool,
    pub available: Vec<Profile>,
}

/// Profile settings: the automatic switch. A hand-picked profile is runtime state, like modes.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ProfileSettings {
    /// Follow the power source while nothing is picked by hand: Performance on the adapter,
    /// Battery on battery.
    pub auto: bool,
}

/// The machine itself. Low Power Mode goes through the existing power helper; Spotlight and Time
/// Machine through the same administrator dialog the DNS changer uses; Do Not Disturb is a plain
/// preference write, which newer macOS may ignore — then the knob is read back as unreadable and
/// simply left untouched.
pub struct Os;

impl System for Os {
    fn get(&self, knob: Knob) -> Option<bool> {
        match knob {
            Knob::LowPower => crate::tools::low_power_state(),
            Knob::Spotlight => run("/usr/bin/mdutil", &["-a", "-s"]).as_deref().and_then(parse_indexing),
            Knob::TimeMachine => run("/usr/bin/defaults", &["read", "/Library/Preferences/com.apple.TimeMachine", "AutoBackup"])
                .as_deref()
                .and_then(parse_flag),
            Knob::Mute => run("/usr/bin/defaults", &["-currentHost", "read", "com.apple.notificationcenterui", "doNotDisturb"])
                .as_deref()
                .and_then(parse_flag),
        }
    }

    fn set(&self, knob: Knob, on: bool) -> bool {
        match knob {
            Knob::LowPower => crate::tools::set_low_power(on),
            Knob::Spotlight => crate::dns::admin(&format!("/usr/bin/mdutil -a -i {}", if on { "on" } else { "off" })).is_ok(),
            Knob::TimeMachine => crate::dns::admin(&format!("/usr/bin/tmutil {}", if on { "enable" } else { "disable" })).is_ok(),
            Knob::Mute => run(
                "/usr/bin/defaults",
                &["-currentHost", "write", "com.apple.notificationcenterui", "doNotDisturb", "-bool", if on { "true" } else { "false" }],
            )
            .is_some(),
        }
    }
}

/// Runs a command and returns its stdout when it exited zero.
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `mdutil -a -s` mentions both states when several volumes answer; "disabled" wins, because one
/// enabled volume must not mask a paused one.
fn parse_indexing(text: &str) -> Option<bool> {
    if text.contains("Indexing disabled") {
        Some(false)
    } else if text.contains("Indexing enabled") {
        Some(true)
    } else {
        None
    }
}

/// `defaults read` prints `1` or `0` for a boolean preference.
fn parse_flag(text: &str) -> Option<bool> {
    match text.trim() {
        "1" | "true" | "YES" => Some(true),
        "0" | "false" | "NO" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    /// A machine in a map: no command runs, every change is recorded.
    #[derive(Default)]
    struct Fake {
        state: RefCell<BTreeMap<Knob, bool>>,
        writes: RefCell<Vec<(Knob, bool)>>,
    }

    impl Fake {
        /// Only the knobs listed here can be read; the rest look unreadable.
        fn new(state: &[(Knob, bool)]) -> Self {
            Self { state: RefCell::new(state.iter().copied().collect()), writes: RefCell::new(Vec::new()) }
        }
        fn snapshot(&self) -> BTreeMap<Knob, bool> {
            self.state.borrow().clone()
        }
        fn writes(&self) -> Vec<(Knob, bool)> {
            self.writes.borrow().clone()
        }
    }

    impl System for Fake {
        fn get(&self, knob: Knob) -> Option<bool> {
            self.state.borrow().get(&knob).copied()
        }
        fn set(&self, knob: Knob, on: bool) -> bool {
            self.writes.borrow_mut().push((knob, on));
            self.state.borrow_mut().insert(knob, on);
            true
        }
    }

    /// Indexing and backups on, Low Power Mode and Do Not Disturb off.
    const ALL_OFF: [(Knob, bool); 4] = [(Knob::LowPower, false), (Knob::Spotlight, true), (Knob::TimeMachine, true), (Knob::Mute, false)];

    #[test]
    fn apply_then_restore_returns_to_the_captured_state() {
        let fake = Fake::new(&ALL_OFF);
        let before = fake.snapshot();
        let mut rt = Rt::default();
        let out = rt.select(&fake, Profile::Performance);
        assert_eq!(out.profile, Some(Profile::Performance));
        assert!(out.failed.is_empty());
        assert_eq!(fake.get(Knob::Spotlight), Some(false));
        assert_eq!(fake.get(Knob::TimeMachine), Some(false));
        // Only the two knobs that were on are held, each with the value it had.
        assert_eq!(
            rt.status(false).applied,
            vec![Change { knob: Knob::Spotlight, was: true }, Change { knob: Knob::TimeMachine, was: true },]
        );
        assert_eq!(rt.restore(&fake).profile, None);
        assert_eq!(fake.snapshot(), before);
        assert!(rt.status(false).applied.is_empty() && rt.status(false).active.is_none());
    }

    #[test]
    fn a_new_profile_puts_the_previous_one_back_first() {
        let fake = Fake::new(&ALL_OFF);
        let before = fake.snapshot();
        let mut rt = Rt::default();
        rt.select(&fake, Profile::Performance);
        rt.select(&fake, Profile::Silent);
        // Performance's Spotlight and Time Machine are back on; Silent's knobs are set.
        assert_eq!(fake.get(Knob::Spotlight), Some(true));
        assert_eq!(fake.get(Knob::TimeMachine), Some(true));
        assert_eq!(fake.get(Knob::LowPower), Some(true));
        assert_eq!(fake.get(Knob::Mute), Some(true));
        rt.restore(&fake);
        assert_eq!(fake.snapshot(), before, "one Restore undoes the whole hand-picked chain");
    }

    #[test]
    fn automatic_switching_follows_the_power_source_without_a_password() {
        // Only Low Power Mode is readable: the automatic switch must not try the password knobs.
        let fake = Fake::new(&[(Knob::LowPower, false)]);
        let mut rt = Rt::default();
        assert_eq!(auto_target(true), Profile::Performance);
        assert_eq!(auto_target(false), Profile::Battery);
        assert!(rt.observe(&fake, false, false).is_none(), "automatic is off");
        assert_eq!(rt.observe(&fake, true, false).map(|o| o.profile), Some(Some(Profile::Battery)));
        assert_eq!(fake.get(Knob::LowPower), Some(true));
        assert!(rt.observe(&fake, true, false).is_none(), "the profile already matches: no work");
        assert_eq!(rt.observe(&fake, true, true).map(|o| o.profile), Some(Some(Profile::Performance)));
        assert_eq!(fake.get(Knob::LowPower), Some(false));
        // A hand-picked profile stops the automatic switch from touching anything.
        rt.select(&fake, Profile::Battery);
        assert!(rt.observe(&fake, true, true).is_none());
        assert_eq!(fake.get(Knob::LowPower), Some(true));
    }

    #[test]
    fn a_knob_that_cannot_be_read_is_left_alone() {
        let fake = Fake::new(&[(Knob::LowPower, true)]);
        let mut rt = Rt::default();
        rt.select(&fake, Profile::Performance);
        assert_eq!(fake.writes(), vec![(Knob::LowPower, false)], "only the readable knob is touched");
        assert_eq!(rt.status(false).applied.iter().map(|c| c.knob).collect::<Vec<_>>(), vec![Knob::LowPower]);
    }

    #[test]
    fn a_refused_change_is_reported_and_not_recorded() {
        struct Refusing(Fake);
        impl System for Refusing {
            fn get(&self, knob: Knob) -> Option<bool> {
                self.0.get(knob)
            }
            fn set(&self, _: Knob, _: bool) -> bool {
                false
            }
        }
        let out = Rt::default().select(&Refusing(Fake::new(&ALL_OFF)), Profile::Performance);
        assert_eq!(out.failed, vec![Knob::Spotlight, Knob::TimeMachine]);
    }

    #[test]
    fn an_automatic_switch_never_asks_for_a_password_even_after_a_dismissed_restore() {
        /// The password dialog is dismissed: only the knobs that need none can be set.
        struct Dismissed(Fake);
        impl System for Dismissed {
            fn get(&self, knob: Knob) -> Option<bool> {
                self.0.get(knob)
            }
            fn set(&self, knob: Knob, on: bool) -> bool {
                !knob.needs_admin() && self.0.set(knob, on)
            }
        }
        let fake = Fake::new(&ALL_OFF);
        let mut rt = Rt::default();
        rt.select(&fake, Profile::Performance);
        let locked = Dismissed(fake);
        assert_eq!(rt.restore(&locked).failed, [Knob::TimeMachine, Knob::Spotlight]);
        let Dismissed(fake) = locked;
        let before = fake.writes().len();
        // Now the power source decides again: nothing that opens the dialog may be touched.
        assert!(rt.observe(&fake, true, false).unwrap().failed.is_empty());
        assert!(fake.writes()[before..].iter().all(|(knob, _)| !knob.needs_admin()), "{:?}", &fake.writes()[before..]);
        // What the dismissed dialog left paused is still known, so the next Restore puts it back.
        rt.restore(&fake);
        assert_eq!((fake.get(Knob::Spotlight), fake.get(Knob::TimeMachine)), (Some(true), Some(true)));
        assert!(rt.status(true).applied.is_empty());
    }

    #[test]
    fn quitting_puts_back_every_knob_a_profile_changed() {
        let fake = Fake::new(&ALL_OFF);
        let before = fake.snapshot();
        let mut rt = Rt::default();
        rt.select(&fake, Profile::Performance);
        // The pause the bug is about: Spotlight and Time Machine are off while the profile holds.
        assert_eq!(fake.get(Knob::Spotlight), Some(false));
        assert_eq!(fake.get(Knob::TimeMachine), Some(false));
        let out = rt.restore_on_quit(&fake);
        assert_eq!(out.profile, None);
        assert_eq!(fake.snapshot(), before, "quit restores Spotlight and Time Machine");
        assert!(rt.status(false).applied.is_empty(), "nothing is left held");
    }

    #[test]
    fn quitting_with_nothing_applied_changes_nothing() {
        let fake = Fake::new(&ALL_OFF);
        let mut rt = Rt::default();
        rt.restore_on_quit(&fake);
        assert!(fake.writes().is_empty(), "no writes when no profile was applied");
    }

    #[test]
    fn system_output_is_read_the_way_the_tools_print_it() {
        assert_eq!(parse_indexing("/:\n\tIndexing enabled.\n"), Some(true));
        assert_eq!(parse_indexing("/:\n\tIndexing disabled.\n"), Some(false));
        assert_eq!(parse_indexing("Error: invalid volume"), None);
        assert_eq!(parse_flag("1\n"), Some(true));
        assert_eq!(parse_flag("0"), Some(false));
        assert_eq!(parse_flag("yes"), None);
    }
}
