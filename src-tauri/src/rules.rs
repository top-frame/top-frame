//! Rules engine (#287): "if this metric holds for that long, then do that".
//!
//! A rule is a trigger (a sampled metric, a comparison, a threshold and how long it must hold)
//! plus an action. The intent is small and honest, not a framework: the six metrics the alert
//! engine already reads, four comparisons, a sustained-condition timer, and four action kinds.
//!
//! SAFETY: a `command` action only runs when BOTH the rule opted in (`allow_command`) and the
//! global `Settings::rules_allow_commands` flag is on (default off). Everything else defaults to
//! a notification, which is not destructive. A disabled rule is never evaluated.
//!
//! Evaluation is a pure-ish state machine: `check` advances the per-rule hold timer and returns
//! the actions to run; `dry_run` answers "what would fire now" without touching that state. All
//! of it is testable without a clock or a notification center.

use crate::{ping, stats::Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

/// Triggers a rule may watch. The same readings the alert engine uses.
pub const METRICS: [&str; 6] = ["cpu", "mem", "temp", "disk", "battery", "ping"];
/// Comparisons. Kept explicit so a bad value can be rejected, not silently ignored.
pub const CMPS: [&str; 4] = [">", "<", ">=", "<="];
/// Action kinds. `notify` is the only default; the rest are opt-in. Mode/profile actions are a
/// TODO: they need the modes runtime and are left out of this first cut on purpose.
pub const ACTIONS: [&str; 4] = ["notify", "command", "charge_limit", "dns"];

/// One automation. Order, ids and names are the user's; `enabled` lets a rule sleep without
/// being deleted, and a disabled rule is never evaluated.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// One of `METRICS`.
    pub metric: String,
    /// One of `CMPS`.
    pub cmp: String,
    pub value: f64,
    /// The seconds the comparison must stay true before the action runs.
    pub hold_s: u64,
    /// One of `ACTIONS`.
    pub action: String,
    /// The action's argument: a notification body, a shell command, a charge limit or a DNS preset.
    pub arg: String,
    /// Per-rule opt-in for `command`. The global settings flag must also be on; both default off.
    pub allow_command: bool,
}

impl Default for Rule {
    fn default() -> Self {
        // A newly created rule is live, notify-only and sane: the destructive bits are opt-in.
        Self {
            id: String::new(),
            name: String::new(),
            enabled: true,
            metric: "cpu".into(),
            cmp: ">".into(),
            value: 90.0,
            hold_s: 60,
            action: "notify".into(),
            arg: String::new(),
            allow_command: false,
        }
    }
}

impl Rule {
    /// Repairs anything a settings file or the UI may have got wrong. Unknown metric/action fall
    /// back to a safe default rather than leaving a rule that can never do the right thing.
    pub fn sanitize(&mut self) {
        self.id = self.id.trim().chars().take(40).collect();
        self.name = self.name.trim().chars().take(60).collect();
        one_of(&mut self.metric, &METRICS, "cpu");
        one_of(&mut self.cmp, &CMPS, ">");
        one_of(&mut self.action, &ACTIONS, "notify");
        if !self.value.is_finite() {
            self.value = 0.0;
        }
        self.hold_s = self.hold_s.clamp(1, 86_400);
        self.arg = self.arg.trim().chars().take(1024).collect();
        match self.action.as_str() {
            "dns" if !crate::dns::PRESETS.iter().any(|(p, _)| *p == self.arg) => self.arg = "cloudflare".into(),
            // The macOS charge limit is 80-100%; anything else would be silently ignored by it.
            "charge_limit" if self.arg.parse::<u8>().map_or(true, |p| !(80..=100).contains(&p)) => self.arg = "80".into(),
            _ => {}
        }
    }

    /// The line a notification (and the UI) shows for the moment the rule fired.
    fn describe(&self, value: f64) -> String {
        let (label, unit) = label(&self.metric);
        format!("{label} is {value:.0}{unit} ({}{:.0}{unit} for {}).", self.cmp, self.value, held_text(self.hold_s))
    }
}

/// What a fired rule wants done, plus whether it is allowed to do it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Fired {
    pub id: String,
    pub name: String,
    pub action: String,
    pub arg: String,
    pub body: String,
    /// Command actions need the rule's own opt-in and the global permission flag; the UI shows
    /// this so a blocked rule is visible instead of silently doing nothing.
    pub allowed: bool,
}

