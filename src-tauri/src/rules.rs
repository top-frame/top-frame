//! Rules engine (#287): "if this metric holds for that long, then do that".
//!
//! A rule is a trigger (a sampled metric, a comparison, a threshold and how long it must hold)
//! plus an action. The intent is small and honest, not a framework: metrics the sampler already
//! reads, four comparisons, a sustained-condition timer, and five action kinds.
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
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

/// Triggers a rule may watch: percent, except °C for `temp`, ms for `ping`, GB for `swap` and MB/s for `down`
/// and `up`. `plan` is the part of the monthly data plan that is used.
pub const METRICS: [&str; 12] = ["cpu", "gpu", "mem", "swap", "temp", "disk", "battery", "ping", "loss", "down", "up", "plan"];
/// Comparisons. Kept explicit so a bad value can be rejected, not silently ignored.
pub const CMPS: [&str; 4] = [">", "<", ">=", "<="];
/// Action kinds. `notify` is the only default; the rest are opt-in.
pub const ACTIONS: [&str; 5] = ["notify", "command", "charge_limit", "dns", "mode"];
/// The charge limits macOS knows.
const LIMITS: [&str; 5] = ["80", "85", "90", "95", "100"];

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
    /// The action's argument: a notification body, a shell command, a charge limit, a DNS preset, or a mode or `off`.
    pub arg: String,
    /// Per-rule opt-in for `command`. The global settings flag must also be on; both default off.
    pub allow_command: bool,
    /// Local days of the week the rule may fire on: 0 = Sunday .. 6 = Saturday. Empty = every day.
    pub days: Vec<u8>,
    /// Local time window, minutes after midnight, `[from, to)`. `from == to` = all day; a window
    /// that wraps midnight (`22:00`–`07:00`) is fine, the same convention as alert quiet hours.
    pub from_min: u16,
    pub to_min: u16,
    /// Power: `None` = any, `Some(true)` = only on the charger, `Some(false)` = only on battery.
    pub on_ac: Option<bool>,
    /// Wi-Fi network name (SSID) that must be joined. Empty = any network.
    pub ssid: String,
    /// Display: `None` = any, `Some(true)` = an external display is connected, `Some(false)` = built-in only.
    pub external_display: Option<bool>,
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
            days: Vec::new(),
            from_min: 0,
            to_min: 0,
            on_ac: None,
            ssid: String::new(),
            external_display: None,
        }
    }
}

/// What the conditions are checked against besides the sample itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Env {
    /// External displays connected right now.
    pub external_displays: u32,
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
        self.days.retain(|d| *d <= 6);
        self.days.sort_unstable();
        self.days.dedup();
        self.from_min = self.from_min.min(1439);
        self.to_min = self.to_min.min(1439);
        self.ssid = self.ssid.trim().chars().take(64).collect();
        self.arg = self.arg.trim().chars().take(1024).collect();
        match self.action.as_str() {
            "dns" if !crate::dns::PRESETS.iter().any(|(p, _)| *p == self.arg) => self.arg = "cloudflare".into(),
            // The macOS charge limit is 80-100%; anything else would be silently ignored by it.
            "charge_limit" if self.arg.parse::<u8>().map_or(true, |p| !(80..=100).contains(&p)) => self.arg = "80".into(),
            "mode" => self.arg = crate::modes::Mode::parse(&self.arg).map_or("off", crate::modes::Mode::key).into(),
            _ => {}
        }
    }

    /// The line a notification (and the UI) shows for the moment the rule fired.
    fn describe(&self, value: f64) -> String {
        let (label, unit) = label(&self.metric);
        let cond = condition_text(self);
        let value = if unit.contains('B') { number(value) } else { format!("{value:.0}") };
        format!("{label} is {value}{unit} ({}{}{unit} for {}).{cond}", self.cmp, number(self.value), held_text(self.hold_s))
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
    /// The sampler tick this watch was last evaluated on, to notice suspended time.
    last: u64,
    fired: bool,
}