/// The persisted list plus the in-memory hold timers. Timers never persist: a restart re-arms
/// every rule from scratch, which is the honest behaviour for "held for 5 minutes".
pub struct Store {
    path: PathBuf,
    list: Vec<Rule>,
    watches: HashMap<String, Watch>,
}

#[derive(Clone, Copy)]
struct Watch {
    since: u64,
    fired: bool,
}

impl Store {
    pub fn load(path: &Path) -> Self {
        let mut list: Vec<Rule> = fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut seen = HashSet::new();
        for rule in &mut list {
            rule.sanitize();
            if rule.id.is_empty() || !seen.insert(rule.id.clone()) {
                rule.id = unique(&seen);
                seen.insert(rule.id.clone());
            }
        }
        // A ceiling keeps a runaway UI from turning the file into a problem.
        list.truncate(200);
        Self { path: path.to_path_buf(), list, watches: HashMap::new() }
    }

    pub fn rules(&self) -> &[Rule] {
        &self.list
    }

    /// Adds a rule, assigning an id when it has none (or a duplicate), and persists.
    pub fn add(&mut self, mut rule: Rule) -> io::Result<Rule> {
        rule.sanitize();
        let seen: HashSet<String> = self.list.iter().map(|r| r.id.clone()).collect();
        if rule.id.is_empty() || seen.contains(&rule.id) {
            rule.id = unique(&seen);
        }
        self.list.push(rule.clone());
        if self.list.len() > 200 {
            self.list.remove(0);
        }
        self.save()?;
        Ok(rule)
    }

    pub fn delete(&mut self, id: &str) -> io::Result<bool> {
        let before = self.list.len();
        self.list.retain(|r| r.id != id);
        self.watches.remove(id);
        if self.list.len() == before {
            return Ok(false);
        }
        self.save()?;
        Ok(true)
    }

    /// Turns one rule on or off. A rule switched off forgets its hold timer, so it restarts clean.
    pub fn set_enabled(&mut self, id: &str, on: bool) -> io::Result<bool> {
        match self.list.iter_mut().find(|r| r.id == id) {
            Some(rule) => rule.enabled = on,
            None => return Ok(false),
        }
        if !on {
            self.watches.remove(id);
        }
        self.save()?;
        Ok(true)
    }

    /// Advances the hold timers against this sample and returns the actions to run.
    pub fn check(&mut self, now: u64, snap: &Snapshot, view: &ping::View, allow_commands: bool) -> Vec<Fired> {
        advance(now, &self.list, &mut self.watches, snap, view, allow_commands)
    }

    /// The same decision without touching the timers: "what WOULD have fired now".
    pub fn dry_run(&self, now: u64, snap: &Snapshot, view: &ping::View, allow_commands: bool) -> Vec<Fired> {
        let mut watches = self.watches.clone();
        advance(now, &self.list, &mut watches, snap, view, allow_commands)
    }

    fn save(&self) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        crate::history::replace_file(
            &self.path.with_extension("json.tmp"),
            &self.path,
            &serde_json::to_vec(&self.list).map_err(io::Error::other)?,
        )
    }
}

/// The single place the "held long enough" rule lives, shared by `check` and `dry_run`.
fn advance(
    now: u64,
    list: &[Rule],
    watches: &mut HashMap<String, Watch>,
    snap: &Snapshot,
    view: &ping::View,
    allow_commands: bool,
) -> Vec<Fired> {
    let mut out = Vec::new();
    for rule in list {
        // A disabled rule is never evaluated; a rule whose reading is missing or whose condition
        // is false re-arms, so the next stretch is timed from zero.
        if !rule.enabled {
            watches.remove(&rule.id);
            continue;
        }
        let Some(value) = reading(rule, snap, view) else {
            watches.remove(&rule.id);
            continue;
        };
        if !compare(value, &rule.cmp, rule.value) {
            watches.remove(&rule.id);
            continue;
        }
        let w = watches.entry(rule.id.clone()).or_insert(Watch { since: now, fired: false });
        if now < w.since {
            // The clock stepped back: time the stretch afresh instead of believing the future.
            *w = Watch { since: now, fired: false };
        }
        if !w.fired && now.saturating_sub(w.since) >= rule.hold_s {
            w.fired = true;
            let allowed = rule.action != "command" || (rule.allow_command && allow_commands);
            let name = if rule.name.is_empty() { format!("{} {}", label(&rule.metric).0, rule.cmp) } else { rule.name.clone() };
            out.push(Fired {
                id: rule.id.clone(),
                name,
                action: rule.action.clone(),
                arg: rule.arg.clone(),
                body: rule.describe(value),
                allowed,
            });
        }
    }
    out
}

/// The metric's current value, or `None` when this sample does not carry it. Ping uses the
/// fastest target with at least a few probes, the same target the alert engine trusts.
fn reading(rule: &Rule, snap: &Snapshot, view: &ping::View) -> Option<f64> {
    match rule.metric.as_str() {
        "cpu" => Some(f64::from(snap.cpu)),
        "mem" => (snap.mem_total > 0).then(|| 100.0 * snap.mem_used as f64 / snap.mem_total as f64),
        "temp" => snap.cpu_temp.map(f64::from),
        "disk" => {
            (snap.disk_total > 0).then(|| 100.0 * snap.disk_total.saturating_sub(snap.disk_used) as f64 / snap.disk_total as f64)
        }
        "battery" => snap.battery.as_ref().map(|b| f64::from(b.percent)),
        "ping" => view.targets.iter().filter(|t| t.samples >= 5 && t.avg > 0.0).map(|t| f64::from(t.avg)).reduce(f64::min),
        _ => None,
    }
}

fn compare(value: f64, cmp: &str, threshold: f64) -> bool {
    match cmp {
        ">" => value > threshold,
        "<" => value < threshold,
        ">=" => value >= threshold,
        "<=" => value <= threshold,
        _ => false,
    }
}

fn label(metric: &str) -> (&'static str, &'static str) {
    match metric {
        "cpu" => ("CPU", "%"),
        "mem" => ("Memory", "%"),
        "temp" => ("CPU temperature", " °C"),
        "disk" => ("Free disk space", "%"),
        "battery" => ("Battery", "%"),
        "ping" => ("Ping", " ms"),
        _ => ("Value", ""),
    }
}