/// A gap between rule evaluations longer than this is unobserved time (monitoring paused, the Mac
/// slept, a long sampler stall): a sustained condition starts timing afresh instead of counting it.
/// Must stay above the slowest tick, two minutes on battery (`battery_interval_s`), or no rule could
/// ever hold at that pace.
const MAX_OBSERVATION_GAP_S: u64 = 150;

impl Store {
    pub fn load(path: &Path) -> Self {
        let mut list: Vec<Rule> = crate::history::load_json(path);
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

    /// Adds a rule, assigning an id when it has none (or a duplicate), and persists. The live list
    /// is only changed once the save succeeds, so a failed save cannot leave an unsaved rule active.
    pub fn add(&mut self, mut rule: Rule) -> io::Result<Rule> {
        rule.sanitize();
        let seen: HashSet<String> = self.list.iter().map(|r| r.id.clone()).collect();
        if rule.id.is_empty() || seen.contains(&rule.id) {
            rule.id = unique(&seen);
        }
        let before = self.list.clone();
        let evicted = if self.list.len() >= 200 { self.list.first().map(|r| r.id.clone()) } else { None };
        self.list.push(rule.clone());
        if self.list.len() > 200 {
            self.list.remove(0);
        }
        if let Err(e) = self.save() {
            self.list = before;
            return Err(e);
        }
        // The evicted rule's hold timer goes with it, or a later rule reusing the id would inherit it.
        if let Some(id) = evicted {
            self.watches.remove(&id);
        }
        Ok(rule)
    }

    pub fn delete(&mut self, id: &str) -> io::Result<bool> {
        let before = self.list.clone();
        let had = before.len();
        self.list.retain(|r| r.id != id);
        if self.list.len() == had {
            return Ok(false);
        }
        if let Err(e) = self.save() {
            self.list = before;
            return Err(e);
        }
        self.watches.remove(id);
        Ok(true)
    }

    /// Turns one rule on or off. A rule switched off forgets its hold timer, so it restarts clean.
    pub fn set_enabled(&mut self, id: &str, on: bool) -> io::Result<bool> {
        let before = self.list.clone();
        match self.list.iter_mut().find(|r| r.id == id) {
            Some(rule) => rule.enabled = on,
            None => return Ok(false),
        }
        if let Err(e) = self.save() {
            self.list = before;
            return Err(e);
        }
        if !on {
            self.watches.remove(id);
        }
        Ok(true)
    }

    /// Advances the hold timers against this sample and returns the actions to run.
    pub fn check(&mut self, now: u64, snap: &Snapshot, view: &ping::View, allow_commands: bool, env: Env) -> Vec<Fired> {
        advance(now, &self.list, &mut self.watches, snap, view, allow_commands, env)
    }

    /// The same decision without touching the timers: "what WOULD have fired now".
    pub fn dry_run(&self, now: u64, snap: &Snapshot, view: &ping::View, allow_commands: bool, env: Env) -> Vec<Fired> {
        let mut watches = self.watches.clone();
        advance(now, &self.list, &mut watches, snap, view, allow_commands, env)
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
    env: Env,
) -> Vec<Fired> {
    let mut out = Vec::new();
    for rule in list {
        // A disabled rule is never evaluated; a rule whose reading is missing or whose condition
        // is false re-arms, so the next stretch is timed from zero.
        if !rule.enabled {
            watches.remove(&rule.id);
            continue;
        }
        // Conditions (F36) narrow when a rule may fire: outside them it re-arms like any false reading.
        if !allowed_now(rule, now, snap, env.external_displays) {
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
        let w = watches.entry(rule.id.clone()).or_insert(Watch { since: now, last: now, fired: false });
        let gap = now.saturating_sub(w.last);
        w.last = now;
        if now < w.since || (w.since != now && gap > MAX_OBSERVATION_GAP_S) {
            // The clock stepped back, or monitoring was paused/suspended between samples: time the
            // stretch afresh instead of counting time nobody observed (Astra A1 F10).
            *w = Watch { since: now, last: now, fired: false };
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
        "mem" => (snap.mem_total > 0).then_some(100.0 * snap.mem_used as f64 / snap.mem_total as f64),
        "temp" => snap.cpu_temp.map(f64::from),
        "disk" => (snap.disk_total > 0).then(|| 100.0 * snap.disk_total.saturating_sub(snap.disk_used) as f64 / snap.disk_total as f64),
        "battery" => snap.battery.as_ref().map(|b| f64::from(b.percent)),
        "gpu" => snap.gpu.map(f64::from),
        "swap" => Some(snap.swap_used as f64 / f64::from(1 << 30)),
        "down" => Some(snap.net_down / f64::from(1 << 20)),
        "up" => Some(snap.net_up / f64::from(1 << 20)),
        "plan" => snap.plan.as_ref().map(|p| 100.0 * p.used as f64 / p.limit.max(1) as f64),
        // The best target: one host that drops probes is not the network.
        "loss" => view.targets.iter().filter(|t| t.samples >= 20).map(|t| f64::from(t.loss)).reduce(f64::min),
        "ping" => view.targets.iter().filter(|t| t.samples >= 5 && t.avg > 0.0).map(|t| f64::from(t.avg)).reduce(f64::min),
        _ => None,
    }
}

/// True when the rule's optional conditions all pass at `now` on this sample. Unset conditions
/// always pass; time and days use the Mac's local clock.
fn allowed_now(rule: &Rule, now: u64, snap: &Snapshot, external_displays: u32) -> bool {
    if !crate::when::in_window(&rule.days, rule.from_min, rule.to_min, now) {
        return false;
    }
    if let Some(want_ac) = rule.on_ac {
        match snap.battery.as_ref() {
            Some(b) if b.on_ac == want_ac => {}
            _ => return false,
        }
    }
    if !rule.ssid.is_empty() {
        match snap.wifi.as_ref().and_then(|w| w.ssid.as_deref()) {
            Some(ssid) if ssid == rule.ssid => {}
            _ => return false,
        }
    }
    if let Some(want_external) = rule.external_display {
        if (external_displays > 0) != want_external {
            return false;
        }
    }
    true
}

const DAY_NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// A short human line for the rule's conditions; empty when it has none.
fn condition_text(rule: &Rule) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !rule.days.is_empty() {
        // Seven days listed is the same as no day condition: say "Every day" instead of all names.
        parts.push(if rule.days.len() == 7 {
            "every day".into()
        } else {
            rule.days.iter().map(|d| DAY_NAMES[*d as usize]).collect::<Vec<_>>().join(", ")
        });
    }
    if rule.from_min != rule.to_min {
        let hm = |m: u16| format!("{:02}:{:02}", m / 60, m % 60);
        parts.push(format!("{}–{}", hm(rule.from_min), hm(rule.to_min)));
    }
    if let Some(on_ac) = rule.on_ac {
        parts.push(if on_ac { "on the charger".into() } else { "on battery".into() });
    }
    if !rule.ssid.is_empty() {
        parts.push(format!("on Wi-Fi \"{}\"", rule.ssid));
    }
    if let Some(ext) = rule.external_display {
        parts.push(if ext { "with an external display".into() } else { "without an external display".into() });
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" Only {}.", parts.join(", "))
    }
}

/// A number without a needless ".0": 2, 1.5.
fn number(v: f64) -> String {
    let text = format!("{v:.1}");
    text.strip_suffix(".0").map_or_else(|| text.clone(), str::to_string)
}

/// What the actions with a fixed set of arguments accept, as (value, name) for the form.
pub fn choices() -> BTreeMap<&'static str, Vec<(&'static str, String)>> {
    let modes = crate::modes::Mode::ALL.iter().map(|m| (m.key(), m.label().to_string()));
    let title = |p: &str| match p {
        "default" => "Automatic (from the router)".into(),
        "114dns" => "114DNS".into(),
        "nextdns" => "NextDNS".into(),
        "adguard" => "AdGuard".into(),
        "dnscrypt-proxy" => p.into(),
        _ => p[..1].to_uppercase() + &p[1..],
    };
    BTreeMap::from([
        ("mode", modes.chain([("off", "Off (your own settings)".to_string())]).collect()),
        ("charge_limit", LIMITS.iter().map(|l| (*l, format!("{l}%"))).collect()),
        ("dns", crate::dns::PRESETS.iter().map(|(p, _)| (*p, title(p))).collect()),
    ])
}

/// Starter rules the UI offers (F36). Each is an ordinary rule: editable, switchable, deletable.
pub fn templates() -> Vec<Rule> {
    let t = |name: &str, metric: &str, cmp: &str, value: f64, hold_s: u64, action: &str, arg: &str| Rule {
        name: name.into(),
        metric: metric.into(),
        cmp: cmp.into(),
        value,
        hold_s,
        action: action.into(),
        arg: arg.into(),
        ..Default::default()
    };
    vec![
        t("CPU maxed", "cpu", ">", 90.0, 60, "notify", ""),
        t("Memory nearly full", "mem", ">", 90.0, 120, "notify", ""),
        Rule { on_ac: Some(false), ..t("Battery low on battery", "battery", "<", 20.0, 60, "notify", "") },
        Rule {
            from_min: 9 * 60,
            to_min: 17 * 60 + 30,
            days: vec![1, 2, 3, 4, 5],
            ..t("Work hours: memory above 85%", "mem", ">", 85.0, 300, "notify", "")
        },
        Rule { ssid: "Office".into(), ..t("At the office: battery below 30%", "battery", "<", 30.0, 120, "notify", "") },
        Rule { external_display: Some(true), ..t("Docked: CPU above 85%", "cpu", ">", 85.0, 120, "notify", "") },
        t("Data plan 90% used", "plan", ">=", 90.0, 60, "notify", ""),
        Rule { on_ac: Some(false), ..t("Battery Saver below 30%", "battery", "<", 30.0, 60, "mode", "battery_saver") },
        Rule { from_min: 23 * 60, to_min: 6 * 60, ..t("Overnight: disk below 15%", "disk", "<", 15.0, 300, "notify", "") },
    ]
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
        "gpu" => ("GPU", "%"),
        "swap" => ("Swap", " GB"),
        "loss" => ("Packet loss", "%"),
        "down" => ("Download", " MB/s"),
        "up" => ("Upload", " MB/s"),
        "plan" => ("Data plan used", "%"),
        _ => ("Value", ""),
    }
}