fn held_text(secs: u64) -> String {
    if secs >= 60 {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

fn one_of(s: &mut String, allowed: &[&str], default: &str) {
    if !allowed.contains(&s.as_str()) {
        *s = default.into();
    }
}

fn unique(seen: &HashSet<String>) -> String {
    (1..).map(|n| format!("r{n}")).find(|id| !seen.contains(id)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iokit::Battery;

    fn store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("topframe-rules-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::load(&dir.join("rules.json"))
    }

    /// Sample once to arm the timer, then again past the hold.
    fn armed(store: &mut Store, snap: &Snapshot, view: &ping::View, allow: bool) -> Vec<Fired> {
        let _ = store.check(0, snap, view, allow);
        store.check(10, snap, view, allow)
    }

    fn cpu_rule() -> Rule {
        Rule { id: "r1".into(), name: "Hot".into(), metric: "cpu".into(), value: 90.0, hold_s: 5, ..Default::default() }
    }

    #[test]
    fn fires_only_after_the_hold_and_once_per_stretch() {
        let mut s = store("hold");
        s.list.push(cpu_rule());
        let mut snap = Snapshot::default();
        snap.cpu = 95.0;
        let view = ping::View::default();
        assert!(s.check(1000, &snap, &view, false).is_empty(), "no fire before the hold");
        assert!(s.check(1004, &snap, &view, false).is_empty());
        let fired = s.check(1005, &snap, &view, false);
        assert_eq!(fired.len(), 1);
        assert_eq!((fired[0].id.as_str(), fired[0].action.as_str()), ("r1", "notify"));
        assert!(s.check(1100, &snap, &view, false).is_empty(), "one fire per stretch");
        snap.cpu = 20.0;
        assert!(s.check(1200, &snap, &view, false).is_empty());
        snap.cpu = 95.0;
        assert!(s.check(1300, &snap, &view, false).is_empty(), "re-arms from scratch");
        assert_eq!(s.check(1305, &snap, &view, false).len(), 1);
    }

    #[test]
    fn a_disabled_rule_is_never_evaluated() {
        let mut s = store("off");
        let mut rule = cpu_rule();
        rule.enabled = false;
        s.list.push(rule);
        let mut snap = Snapshot::default();
        snap.cpu = 99.0;
        assert!(armed(&mut s, &snap, &ping::View::default(), true).is_empty());
    }

    #[test]
    fn command_actions_need_the_rule_and_the_global_flag() {
        let base = Rule {
            id: "c1".into(),
            metric: "cpu".into(),
            value: 1.0,
            hold_s: 1,
            action: "command".into(),
            arg: "echo hi".into(),
            allow_command: true,
            ..Default::default()
        };
        let mut snap = Snapshot::default();
        snap.cpu = 50.0;
        let view = ping::View::default();

        let mut global_off = store("cmd-global");
        global_off.list.push(base.clone());
        assert!(!armed(&mut global_off, &snap, &view, false)[0].allowed, "the global flag gates commands");

        let mut rule_off = store("cmd-rule");
        rule_off.list.push(Rule { allow_command: false, ..base.clone() });
        assert!(!armed(&mut rule_off, &snap, &view, true)[0].allowed, "the rule must opt in too");

        let mut both_on = store("cmd-both");
        both_on.list.push(base.clone());
        assert!(armed(&mut both_on, &snap, &view, true)[0].allowed);

        let mut notify = store("cmd-notify");
        notify.list.push(Rule { action: "notify".into(), ..base });
        assert!(armed(&mut notify, &snap, &view, false)[0].allowed, "notify never needs the flag");
    }

    #[test]
    fn dry_run_reports_without_arming_the_hold() {
        let mut s = store("dry");
        s.list.push(cpu_rule());
        let mut snap = Snapshot::default();
        snap.cpu = 99.0;
        let view = ping::View::default();
        let _ = s.check(0, &snap, &view, false);
        assert_eq!(s.dry_run(10, &snap, &view, false).len(), 1, "would fire");
        assert_eq!(s.check(10, &snap, &view, false).len(), 1, "the dry run did not consume the fire");
    }

    #[test]
    fn bad_values_fall_back_to_safe_defaults() {
        let mut r =
            Rule { metric: "wat".into(), cmp: "~=".into(), action: "rm-rf".into(), hold_s: 0, value: f64::NAN, ..Default::default() };
        r.sanitize();
        assert_eq!((r.metric.as_str(), r.cmp.as_str(), r.action.as_str()), ("cpu", ">", "notify"));
        assert_eq!((r.hold_s, r.value), (1, 0.0));
        let mut d = Rule { action: "dns".into(), arg: "evil".into(), ..Default::default() };
        d.sanitize();
        assert!(crate::dns::PRESETS.iter().any(|(p, _)| *p == d.arg), "bogus DNS preset repaired");
        let mut c = Rule { action: "charge_limit".into(), arg: "500".into(), ..Default::default() };
        c.sanitize();
        assert_eq!(c.arg, "80");
    }

    #[test]
    fn rules_survive_a_restart_with_a_unique_id() {
        let dir = std::env::temp_dir().join(format!("topframe-rules-persist-{}", std::process::id()));
        let path = dir.join("rules.json");
        let _ = fs::remove_dir_all(&dir);
        let mut s = Store::load(&path);
        let added = s.add(Rule { name: "Disk low".into(), metric: "disk".into(), cmp: "<".into(), value: 10.0, hold_s: 60, ..Default::default() }).unwrap();
        assert!(!added.id.is_empty());
        let again = Store::load(&path);
        assert_eq!(again.rules().len(), 1);
        assert_eq!(again.rules()[0].id, added.id);
        assert_eq!(again.rules()[0].metric, "disk");
        assert!(again.rules()[0].enabled, "a new rule is live");
        // A duplicate id is re-keyed instead of colliding.
        let mut s = Store::load(&path);
        let dup = s.add(Rule { id: added.id.clone(), metric: "mem".into(), ..Default::default() }).unwrap();
        assert_ne!(dup.id, added.id);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn readings_come_from_the_snapshot() {
        let mut snap = Snapshot::default();
        snap.cpu = 42.0;
        snap.mem_used = 50;
        snap.mem_total = 100;
        snap.disk_total = 100;
        snap.disk_used = 10;
        snap.battery = Some(Battery { percent: 7.0, ..Default::default() });
        let mut view = ping::View::default();
        view.targets.push(ping::Summary { avg: 200.0, samples: 10, ..Default::default() });
        view.targets.push(ping::Summary { avg: 120.0, samples: 10, ..Default::default() });
        let read = |m: &str| reading(&Rule { metric: m.into(), ..Default::default() }, &snap, &view);
        assert_eq!(read("cpu"), Some(42.0));
        assert_eq!(read("mem"), Some(50.0));
        assert_eq!(read("disk"), Some(90.0));
        assert_eq!(read("battery"), Some(7.0));
        assert_eq!(read("ping"), Some(120.0), "the fastest target");
        assert_eq!(read("temp"), None, "a missing reading is None, not zero");
    }
}