fn held_text(secs: u64) -> String {
    match (secs / 60, secs % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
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
        let _ = store.check(0, snap, view, allow, Env::default());
        store.check(10, snap, view, allow, Env::default())
    }

    fn cpu_rule() -> Rule {
        Rule { id: "r1".into(), name: "Hot".into(), metric: "cpu".into(), value: 90.0, hold_s: 5, ..Default::default() }
    }

    #[test]
    fn fires_only_after_the_hold_and_once_per_stretch() {
        let mut s = store("hold");
        s.list.push(cpu_rule());
        let mut snap = Snapshot { cpu: 95.0, ..Default::default() };
        let view = ping::View::default();
        assert!(s.check(1000, &snap, &view, false, Env::default()).is_empty(), "no fire before the hold");
        assert!(s.check(1004, &snap, &view, false, Env::default()).is_empty());
        let fired = s.check(1005, &snap, &view, false, Env::default());
        assert_eq!(fired.len(), 1);
        assert_eq!((fired[0].id.as_str(), fired[0].action.as_str()), ("r1", "notify"));
        assert!(s.check(1100, &snap, &view, false, Env::default()).is_empty(), "one fire per stretch");
        snap.cpu = 20.0;
        assert!(s.check(1200, &snap, &view, false, Env::default()).is_empty());
        snap.cpu = 95.0;
        assert!(s.check(1300, &snap, &view, false, Env::default()).is_empty(), "re-arms from scratch");
        assert_eq!(s.check(1305, &snap, &view, false, Env::default()).len(), 1);
    }

    #[test]
    fn a_disabled_rule_is_never_evaluated() {
        let mut s = store("off");
        let mut rule = cpu_rule();
        rule.enabled = false;
        s.list.push(rule);
        let snap = Snapshot { cpu: 99.0, ..Default::default() };
        assert!(armed(&mut s, &snap, &ping::View::default(), true).is_empty());
    }

    fn local_ts(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> u64 {
        chrono::NaiveDate::from_ymd_opt(y, mo, d)
            .unwrap()
            .and_hms_opt(h, mi, 0)
            .unwrap()
            .and_local_timezone(chrono::Local)
            .single()
            .unwrap()
            .timestamp() as u64
    }

    #[test]
    fn time_window_and_days_narrow_a_rule() {
        // 2027-01-06 is a Wednesday, 2027-01-07 a Thursday.
        let mut s = store("window");
        let rule = Rule {
            id: "w1".into(),
            metric: "cpu".into(),
            value: 50.0,
            hold_s: 5,
            days: vec![3],
            from_min: 9 * 60,
            to_min: 10 * 60,
            ..Default::default()
        };
        s.list.push(rule);
        let snap = Snapshot { cpu: 90.0, ..Default::default() };
        let view = ping::View::default();
        let env = Env::default();
        // Wednesday 09:30: inside both the day and the window.
        let inside = local_ts(2027, 1, 6, 9, 30);
        assert!(s.check(inside, &snap, &view, false, env).is_empty(), "first sample only arms");
        assert_eq!(s.check(inside + 5, &snap, &view, false, env).len(), 1, "fires inside its window");
        // Past the window: re-arms and never fires.
        let after = local_ts(2027, 1, 6, 10, 30);
        assert!(s.check(after, &snap, &view, false, env).is_empty());
        assert!(s.check(after + 60, &snap, &view, false, env).is_empty());
        // Right day, right time, wrong weekday (Thursday).
        let other_day = local_ts(2027, 1, 7, 9, 30);
        assert!(s.check(other_day, &snap, &view, false, env).is_empty());
        assert!(s.check(other_day + 5, &snap, &view, false, env).is_empty());
    }

    #[test]
    fn a_window_may_wrap_midnight() {
        let mut s = store("wrap");
        s.list.push(Rule {
            id: "n1".into(),
            metric: "cpu".into(),
            value: 50.0,
            hold_s: 5,
            from_min: 23 * 60,
            to_min: 6 * 60,
            ..Default::default()
        });
        let snap = Snapshot { cpu: 90.0, ..Default::default() };
        let view = ping::View::default();
        let env = Env::default();
        let at_2330 = local_ts(2027, 1, 6, 23, 30);
        let _ = s.check(at_2330, &snap, &view, false, env);
        assert_eq!(s.check(at_2330 + 5, &snap, &view, false, env).len(), 1, "23:30 is inside 23:00-06:00");
        let at_noon = local_ts(2027, 1, 6, 12, 0);
        let _ = s.check(at_noon, &snap, &view, false, env);
        assert!(s.check(at_noon + 5, &snap, &view, false, env).is_empty(), "noon is outside");
    }

    #[test]
    fn the_hours_after_midnight_belong_to_the_evening_before() {
        // Friday nights, 23:00-06:00. 2027-01-08 is a Friday.
        let mut s = store("night-days");
        s.list.push(Rule { hold_s: 0, days: vec![5], from_min: 23 * 60, to_min: 6 * 60, ..cpu_rule() });
        let snap = Snapshot { cpu: 95.0, ..Default::default() };
        let mut fires = |at: u64| !s.check(at, &snap, &ping::View::default(), false, Env::default()).is_empty();
        assert!(!fires(local_ts(2027, 1, 8, 1, 0)), "Friday 01:00 is still Thursday night");
        assert!(fires(local_ts(2027, 1, 8, 23, 30)));
        assert!(!fires(local_ts(2027, 1, 9, 12, 0)), "outside: armed again");
        assert!(fires(local_ts(2027, 1, 9, 1, 0)), "Saturday 01:00 is Friday night");
        assert!(!fires(local_ts(2027, 1, 9, 23, 30)));
    }

    #[test]
    fn every_metric_has_a_name_and_reads_what_it_says() {
        const GB: u64 = 1 << 30;
        let snap = Snapshot {
            gpu: Some(70.0),
            swap_used: 3 * GB / 2,
            net_down: 2.5 * 1_048_576.0,
            net_up: 1_048_576.0,
            plan: Some(crate::plan::Report { used: 45 * GB, limit: 50 * GB, ..Default::default() }),
            ..Default::default()
        };
        let target = |loss, samples| ping::Summary { loss, samples, ..Default::default() };
        let view = ping::View { targets: vec![target(30.0, 40), target(5.0, 40), target(0.0, 3)], ..Default::default() };
        let value = |metric: &str| reading(&Rule { metric: metric.into(), ..Default::default() }, &snap, &view);
        assert_eq!(["gpu", "swap", "down", "up", "plan", "loss"].map(value), [70.0, 1.5, 2.5, 1.0, 90.0, 5.0].map(Some));
        assert_eq!(reading(&Rule { metric: "plan".into(), ..Default::default() }, &Snapshot::default(), &view), None, "no plan is set");
        assert!(METRICS.iter().all(|m| label(m).0 != "Value"));
        let swap = Rule { metric: "swap".into(), cmp: ">".into(), value: 1.0, hold_s: 60, ..Default::default() };
        assert_eq!(swap.describe(1.52), "Swap is 1.5 GB (>1 GB for 1 min).");
    }

    #[test]
    fn a_rule_that_switches_the_mode_takes_a_mode_or_off() {
        let arg = |a: &str| {
            let mut r = Rule { action: "mode".into(), arg: a.into(), ..Default::default() };
            r.sanitize();
            r.arg
        };
        assert_eq!(["gaming", "battery-saver", "off", "party", ""].map(arg), ["gaming", "battery_saver", "off", "off", "off"]);
        for (action, options) in choices() {
            assert!(ACTIONS.contains(&action));
            for (value, _) in options {
                let mut r = Rule { action: action.into(), arg: value.into(), ..Default::default() };
                r.sanitize();
                assert_eq!(r.arg, value, "the form offers only what a rule keeps");
            }
        }
    }

    #[test]
    fn a_hold_is_told_in_full() {
        assert_eq!([5, 60, 90, 600].map(held_text), ["5 s", "1 min", "1 min 30 s", "10 min"]);
    }

    #[test]
    fn power_wifi_and_display_conditions() {
        let mut s = store("env");
        let rule = |id: &str, edit: &dyn Fn(&mut Rule)| {
            let mut r = Rule { id: id.into(), metric: "cpu".into(), value: 50.0, hold_s: 5, ..Default::default() };
            edit(&mut r);
            r
        };
        s.list.push(rule("ac", &|r| r.on_ac = Some(true)));
        s.list.push(rule("ssid", &|r| r.ssid = "Office".into()));
        s.list.push(rule("ext", &|r| r.external_display = Some(true)));
        let mut snap = Snapshot {
            cpu: 90.0,
            battery: Some(crate::iokit::Battery { on_ac: true, ..Default::default() }),
            wifi: Some(crate::wifi::Wifi { ssid: Some("Office".into()), ..Default::default() }),
            ..Default::default()
        };
        let view = ping::View::default();
        let with_ext = Env { external_displays: 1 };
        let t = 1_000_000;
        let _ = s.check(t, &snap, &view, false, with_ext);
        let fired = s.check(t + 5, &snap, &view, false, with_ext);
        assert_eq!(fired.len(), 3, "all three conditions met: {fired:?}");
        // Battery, network and display each flip off one rule; the rest still fire after re-arming.
        snap.battery = Some(crate::iokit::Battery { on_ac: false, ..Default::default() });
        snap.wifi = Some(crate::wifi::Wifi { ssid: Some("Cafe".into()), ..Default::default() });
        let _ = s.check(t + 20, &snap, &view, false, Env { external_displays: 0 });
        assert!(s.check(t + 25, &snap, &view, false, Env { external_displays: 0 }).is_empty());
        // No Wi-Fi at all fails an ssid condition, and no battery fails the power one.
        snap.wifi = None;
        snap.battery = None;
        let _ = s.check(t + 40, &snap, &view, false, with_ext);
        assert_eq!(s.check(t + 45, &snap, &view, false, with_ext).len(), 1, "only the display rule passes");
    }

    #[test]
    fn conditions_are_sanitized_and_described() {
        let mut r = Rule {
            days: vec![9, 3, 3, 1].into_iter().collect(),
            from_min: 5000,
            to_min: 600,
            ssid: "  Office  ".into(),
            on_ac: Some(false),
            external_display: Some(true),
            ..Default::default()
        };
        r.sanitize();
        assert_eq!(r.days, vec![1, 3]);
        assert_eq!((r.from_min, r.to_min), (1439, 600));
        assert_eq!(r.ssid, "Office");
        let text = condition_text(&r);
        assert!(text.contains("Mon, Wed") && text.contains("23:59–10:00") && text.contains("on battery"), "{text}");
        assert!(text.contains("Wi-Fi \"Office\"") && text.contains("with an external display"), "{text}");
    }

    #[test]
    fn every_template_is_a_valid_rule() {
        let list = templates();
        assert!(list.len() >= 6);
        let mut names = HashSet::new();
        for mut t in list {
            t.sanitize();
            assert!(names.insert(t.name.clone()), "duplicate template {}", t.name);
            assert!(METRICS.contains(&t.metric.as_str()) && ACTIONS.contains(&t.action.as_str()));
            assert!(t.hold_s >= 1);
        }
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
        let snap = Snapshot { cpu: 50.0, ..Default::default() };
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
        let snap = Snapshot { cpu: 99.0, ..Default::default() };
        let view = ping::View::default();
        let _ = s.check(0, &snap, &view, false, Env::default());
        assert_eq!(s.dry_run(10, &snap, &view, false, Env::default()).len(), 1, "would fire");
        assert_eq!(s.check(10, &snap, &view, false, Env::default()).len(), 1, "the dry run did not consume the fire");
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
        let added = s
            .add(Rule { name: "Disk low".into(), metric: "disk".into(), cmp: "<".into(), value: 10.0, hold_s: 60, ..Default::default() })
            .unwrap();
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
        // A damaged file is kept aside instead of being overwritten by the next save.
        fs::write(&path, b"[{\"name\":").unwrap();
        assert!(Store::load(&path).rules().is_empty());
        assert_eq!(fs::read(path.with_extension("json.bad")).unwrap(), b"[{\"name\":");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn readings_come_from_the_snapshot() {
        let snap = Snapshot {
            cpu: 42.0,
            mem_used: 50,
            mem_total: 100,
            disk_total: 100,
            disk_used: 10,
            battery: Some(Battery { percent: 7.0, ..Default::default() }),
            ..Default::default()
        };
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
