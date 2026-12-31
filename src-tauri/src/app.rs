//! Tray process: shared state, the sampler thread, status items + native menu, the hide
//! feature, alerts, timer, keep-awake, and the command dispatcher the UI process and the
//! command line talk to over `rpc`.
//!
//! RAM model: this process never loads a web view (the UI is a separate short-lived process,
//! see `ui`), so it stays at roughly 20 MB no matter how often the dashboard was opened.

use crate::{
    agents, alerts, audio, axbar, bar, battins, btbatt, calibration, charge, clipboard, color, cycles, dns, dvr, energy, fmt, hide,
    history, hotspot, insights, iokit, itemmenu, layouts, lid, liveact, mcp, modes, moments, mouse, nethist, netmon, network_tools,
    personal, ping,
    ping::lock,
    plan, plugins, profiles, rpc, rules, schedule, scratchpad,
    settings::{AwakeSettings, HideSettings, LidSettings, ScheduleSettings, Settings, TintSettings},
    stats, switches, system, timeline, timemachine, tools, ui, vpn, weather, webhook, when, wifi,
};
use chrono::{DateTime, Local, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::{BTreeSet, VecDeque},
    path::PathBuf,
    process::Child,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    async_runtime::JoinHandle,
    menu::{CheckMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu},
    AppHandle, Manager, RunEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt;

/// Hand freed heap pages back to the OS (macOS libmalloc).
pub fn trim_heap() {
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: documented libmalloc call; a null zone means all zones.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
}

struct MenuParts {
    menu: Menu<Wry>,
    /// Rows (cpu, mem, disk, net, battery, ping) with their last text.
    rows: Mutex<Vec<(MenuItem<Wry>, String)>>,
    pause: CheckMenuItem<Wry>,
    /// Menu bar shows just the numbers (no graphs).
    numbers: CheckMenuItem<Wry>,
    hide: Option<CheckMenuItem<Wry>>,
    /// "Reveal all icons", labelled with its shortcut like `hide`.
    reveal: Option<MenuItem<Wry>>,
    /// "Show <app> in the menu bar": in the menu only while a new app's icon was hidden (#306).
    show_new: MenuItem<Wry>,
    awake: CheckMenuItem<Wry>,
    /// Last label of `awake`, so the countdown only touches the menu when it changes.
    awake_text: Mutex<String>,
    awake_lid: CheckMenuItem<Wry>,
    powerbank: CheckMenuItem<Wry>,
    lid_menu: Submenu<Wry>,
    lid_armed: CheckMenuItem<Wry>,
    lid_skip: CheckMenuItem<Wry>,
    lid_cancel: MenuItem<Wry>,
    /// Last (title, armed, skip, pending) shown, so ticks only touch the menu on a change.
    lid_shown: Mutex<(String, bool, bool, bool)>,
    schedule_menu: Submenu<Wry>,
    schedule_enabled: CheckMenuItem<Wry>,
    schedule_when: MenuItem<Wry>,
    schedule_skip: CheckMenuItem<Wry>,
    schedule_cancel: MenuItem<Wry>,
    schedule_postpone: MenuItem<Wry>,
    /// Last (title, next, enabled, skip, countdown) shown for the scheduled power submenu.
    schedule_shown: Mutex<(String, String, bool, bool, bool)>,
    pomo_skip: MenuItem<Wry>,
    mute_menu: Submenu<Wry>,
    /// Last title of `mute_menu`, so the minute ticks only touch the menu on a change.
    mute_text: Mutex<String>,
    /// "Keep awake for": its clock-time entries (the hour each ends at), kept only while that hour is ahead.
    awake_for: Submenu<Wry>,
    awake_clock: Vec<(u32, MenuItem<Wry>)>,
    awake_clock_shown: Mutex<Vec<u32>>,
    /// Modes submenu: one check item per mode, Undo, and the last (active mode, Undo enabled) shown.
    mode_checks: Vec<(modes::Mode, CheckMenuItem<Wry>)>,
    mode_undo: MenuItem<Wry>,
    mode_shown: Mutex<(Option<modes::Mode>, bool)>,
    /// Every entry in menu order with its `MENU_ITEMS` group ("" = always shown), so leaving
    /// groups out (Settings › Menu bar) rebuilds the menu from the same items.
    all: Vec<(&'static str, MenuItemKind<Wry>)>,
}

/// What power bank mode changed, so it can be put back when the mode stops.
#[derive(Clone, Copy)]
struct PowerbankPrev {
    /// Low Power Mode as the system reported it before the mode touched it (`None` = unknown).
    low_power: Option<bool>,
    /// Whether the mode turned Low Power Mode on (the setting may change while it runs).
    set_low_power: bool,
}

pub struct AppState {
    /// Behind an `Arc` so the once-per-tick read is a pointer copy, not a deep clone.
    pub cfg: Mutex<Arc<Settings>>,
    cfg_path: PathBuf,
    data_dir: PathBuf,
    usage_checkpoint: Arc<Mutex<history::Usage>>,
    snap: std::sync::RwLock<Arc<stats::Snapshot>>,
    ping: Arc<Mutex<ping::Shared>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    /// Number of open UI processes: the sampler reads the heavy details only while > 0.
    pub ui_open: AtomicUsize,
    /// Display asleep or screen locked, as the sampler last saw it: nothing on screen needs work.
    dark: AtomicBool,
    pub closed_at: AtomicU64,
    pub trim_in: AtomicU32,
    pub pop_pid: Mutex<Option<u32>>,
    /// The dashboard process is alive but hidden, ready to be shown again.
    pub pop_hidden: AtomicBool,
    /// A hidden dashboard has drawn its page and listens for the click. False while it still starts.
    pub pop_ready: AtomicBool,
    /// What a hidden dashboard should show when it comes back: (anchor, module to focus).
    pub ui_req: Mutex<Option<ui::Reopen>>,
    pub set_pid: Mutex<Option<u32>>,
    /// The bar of hidden icons under the chevron, and when it last closed by itself.
    pub panel_pid: Mutex<Option<u32>>,
    pub panel_closed: AtomicU64,
    sampler: OnceLock<thread::Thread>,
    pub procs: Mutex<Option<stats::Procs>>,
    /// Which apps are draining the battery, per battery session (#289).
    energy: Mutex<energy::Tracker>,
    menu: OnceLock<MenuParts>,
    pub bar: Mutex<bar::Bar>,
    /// Bumped on every manual hide/reveal so a stale auto-rehide timer can tell it was overtaken.
    hide_gen: AtomicU64,
    hover_gen: AtomicU64,
    // Wall-clock deadline: `Instant` stops while the Mac sleeps, so a timer would end late after a nap.
    timer: Mutex<Option<(SystemTime, u64)>>,
    /// A paused timer: (seconds left, seconds in total). It is not running, so it never ends.
    timer_paused: Mutex<Option<(u64, u64)>>,
    /// Notices are held until this unix second (0 = no mute), set from the menu.
    mute_until: AtomicU64,
    /// A new app (bundle id, name) whose icon hiding held back, offered in the menu (#306).
    hide_new: Mutex<Option<(String, String)>>,
    /// Finished keep-awake sessions, newest last (the Keep awake card lists the newest 20).
    awake_log: Mutex<history::AwakeLog>,
    awake: Mutex<Option<Child>>,
    #[cfg(target_os = "macos")]
    closed_lid_awake: Mutex<ClosedLidAwake>,
    awake_rt: Mutex<AwakeRt>,
    /// Power bank mode: keep the Mac awake with the lid shut while it charges a phone in a bag.
    powerbank: AtomicBool,
    /// Settings the mode changed, restored when it stops.
    powerbank_prev: Mutex<Option<PowerbankPrev>>,
    modes: Mutex<modes::Runtime>,
    mode_effects: Mutex<ModeEffects>,
    /// Focus / energy profiles (#293): the hand-picked choice and what it changed.
    profiles: Mutex<profiles::Rt>,
    /// `mode_cfg`'s last answer: deriving one deep-clones `Settings`, and the sampler asks for
    /// it every tick.
    derived_cfg: Mutex<Option<DerivedCfg>>,
    external_layout: AtomicBool,
    /// The layout and icons the conditions ask for (`when`), and the layout picked by hand.
    when: Mutex<when::Rt>,
    /// The display hosting the menu bar (#265), by name. Empty = no per-display rule. Written on
    /// the main thread by `watch_display`; the sampler reads it to pick the bar's item list.
    display: Mutex<String>,
    metered: AtomicBool,
    folder_index: AtomicUsize,
    mcp_audit: Mutex<VecDeque<mcp::Audit>>,
    mcp_detail_until: AtomicU64,
    lid: Mutex<LidRt>,
    schedule: Mutex<ScheduleRt>,
    /// Smart charging's books: the top-up already run today, whether one is in progress, and
    /// whether it is paused for heat.
    charge: Mutex<charge::Rt>,
    /// The VPN stat's last exit location and public IP, when they were looked up, and whether a
    /// lookup is in flight.
    vpn_geo: Mutex<VpnGeo>,
    /// The tunnel (interface, address) and when it took the default route: how long it has been up.
    vpn_since: Mutex<Option<(String, String, Instant)>>,
    /// Next meeting / reminders / Focus: the last read and when, so a bar that shows them reads
    /// again about once a minute instead of every tick.
    personal: Mutex<personal::Cache>,
    /// Weather / air quality's last good readings and refresh bookkeeping.
    weather: Mutex<WeatherRt>,
    /// Time Machine's last reading.
    tm: Mutex<TmRt>,
    /// The VPN service list and the connected session's tunnel detail.
    vpn_detail: Mutex<VpnDetailRt>,
    /// The Wi-Fi roaming log: SSID/BSSID changes, in memory only.
    wifi_roam: Mutex<wifi::RoamLog>,
    /// The 4.0 system insight pack's in-memory state: thermal ring, memory watch, port watch.
    insights: Mutex<insights::Rt>,
    /// Last sleep state sent to the power helper, and when (`None`: unknown, send again).
    nosleep: Mutex<Option<(bool, Instant)>>,
    helper_starting: AtomicBool,
    alerts: Mutex<alerts::Engine>,
    /// Rules engine (#287): the persisted list plus the in-memory hold timers.
    rules: Mutex<rules::Store>,
    /// Recent notices and what became of them (memory only).
    alert_log: Mutex<alerts::History>,
    outages: Mutex<history::Outages>,
    /// The internet is down or the battery is low, as of the last sample: the menu bar colour may turn red.
    trouble: AtomicBool,
    dns_applied: Mutex<Option<String>>,
    dns_restore: Mutex<Option<String>>,
    started: Instant,
    /// Pomodoro rounds riding on the timer.
    pomo: Mutex<Option<Pomo>>,
    /// Text for the dashboard's menu bar app finder (`topframe search`), taken once.
    search_q: Mutex<String>,
}

/// Focus rounds and breaks, one after the other on the timer.
#[derive(Clone, Copy, Serialize)]
struct Pomo {
    work: u64,
    rest: u64,
    round: u32,
    rounds: u32,
    on_break: bool,
}

/// `mode_cfg`'s answer and the three things it is a function of. The base `Arc` is kept so its
/// address stays unique: without a live reference a freed `Settings` could be handed the same
/// address again and make a stale entry look like a hit.
struct DerivedCfg {
    base: Arc<Settings>,
    layout: String,
    /// The menu-bar display the answer was derived for (#265); part of the memo key.
    display: String,
    mode: Option<modes::Mode>,
    cfg: Arc<Settings>,
}

impl AppState {
    fn snapshot(&self) -> Arc<stats::Snapshot> {
        self.snap.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn effective_cfg(&self) -> Arc<Settings> {
        let cfg = lock(&self.cfg).clone();
        mode_cfg(self, cfg)
    }

    pub fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    pub fn wake(&self) {
        if let Some(t) = self.sampler.get() {
            t.unpark();
        }
    }
}

// ------------------------------------------------------------------ menu rows

fn menu_rows(cfg: &Settings, s: &stats::Snapshot, v: &ping::View) -> Vec<String> {
    let batt = match &s.battery {
        Some(b) => format!(
            "Battery    {}{}",
            fmt::pct(b.percent),
            if b.charging {
                " · charging"
            } else if b.plugged {
                " · plugged in"
            } else {
                ""
            }
        ),
        None => "Battery    —".into(),
    };
    let saved = match &s.cycles {
        Some(c) if !c.energy_measured => "Saved (est.)    not measured on this platform".into(),
        Some(c) => format!("Saved (est.)    {:.1} to {:.1} cycles, net of calendar wear", c.saved_low, c.saved_high),
        None => "Saved (est.)    —".into(),
    };
    let best =
        v.targets.iter().filter(|t| t.last.is_some()).min_by(|a, b| a.last.partial_cmp(&b.last).unwrap_or(std::cmp::Ordering::Equal));
    let ping = match best {
        Some(t) => format!("Ping    {} · {} · loss {:.1}%", fmt::ms(t.last.unwrap_or(0.0)), t.host, t.loss),
        None => format!("Ping    {}", bar::ping_text(cfg, v).unwrap_or_else(|| "off".into())),
    };
    // PingBar's menu: a Unicode sparkline of the recent pings, and how far loss sampling got.
    // The graph and loss rows describe the same target the Ping row names.
    let first = best.or(v.targets.first());
    let spark = first.map_or_else(
        || "Ping graph    —".to_string(),
        |t| {
            let hist: Vec<Option<f32>> = t.hist.iter().rev().take(24).rev().copied().collect();
            format!("{}    avg {} · min {} · max {}", sparkline(&hist), fmt::ms(t.avg), fmt::ms(t.min), fmt::ms(t.max))
        },
    );
    let collecting = first.map_or_else(
        || "Loss    —".to_string(),
        |t| {
            format!(
                "Loss    {:.1}% · {} of {} samples · {}",
                t.loss,
                t.samples.min(cfg.loss_window as usize),
                cfg.loss_window,
                cfg.loss_mode
            )
        },
    );
    vec![
        format!("CPU    {}", fmt::pct(s.cpu)),
        format!("Memory    {} of {}", fmt::gb(s.mem_used), fmt::gb(s.mem_total)),
        format!("Disk    {} of {}", fmt::gb(s.disk_used), fmt::gb(s.disk_total)),
        format!("Network    ↓ {}/s   ↑ {}/s", fmt::rate(s.net_down), fmt::rate(s.net_up)),
        batt,
        saved,
        ping,
        spark,
        collecting,
    ]
}

/// `▁▃▅█` blocks for latencies, `·` for a lost probe.
fn sparkline(hist: &[Option<f32>]) -> String {
    const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let (lo, hi) = hist.iter().flatten().fold((f32::MAX, 0.0_f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let mut out = String::with_capacity(hist.len() * 3);
    for v in hist {
        let ch = match v {
            None => '·',
            Some(_) if hi - lo < 0.5 => BLOCKS[1],
            Some(v) => BLOCKS[(((v - lo) / (hi - lo)) * 7.0).round().clamp(0.0, 7.0) as usize],
        };
        out.push(ch);
    }
    out
}

/// The menu rows as plain text (`topframe stats`, "Copy Stats"): every row, in menu order.
fn stats_text(st: &AppState) -> String {
    let (cfg, snap) = (lock(&st.cfg).clone(), st.snapshot());
    let view = lock(&st.ping).view();
    rows_text(&menu_rows(&cfg, &snap, &view))
}

fn rows_text(rows: &[String]) -> String {
    rows.iter().map(|r| r.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

/// Everything besides the samples that the bar draws. `hidden_icons` is the caller's count.
fn bar_ctx(st: &AppState, cfg: &Settings, now: u64, timer: Option<(u64, u64)>, privacy: (bool, bool), hidden_icons: usize) -> bar::Ctx {
    // Never wait for these: the tick threads hold them only briefly, but a frozen sampler is worse
    // than a bar one tick out of date.
    let (weather, air) = st.weather.try_lock().ok().map_or((None, None), |rt| (rt.reading.clone(), rt.air.clone()));
    let session = st.vpn_detail.try_lock().ok().and_then(|d| d.session.clone());
    bar::Ctx {
        timer,
        hide_open: hide::mode() != hide::Mode::Hidden,
        clock: bar::clock(cfg),
        awake: awake_on(st).then(|| awake_left(st)),
        privacy,
        vpn_geo: lock(&st.vpn_geo).value.clone(),
        personal: lock(&st.personal).view.clone(),
        weather,
        air,
        tm: st.tm.try_lock().ok().and_then(|rt| rt.reading.clone()),
        vpn_up: session.as_ref().and_then(|s| s.since).map(|t| now.saturating_sub(t)),
        vpn_name: session.map(|s| s.name),
        hidden_icons,
    }
}

/// Menu rows are updated here; the status item widgets are drawn and pushed on the main thread.
/// One main-thread hop per tick: each menu setter called from the sampler waited for its own.
fn refresh(app: &AppHandle, st: &AppState, cfg: &Arc<Settings>, s: Arc<stats::Snapshot>, v: ping::View, ctx: bar::Ctx) {
    let rows = st.menu.get().map(|_| menu_rows(cfg, &s, &v));
    let (a, cfg) = (app.clone(), Arc::clone(cfg));
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let st = a.state::<AppState>();
            if let (Some(m), Some(rows)) = (st.menu.get(), rows) {
                for ((item, last), text) in lock(&m.rows).iter_mut().zip(rows) {
                    if *last != text {
                        let _ = item.set_text(fmt::menu_text(&text));
                        *last = text;
                    }
                }
            }
            // Checked live, not from `cfg`: a refresh queued before a pause must not paint numbers over it (#116).
            let paused = lock(&st.cfg).paused;
            let came = bar::update(&mut lock(&st.bar), &cfg, &s, &v, &ctx, paused);
            if came && hide::is_active() {
                hide_after_placed(&a, hide::mode()); // sees to it that macOS places the new one
            }
        })
    });
}

// ------------------------------------------------------------------ timer, keep-awake

/// (seconds left, seconds in total) while the timer runs or is paused. Reading never clears an
/// ended timer: the task that finishes it does, and it only says "finished" if the timer is still there.
fn timer_left(st: &AppState) -> Option<(u64, u64)> {
    timer_left_of(&st.timer).or_else(|| *lock(&st.timer_paused))
}

/// Seconds until a timer's minute label changes (the label rounds up to whole minutes).
fn timer_tick_secs(left: u64) -> u64 {
    match left % 60 {
        0 => 60,
        r => r,
    }
}

fn timer_left_of(timer: &Mutex<Option<(SystemTime, u64)>>) -> Option<(u64, u64)> {
    let (end, total) = (*lock(timer))?;
    let left = end.duration_since(SystemTime::now()).map_or(0, |d| d.as_secs_f64().ceil() as u64);
    Some((left, total))
}

/// The timer as it is kept across a restart, in `timer-state.json`. A pomodoro is not kept.
#[derive(Serialize, Deserialize)]
struct TimerSaved {
    total: u64,
    /// Unix second the running timer ends at.
    end_unix: Option<u64>,
    /// Seconds left of a paused timer.
    left: Option<u64>,
}

/// What a saved timer means after a restart.
#[derive(Debug, PartialEq)]
enum Restored {
    Running {
        secs: u64,
        total: u64,
    },
    Paused {
        secs: u64,
        total: u64,
    },
    /// The end passed while Top Frame was off.
    Ended,
    /// Unreadable or impossible: ignored and removed.
    Corrupt,
}

fn restored_timer(bytes: &[u8], now: u64) -> Restored {
    let Ok(saved) = serde_json::from_slice::<TimerSaved>(bytes) else { return Restored::Corrupt };
    if saved.total == 0 || saved.total > 24 * 3600 {
        return Restored::Corrupt;
    }
    match (saved.end_unix, saved.left) {
        (Some(end), None) if end > now => Restored::Running { secs: (end - now).min(saved.total), total: saved.total },
        (Some(_), None) => Restored::Ended,
        (None, Some(left)) if (1..=saved.total).contains(&left) => Restored::Paused { secs: left, total: saved.total },
        _ => Restored::Corrupt,
    }
}

/// Writes the running or paused timer to disk, or removes the file when there is none (or a pomodoro runs).
fn timer_save(st: &AppState) {
    let path = st.data_dir.join("timer-state.json");
    let pomo = lock(&st.pomo).is_some();
    let running = *lock(&st.timer);
    let paused = *lock(&st.timer_paused);
    let saved = match (running, paused) {
        _ if pomo => None,
        (Some((end, total)), _) => {
            let end_unix = end.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            Some(TimerSaved { total, end_unix: Some(end_unix), left: None })
        }
        (None, Some((left, total))) => Some(TimerSaved { total, end_unix: None, left: Some(left) }),
        (None, None) => None,
    };
    match saved.and_then(|s| serde_json::to_vec(&s).ok()) {
        Some(text) => {
            let _ = std::fs::write(&path, text);
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Puts back the timer saved before the last quit. An end that passed while the app was off gives one notice.
fn timer_restore(app: &AppHandle) {
    let st = app.state::<AppState>();
    let Ok(bytes) = std::fs::read(st.data_dir.join("timer-state.json")) else { return };
    match restored_timer(&bytes, history::unix_now()) {
        Restored::Running { secs, total } => timer_run_for(app, secs, total),
        Restored::Paused { secs, total } => *lock(&st.timer_paused) = Some((secs, total)),
        Restored::Ended => alerts::notify("Timer finished", "Your timer ended while Top Frame was off."),
        Restored::Corrupt => {}
    }
    timer_save(&st);
}

fn timer_start(app: &AppHandle, secs: u64) {
    *lock(&app.state::<AppState>().pomo) = None;
    timer_run(app, secs);
}

/// Pomodoro: `rounds` focus rounds of `work` seconds with `rest` second breaks in between.
fn pomodoro_start(app: &AppHandle, work: u64, rest: u64, rounds: u32) {
    *lock(&app.state::<AppState>().pomo) = Some(Pomo { work, rest, round: 1, rounds: rounds.max(1), on_break: false });
    timer_run(app, work);
}

/// The next phase when a pomodoro timer ends: (seconds, title, body), or `None` when done.
fn pomo_next(p: &mut Pomo) -> Option<(u64, String, String)> {
    if p.on_break {
        p.on_break = false;
        p.round += 1;
        Some((p.work, "Break over".into(), format!("Focus round {} of {}.", p.round, p.rounds)))
    } else if p.round >= p.rounds {
        None
    } else {
        p.on_break = true;
        Some((p.rest, format!("Focus round {} of {} done", p.round, p.rounds), format!("Take a {} break.", span(p.rest))))
    }
}

/// Ends the running break now and starts the next focus round, through the same transition as the timer's end.
fn pomo_skip(app: &AppHandle) -> Result<String, String> {
    let st = app.state::<AppState>();
    let next = match lock(&st.pomo).as_mut() {
        Some(p) if p.on_break => pomo_next(p),
        _ => None,
    };
    let (secs, title, body) = next.ok_or("No break is running.")?;
    alerts::notify(&title, &body);
    timer_run(app, secs);
    Ok(format!("{title}. {body}"))
}

/// Pauses a running timer, keeping what is left. False when no timer runs.
fn timer_pause(app: &AppHandle) -> bool {
    let st = app.state::<AppState>();
    let Some((end, total)) = lock(&st.timer).take() else { return false };
    *lock(&st.timer_paused) = Some((end.duration_since(SystemTime::now()).map_or(0, |d| d.as_secs_f64().ceil() as u64), total));
    timer_save(&st);
    sync_timer_menu(&st);
    st.wake();
    true
}

/// Resumes a paused timer from its remainder. False when none is paused.
fn timer_resume(app: &AppHandle) -> bool {
    let Some((left, total)) = lock(&app.state::<AppState>().timer_paused).take() else { return false };
    timer_run_for(app, left.max(1), total);
    true
}

/// Menu item and `topframe timer pause`: pauses a running timer or resumes a paused one.
fn timer_toggle_pause(app: &AppHandle) -> Result<&'static str, String> {
    if timer_pause(app) {
        Ok("paused")
    } else if timer_resume(app) {
        Ok("resumed")
    } else {
        Err("No timer is running.".into())
    }
}

fn timer_run(app: &AppHandle, secs: u64) {
    timer_run_for(app, secs, secs);
}

/// Runs `secs` of a timer whose full length is `total` (a paused timer keeps its total for the progress bar).
fn timer_run_for(app: &AppHandle, secs: u64, total: u64) {
    let st = app.state::<AppState>();
    let end = SystemTime::now() + Duration::from_secs(secs);
    *lock(&st.timer) = Some((end, total));
    *lock(&st.timer_paused) = None;
    timer_save(&st);
    sync_timer_menu(&st);
    st.wake();
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        // Short steps against the wall clock, so a timer that ran out during sleep ends within
        // seconds of waking instead of resuming where the paused monotonic clock left off.
        while let Ok(left) = end.duration_since(SystemTime::now()) {
            if left.is_zero() {
                break;
            }
            tokio::time::sleep(left.min(Duration::from_secs(5))).await;
        }
        let st = a.state::<AppState>();
        let still_ours = {
            let mut timer = lock(&st.timer);
            if timer.is_some_and(|(e, _)| e == end) {
                *timer = None;
                true
            } else {
                false
            }
        };
        if still_ours {
            let cfg = lock(&st.cfg).clone();
            let pomo = lock(&st.pomo).is_some();
            let category = if pomo { "pomodoro" } else { "timer" };
            let sound = cfg.alert_sounds.get(category).map_or(if cfg.timer_sound { "Sosumi" } else { "" }, String::as_str);
            let next = lock(&st.pomo).as_mut().and_then(pomo_next);
            match next {
                Some((secs, title, body)) => {
                    alerts::notify_named(&title, &body, sound);
                    timer_run(&a, secs);
                }
                None if pomo => {
                    *lock(&st.pomo) = None;
                    alerts::notify_named("Pomodoro complete", "Every focus round is done. Nice work.", sound);
                    timer_save(&st);
                }
                None => {
                    alerts::notify_named("Timer finished", &format!("Your {} timer is up.", span(total)), sound);
                    timer_save(&st);
                }
            }
            sync_timer_menu(&st);
            st.wake();
        }
    });
}

fn timer_stop(st: &AppState) {
    *lock(&st.timer) = None;
    *lock(&st.timer_paused) = None;
    *lock(&st.pomo) = None;
    timer_save(st);
    sync_timer_menu(st);
    st.wake();
}

/// "Skip break" is enabled only while a break runs.
fn sync_timer_menu(st: &AppState) {
    if let Some(m) = st.menu.get() {
        let on_break = lock(&st.pomo).is_some_and(|p| p.on_break);
        let _ = m.pomo_skip.set_enabled(on_break);
    }
}

fn awake_on(st: &AppState) -> bool {
    let mut a = lock(&st.awake);
    if let Some(child) = a.as_mut() {
        if child.try_wait().ok().flatten().is_some() {
            *a = None;
        }
    }
    a.is_some()
}

/// Bookkeeping for keep-awake sessions.
#[derive(Default)]
struct AwakeRt {
    active: bool,
    by_trigger: bool,
    /// The session also keeps the display on.
    display: bool,
    /// Triggers stay quiet after a manual stop or the low-battery limit, until their condition clears.
    blocked: bool,
    /// The block came from the low-battery limit: plugging in lifts it too.
    blocked_by_battery: bool,
    end: Option<Instant>,
    started: Option<Instant>,
    sessions: u32,
    total_secs: u64,
    /// Last process scan (app and agent triggers); one runs at most every 5 s.
    scan_at: Option<Instant>,
    /// An app from the trigger list was running at the last scan.
    apps_seen: bool,
    /// AI coding agents seen at the scans, and whether each is working.
    agents: agents::Agents,
    /// Last time the network moved faster than the download trigger's threshold.
    net_busy_at: Option<Instant>,
    /// Last time a picked Bluetooth device was connected; its grace period runs from here.
    bt_seen_at: Option<Instant>,
    /// Last full-screen check and its result; checked at most every three seconds.
    fullscreen_at: Option<Instant>,
    fullscreen: bool,
    /// Why the running trigger session runs ("Claude Code is working").
    why: String,
    /// The password dialog was cancelled: this session runs without lid-closed mode.
    lid_refused: bool,
    /// Started by a `topframe://` link, which any web page can open: it never brings up the password dialog.
    from_link: bool,
    /// Why the last start failed; cleared by a successful start or when the trigger condition clears.
    start_error: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Default)]
struct ClosedLidAwake {
    child: Option<(Child, u32)>,
    failed: bool,
}

/// Whole minutes are rounded up once, then split, so the hour boundary never shows a zero unit.
fn span(secs: u64) -> String {
    let mins = secs.div_ceil(60);
    match mins {
        m if m < 60 => format!("{m} min"),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{} h {} min", m / 60, m % 60),
    }
}

/// The child exits a few ms before its deadline: only a stop this close to it counts as the time being up.
const DEADLINE_SLACK: Duration = Duration::from_millis(250);

fn reached_deadline(now: Instant, end: Option<Instant>) -> bool {
    end.is_some_and(|e| now + DEADLINE_SLACK >= e)
}

/// Seconds left of a timed session.
fn awake_left(st: &AppState) -> Option<u64> {
    if !awake_on(st) {
        return None;
    }
    let end = lock(&st.awake_rt).end?;
    Some(end.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64)
}

fn sync_awake_menu(st: &AppState) {
    if let Some(m) = st.menu.get() {
        let _ = m.awake.set_checked(awake_on(st));
        let _ = m.powerbank.set_checked(powerbank_on(st));
    }
}

/// The menu's keep-awake switch.
const AWAKE_LABEL: &str = if cfg!(target_os = "macos") { "Keep Mac awake" } else { "Keep awake" };

/// "Keep Mac awake · 25 min left" while a timed session runs.
fn sync_awake_text(st: &AppState) {
    sync_awake_clock(st);
    let Some(m) = st.menu.get() else { return };
    let text = awake_left(st).map_or_else(
        || AWAKE_LABEL.to_string(),
        |s| format!("{AWAKE_LABEL} · {} left, until {}", span(s), (Local::now() + chrono::TimeDelta::seconds(s as i64)).format("%H:%M")),
    );
    if menu_changed(&m.awake_text, &text, false) {
        let _ = m.awake.set_text(&text);
    }
}

fn awake_kill(st: &AppState) {
    if let Some(mut c) = lock(&st.awake).take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

// ------------------------------------------------------------------ sleep with the lid closed

/// Sleep must stay off while the lid action is armed or power bank mode needs USB power.
fn want_nosleep(st: &AppState) -> bool {
    if powerbank_on(st) || lock(&st.lid).armed {
        return true;
    }
    // A lid-closed keep-awake session: the clamshell assertion alone lets the Mac sleep on battery.
    let (awake_lid, agent_lid, idle) = {
        let c = lock(&st.cfg);
        (c.awake.lid, c.awake.agents && c.awake.agent_lid, agent_idle(&c.awake))
    };
    let rt = lock(&st.awake_rt);
    // A stopped session (manual stop, low battery, too hot) must also release lid-closed
    // sleep prevention for the agent trigger (Astra A2 F5).
    !rt.lid_refused && (awake_lid && rt.active && !rt.by_trigger || agent_lid && rt.active && !rt.blocked && rt.agents.working(idle))
}

/// Whether a session may install the power helper, which shows the password dialog. Only one you started
/// yourself does; triggers and links only use a helper that is already there.
fn may_install_helper(awake_lid: bool, rt: &AwakeRt) -> bool {
    awake_lid && rt.active && !rt.by_trigger && !rt.from_link
}

#[cfg(any(target_os = "macos", test))]
fn closed_lid_awake_needed(awake: &AwakeSettings, active: bool, by_trigger: bool, agent_working: bool, powerbank: bool) -> bool {
    !powerbank && active && (!by_trigger && awake.lid || awake.agents && awake.agent_lid && agent_working)
}

/// Whether a user-requested session needs macOS's unprivileged clamshell-mode assertion.
#[cfg(target_os = "macos")]
fn want_closed_lid_awake(st: &AppState) -> Option<u32> {
    let cfg = lock(&st.cfg);
    let rt = lock(&st.awake_rt);
    let needed = closed_lid_awake_needed(&cfg.awake, rt.active, rt.by_trigger, rt.agents.working(agent_idle(&cfg.awake)), powerbank_on(st));
    if !needed {
        return None;
    }
    let mut awake = lock(&st.awake);
    let child_state = awake.as_mut().map(|child| (child.id(), child.try_wait()));
    match child_state {
        Some((pid, Ok(None))) | Some((pid, Err(_))) => Some(pid),
        Some((_, Ok(Some(_)))) => {
            *awake = None;
            None
        }
        None => None,
    }
}

/// Holds a process-scoped system-sleep assertion while a selected session can use clamshell mode.
#[cfg(target_os = "macos")]
fn sync_closed_lid_awake(st: &AppState) {
    let target_pid = want_closed_lid_awake(st);
    let mut state = lock(&st.closed_lid_awake);
    let Some(target_pid) = target_pid else {
        if let Some((mut child, _)) = state.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        state.failed = false;
        return;
    };
    if state.child.as_ref().is_some_and(|(_, pid)| *pid != target_pid) {
        if let Some((mut child, _)) = state.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        state.failed = false;
    }
    let child_status = state.child.as_mut().map(|(child, _)| child.try_wait());
    if let Some(child_status) = child_status {
        match child_status {
            Ok(None) => return,
            Ok(Some(status)) => {
                state.child = None;
                if !status.success() {
                    state.failed = true;
                    drop(state);
                    alerts::notify("Closed-lid keep-awake unavailable", "macOS ended its sleep assertion unexpectedly.");
                    return;
                }
            }
            Err(e) => {
                if let Some((mut child, _)) = state.child.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                state.failed = true;
                drop(state);
                alerts::notify("Closed-lid keep-awake unavailable", &format!("Could not check the sleep assertion process ({e})."));
                return;
            }
        }
    }
    if state.failed {
        return;
    }
    match tools::keep_awake_with_lid_closed(target_pid) {
        Ok(child) => state.child = Some((child, target_pid)),
        Err(e) => {
            state.failed = true;
            drop(state);
            alerts::notify("Closed-lid keep-awake unavailable", &format!("macOS could not start its sleep assertion ({e})."));
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn sync_closed_lid_awake(_: &AppState) {}

/// Brings `pmset disablesleep` in line with lid-action and power-bank requirements through the
/// power helper. The sampler retries while sleep should stay off, in case the helper restarted.
fn sync_nosleep(app: &AppHandle) {
    if std::env::var_os("TOPFRAME_ISOLATED").is_some() {
        return;
    }
    let st = app.state::<AppState>();
    if st.helper_starting.load(Relaxed) {
        return;
    }
    let want = want_nosleep(&st);
    {
        let mut last = lock(&st.nosleep);
        let due = last.is_none_or(|(w, t)| w != want || want && t.elapsed() >= Duration::from_secs(30));
        if !due {
            return;
        }
        let sent = if want { tools::helper_send(&format!("nosleep {}", std::process::id())) } else { tools::helper_allow_sleep() };
        if sent || !want {
            // Nothing listening and nothing to switch off: sleep is already normal.
            *last = Some((want, Instant::now()));
            return;
        }
    }
    if tools::helper_installed() {
        return; // installed but restarting: launchd brings it back, the next tick retries
    }
    // A session the user started with "Also with the lid closed" on installs the helper now (one
    // password dialog); triggers and links never ask, they only use a helper that is already there.
    let awake_lid = lock(&st.cfg).awake.lid;
    let manual = may_install_helper(awake_lid, &lock(&st.awake_rt));
    if !lock(&st.lid).armed && !manual {
        lock(&st.awake_rt).lid_refused = true;
        return;
    }
    if st.helper_starting.swap(true, Relaxed) {
        return; // another tick (or the lid arm) is installing it already
    }
    let a = app.clone();
    thread::spawn(move || {
        let st = a.state::<AppState>();
        if let Err(e) = tools::helper_install() {
            if std::mem::take(&mut lock(&st.lid).armed) {
                lid_log(&st, format!("not armed: {e}"));
                lid_save_armed(&st, false);
                sync_lid_menu(&st, true);
            }
            lock(&st.awake_rt).lid_refused = true;
            if manual {
                // Declined (or failed): stop asking on every session; the switch is there to try again.
                let _ = update_cfg(&st, |c| c.awake.lid = false);
                if let Some(m) = st.menu.get() {
                    let _ = m.awake_lid.set_checked(false);
                }
            }
            alerts::notify("Sleep was not changed", &format!("Closing the lid sleeps the Mac as usual ({e})."));
        } else {
            lid_log(&st, "power helper installed: no more password prompts");
            lid_remember(&st);
        }
        *lock(&st.nosleep) = None;
        st.helper_starting.store(false, Relaxed);
        sync_nosleep(&a);
    });
}

/// Edits the settings under their lock and saves them; returns what `f` returns. A failed save is
/// an error for the caller to report, so a change never looks stored when it is not.
fn update_cfg<R>(st: &AppState, f: impl FnOnce(&mut Settings) -> R) -> Result<R, String> {
    update_cfg_at(&mut lock(&st.cfg), &st.cfg_path, f)
}

fn update_cfg_at<R>(cfg: &mut Arc<Settings>, path: &std::path::Path, f: impl FnOnce(&mut Settings) -> R) -> Result<R, String> {
    let c = Arc::make_mut(cfg);
    let r = f(c);
    c.save(path).map_err(|e| format!("settings not saved: {e}"))?;
    Ok(r)
}

/// Remembers whether the lid action is armed, so it comes back armed after a restart.
fn lid_save_armed(st: &AppState, on: bool) {
    if lock(&st.cfg).lid.armed != on {
        if let Err(e) = update_cfg(st, |c| c.lid.armed = on) {
            alerts::notify("Keep awake with the lid closed", &e);
            lid_log(st, e);
        }
    }
}

/// Switches "keep awake with the lid closed" (or its AI-agent twin) on or off. Blocking (it may wait
/// for the helper's password dialog); never call it on the main thread.
fn set_awake_lid(app: &AppHandle, agents: bool, on: bool) -> Result<bool, String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, agents, on);
        Err(crate::platform::unsupported("keeping awake with the lid closed"))
    }

    #[cfg(target_os = "macos")]
    {
        let st = app.state::<AppState>();
        // The clamshell assertion needs no password but macOS honours it only on AC power with an
        // external display; on battery the lid still sleeps the Mac. `pmset disablesleep` through the
        // power helper covers that, so switching this on installs the helper (one password dialog).
        if on && !tools::helper_installed() {
            if st.helper_starting.swap(true, Relaxed) {
                return Err("the power helper is being installed; try again in a moment".into());
            }
            let res = tools::helper_install();
            st.helper_starting.store(false, Relaxed);
            res?;
            *lock(&st.nosleep) = None;
        }
        update_cfg(&st, |c| *(if agents { &mut c.awake.agent_lid } else { &mut c.awake.lid }) = on)?;
        lock(&st.awake_rt).lid_refused = false;
        if let Some(m) = st.menu.get().filter(|_| !agents) {
            let _ = m.awake_lid.set_checked(on);
        }
        sync_nosleep(app);
        sync_closed_lid_awake(&st);
        Ok(on)
    }
}

fn awake_lid_toggle(app: &AppHandle) {
    let st = app.state::<AppState>();
    let on = !lock(&st.cfg).awake.lid;
    if let Some(m) = st.menu.get() {
        let _ = m.awake_lid.set_checked(!on); // a click flips the check; the setting decides
    }
    let a = app.clone();
    thread::spawn(move || {
        if let Err(e) = set_awake_lid(&a, false, on) {
            alerts::notify("Keep awake with the lid closed stays off", &e);
        }
    });
}

// ------------------------------------------------------------------ lid action (Lidkill)

/// Runtime state of the lid action. Arming is deliberately not saved: it needs the
/// administrator password, so it only comes back at launch when `arm_at_launch` says so.
#[derive(Default)]
struct LidRt {
    armed: bool,
    /// Timed arm: disarm at this instant.
    until: Option<Instant>,
    skip_next: bool,
    /// Countdown running: the action fires at this instant unless the lid opens.
    pending: Option<Instant>,
    /// Bumped whenever a countdown starts or is cancelled, so a stale one cannot fire.
    gen: u64,
    log: VecDeque<String>,
    /// `lid test`: lid changes are logged (nothing runs) until then.
    test_until: Option<Instant>,
    /// The running countdown is a preview: it ends without doing anything.
    preview: bool,
    /// The Lid Page window's process.
    page: Option<std::process::Child>,
    /// Date of the daily arm time last handled, so it arms at most once a day.
    arm_day: Option<chrono::NaiveDate>,
    /// Date of the daily disarm time last handled.
    disarm_day: Option<chrono::NaiveDate>,
}

fn lid_action_name(action: &str) -> &'static str {
    match action {
        "reboot" => "restart",
        "hard" => "hard shut down",
        "hard-restart" => "hard restart",
        "nuke" => "cut power (no disk flush)",
        _ => "power off",
    }
}

fn lid_log(st: &AppState, msg: impl Into<String>) {
    let line = format!("{}  {}", chrono::Local::now().format("%H:%M:%S"), msg.into());
    let mut rt = lock(&st.lid);
    if rt.log.len() == 30 {
        rt.log.pop_front();
    }
    rt.log.push_back(line);
}

fn secs_until(t: Instant) -> u64 {
    t.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64
}

/// Records `now` as what the menu shows and says whether it has to be changed (`force`: always).
/// The lock ends here, before any menu call: each setter waits for the main thread, which may itself
/// be waiting for this lock (a menu click), a deadlock that froze the app.
fn menu_changed<T: PartialEq + Clone>(shown: &Mutex<T>, now: &T, force: bool) -> bool {
    let mut shown = lock(shown);
    let changed = force || *shown != *now;
    if changed {
        shown.clone_from(now);
    }
    changed
}

/// Updates the "Lid Action" submenu; `force` after a click, because a check item toggles itself.
fn sync_lid_menu(st: &AppState, force: bool) {
    let Some(m) = st.menu.get() else { return };
    let (armed, skip, pending, until) = {
        let rt = lock(&st.lid);
        (rt.armed, rt.skip_next, rt.pending, rt.until)
    };
    let action = lid_action_name(&lock(&st.cfg).lid.action);
    let title = match (pending, until) {
        (Some(at), _) if lock(&st.lid).preview => format!("Lid Action · preview {} s", secs_until(at)),
        (Some(at), _) => format!("Lid Action · {action} in {} s", secs_until(at)),
        _ if !armed => "Lid Action".to_string(),
        (_, Some(u)) => format!("Lid Action · armed, {} left", span(secs_until(u))),
        _ => "Lid Action · armed".to_string(),
    };
    let now = (title, armed, skip, pending.is_some());
    if menu_changed(&m.lid_shown, &now, force) {
        let _ = m.lid_menu.set_text(&now.0);
        let _ = m.lid_armed.set_checked(armed);
        let _ = m.lid_skip.set_checked(skip);
        let _ = m.lid_cancel.set_enabled(now.3);
    }
}

/// Why a lid close should be ignored right now, if it should.
fn lid_blocked(cfg: &LidSettings, powerbank: bool) -> Option<String> {
    if powerbank {
        return Some("power bank mode is on".into());
    }
    if cfg.when != "any" {
        // Read fresh: the sampler's copy can be a minute old on battery.
        if let Some(b) = iokit::battery() {
            if b.plugged != (cfg.when == "ac") {
                return Some(if b.plugged { "on the power adapter".into() } else { "on battery".into() });
            }
        }
    }
    if cfg.ignore_external && lid::external_displays() > 0 {
        return Some("an external display is connected".into());
    }
    None
}

/// Runs the action: first the optional hook (as you, time-limited, on its own thread so the
/// lid thread and the async workers never wait for it), then the power command either way.
fn lid_fire(app: &AppHandle, cfg: &LidSettings) {
    let st = app.state::<AppState>();
    let name = lid_action_name(&cfg.action);
    let hook = cfg.hook_enabled && !cfg.hook.is_empty();
    if cfg.dry_run {
        let also = if hook { " (the hook is not run in a dry run)" } else { "" };
        lid_log(&st, format!("dry run: would {name} now{also}"));
        alerts::notify("Lid action (dry run)", &format!("Would {name} now. Turn off dry run to do it for real."));
    } else if hook {
        let (a, cfg) = (app.clone(), cfg.clone());
        thread::spawn(move || {
            let st = a.state::<AppState>();
            lid_log(&st, format!("running hook {}", cfg.hook));
            lid_log(
                &st,
                match tools::run_hook(&cfg.hook, &cfg.action, cfg.hook_timeout_s, false) {
                    Ok(msg) => format!("hook {msg}"),
                    Err(e) => format!("hook {e}; going ahead"),
                },
            );
            lid_power(&st, &cfg);
        });
    } else {
        lid_power(&st, cfg);
    }
}

fn lid_power(st: &AppState, cfg: &LidSettings) {
    let name = lid_action_name(&cfg.action);
    if tools::helper_send(&cfg.action) {
        lid_log(st, format!("{name} now"));
    } else {
        lid_log(st, format!("could not {name}: the power helper did not answer"));
        alerts::notify("Lid action failed", "The power helper did not answer. Reinstall it in Settings › Lid action.");
    }
}

/// Every lid change, on the `bw-lid` thread.
fn lid_event(app: &AppHandle, closed: bool) {
    let st = app.state::<AppState>();
    let cfg = lock(&st.cfg).lid.clone();
    let testing = {
        let mut rt = lock(&st.lid);
        rt.test_until = rt.test_until.filter(|u| Instant::now() < *u);
        rt.test_until.is_some() && !rt.armed
    };
    if testing {
        let name = lid_action_name(&cfg.action);
        let msg = match (closed, lid_blocked(&cfg, powerbank_on(&st))) {
            (false, _) => "test: lid opened".to_string(),
            (true, Some(why)) => format!("test: lid closed, would be ignored ({why})"),
            (true, None) => format!("test: lid closed, would {name} after {} s", lid_secs(&cfg)),
        };
        lid_log(&st, msg);
        return;
    }
    if closed && powerbank_on(&st) {
        // Power bank mode keeps the Mac awake on purpose: the lid action must not fire and sleep or
        // power the Mac off while it is charging a phone in a bag.
        lid_log(&st, "lid closed in power bank mode: staying awake to charge");
        return;
    }
    if !closed {
        if !cfg.cancel_on_open && lock(&st.lid).pending.is_some() {
            lid_log(&st, "lid opened: the countdown keeps running (cancel it from the menu)");
            return;
        }
        let cancelled = lid_stop_countdown(&st);
        if cancelled {
            lid_log(&st, "lid opened: countdown cancelled");
            sync_lid_menu(&st, false);
        }
        return;
    }
    // The arm timer may have ended since the last tick, which can be two minutes ago on battery.
    lid_tick(app, &st);
    if !lock(&st.lid).armed {
        return;
    }
    if std::mem::take(&mut lock(&st.lid).skip_next) {
        lid_log(&st, "lid closed: skipped once as asked");
        sync_lid_menu(&st, false);
        return;
    }
    if let Some(why) = lid_blocked(&cfg, powerbank_on(&st)) {
        lid_log(&st, format!("lid closed: ignored, {why}"));
        return;
    }
    if lid_secs(&cfg) == 0 {
        lid_fire(app, &cfg);
        return;
    }
    lid_countdown(app, &cfg, false);
}

/// Countdown length: the Lid Page's own (it needs time to be read), else the delay.
fn lid_secs(cfg: &LidSettings) -> u32 {
    if lid_page_on(cfg) {
        cfg.page_secs
    } else {
        cfg.delay_s
    }
}

fn lid_page_on(cfg: &LidSettings) -> bool {
    cfg.page_enabled && crate::settings::valid_page_url(&cfg.page_url)
}

/// Ends a running countdown (and its Lid Page); true if one was running.
fn lid_stop_countdown(st: &AppState) -> bool {
    let mut rt = lock(&st.lid);
    rt.gen += 1;
    rt.preview = false;
    if let Some(mut c) = rt.page.take() {
        let _ = c.kill();
        thread::spawn(move || c.wait());
    }
    rt.pending.take().is_some()
}

/// Opens the Lid Page: the site with the countdown on top, in its own short-lived process.
fn lid_open_page(st: &AppState, cfg: &LidSettings, secs: u32, preview: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let child = std::process::Command::new(exe)
        .args(["--lidpage", &cfg.page_url, &secs.to_string(), if preview { "preview" } else { lid_action_name(&cfg.action) }])
        .env("TOPFRAME_SOCK", rpc::socket_path())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn();
    match child {
        Ok(c) => lock(&st.lid).page = Some(c),
        Err(e) => lid_log(st, format!("could not open the lid page: {e}")),
    }
}

/// Starts the countdown to the action; a `preview` shows it (menu, Lid Page) and does nothing.
fn lid_countdown(app: &AppHandle, cfg: &LidSettings, preview: bool) {
    let st = app.state::<AppState>();
    let real_running = {
        let rt = lock(&st.lid);
        rt.pending.is_some() && !rt.preview
    };
    if preview && real_running {
        lid_log(&st, "preview skipped: a real countdown is running");
        return;
    }
    lid_stop_countdown(&st);
    let secs = lid_secs(cfg).max(1);
    let delay = Duration::from_secs(secs.into());
    let gen = {
        let mut rt = lock(&st.lid);
        rt.gen += 1;
        rt.pending = Some(Instant::now() + delay);
        rt.preview = preview;
        rt.gen
    };
    let name = lid_action_name(&cfg.action);
    lid_log(
        &st,
        if preview { format!("preview: {name} in {secs} s (nothing will happen)") } else { format!("lid closed: {name} in {secs} s") },
    );
    if lid_page_on(cfg) {
        lid_open_page(&st, cfg, secs, preview);
    }
    if cfg.notify && !preview {
        let how = if cfg.cancel_on_open { "Open the lid to cancel." } else { "Cancel it from the menu." };
        alerts::notify_sound("Lid closed", &format!("Top Frame will {name} in {secs} s. {how}"), cfg.sound);
    }
    sync_lid_menu(&st, false);
    st.wake();
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(delay).await;
        let st = a.state::<AppState>();
        let preview = {
            let mut rt = lock(&st.lid);
            if rt.gen != gen || rt.pending.take().is_none() || !(rt.armed || rt.preview) {
                return;
            }
            std::mem::take(&mut rt.preview)
        };
        sync_lid_menu(&st, false);
        let cfg = lock(&st.cfg).lid.clone();
        if preview {
            lid_stop_countdown(&st);
            lid_log(&st, format!("preview ended: would {} now", lid_action_name(&cfg.action)));
            return;
        }
        // Check again at the moment of action: settings, the lid itself and the conditions.
        if cfg.cancel_on_open && lid::closed() == Some(false) {
            lid_log(&st, "lid is open: cancelled");
            lid_stop_countdown(&st);
        } else if let Some(why) = lid_blocked(&cfg, powerbank_on(&st)) {
            lid_log(&st, format!("cancelled, {why}"));
            lid_stop_countdown(&st);
        } else {
            lid_stop_countdown(&st); // closes the Lid Page (a dry run or a hook leaves the Mac on)
            lid_fire(&a, &cfg);
        }
    });
}

/// Starts watching the lid; false on a Mac without one.
fn lid_watch(app: &AppHandle) -> bool {
    let a = app.clone();
    let has = lid::has_lid();
    if has {
        lid::watch(move |closed| lid_event(&a, closed));
    }
    has
}

/// `lid test [seconds]`: logs lid changes and what would happen, runs nothing, needs no helper.
fn lid_test(app: &AppHandle, secs: u64) -> Result<(), String> {
    let st = app.state::<AppState>();
    if !lid_watch(app) {
        return Err("this Mac has no lid".into());
    }
    if lock(&st.lid).armed {
        return Err("the lid action is armed — disarm it before running a dry-run test".into());
    }
    lock(&st.lid).test_until = Some(Instant::now() + Duration::from_secs(secs));
    lid_log(&st, format!("test for {secs} s: close and open the lid, nothing will run (the Mac may sleep as usual)"));
    Ok(())
}

/// Plain-text state for a bug report (`lid report`, "Copy diagnostic report").
fn lid_report(st: &AppState) -> String {
    let cfg = lock(&st.cfg).lid.clone();
    let v = lid_view(st);
    let mut t = format!(
        "Top Frame {} lid report\nmacOS {}\nlid: {}  closed now: {:?}  external displays: {}\npower helper installed: {}  current: {}\narmed: {}  left: {:?}  countdown: {:?}  skip next: {}\n",
        env!("CARGO_PKG_VERSION"),
        sysinfo::System::long_os_version().unwrap_or_default(),
        if v.supported { "yes" } else { "no" },
        lid::closed(),
        lid::external_displays(),
        v.helper,
        tools::helper_current(),
        v.armed,
        v.armed_left,
        v.pending_left,
        v.skip_next,
    );
    t += &format!(
        "action: {}  delay: {} s  when: {}  ignore external: {}  cancel on open: {}  notify: {} (sound {})  dry run: {}  hook: {}  lid page: {} ({} s)\ndaily: arm {} at {}  disarm {} at {}\n\nlog (newest first):\n",
        cfg.action,
        cfg.delay_s,
        cfg.when,
        cfg.ignore_external,
        cfg.cancel_on_open,
        cfg.notify,
        cfg.sound,
        cfg.dry_run,
        cfg.hook_enabled,
        cfg.page_enabled,
        cfg.page_secs,
        cfg.arm_at_time,
        schedule::clock(cfg.arm_time),
        cfg.disarm_at_time,
        schedule::clock(cfg.disarm_time)
    );
    for l in v.log {
        t += &l;
        t.push('\n');
    }
    t
}

/// Arms the lid action, for `secs` or until disarmed.
fn lid_arm(app: &AppHandle, secs: Option<u64>) -> Result<(), String> {
    let st = app.state::<AppState>();
    if !lid_watch(app) {
        sync_lid_menu(&st, true);
        return Err("this Mac has no lid".into());
    }
    // A helper too old for the chosen action is replaced (one password prompt); any other keeps
    // working, so the password is only ever asked the first time.
    let action = lock(&st.cfg).lid.action.clone();
    if tools::helper_installed() && !tools::helper_supports(&action) && !st.helper_starting.swap(true, Relaxed) {
        let a = app.clone();
        thread::spawn(move || {
            let st = a.state::<AppState>();
            lid_log(
                &st,
                match tools::helper_install() {
                    Ok(()) => "power helper updated".to_string(),
                    Err(e) => format!("power helper not updated ({e}): newer lid actions may not run"),
                },
            );
            *lock(&st.nosleep) = None;
            st.helper_starting.store(false, Relaxed);
            sync_nosleep(&a);
        });
    }
    {
        let mut rt = lock(&st.lid);
        rt.armed = true;
        rt.until = secs.map(|s| Instant::now() + Duration::from_secs(s));
    }
    // Armed until stopped survives restarts; a timed arm does not.
    lid_save_armed(&st, secs.is_none());
    if secs.is_none() {
        lid_remember(&st);
    }
    lid_log(
        &st,
        match secs {
            Some(s) => format!("armed for {}: closing the lid will {}", span(s), lid_action_name(&action)),
            None => format!("armed: closing the lid will {}", lid_action_name(&action)),
        },
    );
    sync_lid_menu(&st, true);
    sync_nosleep(app);
    st.wake();
    Ok(())
}

/// Marks that the lid action was armed with the power helper in place: from then on it arms
/// itself at every launch, with no password (the helper needs none).
fn lid_auto_file(st: &AppState) -> std::path::PathBuf {
    st.data_dir.join("lid-auto-arm")
}

fn lid_remember(st: &AppState) {
    if lock(&st.lid).armed && tools::helper_installed() {
        let _ = std::fs::write(lid_auto_file(st), "");
    }
}

fn lid_disarm(app: &AppHandle, why: &str) {
    let st = app.state::<AppState>();
    {
        let mut rt = lock(&st.lid);
        if !rt.armed {
            drop(rt);
            sync_lid_menu(&st, true);
            return;
        }
        rt.armed = false;
        rt.until = None;
        rt.skip_next = false;
    }
    lid_stop_countdown(&st);
    lid_save_armed(&st, false);
    lid_log(&st, format!("disarmed ({why})"));
    sync_lid_menu(&st, true);
    sync_nosleep(app);
    st.wake();
}

fn lid_skip(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    lock(&st.lid).skip_next = on;
    lid_log(&st, if on { "the next lid close will be ignored" } else { "skip cleared" });
    sync_lid_menu(&st, true);
}

fn lid_cancel(app: &AppHandle) {
    let st = app.state::<AppState>();
    if lid_stop_countdown(&st) {
        lid_log(&st, "countdown cancelled from the menu");
    }
    sync_lid_menu(&st, true);
}

/// Minutes after midnight of a local wall-clock time.
fn day_minute(now: DateTime<Local>) -> u32 {
    now.hour() * 60 + now.minute()
}

/// Today's arm time when `now` is within the same grace scheduled power allows after it. A time
/// that went by while the Mac slept or Top Frame was closed is skipped, never armed late.
fn lid_arm_occurrence(cfg: &LidSettings, now: DateTime<Local>) -> Option<DateTime<Local>> {
    if !cfg.arm_at_time {
        return None;
    }
    let occ = schedule::at(now.date_naive(), cfg.arm_time)?;
    (now >= occ && now <= occ + chrono::Duration::seconds(schedule::GRACE_S)).then_some(occ)
}

/// The daily disarm time that has come by `now`, on its date. A disarm slept through still
/// holds later that day (the safe direction). With an overnight pair (arm 22:00, disarm 07:00)
/// the evening arm window ends the morning's disarm, so arming again that evening keeps it.
/// `None` without a daily disarm time.
fn lid_disarm_due(cfg: &LidSettings, now: DateTime<Local>) -> Option<chrono::NaiveDate> {
    if !cfg.disarm_at_time {
        return None;
    }
    let (today, m) = (now.date_naive(), day_minute(now));
    let overnight = cfg.arm_at_time && cfg.arm_time > cfg.disarm_time;
    (m >= cfg.disarm_time && !(overnight && m >= cfg.arm_time)).then_some(today)
}

/// The next daily arm or disarm time after `now`, so the sampler wakes when it is due.
fn lid_daily_next(cfg: &LidSettings, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let arm = cfg.arm_at_time.then(|| schedule::next(now, cfg.arm_time, "daily")).flatten();
    let disarm = cfg.disarm_at_time.then(|| schedule::next(now, cfg.disarm_time, "daily")).flatten();
    match (arm, disarm) {
        (Some(a), Some(d)) => Some(a.min(d)),
        (a, d) => a.or(d),
    }
}

/// Once per sampler tick: arm or disarm at the daily times, once each a day. Arming needs the
/// power helper and never asks for a password: without it the time is logged and left alone.
fn lid_daily_tick(app: &AppHandle, st: &AppState) {
    let cfg = lock(&st.cfg).lid.clone();
    let now = Local::now();
    let today = now.date_naive();
    if cfg.arm_at_time {
        let at = schedule::clock(cfg.arm_time);
        // One lock decides: the sampler tick and the lid thread must not arm twice.
        let step = {
            let mut rt = lock(&st.lid);
            if schedule::at(today, cfg.arm_time).is_some_and(|o| o <= now) && rt.arm_day != Some(today) {
                rt.arm_day = Some(today);
                Some((lid_arm_occurrence(&cfg, now).is_some(), rt.armed))
            } else {
                None
            }
        };
        match step {
            Some((true, false)) if lid::has_lid() => {
                if !tools::helper_installed() {
                    lid_log(st, format!("not armed at the daily time {at}: the power helper is not installed"));
                    alerts::notify(
                        "Lid action not armed",
                        &format!(
                            "The daily arm time ({at}) came, but the power helper is not installed. Install it in Settings › Lid action."
                        ),
                    );
                } else {
                    match lid_arm(app, None) {
                        Ok(()) => {
                            lid_log(st, format!("daily arm time {at}"));
                            alerts::notify(
                                "Lid action armed",
                                &format!(
                                    "The daily arm time ({at}) came. Closing the lid will {}. Disarm it from the menu bar.",
                                    lid_action_name(&cfg.action)
                                ),
                            );
                        }
                        Err(e) => lid_log(st, format!("not armed at the daily time {at}: {e}")),
                    }
                }
            }
            // Armed already, or no lid: nothing to do. Past the grace it was not armed at all.
            Some((false, false)) => lid_log(st, format!("{at} missed (the Mac was asleep or Top Frame was closed); not arming late")),
            _ => {}
        }
    }
    if let Some(day) = lid_disarm_due(&cfg, now) {
        let due = {
            let mut rt = lock(&st.lid);
            if rt.disarm_day == Some(day) {
                return;
            }
            rt.disarm_day = Some(day);
            rt.armed
        };
        if due {
            lid_disarm(app, &format!("the daily disarm time {}", schedule::clock(cfg.disarm_time)));
        }
    }
}

/// Once per sampler tick: the arm timer, the daily times and the menu countdown.
fn lid_tick(app: &AppHandle, st: &AppState) {
    if lock(&st.lid).until.is_some_and(|u| Instant::now() >= u) {
        lid_disarm(app, "the arm timer ended");
        alerts::notify("Lid action disarmed", "The arm timer ended. Closing the lid sleeps the Mac as usual.");
    }
    lid_daily_tick(app, st);
    sync_lid_menu(st, false);
}

#[derive(Serialize)]
struct LidView {
    supported: bool,
    /// The power helper is installed: arming needs no password.
    helper: bool,
    armed: bool,
    armed_left: Option<u64>,
    pending_left: Option<u64>,
    skip_next: bool,
    action: &'static str,
    /// Arms itself at every launch when the helper is installed.
    auto_arm: bool,
    /// Arms itself every day at this local time ("HH:MM") when the helper is installed.
    auto_at: Option<String>,
    /// Disarms itself every day at this local time ("HH:MM").
    auto_off_at: Option<String>,
    log: Vec<String>,
}

fn lid_view(st: &AppState) -> LidView {
    // The settings first and on their own: other code locks `lid` while it holds `cfg`.
    let (action, at_launch, arm_daily, arm_time, disarm_daily, disarm_time) = {
        let cfg = lock(&st.cfg);
        (
            lid_action_name(&cfg.lid.action),
            cfg.lid.arm_at_launch,
            cfg.lid.arm_at_time,
            cfg.lid.arm_time,
            cfg.lid.disarm_at_time,
            cfg.lid.disarm_time,
        )
    };
    let helper = tools::helper_status().installed;
    let rt = lock(&st.lid);
    LidView {
        supported: lid::has_lid(),
        helper,
        armed: rt.armed,
        armed_left: rt.until.map(secs_until),
        pending_left: rt.pending.map(secs_until),
        skip_next: rt.skip_next,
        action,
        auto_arm: at_launch && helper,
        auto_at: (arm_daily && helper).then(|| schedule::clock(arm_time)),
        auto_off_at: disarm_daily.then(|| schedule::clock(disarm_time)),
        log: rt.log.iter().rev().cloned().collect(),
    }
}

// ------------------------------------------------------------------ scheduled power

/// What the schedule keeps across launches besides the settings themselves.
#[derive(Serialize, Deserialize, Default)]
struct ScheduleSaved {
    last: Option<String>,
    skipped: Option<String>,
    /// The occurrence a `once` schedule is waiting for.
    once_at: Option<String>,
}

/// Runtime state of the scheduled power action. The schedule is in the settings; the countdown,
/// what has already run and the log live here.
#[derive(Default)]
struct ScheduleRt {
    /// The occurrence being counted down to, with the instant it fires at.
    pending: Option<(DateTime<Local>, Instant)>,
    /// Bumped whenever a countdown starts or is cancelled, so a stale one cannot fire.
    gen: u64,
    /// The occurrence last run, missed or skipped, so it never runs twice.
    last: Option<String>,
    /// One occurrence to step over.
    skipped: Option<String>,
    /// The occurrence a `once` schedule waits for (kept in step with the settings).
    once_at: Option<String>,
    log: VecDeque<String>,
}

impl ScheduleRt {
    fn load(path: &std::path::Path) -> Self {
        let saved: ScheduleSaved = history::load_json(path);
        Self { last: saved.last, skipped: saved.skipped, once_at: saved.once_at, ..Self::default() }
    }

    /// The schedule was switched on or given another time at `now`: nothing about the old one applies,
    /// and an occurrence from before that moment was not missed.
    fn restart(&mut self, now: DateTime<Local>) {
        self.skipped = None;
        self.once_at = None;
        self.last = Some(schedule::key(now));
    }
}

fn schedule_save(st: &AppState) {
    let saved = {
        let rt = lock(&st.schedule);
        ScheduleSaved { last: rt.last.clone(), skipped: rt.skipped.clone(), once_at: rt.once_at.clone() }
    };
    if let Ok(text) = serde_json::to_vec_pretty(&saved) {
        let _ = std::fs::write(st.data_dir.join("schedule-state.json"), text);
    }
}

fn schedule_log(st: &AppState, msg: impl Into<String>) {
    let line = format!("{}  {}", chrono::Local::now().format("%H:%M:%S"), msg.into());
    let mut rt = lock(&st.schedule);
    if rt.log.len() == 30 {
        rt.log.pop_front();
    }
    rt.log.push_back(line);
}

fn schedule_describe(cfg: &ScheduleSettings) -> String {
    format!("{} at {} ({})", lid_action_name(&cfg.action), schedule::clock(cfg.at), cfg.repeat)
}

/// The moment the schedule is waiting for: a running (or cancelled) countdown's occurrence, the
/// saved `once` target, else the next matching occurrence after `now`.
fn schedule_next_time(st: &AppState, cfg: &ScheduleSettings, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let (pending, skipped, once_at) = {
        let rt = lock(&st.schedule);
        (rt.pending.map(|(t, _)| t), rt.skipped.clone(), rt.once_at.clone())
    };
    if let Some(t) = pending {
        return Some(t);
    }
    if !cfg.enabled {
        return None;
    }
    if cfg.repeat == "once" {
        return once_at.as_deref().and_then(schedule::parse_key).or_else(|| schedule::next(now, cfg.at, "once"));
    }
    schedule::next_unskipped(now, cfg.at, &cfg.repeat, skipped.as_deref())
}

/// Updates the "Scheduled power" submenu; `force` after a click, because a check item toggles itself.
fn sync_schedule_menu(st: &AppState, force: bool) {
    let Some(m) = st.menu.get() else { return };
    let cfg = lock(&st.cfg).schedule.clone();
    let now = Local::now();
    let (pending, skipped) = {
        let rt = lock(&st.schedule);
        (rt.pending, rt.skipped.is_some())
    };
    let title = match pending {
        Some((_, at)) => format!("Scheduled power · {} in {} s", lid_action_name(&cfg.action), secs_until(at)),
        None => "Scheduled power".to_string(),
    };
    let when = match schedule_next_time(st, &cfg, now) {
        Some(t) => format!("Next: {} at {} {}", lid_action_name(&cfg.action), schedule::clock(cfg.at), schedule::day_label(now, t)),
        None if !cfg.enabled => "Off".to_string(),
        None => "Next: no occurrence in the next week".to_string(),
    };
    let now = (title, when, cfg.enabled, skipped, pending.is_some());
    if menu_changed(&m.schedule_shown, &now, force) {
        let _ = m.schedule_menu.set_text(&now.0);
        let _ = m.schedule_when.set_text(&now.1);
        let _ = m.schedule_enabled.set_checked(now.2);
        let _ = m.schedule_skip.set_checked(now.3);
        let _ = m.schedule_cancel.set_enabled(now.4);
        let _ = m.schedule_postpone.set_enabled(now.4);
    }
}

/// Ends a running countdown; true if one was running. Internal cancel: used when the schedule is
/// retimed, turned off or skipped, where the occurrence is handled by the caller.
fn schedule_cancel(st: &AppState, why: &str) -> bool {
    let cancelled = {
        let mut rt = lock(&st.schedule);
        rt.gen += 1;
        rt.pending.take().is_some()
    };
    if cancelled {
        schedule_log(st, format!("countdown cancelled ({why})"));
    }
    sync_schedule_menu(st, true);
    cancelled
}

/// A user pressed Cancel / `topframe schedule cancel`. Unlike the internal cancel above, this must
/// consume the occurrence — otherwise the next sampler tick sees the same occurrence in its warning
/// window and starts the countdown again (Astra F2/F3).
fn schedule_user_cancel(st: &AppState, why: &str) -> bool {
    let pending = {
        let mut rt = lock(&st.schedule);
        rt.gen += 1;
        rt.pending.take()
    };
    let cfg = lock(&st.cfg).schedule.clone();
    let Some((target, _)) = pending else {
        sync_schedule_menu(st, true);
        return false;
    };
    let k = schedule::key(target);
    {
        let mut rt = lock(&st.schedule);
        rt.last = Some(k.clone());
        if rt.skipped.as_deref() == Some(k.as_str()) {
            rt.skipped = None;
        }
    }
    if cfg.repeat == "once" {
        if let Err(e) = update_cfg(st, |c| c.schedule.enabled = false) {
            schedule_log(st, e);
        }
    }
    schedule_save(st);
    schedule_log(st, format!("{k}: cancelled ({why}); it will not run"));
    sync_schedule_menu(st, true);
    st.wake();
    true
}

/// Keeps the runtime in step after the schedule settings changed: a new time or repeat makes an
/// old countdown, skip and one-off target meaningless; enabling `once` arms its target now.
fn schedule_settings_changed(st: &AppState, old: &ScheduleSettings, new: &ScheduleSettings) {
    if old == new {
        return;
    }
    let retimed = old.at != new.at || old.repeat != new.repeat;
    let turned_off = old.enabled && !new.enabled;
    let started = retimed || !old.enabled && new.enabled;
    if retimed || turned_off {
        schedule_cancel(st, if turned_off { "turned off" } else { "the schedule changed" });
    }
    if started {
        let now = Local::now();
        {
            let mut rt = lock(&st.schedule);
            rt.restart(now);
            if new.enabled && new.repeat == "once" {
                rt.once_at = schedule::next(now, new.at, "once").map(schedule::key);
            }
        }
        schedule_save(st);
    }
    if old.enabled != new.enabled {
        schedule_log(st, if new.enabled { format!("enabled: {}", schedule_describe(new)) } else { "turned off".into() });
    } else {
        schedule_log(st, format!("schedule updated: {}", schedule_describe(new)));
    }
    sync_schedule_menu(st, true);
}

/// Changes the schedule from the menu or the CLI, saving it and keeping the countdown in step.
fn schedule_apply<F>(app: &AppHandle, f: F) -> Result<ScheduleSettings, String>
where
    F: FnOnce(&mut ScheduleSettings) -> Result<(), String>,
{
    let st = app.state::<AppState>();
    let old = lock(&st.cfg).schedule.clone();
    let mut new = old.clone();
    f(&mut new)?;
    new.sanitize();
    if new == old {
        return Ok(new);
    }
    update_cfg(&st, |c| c.schedule = new.clone())?;
    schedule_settings_changed(&st, &old, &new);
    st.wake();
    Ok(new)
}

fn schedule_set_enabled(app: &AppHandle, on: bool) -> Result<(), String> {
    schedule_apply(app, |c| {
        c.enabled = on;
        Ok(())
    })?;
    Ok(())
}

/// Ends an occurrence without running it: a skip, or a moment that went by while asleep.
fn schedule_handled(st: &AppState, k: &str, why: &str) {
    {
        let mut rt = lock(&st.schedule);
        // A skip only belongs to its own occurrence; an older missed occurrence must not clear it.
        if rt.skipped.as_deref() == Some(k) {
            rt.skipped = None;
        }
        // Occurrence keys sort chronologically: keep a monotonic watermark so a newer handled
        // occurrence is never replaced by an older one (Astra F2/F3).
        if rt.last.as_deref().is_none_or(|l| k > l) {
            rt.last = Some(k.to_string());
        }
        rt.pending = None;
    }
    schedule_save(st);
    schedule_log(st, format!("{k}: {why}"));
    sync_schedule_menu(st, true);
}

fn schedule_once_off(st: &AppState, why: &str) {
    if let Err(e) = update_cfg(st, |c| c.schedule.enabled = false) {
        schedule_log(st, e);
    }
    schedule_log(st, format!("once: {why}; schedule turned off"));
    sync_schedule_menu(st, true);
}

fn schedule_missed(st: &AppState, cfg: &ScheduleSettings, target: DateTime<Local>) {
    let k = schedule::key(target);
    let recent = Local::now().signed_duration_since(target).num_seconds() <= 3600;
    schedule_handled(st, &k, "missed (the Mac was asleep or Top Frame was closed); not running it late");
    if cfg.notify && recent {
        alerts::notify(
            "Scheduled power skipped",
            &format!(
                "The {} action at {} was missed. Top Frame does not run it late.",
                lid_action_name(&cfg.action),
                schedule::clock(cfg.at)
            ),
        );
    }
    if cfg.repeat == "once" {
        schedule_once_off(st, "missed");
    }
}

/// Counts down to `due`, then runs occurrence `target` (`due` is later after a Postpone).
fn schedule_countdown(app: &AppHandle, target: DateTime<Local>, due: DateTime<Local>) {
    let st = app.state::<AppState>();
    let cfg = lock(&st.cfg).schedule.clone();
    let secs = due.signed_duration_since(Local::now()).num_seconds().max(1) as u64;
    let gen = {
        let mut rt = lock(&st.schedule);
        rt.gen += 1;
        rt.pending = Some((target, Instant::now() + Duration::from_secs(secs)));
        rt.gen
    };
    let at = due.format("%H:%M");
    schedule_log(&st, format!("{} at {at} in {secs} s", lid_action_name(&cfg.action)));
    if cfg.notify {
        alerts::notify_sound(
            "Scheduled power",
            &format!("Top Frame will {} at {at} (in {secs} s). Cancel or postpone it from the menu.", lid_action_name(&cfg.action)),
            true,
        );
    }
    sync_schedule_menu(&st, true);
    st.wake();
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        // Short steps against the wall clock: one long sleep would not advance while the Mac sleeps.
        while let Some(step) = countdown_step(due, Local::now()) {
            tokio::time::sleep(step).await;
        }
        let st = a.state::<AppState>();
        {
            let mut rt = lock(&st.schedule);
            if rt.gen != gen || rt.pending.is_none() {
                return;
            }
            rt.pending = None;
        }
        // If the wall clock was moved backwards during the countdown, the target is still ahead:
        // wait out the new remaining time instead of firing early (Astra F50).
        if Local::now() < target {
            schedule_countdown(&a, target, due);
            return;
        }
        schedule_fire(&a, target, due);
    });
}

/// Moves the running countdown `mins` later (#543), never into the next occurrence's warning.
fn schedule_postpone(app: &AppHandle, mins: i64) -> Result<(), String> {
    let st = app.state::<AppState>();
    let cfg = lock(&st.cfg).schedule.clone();
    let (target, fires) = lock(&st.schedule).pending.ok_or("no scheduled action is counting down")?;
    let due = Local::now() + chrono::Duration::seconds(secs_until(fires) as i64);
    let next = (cfg.repeat != "once").then(|| schedule::next(target, cfg.at, &cfg.repeat)).flatten();
    let later = schedule::postponed(due, mins, next, chrono::Duration::seconds(i64::from(cfg.warn_s)))?;
    schedule_log(&st, format!("{} postponed to {}", schedule::key(target), later.format("%H:%M")));
    schedule_countdown(app, target, later);
    Ok(())
}

/// How long a countdown still sleeps before `target`, in steps of at most 5 s; None once it is reached.
fn countdown_step(target: DateTime<Local>, now: DateTime<Local>) -> Option<Duration> {
    let left = target.signed_duration_since(now).to_std().ok()?;
    (!left.is_zero()).then(|| left.min(Duration::from_secs(5)))
}

fn schedule_fire(app: &AppHandle, target: DateTime<Local>, due: DateTime<Local>) {
    let st = app.state::<AppState>();
    let cfg = lock(&st.cfg).schedule.clone();
    let k = schedule::key(target);
    let late = Local::now().signed_duration_since(due).num_seconds();
    {
        let mut rt = lock(&st.schedule);
        rt.last = Some(k.clone());
        rt.pending = None;
        rt.gen += 1;
    }
    schedule_save(&st);
    if !cfg.enabled {
        schedule_log(&st, format!("{k}: the schedule is off; nothing ran"));
    } else if late > schedule::GRACE_S {
        schedule_missed(&st, &cfg, target);
        return;
    } else if cfg.dry_run {
        schedule_log(&st, format!("dry run: would {} at {k}", lid_action_name(&cfg.action)));
        alerts::notify(
            "Scheduled power (dry run)",
            &format!("Would {} at {}. Turn off dry run to do it for real.", lid_action_name(&cfg.action), schedule::clock(cfg.at)),
        );
    } else if tools::helper_send(&cfg.action) {
        schedule_log(&st, format!("{} at {k}", lid_action_name(&cfg.action)));
    } else {
        schedule_log(&st, format!("could not {}: the power helper did not answer", lid_action_name(&cfg.action)));
        alerts::notify("Scheduled power failed", "The power helper did not answer. Reinstall it in Settings › Scheduled power.");
    }
    if cfg.repeat == "once" && cfg.enabled {
        schedule_once_off(&st, if late > schedule::GRACE_S { "missed" } else { "done" });
    }
    sync_schedule_menu(&st, true);
    st.wake();
}

fn schedule_step_once(app: &AppHandle, st: &AppState, cfg: &ScheduleSettings, now: DateTime<Local>) {
    let target = {
        let rt = lock(&st.schedule);
        rt.once_at.as_deref().and_then(schedule::parse_key)
    };
    let target = match target {
        Some(t) => t,
        None => {
            let Some(t) = schedule::next(now, cfg.at, "once") else { return };
            lock(&st.schedule).once_at = Some(schedule::key(t));
            schedule_save(st);
            t
        }
    };
    let k = schedule::key(target);
    if lock(&st.schedule).last.as_deref() == Some(k.as_str()) {
        return;
    }
    if lock(&st.schedule).skipped.as_deref() == Some(k.as_str()) {
        schedule_handled(st, &k, "skipped as asked");
        schedule_once_off(st, "skipped");
        return;
    }
    let lead = chrono::Duration::seconds(i64::from(cfg.warn_s));
    if now < target - lead {
        return;
    }
    if now < target {
        schedule_countdown(app, target, target);
    } else if cfg.warn_s == 0 && now <= target + chrono::Duration::seconds(schedule::GRACE_S) {
        schedule_fire(app, target, target);
    } else {
        schedule_missed(st, cfg, target);
    }
}

fn schedule_step_repeat(app: &AppHandle, st: &AppState, cfg: &ScheduleSettings, now: DateTime<Local>) {
    let today = now.date_naive();
    for back in [-1, 0, 1] {
        let date = today + chrono::Duration::days(back);
        if !schedule::day_matches(&cfg.repeat, date) {
            continue;
        }
        let Some(occ) = schedule::at(date, cfg.at) else { continue };
        let k = schedule::key(occ);
        let (last, skipped) = {
            let rt = lock(&st.schedule);
            (rt.last.clone(), rt.skipped.clone())
        };
        // Already handled anything at or before the watermark: never re-process old occurrences.
        if last.as_deref().is_some_and(|l| k.as_str() <= l) {
            continue;
        }
        let lead = chrono::Duration::seconds(i64::from(cfg.warn_s));
        if skipped.as_deref() == Some(k.as_str()) {
            if now >= occ - lead {
                schedule_handled(st, &k, "skipped as asked");
            }
            continue;
        }
        if now < occ - lead {
            continue;
        }
        if now < occ {
            schedule_countdown(app, occ, occ);
            return;
        }
        if cfg.warn_s == 0 && now <= occ + chrono::Duration::seconds(schedule::GRACE_S) {
            schedule_fire(app, occ, occ);
            return;
        }
        schedule_missed(st, cfg, occ);
        return;
    }
}

/// Once per sampler tick: start the warning countdown, or log an occurrence that went by while
/// the Mac slept. Never runs an action late.
fn schedule_tick(app: &AppHandle, st: &AppState) {
    let cfg = lock(&st.cfg).schedule.clone();
    sync_schedule_menu(st, false);
    if !cfg.enabled || lock(&st.schedule).pending.is_some() {
        return;
    }
    let now = Local::now();
    if cfg.repeat == "once" {
        schedule_step_once(app, st, &cfg, now);
    } else {
        schedule_step_repeat(app, st, &cfg, now);
    }
}

fn schedule_set_skip(app: &AppHandle, on: bool) -> Result<(), String> {
    let st = app.state::<AppState>();
    if !on {
        let had = lock(&st.schedule).skipped.take();
        schedule_save(&st);
        if had.is_some() {
            schedule_log(&st, "skip cleared");
            sync_schedule_menu(&st, true);
        }
        return Ok(());
    }
    let cfg = lock(&st.cfg).schedule.clone();
    if !cfg.enabled {
        return Err("the schedule is off".into());
    }
    if cfg.repeat == "once" {
        schedule_cancel(&st, "skipped");
        update_cfg(&st, |c| c.schedule.enabled = false)?;
        {
            let mut rt = lock(&st.schedule);
            rt.once_at = None;
            rt.last = None;
        }
        schedule_save(&st);
        schedule_log(&st, "skipped; once: schedule turned off");
        sync_schedule_menu(&st, true);
        st.wake();
        return Ok(());
    }
    // Only one skip slot: a second one would overwrite the first and say nothing.
    if let Some(held) = lock(&st.schedule).skipped.clone() {
        return Err(format!("{held} is already skipped; clear the skip before skipping the next one"));
    }
    let pending = lock(&st.schedule).pending.map(|(t, _)| t);
    // The occurrence the menu shows as Next, the same one schedule_next_time reports.
    let target = schedule_next_time(&st, &cfg, Local::now()).ok_or("no upcoming occurrence")?;
    let k = schedule::key(target);
    lock(&st.schedule).skipped = Some(k.clone());
    schedule_save(&st);
    if pending.is_some() {
        schedule_cancel(&st, "skipped");
    }
    schedule_log(&st, format!("skipping {k}"));
    sync_schedule_menu(&st, true);
    st.wake();
    Ok(())
}

#[derive(Serialize)]
struct ScheduleView {
    enabled: bool,
    at: String,
    at_min: u32,
    action: &'static str,
    repeat: String,
    warn_s: u32,
    notify: bool,
    dry_run: bool,
    helper: bool,
    /// The next occurrence, local `YYYY-MM-DD HH:MM`.
    next: Option<String>,
    /// "today", "tomorrow" or "on Mon 15 Dec".
    next_label: Option<String>,
    pending_left: Option<u64>,
    skipped: Option<String>,
    log: Vec<String>,
}

fn schedule_view(st: &AppState) -> ScheduleView {
    let cfg = lock(&st.cfg).schedule.clone();
    let now = Local::now();
    let next = schedule_next_time(st, &cfg, now);
    let (pending_left, skipped, log) = {
        let rt = lock(&st.schedule);
        (rt.pending.map(|(_, at)| secs_until(at)), rt.skipped.clone(), rt.log.iter().rev().cloned().collect())
    };
    ScheduleView {
        enabled: cfg.enabled,
        at: schedule::clock(cfg.at),
        at_min: cfg.at,
        action: lid_action_name(&cfg.action),
        repeat: cfg.repeat.clone(),
        warn_s: cfg.warn_s,
        notify: cfg.notify,
        dry_run: cfg.dry_run,
        helper: tools::helper_installed(),
        next: next.map(schedule::key),
        next_label: next.map(|t| schedule::day_label(now, t)),
        pending_left,
        skipped,
        log,
    }
}

/// Plain-text state for a bug report (`schedule report`).
fn schedule_report(st: &AppState) -> String {
    let cfg = lock(&st.cfg).schedule.clone();
    let v = schedule_view(st);
    let mut t = format!(
        "Top Frame {} scheduled power report\nmacOS {}\npower helper installed: {}  current: {}\nenabled: {}  at: {}  action: {}  repeat: {}  warn: {} s  notify: {}  dry run: {}\nnext: {:?}  countdown: {:?} s  skipped: {:?}\n\nlog (newest first):\n",
        env!("CARGO_PKG_VERSION"),
        sysinfo::System::long_os_version().unwrap_or_default(),
        v.helper,
        tools::helper_current(),
        cfg.enabled,
        v.at,
        v.action,
        v.repeat,
        cfg.warn_s,
        cfg.notify,
        cfg.dry_run,
        v.next,
        v.pending_left,
        v.skipped
    );
    for l in v.log {
        t += &l;
        t.push('\n');
    }
    t
}

/// `topframe schedule …`: status, on/off, a time (and action/repeat), skip/cancel, warning, dry run.
fn schedule_cli(app: &AppHandle, st: &AppState, arg: &str) -> Result<Value, String> {
    let words: Vec<&str> = arg.split_whitespace().collect();
    match words.as_slice() {
        [] | ["status"] => to_json(schedule_view(st)),
        ["on"] => {
            schedule_set_enabled(app, true)?;
            to_json(schedule_view(st))
        }
        ["off"] => {
            schedule_set_enabled(app, false)?;
            to_json(schedule_view(st))
        }
        ["cancel"] => {
            schedule_user_cancel(st, "from the command line");
            to_json(schedule_view(st))
        }
        ["postpone"] => {
            schedule_postpone(app, schedule::POSTPONE_MIN)?;
            to_json(schedule_view(st))
        }
        ["postpone", n] => {
            let mins = n.parse::<i64>().ok().filter(|m| (1..=120).contains(m)).ok_or("postpone takes minutes, 1-120")?;
            schedule_postpone(app, mins)?;
            to_json(schedule_view(st))
        }
        ["skip"] => {
            schedule_set_skip(app, true)?;
            to_json(schedule_view(st))
        }
        ["unskip"] => {
            schedule_set_skip(app, false)?;
            to_json(schedule_view(st))
        }
        ["report"] => to_json(schedule_report(st)),
        ["settings"] => {
            ui::open_section(app, "schedule");
            to_json(schedule_view(st))
        }
        ["warn", n] => {
            let secs = n.parse::<u32>().map_err(|_| "warn takes seconds, 0-300")?;
            if secs > 300 {
                return Err("warn takes seconds, 0-300".into());
            }
            schedule_apply(app, |c| {
                c.warn_s = secs;
                Ok(())
            })?;
            to_json(schedule_view(st))
        }
        ["dry", v] => {
            let on = match *v {
                "on" | "true" | "yes" | "1" => true,
                "off" | "false" | "no" | "0" => false,
                // Never read a typo as "off": the next run would be real.
                _ => return Err("use: topframe schedule dry on|off".into()),
            };
            schedule_apply(app, |c| {
                c.dry_run = on;
                Ok(())
            })?;
            to_json(schedule_view(st))
        }
        [time, rest @ ..] => {
            let at = schedule::parse_clock(time).ok_or("use a 24-hour time like 23:30")?;
            let (mut action, mut repeat) = (None, None);
            for w in rest {
                match *w {
                    "poweroff" | "shutdown" | "shut" | "off" => action = Some("poweroff"),
                    "reboot" | "restart" => action = Some("reboot"),
                    "daily" | "weekdays" | "weekends" | "once" => repeat = Some(*w),
                    _ => return Err("use: topframe schedule HH:MM [poweroff|reboot] [daily|weekdays|weekends|once]".into()),
                }
            }
            schedule_apply(app, |c| {
                c.at = at;
                if let Some(a) = action {
                    c.action = a.into();
                }
                if let Some(r) = repeat {
                    c.repeat = r.into();
                }
                c.enabled = true;
                Ok(())
            })?;
            to_json(schedule_view(st))
        }
    }
}

/// Starts (or restarts) a session: `secs` of `None` runs until stopped.
fn awake_start(app: &AppHandle, secs: Option<u64>, by_trigger: bool) {
    let display = lock(&app.state::<AppState>().cfg).awake.display;
    awake_start_with(app, secs, by_trigger, display);
}

/// Starts the process that keeps the Mac awake, and only then ends the one before it, so the Mac
/// cannot sleep in between. When the new one does not start, the old one goes on.
fn awake_hold(st: &AppState, secs: Option<u64>, display: bool) -> Result<(), String> {
    let child = tools::keep_awake(display, secs).map_err(|e| e.to_string())?;
    let old = lock(&st.awake).replace(child);
    if let Some(mut old) = old {
        let _ = old.kill();
        let _ = old.wait();
    }
    Ok(())
}

/// `display`: also keep the screen on. Background work (an agent, a download) lets it sleep.
fn awake_start_with(app: &AppHandle, secs: Option<u64>, by_trigger: bool, display: bool) {
    awake_begin(app, secs, by_trigger, display, false);
}

fn awake_begin(app: &AppHandle, secs: Option<u64>, by_trigger: bool, display: bool, from_link: bool) {
    let st = app.state::<AppState>();
    let notify = lock(&st.cfg).awake.notify;
    if let Err(e) = awake_hold(&st, secs, display) {
        {
            let mut rt = lock(&st.awake_rt);
            // A trigger that could not start stays blocked until its condition clears, not retried each tick.
            rt.blocked |= by_trigger;
            rt.start_error = Some(e.clone());
        }
        alerts::notify("Keep awake could not start", &e);
        sync_awake_menu(&st);
        st.wake();
        return;
    }
    {
        let mut rt = lock(&st.awake_rt);
        if !rt.active {
            rt.sessions += 1;
            rt.started = Some(Instant::now());
        }
        rt.active = true;
        rt.by_trigger = by_trigger;
        rt.from_link = from_link;
        rt.display = display;
        rt.end = secs.map(|s| Instant::now() + Duration::from_secs(s));
        if !by_trigger {
            rt.blocked = false;
            rt.blocked_by_battery = false;
        }
        rt.start_error = None;
        rt.lid_refused = false;
    }
    sync_nosleep(app);
    sync_closed_lid_awake(&st);
    if notify {
        alerts::notify("Keeping your Mac awake", &secs.map_or("Until you stop it.".to_string(), |s| format!("For {}.", span(s))));
    }
    sync_awake_menu(&st);
    st.wake();
}

/// Bookkeeping when a session is over, however it ended.
fn awake_finish(st: &AppState, why: &str) {
    let notify = lock(&st.cfg).awake.notify;
    let finished = {
        let mut rt = lock(&st.awake_rt);
        if !rt.active {
            return;
        }
        let reason = if rt.by_trigger { std::mem::take(&mut rt.why) } else { "Manual".to_string() };
        rt.active = false;
        rt.by_trigger = false;
        rt.end = None;
        let started = rt.started.take();
        if let Some(t) = started {
            rt.total_secs += t.elapsed().as_secs();
        }
        started.map(|t| (t, reason))
    };
    if let Some((started, reason)) = finished {
        let (end, secs) = (history::unix_now(), started.elapsed().as_secs());
        let mut log = lock(&st.awake_log);
        log.add(history::AwakeSession { start: end.saturating_sub(secs), end, secs, reason, ended: why.to_string() });
        let _ = log.save(&st.data_dir.join("keep-awake-log.json"));
    }
    sync_closed_lid_awake(st);
    if notify {
        alerts::notify("Awake session ended", why);
    }
    sync_awake_menu(st);
    st.wake();
}

/// "Add time" in the keep-awake menu: a timed session gets `extend_minutes` more. The new process
/// starts before the old one is stopped (see `awake_start_with`), and a trigger session stays one.
fn awake_extend(app: &AppHandle) {
    let st = app.state::<AppState>();
    if !awake_on(&st) {
        alerts::notify("Keep awake", "Nothing to extend: keep-awake is not running.");
        return;
    }
    let (end, by_trigger) = {
        let rt = lock(&st.awake_rt);
        (rt.end, rt.by_trigger)
    };
    let Some(end) = end else {
        alerts::notify("Keep awake", "This session runs until you stop it, so there is no time to add.");
        return;
    };
    let (add, display) = {
        let c = lock(&st.cfg);
        (u64::from(c.awake.extend_minutes) * 60, c.awake.display)
    };
    awake_start_with(app, Some(secs_until(end) + add), by_trigger, display);
}

/// Whether notices are muted at unix second `now`: a mute set from the menu lasts until `until`.
fn muted_at(until: u64, now: u64) -> bool {
    now < until
}

fn mute_for(app: &AppHandle, mins: u64) {
    let st = app.state::<AppState>();
    st.mute_until.store(history::unix_now() + mins * 60, Relaxed);
    sync_mute_menu(&st);
    st.wake();
}

fn mute_cancel(app: &AppHandle) {
    let st = app.state::<AppState>();
    st.mute_until.store(0, Relaxed);
    sync_mute_menu(&st);
    st.wake();
}

/// The mute submenu's title: "Muted until 15:40" while a mute runs, back to "Mute notices" once it ends.
fn sync_mute_menu(st: &AppState) {
    let Some(m) = st.menu.get() else { return };
    let until = st.mute_until.load(Relaxed);
    let text = if muted_at(until, history::unix_now()) {
        let end = DateTime::<Local>::from(UNIX_EPOCH + Duration::from_secs(until));
        format!("Muted until {}", end.format("%H:%M"))
    } else {
        "Mute notices".to_string()
    };
    if menu_changed(&m.mute_text, &text, false) {
        let _ = m.mute_menu.set_text(&text);
    }
}

/// Kills the session and books it as over. `block`: triggers stay quiet until their condition
/// clears (`Some(true)`: the battery limit did it, so the charger lifts it too).
fn awake_end(st: &AppState, why: &str, block: Option<bool>) {
    awake_kill(st);
    if let Some(by_battery) = block {
        let mut rt = lock(&st.awake_rt);
        rt.blocked = true;
        rt.blocked_by_battery = by_battery;
    }
    awake_finish(st, why);
}

fn awake_stop(app: &AppHandle) {
    let st = app.state::<AppState>();
    // Also after a session started by hand: a trigger that holds would start the next one at once.
    awake_end(&st, "You stopped it.", Some(false));
    sync_nosleep(app);
}

/// Menu bar cup, ⌥⌘A: starts a session (default length) or stops the running one.
pub fn awake_toggle(app: &AppHandle) {
    let on = awake_on(&app.state::<AppState>());
    awake_set(app, !on);
}

/// Whether power bank mode is on.
pub(crate) fn powerbank_on(st: &AppState) -> bool {
    st.powerbank.load(Relaxed)
}

/// Power bank mode: carry the sleeping Mac in a bag and charge a phone from it. The mode keeps
/// the Mac awake with the lid shut (the USB ports stay powered), lets the screen sleep, and stops
/// itself before the battery is drained. Everything it changed is put back when it stops.
pub fn powerbank_set(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    if on == powerbank_on(&st) {
        return;
    }
    let opts = lock(&st.cfg).powerbank.clone();
    if on {
        st.powerbank.store(true, Relaxed);
        lock(&st.mode_effects).clear();
        let _ = app.run_on_main_thread(modes::unhide_others);
        // The mode leaves the saved settings alone: the lid-closed keep-awake comes from
        // `want_nosleep`, the screen-off from the session's display flag, and the battery floor
        // from `awake_tick`. So a restart in the middle puts nothing back the wrong way.
        let prev = PowerbankPrev { low_power: tools::low_power_state(), set_low_power: opts.low_power };
        // While the Mac charges in a bag its only job is watching the battery: stop the network
        // probes and icon scans, and close Top Frame's own windows so WebKit adds no heat.
        // The settings in their own statement: `restart_ping` locks more, so none may still be held.
        let cfg = lock(&st.cfg).clone();
        restart_ping(&st, &cfg);
        ui::close_all(app);
        awake_start_with(app, None, false, false); // open-ended session, screen may sleep
        *lock(&st.powerbank_prev) = Some(prev);
        if opts.low_power {
            let _ = tools::set_low_power(true); // slower clocks, less background work, less heat
        }
        if opts.screen_off {
            let _ = tools::power_now("display");
        }
        if opts.notify {
            let body = if opts.min_battery == 0 {
                "Keeping the Mac awake for charging. It stays on until you stop it.".to_string()
            } else {
                format!("Keeping the Mac awake for charging; it stops at {}% battery.", opts.min_battery)
            };
            alerts::notify("Power bank mode", &body);
        }
    } else {
        // End the session without the generic "awake session ended" wording.
        awake_kill(&st);
        {
            let mut rt = lock(&st.awake_rt);
            if let Some(t) = rt.started.take() {
                rt.total_secs += t.elapsed().as_secs();
            }
            rt.active = false;
            rt.by_trigger = false;
            rt.end = None;
        }
        // Put Low Power Mode back the way we found it (only when the mode turned it on).
        if let Some(prev) = lock(&st.powerbank_prev).take() {
            if prev.set_low_power {
                let _ = tools::set_low_power(prev.low_power.unwrap_or(false));
            }
        }
        st.powerbank.store(false, Relaxed);
        // Back to normal: network probes and icon watching resume on the next tick.
        let cfg = lock(&st.cfg).clone();
        restart_ping(&st, &cfg);
        // The lid is already shut, so no later close can fire the lid action. Leaving it armed
        // would keep the Mac awake (sleep disabled) until the battery is flat; let it sleep.
        if lid::closed() == Some(true) && lock(&st.lid).armed {
            lid_disarm(app, "power bank mode ended with the lid closed");
        }
        sync_nosleep(app);
        if opts.notify {
            alerts::notify("Power bank mode off", "The Mac sleeps normally again.");
        }
    }
    sync_awake_menu(&st);
    st.wake();
}

/// The plain on switch uses the default session length from the settings.
fn awake_set(app: &AppHandle, on: bool) {
    if on {
        awake_start(app, awake_default_secs(app), false);
    } else {
        awake_stop(app);
    }
}

/// The length of a session started without one; `None` runs until stopped.
fn awake_default_secs(app: &AppHandle) -> Option<u64> {
    let m = u64::from(lock(&app.state::<AppState>().cfg).awake.default_minutes);
    (m > 0).then_some(m * 60)
}

/// `topframe://awake`: the same as the command, but the session never asks for the password.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn awake_link(app: &AppHandle, arg: &str) -> Result<(), String> {
    let st = app.state::<AppState>();
    let secs = match awake_cmd(arg)? {
        AwakeCmd::Off => {
            awake_stop(app);
            return Ok(());
        }
        AwakeCmd::Toggle if awake_on(&st) => {
            awake_stop(app);
            return Ok(());
        }
        AwakeCmd::On | AwakeCmd::Toggle => awake_default_secs(app),
        AwakeCmd::Minutes(m) => Some(m * 60),
    };
    let display = lock(&st.cfg).awake.display;
    awake_begin(app, secs, false, display, true);
    Ok(())
}

fn agent_idle(a: &AwakeSettings) -> Duration {
    Duration::from_secs(u64::from(a.agent_idle_min) * 60)
}

/// The app and agent triggers from one process scan (no child processes), at most every 5 s.
/// Returns (an app from the list runs, an agent works, agents that just finished).
fn proc_triggers(st: &AppState, a: &AwakeSettings, record: bool, snap: &stats::Snapshot) -> (bool, bool, Vec<String>) {
    let idle = agent_idle(a);
    let mut rt = lock(&st.awake_rt);
    let observe = a.agents || record;
    if !observe {
        rt.agents = agents::Agents::default();
    }
    let mut finished = vec![];
    if (observe || !a.apps.is_empty()) && rt.scan_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
        rt.scan_at = Some(Instant::now());
        let table = agents::scan();
        rt.apps_seen = agents::any_named(&table, &a.apps);
        if observe {
            let observed = rt.agents.update(&table, &a.agent_names, idle);
            rt.agents.resources(snap.thermal, snap.gpu);
            if a.agents {
                finished = observed;
            }
        }
    }
    finished.sort();
    finished.dedup();
    (rt.apps_seen && !a.apps.is_empty(), a.agents && rt.agents.working(idle), finished)
}

fn join_names(v: &[String]) -> String {
    let mut v: Vec<String> = v.iter().map(|n| agents::label(n)).collect();
    v.dedup();
    match v.len() {
        0 => String::new(),
        1 => v.remove(0),
        _ => format!("{} and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

/// The CPU temperature that ends a session. In power bank mode the stricter of its own limit and
/// the general keep-awake limit wins: either may be there to protect a closed Mac in a bag.
fn temp_limit(powerbank: bool, awake: u32, powerbank_limit: u32) -> u32 {
    if !powerbank {
        return awake;
    }
    match (awake, powerbank_limit) {
        (0, pb) => pb,
        (aw, 0) => aw,
        (aw, pb) => aw.min(pb),
    }
}

/// The keep-awake schedule is on at `weekday` (0 = Monday) and `minute` after midnight. A window
/// that ends before it starts runs past midnight.
fn in_schedule(a: &AwakeSettings, weekday: u8, minute: u32) -> bool {
    if !a.schedule {
        return false;
    }
    let (from, to) = (a.schedule_from, a.schedule_to);
    if from <= to {
        a.schedule_days.contains(&weekday) && (from..to).contains(&minute)
    } else {
        // Overnight: the evening belongs to today, the early morning to yesterday's schedule.
        (minute >= from && a.schedule_days.contains(&weekday)) || (minute < to && a.schedule_days.contains(&((weekday + 6) % 7)))
    }
}

/// The VPN stat's exit location: looked up only while a tunnel is up and the module is shown.
#[derive(Default)]
struct VpnGeo {
    /// "City, CC".
    value: Option<String>,
    /// The public IP the lookup saw, which is the exit address while a tunnel carries the route.
    ip: Option<String>,
    /// The tunnel (interface + address) the cached value belongs to.
    tunnel: Option<String>,
    at: Option<Instant>,
    busy: bool,
    /// Bumped when the tunnel changes or ends, so a late reply for an earlier tunnel is ignored.
    gen: u64,
}

/// One lookup every 15 minutes while it can be seen; the value is dropped when the tunnel ends.
fn vpn_geo_tick(app: &AppHandle, st: &AppState, cfg: &Settings, s: &stats::Snapshot) {
    // `try_lock` throughout: the sampler must never wait for a lock a reply thread holds, or the
    // two wait on each other (the dashboard froze on exactly that in 2.4.0).
    // Demand-driven: the lookup only runs while the stat can actually be seen — the VPN module is
    // in the bar, or a dashboard/settings window is open (Astra F15).
    let seen = cfg.bar.iter().any(|b| b == "vpn") || st.ui_open.load(Relaxed) > 0;
    let key = s.vpn.as_ref().map(|(i, a)| format!("{i}|{a}"));
    if !cfg.vpn_geo || !seen || key.is_none() {
        if let Ok(mut g) = st.vpn_geo.try_lock() {
            if g.tunnel.is_some() || g.value.is_some() || g.ip.is_some() || g.at.is_some() || g.busy {
                g.gen += 1;
                g.tunnel = None;
                g.value = None;
                g.ip = None;
                g.at = None;
                g.busy = false;
            }
        }
        return;
    }
    let my_gen = {
        let Ok(mut g) = st.vpn_geo.try_lock() else { return };
        // A different tunnel (or a reconnect) invalidates the cached location and its cooldown: one
        // tunnel's exit must never be shown, or delay, another (Astra F17/F22).
        if g.tunnel != key {
            g.gen += 1;
            g.tunnel = key;
            g.value = None;
            g.ip = None;
            g.at = None;
            g.busy = false;
        }
        if g.busy || g.at.is_some_and(|t| t.elapsed() < Duration::from_secs(900)) {
            return;
        }
        g.busy = true;
        g.gen
    };
    let a = app.clone();
    thread::spawn(move || {
        let found = tools::vpn_location();
        let st = a.state::<AppState>();
        {
            let mut g = lock(&st.vpn_geo);
            if g.gen != my_gen {
                return; // an answer for a tunnel that is no longer up
            }
            g.value = found.as_ref().map(|(place, _)| place.clone());
            g.ip = found.and_then(|(_, ip)| ip);
            g.at = Some(Instant::now());
            g.busy = false;
        }
        st.wake();
    });
}

/// Reads the personal modules (Next meeting, Reminders, Focus) on a background thread, about once a
/// minute and only while one of them is on the bar. `try_lock` throughout so the sampler never waits
/// on a lock a reply thread holds.
fn personal_tick(app: &AppHandle, st: &AppState, cfg: &Settings) {
    let on = |m: &str| cfg.bar.iter().any(|b| b == m);
    let (meeting, reminders, focus) = (on("meeting"), on("reminders"), on("focus"));
    if !(meeting || reminders || focus) {
        if let Ok(mut c) = st.personal.try_lock() {
            c.view = personal::View::default();
            c.at = None;
        }
        return;
    }
    {
        let Ok(mut c) = st.personal.try_lock() else { return };
        if !c.due(true, Instant::now()) {
            return;
        }
        c.busy = true;
    }
    let a = app.clone();
    thread::spawn(move || {
        let (now, _start, day_end) = personal::day_bounds();
        // EventKit wants the caller to drain its autoreleased objects; the read never blocks the
        // sampler, and the run loop inside `read_reminders` is bounded by `READ_TIMEOUT`.
        let view = crate::platform::proc::autorelease(|| personal::read(meeting, reminders, focus, now, day_end));
        let st = a.state::<AppState>();
        {
            let mut c = lock(&st.personal);
            c.view = view;
            c.at = Some(Instant::now());
            c.busy = false;
        }
        st.wake();
    });
}

/// Whether something last done at `at` (unix seconds, 0 = never) is due again. The wall clock, because
/// `Instant` stands still while the Mac sleeps: a reading from the evening is old in the morning.
fn due_again(at: u64, every_s: u64, now: u64) -> bool {
    at == 0 || now < at || now - at >= every_s
}

/// Weather and air quality: the last good readings, when they were last attempted (which paces
/// the refresh), and whether a fetch is in flight. A failed refresh keeps the previous reading.
#[derive(Default)]
struct WeatherRt {
    /// The place these are for; empty while the module is off the bar or no place is set.
    place: String,
    reading: Option<weather::Reading>,
    air: Option<weather::AirQuality>,
    /// Unix time of the last forecast attempt; 0 = never.
    at: u64,
    air_at: u64,
    busy: bool,
    air_busy: bool,
    /// Why the last forecast attempt failed, for the popover.
    error: Option<String>,
    air_error: Option<String>,
}

/// After a failed look (often just the network not being up yet), the next one comes this soon.
const WEATHER_RETRY_S: u64 = 120;

impl WeatherRt {
    /// Follows the settings and says which of (forecast, air quality) to fetch now. Another place, or
    /// none, drops everything about the old one, its clocks included.
    fn plan(&mut self, place: &str, w: &crate::settings::WeatherSettings, now: u64) -> (bool, bool) {
        if self.place != place {
            *self = Self { place: place.to_string(), ..Self::default() };
        }
        if place.is_empty() {
            return (false, false);
        }
        if !w.air_quality {
            (self.air, self.air_error, self.air_at) = (None, None, 0);
        }
        let every = |minutes: u32, failed: bool| if failed { WEATHER_RETRY_S } else { u64::from(minutes) * 60 };
        let due = !self.busy && due_again(self.at, every(w.refresh_min, self.error.is_some()), now);
        let air_due = w.air_quality && !self.air_busy && due_again(self.air_at, every(w.air_refresh_min, self.air_error.is_some()), now);
        self.busy |= due;
        self.air_busy |= air_due;
        (due, air_due)
    }
}

/// Time Machine's last reading and when it was attempted.
#[derive(Default)]
struct TmRt {
    reading: Option<timemachine::Reading>,
    /// Unix time of the last look, and of the last one that also asked for the newest backup; 0 = never.
    at: u64,
    full_at: u64,
    busy: bool,
}

/// The VPN module's service list and the connected session's tunnel numbers, refreshed off-thread.
#[derive(Default)]
struct VpnDetailRt {
    list: Vec<vpn::Entry>,
    session: Option<vpn::Session>,
    /// Bytes (received, sent) on the tunnel interface.
    bytes: Option<(u64, u64)>,
    at: Option<Instant>,
    busy: bool,
}

/// Weather and (when switched on) air quality, fetched off the sampler thread while the module is
/// in the bar. A disabled module, or one with no location, makes no request at all.
fn weather_tick(app: &AppHandle, st: &AppState, cfg: &Settings) {
    let on = cfg.on_bar("weather");
    // Off the bar means off: no thread, no request, nothing kept.
    let place = if on { cfg.weather.location.trim() } else { "" };
    let now = history::unix_now();
    let (due, air_due) = {
        let Ok(mut rt) = st.weather.try_lock() else { return };
        let due = rt.plan(place, &cfg.weather, now);
        if on && place.is_empty() && rt.error.is_none() {
            rt.error = Some("set a location".into());
        }
        due
    };
    if !due && !air_due {
        return;
    }
    let (a, place) = (app.clone(), place.to_string());
    thread::spawn(move || {
        let st = a.state::<AppState>();
        let spot = weather::resolve(&place);
        let (forecast, air) = match &spot {
            Ok(spot) => {
                (due.then(|| weather::forecast(spot, now)).transpose(), air_due.then(|| weather::air_quality(spot, now)).transpose())
            }
            Err(e) => (Err(e.clone()), Err(e.clone())),
        };
        {
            let mut rt = lock(&st.weather);
            if rt.place != place {
                return; // another place was picked meanwhile: this is the old one's weather
            }
            // The attempt clock moves on every try (success or not) so a failure backs off instead
            // of retrying on the next tick.
            if due {
                rt.at = history::unix_now();
                rt.error = None;
                match forecast {
                    Ok(Some(r)) => rt.reading = Some(r),
                    Ok(None) => {}
                    Err(e) => rt.error = Some(e),
                }
                rt.busy = false;
            }
            if air_due {
                rt.air_at = history::unix_now();
                rt.air_error = None;
                match air {
                    Ok(Some(aq)) => rt.air = Some(aq),
                    Ok(None) => {}
                    Err(e) => rt.air_error = Some(e),
                }
                rt.air_busy = false;
            }
        }
        st.wake();
    });
}

/// Time Machine, read off-thread while the module is in the bar. Runs every few seconds while a
/// backup is in progress, otherwise every few minutes.
fn tm_tick(app: &AppHandle, st: &AppState, cfg: &Settings) {
    let now = history::unix_now();
    let prev = {
        let Ok(mut rt) = st.tm.try_lock() else { return };
        if !cfg.on_bar("timemachine") {
            (rt.reading, rt.at) = (None, 0);
            return;
        }
        let every = timemachine::poll_every(rt.reading.as_ref().is_some_and(|r| r.running));
        if rt.busy || !due_again(rt.at, every.as_secs(), now) {
            return;
        }
        rt.busy = true;
        rt.reading.clone().filter(|_| !due_again(rt.full_at, timemachine::FULL_EVERY_S, now))
    };
    let a = app.clone();
    thread::spawn(move || {
        let (mut reading, full) = timemachine::read(prev.as_ref());
        let st = a.state::<AppState>();
        {
            let mut rt = lock(&st.tm);
            timemachine::keep_last(&mut reading, rt.reading.as_ref());
            rt.reading = Some(reading);
            rt.at = history::unix_now();
            if full {
                rt.full_at = rt.at;
            }
            rt.busy = false;
        }
        st.wake();
    });
}

/// The VPN module's detail: the configured services (always), and the connected session with its
/// tunnel bytes (while one is up). Read off-thread while the module is in the bar.
fn vpn_detail_tick(app: &AppHandle, st: &AppState, cfg: &Settings, s: &stats::Snapshot) {
    if !cfg.on_bar("vpn") {
        if let Ok(mut rt) = st.vpn_detail.try_lock() {
            rt.list.clear();
            rt.session = None;
            rt.bytes = None;
            rt.at = None;
        }
        return;
    }
    let due = {
        let Ok(rt) = st.vpn_detail.try_lock() else { return };
        !rt.busy && rt.at.is_none_or(|t| t.elapsed() >= Duration::from_secs(10))
    };
    if !due {
        return;
    }
    {
        let Ok(mut rt) = st.vpn_detail.try_lock() else { return };
        rt.busy = true;
    }
    let has_tunnel = s.vpn.is_some();
    let a = app.clone();
    thread::spawn(move || {
        let list = vpn::list();
        let session = list.iter().find(|e| e.connected && e.enabled).and_then(|e| vpn::session_for(&e.name));
        let bytes = has_tunnel.then(|| session.as_ref().and_then(|s| s.interface.as_deref()).and_then(vpn::interface_bytes)).flatten();
        let st = a.state::<AppState>();
        {
            let mut rt = lock(&st.vpn_detail);
            rt.list = list;
            rt.session = session;
            rt.bytes = bytes;
            rt.at = Some(Instant::now());
            rt.busy = false;
        }
        st.wake();
    });
}

/// Whether the Bluetooth-device trigger holds: on while a picked device is connected, and for
/// `grace` after the last tick that saw one. `seen` keeps that time between ticks.
fn bt_device_hold(seen: &mut Option<Instant>, connected: bool, now: Instant, grace: Duration) -> bool {
    if connected {
        *seen = Some(now);
    }
    seen.is_some_and(|t| now.saturating_duration_since(t) < grace)
}

/// Whether a full-screen app is frontmost, read at most every three seconds (the tick runs more often).
fn fullscreen_now(st: &AppState) -> bool {
    let mut rt = lock(&st.awake_rt);
    if rt.fullscreen_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
        rt.fullscreen_at = Some(Instant::now());
        rt.fullscreen = mouse::fullscreen_frontmost();
    }
    rt.fullscreen
}

/// Names of the connected Bluetooth devices, HID peripherals and audio accessories alike.
fn bt_connected_names() -> Vec<String> {
    let mut names: Vec<String> =
        iokit::bluetooth().into_iter().map(|d| d.name).chain(iokit::accessories().into_iter().map(|a| a.name)).collect();
    names.sort();
    names.dedup();
    names
}

/// Once per sampler tick: sessions that ran out, the battery and heat limits and the triggers.
fn awake_tick(app: &AppHandle, st: &AppState, cfg: &Settings, snap: &stats::Snapshot, timer_on: bool, privacy: (bool, bool)) {
    // The mode's session ended on its own (the battery floor was reached, or the app was told to
    // stop): leave the mode too, putting the changed settings back.
    // `powerbank_prev` is set once the mode has started its session: before that there is none to miss.
    if powerbank_on(st) && lock(&st.powerbank_prev).is_some() && !awake_on(st) {
        powerbank_set(app, false);
    }
    let a = &cfg.awake;
    if lock(&st.awake_rt).active && !awake_on(st) {
        let timed_out = {
            let mut rt = lock(&st.awake_rt);
            let timed_out = reached_deadline(Instant::now(), rt.end);
            // The holder gave up right after a trigger started it (`systemd-inhibit` without logind):
            // it would only do so again on every tick, so wait until the trigger clears.
            rt.blocked |= !timed_out && rt.by_trigger && rt.started.is_some_and(|t| t.elapsed() < Duration::from_secs(10));
            timed_out
        };
        awake_finish(st, if timed_out { "The time is up." } else { "The keep-awake process stopped." });
        if timed_out && a.end_action != "none" {
            let _ = tools::power_now(&a.end_action);
        }
    }
    let batt = snap.battery.as_ref();
    // In power bank mode the battery floor comes from the mode, not the keep-awake settings.
    let floor = if powerbank_on(st) { cfg.powerbank.min_battery } else { a.low_battery };
    if floor > 0 && awake_on(st) && batt.is_some_and(|b| !b.plugged && b.percent <= floor as f32) {
        awake_end(st, "The battery is low.", Some(true));
    }
    let max_temp = temp_limit(powerbank_on(st), a.max_temp_c, cfg.powerbank.max_temp_c);
    if max_temp > 0 && awake_on(st) && snap.cpu_temp.is_some_and(|t| t >= max_temp as f32) {
        awake_end(st, "The Mac got too hot.", Some(false));
    }
    // These modes start nothing on their own. A session started by hand still ends on time and at its limits.
    if !powerbank_on(st) && matches!(active_mode(st), Some(modes::Mode::BatterySaver | modes::Mode::Cooldown)) {
        return;
    }
    // Power bank mode keeps awake on its own: no process scans, no agent bookkeeping.
    let (apps_on, agents_on, finished) =
        if powerbank_on(st) { (false, false, Vec::new()) } else { proc_triggers(st, a, cfg.agent_history, snap) };
    let net_on = a.net_kbps > 0 && {
        let mut rt = lock(&st.awake_rt);
        if snap.net_down + snap.net_up >= f64::from(a.net_kbps) * 1000.0 {
            rt.net_busy_at = Some(Instant::now());
        }
        // Held for a minute: a download pauses between files and chunks.
        rt.net_busy_at.is_some_and(|t| t.elapsed() < Duration::from_secs(60))
    };
    let working = {
        let rt = lock(&st.awake_rt);
        let mut names: Vec<String> = rt.agents.view(agent_idle(a)).into_iter().filter(|v| v.working).map(|v| v.name).collect();
        names.sort();
        names.dedup();
        let verb = if names.len() > 1 { "are" } else { "is" };
        format!("{} {verb}", names.join(", "))
    };
    let ssid = snap.wifi.as_ref().and_then(|w| w.ssid.as_deref());
    let bt_on = !a.bluetooth_devices.is_empty() && {
        let connected = bt_connected_names().iter().any(|n| a.bluetooth_devices.contains(n));
        bt_device_hold(&mut lock(&st.awake_rt).bt_seen_at, connected, Instant::now(), Duration::from_secs(60))
    };
    let calls_ok = crate::platform::unsupported_action("trigger:calls").is_none();
    let audio_ok = crate::platform::unsupported_action("trigger:audio").is_none();
    // Every trigger with the reason the dashboard shows; the first true one names the session.
    let fg = [
        (a.timer && timer_on, "The timer runs".to_string()),
        (a.on_power && batt.is_some_and(|b| b.plugged), "On the power adapter".to_string()),
        (
            a.battery_above > 0 && batt.is_some_and(|b| b.percent >= a.battery_above as f32),
            format!("Battery at {}% or more", a.battery_above),
        ),
        (a.cpu_above > 0 && snap.cpu >= a.cpu_above as f32, format!("CPU at {}% or more", a.cpu_above)),
        (ssid.is_some_and(|s| a.wifi.iter().any(|n| n == s)), format!("On Wi-Fi {}", ssid.unwrap_or(""))),
        (apps_on, "An app from your list runs".to_string()),
        (a.external_display && lid::external_displays() > 0, "An external display is connected".to_string()),
        (bt_on, "A chosen Bluetooth device is connected".to_string()),
        (a.fullscreen && fullscreen_now(st), "A full-screen app is in front".to_string()),
        // Off where the readers are missing: the trigger reports unsupported instead of never firing.
        (a.calls && calls_ok && (privacy.0 || privacy.1), "A call is on (camera or microphone in use)".to_string()),
        (a.audio && audio_ok && system::audio_playing(), "Audio is playing".to_string()),
        (a.backup && system::backup_running(), "A Time Machine backup is running".to_string()),
        (
            {
                use chrono::{Datelike, Timelike};
                let now = chrono::Local::now();
                in_schedule(a, now.weekday().num_days_from_monday() as u8, now.hour() * 60 + now.minute())
            },
            "Scheduled hours".to_string(),
        ),
    ];
    // Background work: the Mac must stay up, the screen may sleep.
    let bg = [(agents_on, format!("{working} working")), (net_on, "A download or upload is running".to_string())];
    let want = fg.iter().chain(&bg).any(|(on, _)| *on);
    let only_bg = !fg.iter().any(|(on, _)| *on);
    let display = a.display && !only_bg;
    {
        let mut rt = lock(&st.awake_rt);
        match fg.iter().chain(&bg).find(|(on, _)| *on) {
            Some((_, why)) => rt.why.clone_from(why),
            // The trigger just ended: its session is still to be written to the log under this name.
            None if rt.active && rt.by_trigger => {}
            None => rt.why.clear(),
        }
    }
    let done = (!finished.is_empty()).then(|| format!("{} finished.", join_names(&finished)));
    let (blocked, by_trigger) = {
        let mut rt = lock(&st.awake_rt);
        // A manual stop holds until the triggers clear; the low-battery stop also ends on the charger.
        if !want || rt.blocked_by_battery && batt.is_some_and(|b| b.plugged) {
            rt.blocked = false;
            rt.blocked_by_battery = false;
            rt.start_error = None;
        }
        (rt.blocked, rt.by_trigger)
    };
    let on = awake_on(st);
    // Never start a new session that the safety limits would immediately stop: below the battery
    // floor (on battery) or at/above the heat limit (Astra A1 F48).
    let unsafe_start = floor > 0 && batt.is_some_and(|b| !b.plugged && b.percent <= floor as f32)
        || max_temp > 0 && snap.cpu_temp.is_some_and(|t| t >= max_temp as f32);
    if want && !on && !blocked && !unsafe_start {
        awake_start_with(app, None, true, display);
    } else if want && on && by_trigger && lock(&st.awake_rt).display != display {
        // A call joined a download (or outlived it): the same session, now with the screen kept on (or not).
        if awake_hold(st, None, display).is_ok() {
            lock(&st.awake_rt).display = display;
            sync_closed_lid_awake(st);
        }
    } else if !want && on && by_trigger {
        match &done {
            Some(d) => {
                awake_end(st, &format!("{d} Your Mac can sleep again."), None);
                if a.agent_end_action != "none" {
                    let _ = tools::power_now(&a.agent_end_action);
                }
            }
            None => awake_end(st, "The trigger ended.", None),
        }
        return;
    }
    // The session goes on (another trigger, or one you started): still say the agent is done.
    if let Some(d) = done.filter(|_| a.notify) {
        let why = lock(&st.awake_rt).why.clone();
        let body = if awake_on(st) && !why.is_empty() { format!("Still awake: {why}.") } else { "Done.".to_string() };
        alerts::notify(&d, &body);
    }
}

// ------------------------------------------------------------------ sampler

/// Switches DNS back to the default while a captive portal is up, and restores it afterwards.
/// Both steps ask for the administrator password, which is why the option is off by default.
fn dns_revert(st: &AppState, prev: &str, now: &str) {
    let apply = |label: String| {
        thread::spawn(move || {
            let _ = match label.strip_prefix("custom:") {
                Some(servers) => dns::set_custom(servers),
                None => dns::set(&label),
            };
        });
    };
    if prev != "portal" && now == "portal" {
        if let Some(applied) = lock(&st.dns_applied).clone().filter(|p| p != "default") {
            *lock(&st.dns_restore) = Some(applied);
            apply("default".into());
        }
    } else if now == "ok" {
        // Also after portal -> offline -> ok (the probe often fails while you sign in).
        if let Some(restore) = lock(&st.dns_restore).take() {
            apply(restore);
        }
    }
}

#[derive(Default)]
struct ModeEffects {
    active: Option<modes::Mode>,
    previous_low_power: Option<bool>,
    display: Option<Child>,
    /// When it ends, and whether a link started it.
    resume_awake: Option<(Option<Instant>, bool)>,
}

impl ModeEffects {
    fn clear(&mut self) {
        self.active = None;
        if let Some(mut child) = self.display.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(previous) = self.previous_low_power.take() {
            let _ = tools::set_low_power(previous);
        }
    }
}

fn active_mode(st: &AppState) -> Option<modes::Mode> {
    let armed = lock(&st.lid).armed;
    lock(&st.modes).effective(powerbank_on(st), armed)
}

/// The settings with the selected display layout, the folder-only apps and the active mode
/// applied. Every difference is a deep clone of `Settings`, so `mode_cfg` caches the answer.
fn derive_cfg(base: &Arc<Settings>, layout: &str, display: &str, mode: Option<modes::Mode>) -> Arc<Settings> {
    let mut cfg = Arc::clone(base);
    if let Some(snapshot) = cfg.layouts.snapshots.get(layout).cloned() {
        snapshot.apply(Arc::make_mut(&mut cfg));
    }
    // Per-display items (#265) win over a layout snapshot: the display you are on is the specific
    // rule. Cloned out first, since `Arc::make_mut` needs `cfg` mutably.
    let per_display = (!display.is_empty() && !cfg.bar_displays.is_empty()).then(|| bar::display_bar(&cfg, display).to_vec());
    if let Some(bar) = per_display {
        Arc::make_mut(&mut cfg).bar = bar;
    }
    if cfg.hide.enabled && cfg.layouts.folders.iter().any(|folder| !folder.apps.is_empty()) {
        let cfg = Arc::make_mut(&mut cfg);
        for bundle in cfg.layouts.folders.iter().flat_map(|f| &f.apps) {
            if !cfg.hide.visible.contains(bundle) && !cfg.hide.always_hidden.contains(bundle) {
                cfg.hide.always_hidden.push(bundle.clone());
            }
        }
    }
    if let Some(mode) = mode {
        mode.overlay(Arc::make_mut(&mut cfg));
    }
    cfg
}

/// `derive_cfg` memoised on the inputs it reads: the base settings, the layout in use, the display
/// and the active mode. The sampler calls this on every tick (and `effective_cfg` on
/// every hide, hotkey and popover command), so without the cache each answer cost a full deep
/// clone of `Settings` even when nothing about it could have changed since last tick.
fn mode_cfg(st: &AppState, cfg: Arc<Settings>) -> Arc<Settings> {
    let (layout, mode) = (layout_in_use(st, &cfg).0, active_mode(st));
    // Only a per-display rule needs the active display; otherwise reading it every tick is waste.
    let display = if cfg.bar_displays.is_empty() { String::new() } else { lock(&st.display).clone() };
    if let Some(hit) = lock(&st.derived_cfg)
        .as_ref()
        .filter(|d| d.layout == layout && d.mode == mode && d.display == display && Arc::ptr_eq(&d.base, &cfg))
    {
        return Arc::clone(&hit.cfg);
    }
    let out = derive_cfg(&cfg, &layout, &display, mode);
    *lock(&st.derived_cfg) = Some(DerivedCfg { base: cfg, layout, display, mode, cfg: Arc::clone(&out) });
    out
}

/// The layout snapshot in use (empty: the saved settings) and who picked it, see `Layouts::pick`.
fn layout_in_use(st: &AppState, cfg: &Settings) -> (String, &'static str) {
    let rt = lock(&st.when);
    let (name, by) = cfg.layouts.pick(rt.by_hand.as_deref(), rt.auto(), st.external_layout.load(Relaxed));
    (name.to_string(), by)
}

fn monitor_cost(st: &AppState, mode: Option<modes::Mode>) -> modes::Cost {
    let selected = mode.map_or(modes::Cost::Normal, modes::Mode::cost);
    if st.metered.load(Relaxed) {
        selected.max(modes::Cost::Reduced)
    } else {
        selected
    }
}

fn mode_action(st: &AppState, name: &str) -> Result<Value, String> {
    if name == "list" {
        return to_json(modes::Mode::ALL);
    }
    if !matches!(name, "" | "status") {
        let mut rt = lock(&st.modes);
        if matches!(name, "off" | "undo") {
            rt.manual = None;
            rt.undo();
        } else {
            rt.manual = Some(modes::Mode::parse(name).ok_or("unknown mode")?);
            rt.undo();
        }
        st.wake();
    }
    let effective = active_mode(st);
    let rt = lock(&st.modes);
    to_json(json!({
        "requested": rt.requested(), "effective": effective, "pending": rt.pending(), "automatic": rt.automatic(),
        "cost": if powerbank_on(st) { modes::Cost::Minimal } else { monitor_cost(st, effective) },
        "available": modes::Mode::ALL
    }))
}

/// The profile state plus the settings flag, for the UI and the command line. Blocking: a switch that
/// waits for the administrator dialog holds the state until the dialog is answered.
fn profile_json(st: &AppState) -> Result<Value, String> {
    let auto = lock(&st.cfg).profiles.auto;
    to_json(lock(&st.profiles).status(auto))
}

/// Applies `profile`, or puts everything back for `None`. Blocking for as long as the administrator
/// dialog is open; never call it on the main thread or an async worker.
fn profile_switch(st: &AppState, profile: Option<profiles::Profile>) -> profiles::Outcome {
    let outcome = {
        let mut rt = lock(&st.profiles);
        match profile {
            Some(p) => rt.select(&profiles::Os, p),
            None => rt.restore(&profiles::Os),
        }
    };
    st.wake();
    outcome
}

/// The next step of the profile hotkey: Performance, Silent, Battery, then Restore. Blocking.
fn profile_cycle(st: &AppState) {
    use profiles::Profile::{Battery, Performance, Silent};
    // A second press while the password dialog of the first is open does nothing.
    let Ok(rt) = st.profiles.try_lock() else { return };
    let next = match rt.manual {
        None => Some(Performance),
        Some(Performance) => Some(Silent),
        Some(Silent) => Some(Battery),
        Some(Battery) => None,
    };
    drop(rt);
    let complete = profile_switch(st, next).failed.is_empty();
    if let Some(profile) = next {
        alerts::notify("Top Frame profile", &format!("{} profile is on.", profile.label()));
    } else if complete {
        alerts::notify("Top Frame profile", "Off. Everything is back as it was.");
    }
}

fn sync_mode(app: &AppHandle, st: &AppState, cfg: &Settings) {
    let mut effects = lock(&st.mode_effects);
    let next = active_mode(st);
    if effects.active == next {
        return;
    }
    let previous = effects.active;
    // F39: tell subscribed webhooks which mode became effective (manual or automatic).
    {
        let name = |m: Option<modes::Mode>| m.map(|m| format!("{m:?}").to_lowercase());
        webhook::fire("mode", json!({"from": name(previous), "to": name(next)}));
    }
    let suspended = matches!(next, Some(modes::Mode::BatterySaver | modes::Mode::Cooldown));
    let restore_awake = if suspended { None } else { effects.resume_awake.take() };
    effects.clear();
    if let Some(mode) = next {
        effects.active = Some(mode);
        if let (Some(want), Some(previous)) = (mode.low_power(), tools::low_power_state()) {
            if want != previous && tools::set_low_power(want) {
                effects.previous_low_power = Some(previous);
            }
        }
        if matches!(mode, modes::Mode::Gaming | modes::Mode::Meeting) {
            effects.display = tools::keep_awake(true, None).ok();
        }
    }
    if suspended && awake_on(st) && !lock(&st.awake_rt).by_trigger {
        let rt = lock(&st.awake_rt);
        effects.resume_awake = Some((rt.end, rt.from_link));
    }
    drop(effects);
    if suspended && !powerbank_on(st) && awake_on(st) {
        awake_end(st, "The active mode pauses keep-awake.", None);
    } else if !powerbank_on(st) {
        let display = lock(&st.cfg).awake.display;
        match restore_awake {
            // A session started during the mode is the newer wish.
            _ if awake_on(st) => {}
            Some((None, link)) => awake_begin(app, None, false, display, link),
            Some((Some(end), link)) if end > Instant::now() => awake_begin(app, Some(secs_until(end).max(1)), false, display, link),
            _ => {}
        }
    }
    if next == Some(modes::Mode::Gaming) || previous == Some(modes::Mode::Gaming) {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            crate::platform::proc::autorelease(|| {
                if active_mode(&a.state::<AppState>()) == Some(modes::Mode::Gaming) {
                    modes::hide_others();
                } else {
                    modes::unhide_others();
                }
            })
        });
    }
    restart_ping(st, cfg);
    rebuild_bar(app);
    // Entering Meeting needs nothing more: `rebuild_bar` above puts the meeting bar in place once
    // Top Frame's items are placed.
    if previous == Some(modes::Mode::Meeting) && next != Some(modes::Mode::Meeting) && hide::supported() {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            crate::platform::proc::autorelease(|| {
                let st = a.state::<AppState>();
                let cfg = lock(&st.cfg).clone();
                if cfg.hide.enabled {
                    hide_after_placed(&a, hide::Mode::Hidden);
                } else {
                    hide::deactivate();
                }
            })
        });
    }
}

/// Clipboard history (F10). Its own thread: a slow change-count poll that exists only while the
/// setting is on. The sampler never waits on this. Called at start-up and after every settings save.
fn sync_clipboard(app: &AppHandle) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    let on = |a: &AppHandle| lock(&a.state::<AppState>().cfg).clipboard_enabled;
    // No change counter: this platform's clipboard is not read, so there is nothing to poll.
    if clipboard::change_count().is_none() || !on(app) || RUNNING.swap(true, Relaxed) {
        return;
    }
    let a = app.clone();
    let spawned = thread::Builder::new().name("bw-clipboard".into()).stack_size(256 << 10).spawn(move || {
        // Whatever is on the clipboard when the feature is switched on is the first entry.
        let mut last = None;
        while on(&a) {
            let st = a.state::<AppState>();
            let change = clipboard::change_count();
            if change != last {
                last = change;
                if let Some(reading) = clipboard::read() {
                    let remember = lock(&st.cfg).clipboard_remember_n as usize;
                    let _ = clipboard::record(&st.data_dir, remember, &reading);
                }
            }
            // Nobody copies anything while the display is asleep or the screen locked.
            thread::sleep(Duration::from_millis(if st.dark.load(Relaxed) { 5000 } else { 600 }));
        }
        RUNNING.store(false, Relaxed);
        // Switched on again between the last look and the line above.
        sync_clipboard(&a);
    });
    if spawned.is_err() {
        RUNNING.store(false, Relaxed);
    }
}

/// Seconds between ticks while the bar cannot be seen or monitoring is paused: short enough that the
/// bar is current right after unlocking.
const SLOW_TICK_S: u32 = 5;

fn spawn_sampler(app: AppHandle) {
    let a = app.clone();
    let handle = thread::Builder::new()
        .name("bw-sampler".into())
        .stack_size(1 << 20)
        .spawn(move || {
            let st = a.state::<AppState>();
            let usage_path = st.data_dir.join("usage.json");
            let mut sampler = stats::Sampler::new_with_checkpoint(&usage_path, Arc::clone(&st.usage_checkpoint));
            let mut recorder = dvr::Recorder::default();
            let mut bluetooth_at: Option<Instant> = None;
            let mut quota_at: Option<Instant> = None;
            let mut plan_told = plan::Told::at(&st.data_dir.join("plan-alerts.json"));
            // On a phone's hotspot or a metered Wi-Fi at the last tick, for the data plan.
            let mut on_metered = false;
            let mut recorded_procs: Option<stats::Procs> = None;
            let mut processes_at: Option<Instant> = None;
            let mut energy_at: Option<Instant> = None;
            let mut disk_health_date: Option<String> = None;
            let mut insight_day: Option<String> = None;
            let mut charge_at: Option<Instant> = None;
            // macOS's charge limit for the recorder (0 = unknown), read by a helper process on its own thread.
            let charge_seen = Arc::new(AtomicU8::new(0));
            let mut calib = calibration::Tracker::default();
            let mut calibrate_day: Option<String> = None;
            let mut pending_leaks = BTreeSet::new();
            let mut pending_quotas = Vec::new();
            // Each held notice keeps the time it was held, so a stale one is dropped when the gate opens.
            // The flag: its outcome is already in the alert history (so a mode block is logged once).
            let mut pending_alerts: Vec<(u64, alerts::Alert, bool)> = Vec::new();
            let mut pending_quota_date = String::new();
            let pending_ssd_wear = Arc::new(AtomicBool::new(false));
            let debug = std::env::var_os("TOPFRAME_DEBUG").is_some();
            let (mut n, mut prev_captive, mut trimmed, mut watched) = (0u32, String::new(), Instant::now(), Instant::now());
            let mut apps_watched = Instant::now();
            let mut displays_watched = Instant::now();
            let (mut locked, mut lock_checked) = (false, Instant::now());
            // Icons held back by hiding, and when they were last counted.
            let mut held: (usize, Option<Instant>) = (0, None);
            let mut clocks = (Instant::now(), SystemTime::now());
            loop {
                n += 1;
                let before = std::mem::replace(&mut clocks, (Instant::now(), SystemTime::now()));
                let woke = hide::slept(clocks.0 - before.0, clocks.1.duration_since(before.1).unwrap_or_default());
                if debug && n % 5 == 3 {
                    let b = a.clone();
                    let _ = a.run_on_main_thread(move || {
                        eprintln!("topframe status items:\n{}", bar::debug_rects(&lock(&b.state::<AppState>().bar)));
                    });
                }
                let base_cfg = lock(&st.cfg).clone();
                if base_cfg.layouts.has_rule() && n % 3 == 1 {
                    let external = lid::external_displays() > 0;
                    if st.external_layout.swap(external, Relaxed) != external {
                        rebuild_bar(&a); // also hides again, with the lists of the new layout
                    }
                }
                sync_mode(&a, &st, &base_cfg);
                sync_modes_menu(&st, false);
                let mode = active_mode(&st);
                let cost = monitor_cost(&st, mode);
                let cfg = mode_cfg(&st, base_cfg);
                let pending_mode = lock(&st.modes).pending().is_some();
                // A dashboard starting ahead of the click counts until it is ready, so its first page has every card.
                let ui = st.ui_open.load(Relaxed) > 0 || st.pop_hidden.load(Relaxed) && !st.pop_ready.load(Relaxed);
                // Display asleep or screen locked: nothing draws, the bar's own readings stop and the loop
                // slows down. Alerts, triggers and recording go on. A lock is looked for every 10 s, an
                // unlock on every tick.
                if locked || lock_checked.elapsed() >= Duration::from_secs(10) {
                    lock_checked = Instant::now();
                    locked = system::screen_locked();
                }
                let dark = !ui && (locked || system::display_asleep());
                if st.dark.swap(dark, Relaxed) && !dark || woke {
                    PLUGINS_WAKE.notify_one();
                }
                if woke {
                    // The next meeting is what an opened lid is looked at for.
                    lock(&st.personal).at = None;
                }
                let timer = timer_left(&st);
                let timer_running = lock(&st.timer).is_some();
                let mut on_battery = false;
                lid_tick(&a, &st);
                schedule_tick(&a, &st);
                if cfg.paused {
                    // Keep-awake keeps its own books while monitoring pauses: a timed session must
                    // still end (and run its end action) on time. A protected session (power bank,
                    // or keep awake with a battery floor or heat limit) gets a fresh minimal
                    // battery/temperature sample instead of judging safety by a stale snapshot
                    // (Astra A1 F5 / A2 F4).
                    let guarded = awake_on(&st) && (powerbank_on(&st) || cfg.awake.low_battery > 0 || cfg.awake.max_temp_c > 0);
                    let snap = if guarded {
                        let want = stats::Want { battery: true, temps: true, quiet: true, ..Default::default() };
                        let fresh = crate::platform::proc::autorelease(|| sampler.tick(&want));
                        *st.snap.write().unwrap_or_else(|e| e.into_inner()) = fresh.clone();
                        fresh
                    } else {
                        st.snapshot()
                    };
                    awake_tick(&a, &st, &cfg, &snap, timer_running, (false, false));
                    sync_awake_text(&st);
                    // What the tick may just have ended has to end here too: otherwise the Mac would stay
                    // awake with its lid closed until monitoring resumes.
                    sync_mute_menu(&st);
                    sync_nosleep(&a);
                    sync_closed_lid_awake(&st);
                    if !dark {
                        // The clock, timer and keep-awake items keep working; the rest reads `paused`.
                        let ctx = bar_ctx(&st, &cfg, history::unix_now(), timer, (false, false), held.0);
                        let view = lock(&st.ping).view();
                        refresh(&a, &st, &cfg, snap, view, ctx);
                    }
                } else {
                    // In power bank mode, read as little as possible: the battery (the safety
                    // floor still has to be watched) and nothing of the heavy detail.
                    let powerbank = powerbank_on(&st);
                    let quiet = powerbank || cost == modes::Cost::Minimal;
                    let now = history::unix_now();
                    // Timeline replay rides on the DVR's own recording (same files, same retention);
                    // either setting switched on is enough to keep gauge samples (#288).
                    let recording = cfg.dvr_enabled || cfg.timeline_enabled;
                    let dvr_due = recording && !quiet && recorder.due(now);
                    // The once-a-day battery-health row is independent of the full DVR (#266).
                    let battery_day_due = recorder.battery_day_due(now);
                    let bluetooth_due = !quiet
                        && cfg.alerts.enabled
                        && cfg.alerts.bluetooth_low
                        && bluetooth_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(30));
                    let has = |m: &str| !quiet && !dark && cfg.bar.iter().any(|b| b == m);
                    let chart = |m: &str| has(m) && matches!(bar::style_of(&cfg, m), "bars" | "line");
                    let aw = &cfg.awake;
                    // Enabled automation rules are consumers too: ask the sampler for what they
                    // measure, or a temp/disk/battery/SSID rule stops seeing fresh data once the
                    // dashboard closes (Astra A1 F9 / A2 F10).
                    let (rule_temps, rule_disk, rule_batt, rule_wifi, rule_gpu, rule_net) = {
                        let store = lock(&st.rules);
                        let (mut t, mut d, mut b, mut w, mut g, mut n) = (false, false, false, false, false, false);
                        for r in store.rules().iter().filter(|r| r.enabled) {
                            match r.metric.as_str() {
                                "temp" => t = true,
                                "disk" => d = true,
                                "battery" => b = true,
                                "gpu" => g = true,
                                "down" | "up" => n = true,
                                _ => {}
                            }
                            if !r.ssid.is_empty() {
                                w = true;
                            }
                            if r.on_ac.is_some() {
                                b = true;
                            }
                        }
                        (t, d, b, w, g, n)
                    };
                    let when = when::needs(&cfg, hide::supported());
                    let plan_metered = cfg.data_plan.gb > 0 && cfg.data_plan.only_metered;
                    let want = stats::Want {
                        plan: cfg.data_plan,
                        traffic: rule_net,
                        metered: on_metered,
                        charts: [chart("cpu"), chart("mem"), chart("gpu"), chart("net"), false],
                        quiet,
                        gpu: rule_gpu || has("gpu") || dvr_due || cfg.agent_history && cost == modes::Cost::Normal,
                        battery: quiet
                            || cfg.dvr_enabled
                            || cfg.timeline_enabled
                            || cfg.hot_pack_hold
                            || !cfg.full_by.is_empty()
                            || cfg.mode_auto.battery
                            || cfg.alerts.enabled && cfg.alerts.battery_low > 0
                            || has("batt")
                            || cfg!(not(target_os = "macos")) && cfg.tray_number == "batt"
                            || aw.low_battery > 0
                            || aw.on_power
                            || aw.battery_above > 0
                            || cfg.battery_interval_s > 0
                            // Battery-health day rollover (#266) and smart-charge decisions (#273) both
                            // need a fresh sample even when nothing else asks for the battery.
                            || battery_day_due
                            || cfg.charge_smart
                            || rule_batt
                            || when.battery
                            || cfg.hide.enabled && !cfg.hide.when_battery.is_empty()
                            || has("hotspot"),
                        // The "running hot" alert too: without it the alert never saw a temperature.
                        // Power bank mode reads it even when quiet: its safety stop needs it.
                        temps: mode == Some(modes::Mode::Cooldown)
                            || dvr_due
                            || (!quiet
                                && (has("temp")
                                    || aw.max_temp_c > 0
                                    || cfg.alerts.enabled && (cfg.alerts.temp_c > 0 || cfg.alerts.fan_stall_c > 0)))
                            || (quiet && (aw.max_temp_c > 0 || cfg.powerbank.max_temp_c > 0))
                            || rule_temps,
                        // The Wi-Fi module itself, the network trigger (which needs the name) or its alert.
                        wifi: rule_wifi
                            || when.wifi
                            || plan_metered && !cfg.metered_wifi.is_empty()
                            || !quiet
                                && (has("wifi")
                                    || has("hotspot")
                                    || !aw.wifi.is_empty()
                                    || !cfg.metered_wifi.is_empty()
                                    || cfg.alerts.enabled && cfg.alerts.wifi_change),
                        // The VPN card and `topframe status` need the tunnels on every ordinary
                        // sample, not only while the heavy dashboard sampling runs. In the
                        // read-as-little-as-possible modes they are still read while the dashboard
                        // is open, the VPN module is in the bar or the VPN alert is on: a tunnel that
                        // was not read looks like one that is down.
                        ifaces: !quiet
                            || when.vpn
                            || plan_metered
                            || ui
                            || cfg.bar.iter().any(|b| b == "vpn")
                            || cfg.alerts.enabled && cfg.alerts.vpn
                            || cfg.hide.enabled && cfg.hide.when_wifi == "off_network_or_hotspot",
                        detail: !quiet && (ui || st.now_ms() < st.mcp_detail_until.load(Relaxed)),
                        net_apps: (cfg.net_apps && cost == modes::Cost::Normal || !cfg.app_quotas_mb.is_empty()) && !quiet,
                        // The charger and fan-stall alerts read the sensors too.
                        sensors: dvr_due
                            || !quiet
                                && (has("power")
                                    || has("fan")
                                    || cfg.alerts.enabled && (cfg.alerts.charger_short || cfg.alerts.fan_stall_c > 0)),
                        disk: rule_disk
                            || !quiet
                                && (has("disk")
                                    || cfg.alerts.enabled && cfg.alerts.disk_free_pct > 0
                                    || cfg.insights.enabled && cfg.insights.disk_forecast),
                        disk_io: dvr_due,
                        bluetooth: bluetooth_due,
                        // Only while the module is in the bar: a disabled module reads nothing.
                        btbatt: has("btbatt"),
                        btbatt_s: cfg.bt_interval_s,
                        audio: has("audio"),
                        audio_s: cfg.audio_interval_s,
                        // The module, or the dashboard's hotspot card while it is open.
                        hotspot: has("hotspot") || (!quiet && ui),
                    };
                    // Drains whatever the system frameworks autorelease on this run-loop-less thread.
                    let snap = crate::platform::proc::autorelease(|| sampler.tick(&want));
                    *st.snap.write().unwrap_or_else(|e| e.into_inner()) = snap.clone();
                    // The insight pack's thermal ring: one cheap record per tick while it is on.
                    if cfg.insights.enabled {
                        if cfg.insights.thermal_history {
                            if let Ok(mut rt) = st.insights.try_lock() {
                                rt.thermal.observe(now, snap.thermal, snap.low_power);
                            }
                        } else if let Ok(mut rt) = st.insights.try_lock() {
                            // Switched off: drop the ring so a later switch-on is fresh.
                            rt.thermal = insights::ThermalLog::default();
                        }
                    } else if let Ok(mut rt) = st.insights.try_lock() {
                        if !rt.is_empty() {
                            rt.clear();
                        }
                    }
                    if let Some(b) = snap.battery.as_ref() {
                        charge_tick(&a, &st, &cfg, b);
                    }
                    // How long the tunnel has carried the default route: reset when it changes, not when it was not read.
                    if want.ifaces || want.detail || want.hotspot {
                        let mut since = lock(&st.vpn_since);
                        let same = matches!((&snap.vpn, since.as_ref()), (Some((i, a)), Some((si, sa, _))) if i == si && a == sa);
                        if !same {
                            *since = snap.vpn.as_ref().map(|(i, a)| (i.clone(), a.clone(), Instant::now()));
                        }
                    }
                    on_battery = snap.battery.as_ref().is_some_and(|b| !b.on_ac && !b.charging);
                    let battery = snap.battery.as_ref().map(|b| (b.percent, b.on_ac || b.charging));
                    let wrong = !cfg.paused && color::trouble(lock(&st.outages).ongoing(), battery, cfg.alerts.battery_low);
                    st.trouble.store(wrong, Relaxed);
                    // Focus / energy profiles: follow the power source while nothing is picked by
                    // hand. Only the knobs that need no password move here, so a cable moving never
                    // opens a dialog.
                    let auto = cfg.profiles.auto;
                    // `try_lock`: a switch by hand holds the state while its password dialog is open, and
                    // the bar must not stand still for that long. The next tick asks again.
                    let switched = st.profiles.try_lock().ok().and_then(|mut rt| rt.observe(&profiles::Os, auto, !on_battery));
                    if let Some(outcome) = switched {
                        if let Some(profile) = outcome.profile {
                            let on = if on_battery { "battery" } else { "power" };
                            alerts::notify("Top Frame profile", &format!("{} profile is on ({on}).", profile.label()));
                        }
                        st.wake();
                    }
                    // Energy attribution (#289): rank apps by their share of the battery since the
                    // Mac was unplugged. The `ps` reading is taken only while it matters (on
                    // battery) and never in the quiet modes, but the
                    // on-battery state is fed every tick so a session still starts and ends on
                    // time and a stale sample clock cannot credit an app with minutes of CPU.
                    let energy_every = if ui { energy::SAMPLE_EVERY_SECS } else { energy::BACKGROUND_EVERY_SECS };
                    let energy_due = energy_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(energy_every));
                    let samples = if !quiet && on_battery && energy_due {
                        energy_at = Some(Instant::now());
                        energy::read()
                    } else {
                        Vec::new()
                    };
                    {
                        let mut energy = lock(&st.energy);
                        energy.observe(now, on_battery, snap.battery.as_ref().map(|b| b.percent), samples);
                        // The GPU is not attributed to any app; hand it to the report so a GPU-bound
                        // app is shown as under-ranked rather than invisible (#B4).
                        energy.set_gpu(snap.gpu);
                    }
                    let metered = snap.wifi.as_ref().and_then(|w| w.ssid.as_ref()).is_some_and(|name| cfg.metered_wifi.contains(name));
                    on_metered = metered || snap.ifaces.iter().any(|i| i.ips.iter().any(|ip| hotspot::is_hotspot_ip(ip)));
                    if !quiet && st.metered.swap(metered, Relaxed) != metered {
                        let base = lock(&st.cfg).clone();
                        restart_ping(&st, &base);
                    }
                    let view = lock(&st.ping).view();
                    let today = history::local_date(now);
                    if pending_quota_date != today {
                        pending_quota_date.clone_from(&today);
                        pending_quotas.clear();
                    }
                    let alert_hour = chrono::Timelike::hour(&chrono::Local::now());
                    let muted = muted_at(st.mute_until.load(Relaxed), history::unix_now());
                    let alert_allowed = notifiable(&cfg, mode, alert_hour) && !muted;
                    // Camera and microphone: two property reads, only while something shows or uses them.
                    let privacy = if !powerbank && (cfg.mode_auto.meeting || when.call || !quiet && (has("privacy") || aw.calls)) {
                        (system::camera_in_use(), system::mic_in_use())
                    } else {
                        (false, false)
                    };
                    let ruled = when_tick(&a, &cfg, &snap, when, privacy.0 || privacy.1);
                    let candidate = if powerbank || lock(&st.lid).armed {
                        None
                    } else if cfg.mode_auto.thermal && snap.thermal >= 2 {
                        Some(modes::Mode::Cooldown)
                    } else if cfg.mode_auto.meeting && (privacy.0 || privacy.1) {
                        Some(modes::Mode::Meeting)
                    } else if ruled.is_some() {
                        ruled
                    } else if cfg.mode_auto.battery && on_battery {
                        Some(modes::Mode::BatterySaver)
                    } else {
                        None
                    };
                    if let Some(next) = lock(&st.modes).observe(candidate, Instant::now()) {
                        alerts::notify(
                            "Top Frame is switching modes",
                            &format!("{} starts in 3 seconds. Use Modes → Undo to cancel.", next.label()),
                        );
                        st.wake();
                    }
                    awake_tick(&a, &st, &cfg, &snap, timer_running, privacy);
                    sync_awake_text(&st);
                    sync_mute_menu(&st);
                    sync_nosleep(&a);
                    sync_closed_lid_awake(&st);
                    // Charging quietly: no ping, alert, history or DNS work — only the battery floor.
                    if !powerbank {
                        if !quiet && (cfg.dvr_enabled || cfg.leak_hours > 0 || cfg.insights.enabled && cfg.insights.memory_leaks) {
                            let period = if cfg.leak_hours > 0 { 60 } else { 30 };
                            if processes_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(period)) {
                                processes_at = Some(Instant::now());
                                if let Some(procs) = recorded_procs.as_mut() {
                                    // Every process feeds the leak trend, not just the top 12: one that slips out of
                                    // the top for a sample would otherwise lose its history and never be flagged.
                                    let mut top = procs.top_and_all_memory(12);
                                    let leaks = recorder.leak_tracker.observe(now, cfg.leak_hours, &top.mem);
                                    if cfg.alerts.enabled {
                                        pending_leaks.extend(leaks);
                                    }
                                    if cfg.insights.enabled && cfg.insights.memory_leaks {
                                        if let Ok(mut rt) = st.insights.try_lock() {
                                            rt.leaks.observe(now, &top.mem, u64::from(cfg.insights.leak_floor_mb) * 1_048_576);
                                        }
                                    }
                                    top.mem.truncate(12);
                                    recorder.top = cfg.dvr_enabled.then_some(top);
                                } else {
                                    recorded_procs = stats::Procs::new().ok();
                                }
                            }
                        } else {
                            recorded_procs = None;
                            processes_at = None;
                        }
                        let event = if !quiet {
                            let mut o = lock(&st.outages);
                            let e = o.observe(now, &view);
                            if e.is_some() {
                                let _ = o.save(&st.data_dir.join("outages.json"));
                            }
                            e
                        } else {
                            None
                        };
                        // The retention setting applies to both recording paths: the full DVR and
                        // the Timeline-only writer share the recorder (Astra F16).
                        recorder.keep_days = u64::from(cfg.dvr_keep_days);
                        if cfg.dvr_enabled && !quiet {
                            if disk_health_date.as_deref() != Some(today.as_str()) {
                                disk_health_date = Some(today.clone());
                                let path = st.data_dir.clone();
                                let wear_pending = Arc::clone(&pending_ssd_wear);
                                tauri::async_runtime::spawn(async move {
                                    if let Ok(Ok(true)) = blocking(move || dvr::record_disk_health(&path)).await {
                                        wear_pending.store(true, Relaxed);
                                    }
                                });
                            }
                            if snap.battery.is_some() && charge_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(3600)) {
                                charge_at = Some(Instant::now());
                                let seen = Arc::clone(&charge_seen);
                                thread::spawn(move || {
                                    let limit = charge::run(&["get"]).ok().filter(|info| info.supported).map_or(0, |info| info.limit);
                                    seen.store(limit, Relaxed);
                                });
                            }
                            recorder.charge_limit = Some(charge_seen.load(Relaxed)).filter(|limit| *limit > 0);
                            let outage = matches!(event, Some(history::Event::Started));
                            let _ = recorder.record(&st.data_dir, now, &snap, outage);
                        } else if cfg.timeline_enabled && !quiet {
                            // Timeline without the full DVR: write the gauge sample only. No disk
                            // SMART probe and no hourly charge-limit read, so the cost stays light.
                            let outage = matches!(event, Some(history::Event::Started));
                            let _ = recorder.record(&st.data_dir, now, &snap, outage);
                        }
                        // The disk fill forecast's history: one free-space row per local day,
                        // written off the sampler thread. Reads nothing when the pack is off.
                        // Only once a real startup-disk reading exists; the boot volume's own totals
                        // are recorded, never the largest mounted volume (Astra F13/F14/F20).
                        if cfg.insights.enabled
                            && cfg.insights.disk_forecast
                            && snap.disk_total > 0
                            && insight_day.as_deref() != Some(today.as_str())
                        {
                            insight_day = Some(today.clone());
                            let path = st.data_dir.clone();
                            let (total, free) = (snap.disk_total, snap.disk_total.saturating_sub(snap.disk_used));
                            tauri::async_runtime::spawn(async move {
                                let _ = blocking(move || insights::record_space(&path, now, total, free)).await;
                            });
                        }
                        // Battery health is a battery feature: today's row accrues even with the
                        // full DVR off. With the DVR on, `record` above already wrote it.
                        if battery_day_due {
                            let _ = recorder.record_battery_day(&st.data_dir, now, &snap);
                        }
                        // A discharge to the floor then an uninterrupted charge to full keeps the
                        // fuel gauge honest; log it and say so, once, when the cycle completes.
                        if let Some(b) = snap.battery.as_ref() {
                            if let Some(entry) = calib.observe(&st.data_dir, b, now) {
                                if !quiet {
                                    alerts::notify("Battery calibrated", &calibration::done_message(&entry));
                                }
                            }
                        }
                        if cfg.alerts.enabled
                            && !quiet
                            && !cfg.app_quotas_mb.is_empty()
                            && quota_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(20))
                        {
                            quota_at = Some(Instant::now());
                            let quotas = cfg.app_quotas_mb.iter().map(|(app, cap)| (app.clone(), cap * 1024 * 1024)).collect();
                            pending_quotas.extend(sampler.quota_alerts(&today, &quotas));
                        }
                        if !cfg.alerts.enabled {
                            pending_leaks.clear();
                            pending_quotas.clear();
                            pending_ssd_wear.store(false, Relaxed);
                        } else {
                            if cfg.leak_hours == 0 {
                                pending_leaks.clear();
                            }
                            if !cfg.dvr_enabled {
                                pending_ssd_wear.store(false, Relaxed);
                            }
                            pending_quotas.retain(|quota| cfg.app_quotas_mb.contains_key(&quota.app));
                            if alert_allowed {
                                for name in std::mem::take(&mut pending_leaks) {
                                    show_alert(
                                        &st,
                                        &cfg,
                                        now,
                                        "leak",
                                        "Possible memory leak",
                                        &format!("{name} grew continuously for {} hours.", cfg.leak_hours),
                                        "",
                                    );
                                }
                                for quota in std::mem::take(&mut pending_quotas) {
                                    show_alert(
                                        &st,
                                        &cfg,
                                        now,
                                        "quota",
                                        "App network quota reached",
                                        &format!("{} used {} of {} today.", quota.app, fmt::gb(quota.used), fmt::gb(quota.limit)),
                                        "",
                                    );
                                }
                                let plan = snap.plan.as_ref().filter(|_| mode_allows(&cfg.alerts.mode_groups, mode, "network"));
                                if let Some((title, body)) = plan.and_then(|p| plan_told.check(p)) {
                                    show_alert(&st, &cfg, now, "data_plan", &title, &body, "");
                                }
                                if pending_ssd_wear.swap(false, Relaxed) {
                                    show_alert(
                                        &st,
                                        &cfg,
                                        now,
                                        "ssd_wear",
                                        "SSD wear increased",
                                        "SMART reported a higher percentage of life used.",
                                        "",
                                    );
                                }
                            }
                        }
                        if cfg.alerts.enabled {
                            // Before the engine lock: the summary reads the outage log and the battery file.
                            let weekly = if cfg.alerts.weekly_summary { weekly_summary(&st, &cfg, now) } else { None };
                            let mut engine = lock(&st.alerts);
                            engine.idle_s = if cfg.alerts.break_min > 0 { system::idle_secs() } else { 0.0 };
                            let mut fired = engine.evaluate(now, &cfg.alerts, &snap, &view, event.as_ref());
                            fired.extend(weekly);
                            if bluetooth_due {
                                bluetooth_at = Some(Instant::now());
                                let devices = snap.bluetooth.iter().map(|d| (d.id.clone(), d.name.clone(), d.percent)).collect::<Vec<_>>();
                                fired.extend(engine.evaluate_bluetooth(&devices, cfg.alerts.bluetooth_low_pct));
                            }
                            drop(engine);
                            // Calibration reminder: opt-in, read the log once a day at most, and only
                            // when a cadence is set, so it can never nag.
                            let cadence = cfg.alerts.battery_calibration_days;
                            if cadence > 0 && calibrate_day.as_deref() != Some(today.as_str()) {
                                calibrate_day = Some(today.clone());
                                let last = calibration::last(&st.data_dir).ok().flatten();
                                if calibration::due(last.as_ref(), cadence, now) {
                                    // Replace a held reminder instead of stacking one per day, so a
                                    // closed alert gate does not turn into a burst later.
                                    let alert = alerts::Alert {
                                        key: "batt_calibrate",
                                        title: "Battery calibration is due".into(),
                                        body: calibration::due_message(cadence),
                                    };
                                    if let Some(i) = pending_alerts.iter().position(|old| old.1.key == alert.key) {
                                        pending_alerts[i] = (history::unix_now(), alert, false);
                                    } else {
                                        pending_alerts.push((history::unix_now(), alert, false));
                                    }
                                }
                            }
                            // The engine keeps its books while quiet or in Meeting mode. Hold
                            // newly fired notices until the shared gate opens instead of losing them.
                            // Why a notice waits now, if it does: the gate is shut.
                            let hold = if alert_allowed {
                                None
                            } else if muted {
                                Some("muted")
                            } else if mode == Some(modes::Mode::Meeting) {
                                Some("Meeting mode")
                            } else {
                                Some("quiet hours")
                            };
                            for al in fired {
                                let logged = match hold {
                                    Some(why) => {
                                        lock(&st.alert_log).record(now, al.key, &al.title, alerts::Outcome::Held, why);
                                        true
                                    }
                                    None => false,
                                };
                                if let Some(index) = pending_alerts.iter().position(|old| old.1.key == al.key) {
                                    pending_alerts[index] = (history::unix_now(), al, logged);
                                } else {
                                    pending_alerts.push((history::unix_now(), al, logged));
                                }
                            }
                            if alert_allowed {
                                let mut remaining = Vec::new();
                                for (held_at, al, logged) in pending_alerts.drain(..) {
                                    if !still_relevant(held_at, history::unix_now()) {
                                        continue;
                                    }
                                    let battery = al.key.starts_with("batt") || al.key.starts_with("bluetooth");
                                    let thermal = matches!(al.key, "thermal" | "temp");
                                    let group = if battery {
                                        "battery"
                                    } else if thermal {
                                        "thermal"
                                    } else if al.key.starts_with("outage") {
                                        "network"
                                    } else {
                                        ""
                                    };
                                    let kind = if group.is_empty() { "other" } else { group };
                                    let show = mode_allows(&cfg.alerts.mode_groups, mode, kind);
                                    if show {
                                        webhook::fire(
                                            if al.key == "batt_low" { "battery_low" } else { "alert" },
                                            json!({"key": al.key, "title": al.title, "body": al.body}),
                                        );
                                        show_alert(
                                            &st,
                                            &cfg,
                                            now,
                                            al.key,
                                            &al.title,
                                            &al.body,
                                            cfg.alert_sounds.get(group).map_or("", String::as_str),
                                        );
                                    } else {
                                        if !logged {
                                            let why = format!("{} mode hides {kind} notices", mode.map_or("", |m| m.label()));
                                            lock(&st.alert_log).record(now, al.key, &al.title, alerts::Outcome::BlockedByMode, &why);
                                        }
                                        remaining.push((held_at, al, true));
                                    }
                                }
                                pending_alerts = remaining;
                            }
                        } else {
                            pending_alerts.clear();
                        }
                        // Rules (#287) are independent of the alert gate; like alerts, they run here
                        // whenever the sampler is not paused and not in power bank mode.
                        run_rules(&a, &st, &snap, &view, cfg.rules_allow_commands);
                        if cfg.dns_auto_revert && cost == modes::Cost::Normal {
                            dns_revert(&st, &prev_captive, &view.captive.state);
                        }
                        prev_captive.clone_from(&view.captive.state);
                    }
                    vpn_geo_tick(&a, &st, &cfg, &snap);
                    weather_tick(&a, &st, &cfg);
                    tm_tick(&a, &st, &cfg);
                    vpn_detail_tick(&a, &st, &cfg, &snap);
                    // The Wi-Fi roaming log: remember each SSID/BSSID change while Wi-Fi is read.
                    if let Some(w) = &snap.wifi {
                        lock(&st.wifi_roam).observe(w.ssid.as_deref(), w.bssid.as_deref(), now);
                    }
                    personal_tick(&a, &st, &cfg);
                    moments_tick(&a, &cfg.hide, &snap);
                    if !dark {
                        // Only the chevron's tooltip shows this count, and it lists every running app.
                        if !hide::holding() {
                            held = (0, None);
                        } else if held.1.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
                            let n = hide::hidden_now(&cfg.hide);
                            held = (n.apps_hidden + n.system_hidden, Some(Instant::now()));
                        }
                        let ctx = bar_ctx(&st, &cfg, now, timer, privacy, held.0);
                        refresh(&a, &st, &cfg, snap, view, ctx);
                    }
                }
                if !dark && !powerbank_on(&st) && cost != modes::Cost::Minimal && watched.elapsed() >= Duration::from_secs(20) {
                    watched = Instant::now();
                    watch_icons(&a);
                }
                // Apps launching during a reveal or in Hidden mode (#73, #68): checked every 2 s, and
                // only while hiding is on (or an icon it hid could not be brought back). Also in Battery
                // Saver, whose ticks are a minute apart: nothing else hides a picked app that starts.
                if !dark && !powerbank_on(&st) && apps_watched.elapsed() >= Duration::from_secs(2) {
                    apps_watched = Instant::now();
                    if hide::stuck() || cfg.hide.enabled && hide::supported() {
                        watch_apps(&a);
                    }
                }
                // Per-display bars (#265): the menu-bar display can change while running. Independent
                // of hiding, which `watch_apps` only reconciles while it is on.
                if !cfg.bar_displays.is_empty()
                    && !dark
                    && !powerbank_on(&st)
                    && cost != modes::Cost::Minimal
                    && displays_watched.elapsed() >= Duration::from_secs(2)
                {
                    displays_watched = Instant::now();
                    watch_display(&a);
                }
                // The menu bar colour follows the screens and, where asked, trouble; drawn anew only on a change.
                if color::wanted(&cfg.tint) && !dark {
                    tint_update(&a);
                }
                // Long-running processes slowly collect freed-but-kept heap pages; hand them back.
                if trimmed.elapsed() >= Duration::from_secs(300) {
                    trimmed = Instant::now();
                    trim_heap();
                }
                match st.trim_in.load(Relaxed) {
                    0 => {}
                    1 => {
                        st.trim_in.store(0, Relaxed);
                        trim_heap();
                    }
                    k => st.trim_in.store(k - 1, Relaxed),
                }
                let every = {
                    let mut e = if on_battery { cfg.bar_interval_s.max(cfg.battery_interval_s) } else { cfg.bar_interval_s };
                    if powerbank_on(&st) && cfg.powerbank.slow_updates {
                        e = e.max(10); // charge quietly: fewer wakeups, less heat
                    }
                    if dark || cfg.paused {
                        e = e.max(SLOW_TICK_S);
                    }
                    match mode {
                        Some(modes::Mode::BatterySaver) => e.max(60),
                        Some(modes::Mode::Cooldown) => e.max(10),
                        _ => e,
                    }
                };
                let countdown = lock(&st.lid).pending.is_some() || lock(&st.schedule).pending.is_some();
                // A quiet charge tick never runs at 1 s just because a window happens to be open.
                // A running timer wakes at each minute change unless the bar draws its seconds.
                let timer_seconds = timer_running && !dark && cfg.bar.iter().any(|m| m == "timer");
                let tick = if countdown || timer_seconds || pending_mode || (ui && !powerbank_on(&st) && cost != modes::Cost::Minimal) {
                    1
                } else if let (true, Some((left, _))) = (timer_running, timer) {
                    u64::from(every).min(timer_tick_secs(left))
                } else {
                    u64::from(every)
                };
                // Ticks can be a minute apart: be awake when the warning of a scheduled shutdown is due.
                let now = Local::now();
                let tick = schedule_next_time(&st, &cfg.schedule, now).filter(|t| *t > now).map_or(tick, |t| {
                    let wait = (t - now).num_seconds() - i64::from(cfg.schedule.warn_s);
                    tick.min(wait.max(0) as u64 + 1)
                });
                // And when a daily lid arm or disarm time is due.
                let tick = lid_daily_next(&cfg.lid, now).map_or(tick, |t| tick.min((t - now).num_seconds().max(0) as u64 + 1));
                // Ticks can be a minute apart: a layout that has to change does not wait for the next one.
                let tick = if !dark && !cfg.paused && lock(&st.when).undecided() { tick.min(when::SETTLE.as_secs()) } else { tick };
                thread::park_timeout(Duration::from_secs(tick));
            }
        })
        .expect("spawn sampler");
    let _ = app.state::<AppState>().sampler.set(handle.thread().clone());
}

/// Something an update restart would cut short.
fn update_busy(st: &AppState) -> bool {
    powerbank_on(st)
        || awake_on(st)
        || timer_left(st).is_some()
        || st.ui_open.load(Relaxed) > 0
        || lock(&st.lid).pending.is_some()
        || lock(&st.schedule).pending.is_some()
}

/// Shared notification gate for sampler-side notices that are not driven by the alert engine.
/// `hour` is supplied by the caller so the predicate is deterministic in tests.
/// Notices held by quiet hours, Meeting or Gaming are sent when the gate opens only if this recent.
/// In seconds of the wall clock, because an `Instant` stands still while the Mac sleeps.
const HELD_ALERT_MAX_AGE_S: u64 = 30 * 60;

fn still_relevant(held_at: u64, now: u64) -> bool {
    now.saturating_sub(held_at) <= HELD_ALERT_MAX_AGE_S
}

/// Whether a held notice in `group` ("battery", "thermal", "network" or "other") shows in `mode`.
/// A mode with no entry in the settings, or no mode at all, shows every group.
fn mode_allows(groups: &std::collections::BTreeMap<String, Vec<String>>, mode: Option<modes::Mode>, group: &str) -> bool {
    match mode.and_then(|m| groups.get(m.key())) {
        Some(allowed) => allowed.iter().any(|g| g == group),
        None => true,
    }
}

/// The weekly summary, once per week: uptime, outages and battery health over the last seven days.
/// The slot is saved before anything else, so a late or failed send is never repeated. The first look
/// after turning it on only records the slot: enabling it never sends at once.
fn weekly_summary(st: &AppState, cfg: &Settings, now: u64) -> Option<alerts::Alert> {
    const WEEK: u64 = 7 * 86_400;
    let a = &cfg.alerts;
    let key = alerts::weekly_due(chrono::Local::now().naive_local(), a.weekly_day, a.weekly_hour, &a.weekly_sent)?;
    let first = a.weekly_sent.is_empty();
    // The in-memory value is set even when the file cannot be written, so this session still sends once.
    let _ = update_cfg(st, |c| c.alerts.weekly_sent = key);
    if first {
        return None;
    }
    let (uptime, outages) = {
        let o = lock(&st.outages);
        (o.up_pct(now, WEEK), history::outages_since(&o.log, now.saturating_sub(WEEK), now))
    };
    let health = dvr::battery(&st.data_dir)
        .ok()
        .and_then(|days| dvr::health_between(&days, &history::local_date(now.saturating_sub(WEEK)), &history::local_date(now)));
    Some(alerts::Alert { key: "weekly", title: "Weekly summary".into(), body: weekly_lines(uptime, outages, health) })
}

/// The summary's three lines. `outages` is (count, longest seconds); `health` is battery health (from, to) in percent.
fn weekly_lines(uptime: f64, (count, longest): (usize, u64), health: Option<(f32, f32)>) -> String {
    let outages = match count {
        0 => "No outages this week.".to_string(),
        n => format!("{n} outage{}, the longest {}.", if n == 1 { "" } else { "s" }, span(longest)),
    };
    let battery = health.map_or("Battery health: no reading this week.".to_string(), |(from, to)| {
        format!("Battery health {from:.0}% → {to:.0}% this week.")
    });
    format!("Network up {uptime:.1}% of the week.\n{outages}\n{battery}")
}

/// Shows an alert rule's notice and records it as shown. Callers have checked the gates already.
fn show_alert(st: &AppState, cfg: &Settings, at: u64, key: &'static str, title: &str, body: &str, sound: &str) {
    lock(&st.alert_log).record(at, key, title, alerts::Outcome::Shown, "");
    alerts::notify_named(title, body, sound);
    alerts::post_webhook(&cfg.alerts.webhook_url, title, body, at);
}

fn notifiable(cfg: &Settings, mode: Option<modes::Mode>, hour: u32) -> bool {
    cfg.alerts.enabled && mode != Some(modes::Mode::Meeting) && !alerts::quiet(hour, cfg.alerts.quiet_from, cfg.alerts.quiet_to)
}

/// Downloads and installs the latest release over this app, then restarts into it.
async fn update_now(app: &AppHandle) -> Result<Option<String>, String> {
    let bundle = tools::own_bundle().ok_or("Top Frame is not running from an app bundle")?;
    let st = app.state::<AppState>();
    let cfg_path = st.cfg_path.clone();
    let b2 = bundle.clone();
    let installed = blocking(move || tools::update_bundle(&b2, env!("CARGO_PKG_VERSION"), &cfg_path)).await??;
    if let Some(tag) = &installed {
        alerts::notify("Top Frame updated", &format!("Restarting with {tag}."));
        tools::relaunch_after_exit(&bundle);
        app.exit(0);
    }
    Ok(installed)
}

/// Moves Top Frame to the Applications folder and restarts it there, because hiding the clock takes its own icons along
/// from anywhere else (`hide::own_goes`).
#[cfg(target_os = "macos")]
async fn move_to_applications(app: &AppHandle) -> Result<(), String> {
    if !hide::own_goes() {
        return Err("Top Frame is in the Applications folder already".into());
    }
    let bundle = tools::own_bundle().ok_or("Top Frame is not running from an app bundle")?;
    let target = blocking(move || {
        let target = tools::copy_to_applications(&bundle, std::path::Path::new("/Applications"))?;
        // Two copies would be a trap: opened from the old place, everything is as before.
        if !tools::trash(&bundle) {
            eprintln!("topframe: the old copy stays at {}", bundle.display());
        }
        Ok::<_, String>(target)
    })
    .await??;
    tools::relaunch_after_exit(&target);
    app.exit(0);
    Ok(())
}

/// Menu: asks GitHub for the newest release and says what it found. It installs nothing: that
/// stays a second, explicit step in Settings.
fn check_update_notice() {
    tauri::async_runtime::spawn(async move {
        match blocking(|| tools::check_update(env!("CARGO_PKG_VERSION"))).await {
            Ok(Ok(u)) if u.newer => alerts::notify(
                "Top Frame update available",
                &format!("Version {} is available. Install it from Settings.", u.latest.trim_start_matches('v')),
            ),
            Ok(Ok(_)) => alerts::notify("Top Frame is up to date", "You have the latest version."),
            Ok(Err(e)) | Err(e) => alerts::notify("Update check failed", &e),
        }
    });
}

// ------------------------------------------------------------------ speed test history

const SPEED_LOG: &str = "speed-log.json";
const SPEED_WEEK_S: u64 = 7 * 24 * 3600;
const SPEED_LOG_MAX: usize = 1000;

/// One speed test result kept for the Tools tab's week chart (manual and scheduled runs alike).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct SpeedRow {
    /// Unix seconds.
    t: u64,
    down: f64,
    up: Option<f64>,
    grade: Option<String>,
}

/// The rows no older than a week at `now`, oldest first, at most `SPEED_LOG_MAX` of the newest.
fn speed_rows_kept(mut rows: Vec<SpeedRow>, now: u64) -> Vec<SpeedRow> {
    rows.retain(|r| now.saturating_sub(r.t) <= SPEED_WEEK_S);
    rows.sort_by_key(|r| r.t);
    let excess = rows.len().saturating_sub(SPEED_LOG_MAX);
    rows.drain(..excess);
    rows
}

fn speed_log_read(path: &std::path::Path) -> Vec<SpeedRow> {
    history::load_json(path)
}

fn speed_log_add(path: &std::path::Path, speed: &tools::Speed, now: u64) -> std::io::Result<()> {
    let mut rows = speed_rows_kept(speed_log_read(path), now);
    rows.push(SpeedRow { t: now, down: speed.down_mbps, up: speed.up_mbps, grade: speed.grade.clone() });
    let rows = speed_rows_kept(rows, now);
    let tmp = path.with_extension("json.tmp");
    crate::history::replace_file(&tmp, path, &serde_json::to_vec(&rows).map_err(std::io::Error::other)?)
}

/// Unix seconds of the last scheduled attempt; 0 = the schedule has not run since it was turned on.
static SPEED_SCHEDULE_AT: AtomicU64 = AtomicU64::new(0);

/// Runs the speed test every `speed_every_h` hours while Top Frame runs, first one interval after
/// the schedule is turned on. It follows the manual test's refusals (metered Wi-Fi, power bank),
/// skips a slot while a manual test runs, and keeps each result for the Tools tab.
fn spawn_speed_schedule(app: &AppHandle) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let st = a.state::<AppState>();
            let hours = u64::from(lock(&st.cfg).speed_every_h);
            let now = history::unix_now();
            let last = SPEED_SCHEDULE_AT.load(Relaxed);
            if hours == 0 {
                SPEED_SCHEDULE_AT.store(0, Relaxed);
                continue;
            }
            if last == 0 {
                SPEED_SCHEDULE_AT.store(now, Relaxed);
                continue;
            }
            if now < last + hours * 3600 || tools::speed_busy() {
                continue;
            }
            SPEED_SCHEDULE_AT.store(now, Relaxed);
            let ssid = st.snapshot().wifi.as_ref().and_then(|w| w.ssid.clone());
            if tools::speed_refusal(st.metered.load(Relaxed), powerbank_on(&st), false, ssid.as_deref()).is_some() {
                continue;
            }
            let (down, up) = {
                let c = lock(&st.cfg);
                (c.plan_down_mbps, c.plan_up_mbps)
            };
            if let Ok(Ok(speed)) = blocking(move || tools::speed_test(down, up)).await {
                let _ = speed_log_add(&st.cfg_path.with_file_name(SPEED_LOG), &speed, history::unix_now());
            }
        }
    });
}

/// Automatic updates: first look 2 minutes after launch, then every 6 hours. A found update
/// waits (re-checked hourly) while Top Frame is busy, so nothing running is cut short. The armed
/// lid action and all settings survive the restart.
fn spawn_updater(app: &AppHandle) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        let mut told = String::new();
        loop {
            let st = a.state::<AppState>();
            let mut wait = 6 * 3600;
            if lock(&st.cfg).update_check && !st.metered.load(Relaxed) && !powerbank_on(&st) && tools::own_bundle().is_some() {
                if update_busy(&st) {
                    wait = 3600;
                } else if let Err(e) = update_now(&a).await {
                    // Say it once per problem, not every few hours.
                    if e != told {
                        alerts::notify("Top Frame could not update itself", &e);
                        told = e;
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(wait)).await;
        }
    });
}

/// One smart-charging check per tick (`charge::step` decides). The command runs on its own thread: the
/// helper process behind it may take seconds, and the menu bar must not wait for it.
fn charge_tick(app: &AppHandle, st: &AppState, cfg: &Settings, b: &iokit::Battery) {
    let mut rt = lock(&st.charge);
    let waiting = rt.busy || rt.retry_at.is_some_and(|t| t.elapsed() < Duration::from_secs(60));
    if waiting || rt.supported == Some(false) || !crate::platform::capabilities().charge_limit {
        return;
    }
    let a = app.clone();
    if rt.supported.is_none() {
        if !cfg.charge_smart && !cfg.hot_pack_hold && cfg.full_by.is_empty() {
            return;
        }
        rt.busy = true;
        // A limit still at 80% although a higher one was saved is a hold the last run left behind.
        // shortcut: with no limit saved a crash mid-hold leaves 80% until it is changed. Upgrade by
        // saving the hold in the settings file.
        let left = (cfg.hot_pack_hold && cfg.charge_limit > 80).then_some(charge::MIN_LIMIT);
        thread::spawn(move || {
            let answer = charge::run(&["get"]);
            let st = a.state::<AppState>();
            let mut rt = lock(&st.charge);
            rt.busy = false;
            match answer {
                Ok(info) => (rt.supported, rt.held) = (Some(info.supported), Some(info.limit) == left),
                Err(_) => rt.retry_at = Some(Instant::now()),
            }
        });
        return;
    }
    let minute = |t: chrono::NaiveTime| chrono::Timelike::hour(&t) * 60 + chrono::Timelike::minute(&t);
    let look = charge::Look {
        now: minute(Local::now().time()),
        smart: cfg.charge_smart.then_some(cfg.charge_full_by),
        hot_pause: cfg.charge_hot_pause,
        full_by: chrono::NaiveTime::parse_from_str(&cfg.full_by, "%H:%M").ok().map(minute),
        hold_hot: cfg.hot_pack_hold,
        percent: b.percent,
        on_ac: b.on_ac,
        temp_c: b.temp_c,
    };
    let Some(act) = charge::step(&mut rt, &look) else { return };
    rt.busy = true;
    let (before, saved) = (rt.clone(), cfg.charge_limit);
    thread::spawn(move || {
        let answer = charge::perform(act, &before, saved);
        if let Err(e) = &answer {
            eprintln!("topframe: smart charging ({act:?}): {e}");
        }
        charge::done(&mut lock(&a.state::<AppState>().charge), act, &answer);
    });
}

/// Every five minutes: if macOS's charge limit is no longer the one Top Frame saved (System
/// Settings, an update or another tool changed it), say so once per change. The Battery card
/// shows the difference and offers to reapply the saved value. Each read starts a helper process,
/// so the interval stays long.
fn spawn_charge_watch(app: &AppHandle) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut told: Option<u32> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(300)).await;
            let st = a.state::<AppState>();
            let saved = lock(&st.cfg).charge_limit;
            // A hot-pack hold is Top Frame's own 80%, not a change made elsewhere.
            let own = {
                let rt = lock(&st.charge);
                rt.held || rt.busy
            };
            if saved == 0 || own {
                continue;
            }
            if let Ok(Ok(info)) = blocking(|| charge::run(&["get"])).await {
                let (next, notify) = charge::watch_step(saved, &info, told);
                told = next;
                if notify {
                    alerts::notify(
                        "Charge limit changed outside Top Frame",
                        &format!(
                            "macOS now stops charging at {}%, not the {saved}% Top Frame set. Open the Battery card to reapply it.",
                            info.limit
                        ),
                    );
                }
            }
        }
    });
}

/// Sets macOS's charge limit and remembers it, so a later change made elsewhere can be noticed.
async fn charge_set_json(st: &AppState, p: &str) -> Result<Value, String> {
    let mut v = charge_json(&["set", p]).await?;
    let saved = p.parse::<u32>().unwrap_or(0);
    update_cfg(st, |c| c.charge_limit = saved)?;
    v["saved"] = json!(saved);
    Ok(v)
}

/// Has the plugin loop look at once: a plugin was switched, or the screen can be seen again.
static PLUGINS_WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Runs the plugins that are due. Sleeps until the next one is, so with none switched on it costs nothing.
fn spawn_plugins(app: &AppHandle, path: PathBuf) {
    const IDLE: Duration = Duration::from_secs(300);
    // Plugins run in macOS's sandbox only.
    if !cfg!(target_os = "macos") {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut wait = Duration::from_secs(5);
        loop {
            let _ = tokio::time::timeout(wait, PLUGINS_WAKE.notified()).await;
            let st = app.state::<AppState>();
            if st.dark.load(Relaxed) {
                wait = IDLE;
                continue;
            }
            if powerbank_on(&st) || active_mode(&st).is_some_and(|m| m.cost() != modes::Cost::Normal) {
                wait = Duration::from_secs(15);
                continue;
            }
            let path = path.clone();
            // The menu bar items follow only what ran or was switched since the last look.
            let looked = blocking(move || {
                let (ran, next) = plugins::run_due(&path);
                ((plugins::take_changed() || ran).then(|| plugins::bar_list(&path)), next)
            });
            let (list, next) = looked.await.unwrap_or_default();
            wait = next.unwrap_or(IDLE).clamp(Duration::from_secs(5), IDLE);
            if let Some(list) = list {
                sync_plugin_trays(&app, list);
            }
        }
    });
}

/// Brings the plugins' menu bar items in line with `list` (`plugins::bar_list`).
fn sync_plugin_trays(app: &AppHandle, list: Value) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            if let Err(e) = plugins::sync_trays(&a, &list) {
                eprintln!("topframe: plugin menu: {e}");
            }
        })
    });
}

// ------------------------------------------------------------------ native menu

fn build_menu(app: &AppHandle, cfg: &Settings) -> tauri::Result<MenuParts> {
    let row = |text: &str| MenuItem::with_id(app, "open", text, true, None::<&str>);
    let head = MenuItem::with_id(app, "head", concat!("Top Frame ", env!("CARGO_PKG_VERSION")), false, None::<&str>)?;
    let rows = ["CPU", "Memory", "Disk", "Network", "Battery", "Avoided", "Ping", "Ping graph", "Loss"]
        .into_iter()
        .map(|t| row(t).map(|r| (r, String::new())))
        .collect::<tauri::Result<Vec<_>>>()?;
    let open = MenuItem::with_id(app, "open", "Open Dashboard", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?;
    let check = MenuItem::with_id(app, "check_update", "Check for Updates…", true, None::<&str>)?;
    let copy = MenuItem::with_id(app, "copy_stats", "Copy Stats", true, None::<&str>)?;
    let copy_diag = MenuItem::with_id(app, "copy_diag", "Copy Diagnostics", true, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "Pause monitoring", true, cfg.paused, None::<&str>)?;
    let pause_for = Submenu::with_items(
        app,
        "Pause for",
        true,
        &[
            &MenuItem::with_id(app, "pause_for_15", "15 minutes", true, None::<&str>)?,
            &MenuItem::with_id(app, "pause_for_60", "1 hour", true, None::<&str>)?,
            &MenuItem::with_id(app, "pause_for_240", "4 hours", true, None::<&str>)?,
        ],
    )?;
    let numbers = CheckMenuItem::with_id(app, "numbers", "Numbers only (no graphs)", true, cfg.bar_text_only, None::<&str>)?;
    let awake = CheckMenuItem::with_id(app, "awake", AWAKE_LABEL, true, false, None::<&str>)?;
    let awake_for = Submenu::with_items(
        app,
        "Keep awake for",
        true,
        &[
            &MenuItem::with_id(app, "awake_15", "15 minutes", true, None::<&str>)?,
            &MenuItem::with_id(app, "awake_30", "30 minutes", true, None::<&str>)?,
            &MenuItem::with_id(app, "awake_60", "1 hour", true, None::<&str>)?,
            &MenuItem::with_id(app, "awake_120", "2 hours", true, None::<&str>)?,
            &MenuItem::with_id(app, "awake_240", "4 hours", true, None::<&str>)?,
            &MenuItem::with_id(app, "awake_480", "8 hours", true, None::<&str>)?,
            &MenuItem::with_id(app, "awake_extend", format!("Add {} min", cfg.awake.extend_minutes), true, None::<&str>)?,
        ],
    )?;
    // Clock-time entries are added and removed by `sync_awake_clock` as their hour passes.
    let awake_clock = [(17, "Until 5 PM"), (19, "Until 7 PM")]
        .into_iter()
        .map(|(h, title)| MenuItem::with_id(app, format!("awake_until_{h}"), title, true, None::<&str>).map(|i| (h, i)))
        .collect::<tauri::Result<Vec<_>>>()?;
    let awake_lid = CheckMenuItem::with_id(app, "awake_lid", "Keep awake with lid closed", true, cfg.awake.lid, None::<&str>)?;
    let powerbank = CheckMenuItem::with_id(app, "powerbank", "Power bank mode (charge a phone in a bag)", true, false, None::<&str>)?;
    let lid_armed = CheckMenuItem::with_id(app, "lid_arm", "Armed", true, false, None::<&str>)?;
    let lid_skip = CheckMenuItem::with_id(app, "lid_skip", "Skip next lid close", true, false, None::<&str>)?;
    let lid_cancel = MenuItem::with_id(app, "lid_cancel", "Cancel pending action", false, None::<&str>)?;
    let lid_menu = Submenu::with_items(
        app,
        "Lid Action",
        true,
        &[
            &lid_armed,
            &MenuItem::with_id(app, "lid_arm_60", "Arm for 1 hour", true, None::<&str>)?,
            &MenuItem::with_id(app, "lid_arm_240", "Arm for 4 hours", true, None::<&str>)?,
            &MenuItem::with_id(app, "lid_arm_480", "Arm for 8 hours", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &lid_skip,
            &lid_cancel,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "lid_preview", "Preview countdown", true, None::<&str>)?,
            &MenuItem::with_id(app, "lid_test", "Test lid for 30 s (dry run)", true, None::<&str>)?,
            &MenuItem::with_id(app, "lid_report", "Copy diagnostic report", true, None::<&str>)?,
            &MenuItem::with_id(app, "lid_settings", "Lid Action Settings…", true, None::<&str>)?,
        ],
    )?;
    let schedule_enabled = CheckMenuItem::with_id(app, "schedule_enabled", "Enabled", true, cfg.schedule.enabled, None::<&str>)?;
    let schedule_when = MenuItem::with_id(app, "schedule_when", "Next: none", false, None::<&str>)?;
    let schedule_skip = CheckMenuItem::with_id(app, "schedule_skip", "Skip next scheduled action", true, false, None::<&str>)?;
    let schedule_cancel = MenuItem::with_id(app, "schedule_cancel", "Cancel pending action", false, None::<&str>)?;
    let schedule_postpone = MenuItem::with_id(app, "schedule_postpone", "Postpone 10 minutes", false, None::<&str>)?;
    let schedule_menu = Submenu::with_items(
        app,
        "Scheduled power",
        true,
        &[
            &schedule_enabled,
            &schedule_when,
            &PredefinedMenuItem::separator(app)?,
            &schedule_skip,
            &schedule_cancel,
            &schedule_postpone,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "schedule_settings", "Scheduled Power Settings…", true, None::<&str>)?,
        ],
    )?;
    let pomo_skip = MenuItem::with_id(app, "pomo_skip", "Skip break", false, None::<&str>)?;
    let timer = Submenu::with_items(
        app,
        "Timer",
        true,
        &[
            &MenuItem::with_id(app, "timer5", "5 minutes", true, None::<&str>)?,
            &MenuItem::with_id(app, "timer10", "10 minutes", true, None::<&str>)?,
            &MenuItem::with_id(app, "timer25", "25 minutes", true, None::<&str>)?,
            &MenuItem::with_id(app, "timer_stop", "Stop timer", true, None::<&str>)?,
            &MenuItem::with_id(app, "timer_pause", "Pause or resume timer", true, None::<&str>)?,
            &pomo_skip,
        ],
    )?;
    let mute_menu = Submenu::with_items(
        app,
        "Mute notices",
        true,
        &[
            &MenuItem::with_id(app, "mute_60", "Mute for 1 hour", true, None::<&str>)?,
            &MenuItem::with_id(app, "mute_120", "Mute for 2 hours", true, None::<&str>)?,
            &MenuItem::with_id(app, "mute_cancel", "Cancel mute", true, None::<&str>)?,
        ],
    )?;
    let mode_menu = Submenu::new(app, "Modes", true)?;
    let mut mode_checks = Vec::new();
    for (mode, id, title) in [
        (modes::Mode::Gaming, "gaming", "Gaming"),
        (modes::Mode::Work, "work", "Work"),
        (modes::Mode::Meeting, "meeting", "Meeting"),
        (modes::Mode::BatterySaver, "battery_saver", "Battery Saver"),
        (modes::Mode::Cooldown, "cooldown", "Cooldown"),
    ] {
        let item = CheckMenuItem::with_id(app, format!("mode:{id}"), title, true, false, None::<&str>)?;
        mode_menu.append(&item)?;
        mode_checks.push((mode, item));
    }
    // Off clears every check; Undo is enabled only while an automatic switch can be undone.
    mode_menu.append(&MenuItem::with_id(app, "mode:off", "Off", true, None::<&str>)?)?;
    let mode_undo = MenuItem::with_id(app, "mode:undo", "Undo automatic switch", false, None::<&str>)?;
    mode_menu.append(&mode_undo)?;
    let hide_items = if hide::supported() {
        Some((
            CheckMenuItem::with_id(
                app,
                "hide",
                menu_label("Hide menu bar icons", hotkey_of(cfg, "toggle")),
                true,
                hide::mode() == hide::Mode::Hidden,
                None::<&str>,
            )?,
            MenuItem::with_id(app, "reveal_all", menu_label("Reveal all icons", hotkey_of(cfg, "reveal_all")), true, None::<&str>)?,
        ))
    } else {
        None
    };
    let quit = MenuItem::with_id(app, "quit", "Quit Top Frame", true, Some("CmdOrCtrl+Q"))?;
    let (s1, s2, s3) = (PredefinedMenuItem::separator(app)?, PredefinedMenuItem::separator(app)?, PredefinedMenuItem::separator(app)?);

    let (mi, ck, sub) = (MenuItemKind::MenuItem, MenuItemKind::Check, MenuItemKind::Submenu);
    let sep = |s: &PredefinedMenuItem<Wry>| MenuItemKind::Predefined(s.clone());
    let mut all: Vec<(&'static str, MenuItemKind<Wry>)> = vec![("", mi(head.clone())), ("", sep(&s1))];
    for (i, (r, _)) in rows.iter().enumerate() {
        all.push((if i < 7 { "stats" } else { "sparkline" }, mi(r.clone())));
    }
    all.extend([
        ("", sep(&s2)),
        ("", mi(open.clone())),
        ("", mi(check.clone())),
        ("", mi(settings.clone())),
        ("copy", mi(copy.clone())),
        ("copy", mi(copy_diag.clone())),
        ("numbers", ck(numbers.clone())),
    ]);
    let show_new = MenuItem::with_id(app, "hide_show_new", "Show new app in the menu bar", true, None::<&str>)?;
    if let Some((h, r)) = &hide_items {
        all.extend([("hide", ck(h.clone())), ("hide", mi(r.clone())), (SHOW_NEW_GROUP, mi(show_new.clone()))]);
    }
    all.extend([
        ("awake", ck(awake.clone())),
        ("awake", sub(awake_for.clone())),
        ("awake_lid", ck(awake_lid.clone())),
        ("powerbank", ck(powerbank.clone())),
        ("", sub(mode_menu)),
        ("lid", sub(lid_menu.clone())),
        ("schedule", sub(schedule_menu.clone())),
        ("timer", sub(timer.clone())),
        ("", sub(mute_menu.clone())),
        ("pause", ck(pause.clone())),
        ("pause", sub(pause_for)),
        ("", sep(&s3)),
        ("", mi(quit.clone())),
    ]);
    // What this platform cannot do is not offered: the entry would do nothing.
    let caps = crate::platform::capabilities();
    all.retain(|(group, _)| in_menu(group, &caps));
    // Its own name up to here; from here on it goes with the other keep-awake entries.
    all.iter_mut().filter(|(group, _)| *group == "awake_lid").for_each(|(group, _)| *group = "awake");
    let menu = Menu::new(app)?;
    fill_menu(&menu, &all, cfg, false);
    Ok(MenuParts {
        menu,
        rows: Mutex::new(rows),
        pause,
        numbers,
        show_new,
        reveal: hide_items.as_ref().map(|(_, r)| r.clone()),
        hide: hide_items.map(|(h, _)| h),
        awake,
        awake_text: Mutex::default(),
        awake_lid,
        powerbank,
        lid_menu,
        lid_armed,
        lid_skip,
        lid_cancel,
        lid_shown: Mutex::default(),
        schedule_menu,
        schedule_enabled,
        schedule_when,
        schedule_skip,
        schedule_cancel,
        schedule_postpone,
        schedule_shown: Mutex::default(),
        pomo_skip,
        mute_menu,
        mute_text: Mutex::default(),
        awake_for,
        awake_clock,
        awake_clock_shown: Mutex::default(),
        mode_checks,
        mode_undo,
        mode_shown: Mutex::new((None, false)),
        all,
    })
}

/// Whether the entries of a menu group can work on this platform.
fn in_menu(group: &str, caps: &crate::platform::Capabilities) -> bool {
    match group {
        "lid" => caps.lid_action,
        "awake_lid" | "powerbank" | "schedule" => caps.privileged_helper,
        // Graphs are drawn into menu bar items. The tray tooltip has words only.
        "numbers" => caps.native,
        _ => true,
    }
}

/// Menu group of the "Show <app>" entry: shown with the hide entries, and only while `show_new`.
const SHOW_NEW_GROUP: &str = "hide_new";

/// The places of `groups` (one per menu entry) in the order you chose. Without one everything stays where it is.
/// Entries without a group are Top Frame's own frame: its name on top, then your entries, then the rest.
fn menu_order(groups: &[&str], order: &[String]) -> Vec<usize> {
    let mut at: Vec<usize> = (0..groups.len()).collect();
    if order.is_empty() {
        return at;
    }
    let head = groups.iter().take_while(|g| g.is_empty()).count();
    let rank = |i: &usize| match groups[*i] {
        _ if *i < head => 0,
        "" => usize::MAX,
        g => {
            let g = if g == SHOW_NEW_GROUP { "hide" } else { g };
            1 + order.iter().position(|o| o == g).unwrap_or(order.len())
        }
    };
    at.sort_by_key(rank); // stable: entries of one group keep their order
    at
}

/// (Re)fills `menu` with every entry whose group is not in `hide`, never two separators in a row.
fn fill_menu(menu: &Menu<Wry>, all: &[(&'static str, MenuItemKind<Wry>)], cfg: &Settings, show_new: bool) {
    let hide = &cfg.menu_hide;
    for it in menu.items().unwrap_or_default() {
        let _ = menu.remove(&it);
    }
    let mut last_sep = true;
    let hidden = |g: &str| hide.iter().any(|h| h == g);
    let groups: Vec<&str> = all.iter().map(|(g, _)| *g).collect();
    let shown: Vec<&MenuItemKind<Wry>> = menu_order(&groups, &cfg.menu_order)
        .into_iter()
        .map(|i| &all[i])
        .filter(|(g, _)| match *g {
            "" => true,
            SHOW_NEW_GROUP => show_new && !hidden("hide"),
            g => !hidden(g),
        })
        .map(|(_, i)| i)
        .collect();
    for it in shown {
        let is_sep = matches!(it, MenuItemKind::Predefined(_));
        if !(is_sep && last_sep) {
            let _ = menu.append(it);
        }
        last_sep = is_sep;
    }
}

/// Pauses monitoring until it is switched on again, or resumes it. Ends a timed pause either way.
fn set_paused(app: &AppHandle, paused: bool) {
    set_paused_until(app, paused, 0);
}

/// `until`: the unix time monitoring resumes by itself; 0 = when it is switched on again.
fn set_paused_until(app: &AppHandle, paused: bool, until: u64) {
    let st = app.state::<AppState>();
    if let Err(e) = update_cfg(&st, |c| (c.paused, c.paused_until) = (paused, until)) {
        alerts::notify("Pause not saved", &e);
    }
    sync_pause_menu(&st);
    st.wake();
}

/// The menu's check and, while a timed pause runs, the time left.
fn sync_pause_menu(st: &AppState) {
    let Some(m) = st.menu.get() else { return };
    let (paused, until) = {
        let cfg = lock(&st.cfg);
        (cfg.paused, cfg.paused_until)
    };
    let _ = m.pause.set_checked(paused);
    let _ = m.pause.set_text(match until.saturating_sub(history::unix_now()) {
        left if paused && left > 0 => format!("Pause monitoring · {} left", span(left)),
        _ => "Pause monitoring".into(),
    });
}

/// Pauses monitoring for `secs`, then resumes it even while the menu is closed. The menu item
/// shows the time left.
fn pause_for(app: &AppHandle, secs: u64) {
    set_paused_until(app, true, history::unix_now() + secs);
    watch_pause(app);
}

/// Resumes monitoring when a timed pause is over: by the wall clock, so the time the Mac slept counts,
/// and from the settings file, so a restart in between does not leave it paused for good.
fn watch_pause(app: &AppHandle) {
    let until = lock(&app.state::<AppState>().cfg).paused_until;
    if until == 0 {
        return;
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let st = a.state::<AppState>();
            // Resumed by hand, or paused anew: that pause has its own watcher.
            let ours = {
                let cfg = lock(&st.cfg);
                cfg.paused && cfg.paused_until == until
            };
            if !ours {
                return;
            }
            let left = until.saturating_sub(history::unix_now());
            if left == 0 {
                set_paused(&a, false);
                return;
            }
            sync_pause_menu(&st);
            tokio::time::sleep(Duration::from_secs(left.min(30))).await;
        }
    });
}

/// Seconds from `now` until today's `hour`:00 (local time); `None` once that hour has passed.
fn secs_to_clock(now: DateTime<Local>, hour: u32) -> Option<u64> {
    let end = now.date_naive().and_hms_opt(hour, 0, 0)?.and_local_timezone(Local).earliest()?;
    u64::try_from((end - now).num_seconds()).ok().filter(|s| *s > 0)
}

/// Shows the "Keep awake for" clock entries whose hour is still ahead, in hour order.
fn sync_awake_clock(st: &AppState) {
    let Some(m) = st.menu.get() else { return };
    let ahead: Vec<u32> = m.awake_clock.iter().map(|(h, _)| *h).filter(|h| secs_to_clock(Local::now(), *h).is_some()).collect();
    if menu_changed(&m.awake_clock_shown, &ahead, false) {
        for (_, item) in &m.awake_clock {
            let _ = m.awake_for.remove(item);
        }
        for (h, item) in &m.awake_clock {
            if ahead.contains(h) {
                let _ = m.awake_for.append(item);
            }
        }
    }
}

/// Checks the active mode in the Modes submenu and enables Undo while an automatic switch can be
/// undone. `force` redraws even when nothing changed: a click has already toggled its check.
fn sync_modes_menu(st: &AppState, force: bool) {
    let Some(m) = st.menu.get() else { return };
    let now = (active_mode(st), lock(&st.modes).automatic());
    if menu_changed(&m.mode_shown, &now, force) {
        for (mode, item) in &m.mode_checks {
            let _ = item.set_checked(now.0 == Some(*mode));
        }
        let _ = m.mode_undo.set_enabled(now.1);
    }
}

/// Menu: a failed arm says why.
fn lid_arm_menu(app: &AppHandle, secs: Option<u64>) {
    if let Err(e) = lid_arm(app, secs) {
        alerts::notify("Lid action", &format!("Not armed: {e}."));
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    if let Some(url) = plugins::link_for_menu_id(id) {
        let _ = open_with_system(&url);
        return;
    }
    if let Some(mode) = id.strip_prefix("mode:") {
        let _ = mode_action(&st, mode);
        sync_modes_menu(&st, true);
        return;
    }
    if itemmenu::run(id) {
        return;
    }
    if let Some(icon) = id.strip_prefix(itemmenu::ICON) {
        return icon_open_now(app, icon, false);
    }
    if let Some(bundle) = id.strip_prefix("folder-app:").filter(|s| crate::settings::valid_bundle_id(s)) {
        let _ = crate::extras::open_app(bundle);
        return;
    }
    match id {
        "open" => ui::open(app, "popover", None),
        "settings" => ui::open(app, "settings", None),
        "check_update" => check_update_notice(),
        "copy_stats" => {
            if tools::copy_text(&stats_text(&st)) {
                alerts::notify("Stats copied", "CPU, memory, disk, network, battery and ping, as plain text.");
            }
        }
        "copy_diag" => {
            let items = bar_report(&lock(&st.bar));
            if tools::copy_text(&diagnostics(&st, items)) {
                alerts::notify("Diagnostics copied", "The same report as `topframe doctor`. Paste it into a bug report.");
            } else {
                alerts::notify("Diagnostics not copied", "The clipboard is unavailable. Try again.");
            }
        }
        "pause" => {
            // Read first: a guard in the call's arguments would still be held when set_paused locks.
            let on = !lock(&st.cfg).paused;
            set_paused(app, on);
        }
        id if id.starts_with("pause_for_") => {
            if let Ok(m) = id[10..].parse::<u64>() {
                pause_for(app, m * 60);
            }
        }
        "numbers" => {
            let on = update_cfg(&st, |c| {
                c.bar_text_only = !c.bar_text_only;
                c.bar_text_only
            })
            .unwrap_or_else(|e| {
                alerts::notify("Setting not saved", &e);
                lock(&st.cfg).bar_text_only
            });
            if let Some(m) = st.menu.get() {
                let _ = m.numbers.set_checked(on);
            }
            st.wake();
        }
        "hide" => hide_toggle(app),
        "reveal_all" => hide_reveal_all(app),
        "awake" => awake_toggle(app),
        "awake_lid" => awake_lid_toggle(app),
        // Not on this thread: switching Low Power Mode waits for `pmset`, up to two seconds.
        "powerbank" => {
            let (a, on) = (app.clone(), !powerbank_on(&st));
            thread::spawn(move || powerbank_set(&a, on));
        }
        "lid_arm" => {
            if lock(&st.lid).armed {
                lid_disarm(app, "from the menu");
            } else {
                lid_arm_menu(app, None);
            }
        }
        id if id.starts_with("lid_arm_") => {
            if let Ok(m) = id[8..].parse::<u64>() {
                lid_arm_menu(app, Some(m * 60));
            }
        }
        "lid_skip" => {
            let on = !lock(&st.lid).skip_next;
            lid_skip(app, on);
        }
        "lid_cancel" => lid_cancel(app),
        "lid_preview" => {
            let cfg = lock(&st.cfg).lid.clone();
            lid_countdown(app, &cfg, true);
        }
        "lid_test" => {
            if let Err(e) = lid_test(app, 30) {
                alerts::notify("Lid test", &e);
            } else {
                alerts::notify("Lid test", "For 30 s, closing and opening the lid is logged; nothing runs.");
            }
        }
        "lid_report" => {
            let report = lid_report(&st);
            if tools::copy_text(&report) {
                alerts::notify("Lid report copied", "Paste it into a bug report.");
            }
        }
        "lid_settings" => ui::open_section(app, "lid"),
        "schedule_enabled" => {
            let on = !lock(&st.cfg).schedule.enabled;
            if let Err(e) = schedule_set_enabled(app, on) {
                alerts::notify("Scheduled power", &e);
            }
        }
        "schedule_skip" => {
            let on = lock(&st.schedule).skipped.is_none();
            if let Err(e) = schedule_set_skip(app, on) {
                alerts::notify("Scheduled power", &e);
            }
        }
        "schedule_cancel" => {
            schedule_user_cancel(&st, "from the menu");
        }
        "schedule_postpone" => {
            if let Err(e) = schedule_postpone(app, schedule::POSTPONE_MIN) {
                alerts::notify("Scheduled power", &e);
            }
        }
        "schedule_settings" => ui::open_section(app, "schedule"),
        "hide_show_new" => {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || hide_show_new(&a));
        }
        "awake_extend" => awake_extend(app),
        id if id.starts_with("awake_until_") => {
            if let Some(secs) = id[12..].parse::<u32>().ok().and_then(|h| secs_to_clock(Local::now(), h)) {
                awake_start(app, Some(secs), false);
            }
        }
        id if id.starts_with("awake_") => {
            if let Ok(m) = id[6..].parse::<u64>() {
                awake_start(app, (m > 0).then_some(m * 60), false);
            }
        }
        "timer_stop" => timer_stop(&st),
        "timer_pause" => {
            if let Err(e) = timer_toggle_pause(app) {
                alerts::notify("Timer", &e);
            }
        }
        "pomo_skip" => {
            if let Err(e) = pomo_skip(app) {
                alerts::notify("Skip break", &e);
            }
        }
        "mute_60" => mute_for(app, 60),
        "mute_120" => mute_for(app, 120),
        "mute_cancel" => mute_cancel(app),
        id if id.starts_with("timer") => {
            if let Ok(m) = id[5..].parse::<u64>() {
                timer_start(app, m * 60);
            }
        }
        "quit" => quit_from_menu(app),
        _ => {}
    }
}

/// What a quit would cut short, for the confirmation; `None` when nothing is running.
fn quit_warning(awake: bool, timer: bool, lid: bool) -> Option<String> {
    let parts: Vec<&str> = [(awake, "keep-awake"), (timer, "the timer"), (lid, "the armed lid action")]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| name)
        .collect();
    (!parts.is_empty()).then(|| format!("Quitting now stops {}.", parts.join(", ")))
}

/// Asks before quitting with something running; with nothing running it quits at once. Quit from
/// the CLI and the URL scheme does not ask: those are explicit commands from a script or a shell.
fn quit_from_menu(app: &AppHandle) {
    let st = app.state::<AppState>();
    let (lid_armed, lid_pending) = {
        let lid = lock(&st.lid);
        (lid.armed, lid.pending.is_some())
    };
    // The question is an AppleScript dialog. Without one the answer would always be "no", and Quit
    // would do nothing on Windows and Linux while a timer runs.
    let ask = cfg!(target_os = "macos");
    let warning = quit_warning(awake_on(&st), timer_left(&st).is_some(), lid_armed || lid_pending).filter(|_| ask);
    let Some(warning) = warning else {
        app.exit(0);
        return;
    };
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        // osascript blocks until the dialog is answered; a dismissed or timed-out dialog keeps the app.
        let script = format!(
            "display dialog \"{warning} Quit Top Frame anyway?\" with title \"Top Frame\" buttons {{\"Cancel\", \"Quit Anyway\"}} default button \"Cancel\" cancel button \"Cancel\""
        );
        let quit = blocking(move || tools::run_timeout("/usr/bin/osascript", &["-e", &script], 600)).await;
        if quit.ok().flatten().is_some_and(|out| out.contains("button returned:Quit Anyway")) {
            a.exit(0);
        }
    });
}

/// Shortcuts registered now, with the `HOTKEYS` id each one runs.
static HOTKEYS_ON: Mutex<Vec<(tauri_plugin_global_shortcut::Shortcut, String)>> = Mutex::new(Vec::new());

/// The accelerator for a `HOTKEYS` id: the user's choice, else the default ("" = none).
fn hotkey_of<'a>(cfg: &'a Settings, id: &str) -> &'a str {
    cfg.hotkeys.get(id).map_or_else(|| crate::settings::HOTKEYS.iter().find(|h| h.0 == id).map_or("", |h| h.1), String::as_str)
}

/// The menu symbols for a `HOTKEYS` accelerator in macOS order: `Alt+Cmd+KeyA` is "⌥⌘A", "" for none.
fn accel_symbols(accel: &str) -> String {
    let (mut ctrl, mut alt, mut shift, mut cmd, mut key) = (false, false, false, false, String::new());
    for part in accel.split('+').filter(|p| !p.is_empty()) {
        match part {
            "Ctrl" => ctrl = true,
            "Alt" => alt = true,
            "Shift" => shift = true,
            "Cmd" | "CmdOrCtrl" => cmd = true,
            "Comma" => key = ",".into(),
            "Period" => key = ".".into(),
            "Slash" => key = "/".into(),
            k => key = k.strip_prefix("Key").or_else(|| k.strip_prefix("Digit")).unwrap_or(k).into(),
        }
    }
    let mods: String = [(ctrl, '⌃'), (alt, '⌥'), (shift, '⇧'), (cmd, '⌘')].iter().filter(|m| m.0).map(|m| m.1).collect();
    if key.is_empty() {
        String::new()
    } else {
        mods + &key
    }
}

/// A menu item's text with its shortcut after it, or just the title when the shortcut is cleared.
fn menu_label(title: &str, accel: &str) -> String {
    match accel_symbols(accel) {
        s if s.is_empty() => title.into(),
        s => format!("{title}    {s}"),
    }
}

/// Global shortcuts work on every Mac; the hide ones only where hiding does. A shortcut another
/// app holds is skipped: not an error worth failing start-up for.
fn register_hotkeys(app: &AppHandle, cfg: &Settings) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut on = lock(&HOTKEYS_ON);
    on.clear();
    for (id, _, _) in crate::settings::HOTKEYS {
        let needs_hide = matches!(id, "toggle" | "reveal_all" | "reveal_always" | "bar" | "find" | "notifications");
        if needs_hide && !hide::supported() || id == "color" && !cfg!(target_os = "macos") {
            continue;
        }
        let Ok(sc) = hotkey_of(cfg, id).parse::<Shortcut>() else { continue };
        if on.iter().any(|(k, _)| k.id() == sc.id()) {
            continue; // the same keys twice: the first action keeps them
        }
        if gs.register(sc).is_ok() {
            on.push((sc, id.to_string()));
        }
    }
    // A menu bar folder's own accelerator, stored with the folder; `folder:NAME` routes it back.
    for folder in &cfg.layouts.folders {
        let Ok(sc) = folder.hotkey.parse::<Shortcut>() else { continue };
        if on.iter().any(|(k, _)| k.id() == sc.id()) {
            continue;
        }
        if gs.register(sc).is_ok() {
            on.push((sc, format!("folder:{}", folder.name)));
        }
    }
    // An icon's own shortcut, which opens its menu.
    for (id, keys) in cfg.hide.icon_keys.iter().filter(|_| hide::supported()) {
        let Ok(sc) = keys.parse::<Shortcut>() else { continue };
        if !on.iter().any(|(k, _)| k.id() == sc.id()) && gs.register(sc).is_ok() {
            on.push((sc, format!("icon:{id}")));
        }
    }
}

fn hotkey_action(app: &AppHandle, id: &str) {
    if let Some(name) = id.strip_prefix("folder:") {
        let st = app.state::<AppState>();
        let _ = folder_action(app, &st, &format!("open {name}"));
        return;
    }
    if let Some(icon) = id.strip_prefix("icon:") {
        return icon_open_now(app, icon, false);
    }
    match id {
        "toggle" => hide_toggle(app),
        "notifications" => open_notifications(app),
        "reveal_all" => hide_reveal_all(app),
        "reveal_always" => hide_toggle_always(app),
        "bar" => hidden_bar(app),
        "color" => pick_color(app),
        "dashboard" => ui::open(app, "popover", None),
        "find" => ui::open_section_popover(app, "search"),
        "folder_cycle" => {
            let st = app.state::<AppState>();
            let _ = folder_action(app, &st, "cycle");
        }
        "awake" => awake_toggle(app),
        "pause" => {
            let on = !lock(&app.state::<AppState>().cfg).paused;
            set_paused(app, on);
        }
        "timer" => {
            let st = app.state::<AppState>();
            if timer_left(&st).is_some() {
                timer_stop(&st);
            } else {
                timer_start(app, 25 * 60);
            }
        }
        // Cycle the focus / energy profiles: Performance, Silent, Battery, then Restore.
        // Off the main thread: the switch may wait for the administrator dialog.
        "profile_cycle" => {
            let a = app.clone();
            thread::spawn(move || profile_cycle(&a.state::<AppState>()));
        }
        _ => {}
    }
}

fn rebuild_bar(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let st = a.state::<AppState>();
            let cfg = st.effective_cfg();
            // An allow-list stays in place meanwhile: Top Frame is on it, so macOS places the new items all the same,
            // and no hidden icon shows for a moment. `hide_after_placed` looks whether they did arrive.
            let mode = hide::mode();
            let meeting = active_mode(&st) == Some(modes::Mode::Meeting) && hide::supported();
            if let Some(m) = st.menu.get() {
                if let Err(e) = bar::rebuild(&a, &mut lock(&st.bar), &cfg, &m.menu) {
                    eprintln!("topframe: menu bar items: {e}");
                }
            }
            if let Err(e) = layouts::sync_tray(&a, &cfg.layouts, active_mode(&st) != Some(modes::Mode::Meeting)) {
                eprintln!("topframe: folder menu: {e}");
            }
            match mode {
                // The list was a meeting's that is over: `sync_mode` hides again.
                hide::Mode::All if !meeting => {}
                // The new settings may also pick other apps (a folder, another layout).
                _ => hide_after_placed(&a, mode),
            }
            st.wake();
        })
    });
}

/// Rebuild Top Frame's built-in menu bar items. Call on the main thread.
pub(crate) fn rebuild_own_bar(app: &AppHandle) {
    let st = app.state::<AppState>();
    let cfg = st.effective_cfg();
    if let Some(m) = st.menu.get() {
        if let Err(e) = bar::rebuild(app, &mut lock(&st.bar), &cfg, &m.menu) {
            eprintln!("topframe: menu bar items: {e}");
        }
    }
}

/// Hides (or reveals) once macOS has placed Top Frame's own status items, every one of them: an assertion swallows
/// those it finds unplaced for good, so CPU and memory would be gone with the clock. Should one not arrive while a list
/// is held, that is let go for a moment. Any hide change in the meantime cancels this (#119).
pub(crate) fn hide_after_placed(app: &AppHandle, mode: hide::Mode) {
    let a = app.clone();
    let gen = app.state::<AppState>().hide_gen.load(Relaxed);
    // From the main thread, so behind a rebuild that is still queued there: the wait must not take the
    // items that are about to go for the new ones.
    let _ = app.run_on_main_thread(move || {
        tauri::async_runtime::spawn(async move {
            let mut wait = PlaceWait::new(Instant::now());
            loop {
                let b = a.clone();
                let missing = on_main(&a, move || unplaced_items(&b)).await.unwrap_or_default();
                if wait.over(missing.len(), Instant::now()) {
                    if missing.is_empty() || !hide::is_active() || !may_lift() {
                        break;
                    }
                    debug(&format!("menu bar: not placed, letting go of the allow-list: {}", missing.join(", ")));
                    on_main(&a, hide::lift).await;
                    wait = PlaceWait::new(Instant::now());
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
                if a.state::<AppState>().hide_gen.load(Relaxed) != gen {
                    return;
                }
            }
            // Placement is seen before the frames settle: a short pause keeps the assertion from
            // landing mid-layout.
            tokio::time::sleep(Duration::from_millis(300)).await;
            // Back to Mode::All means back to a meeting's bare bar: if the meeting is over, `sync_mode` hides again.
            let meeting = active_mode(&a.state::<AppState>()) == Some(modes::Mode::Meeting);
            if mode != hide::Mode::All || meeting {
                hide_post_as(&a, mode, gen, false);
            }
        });
    });
}

/// What Top Frame's own items still miss, by name: the modules, plugins and folders macOS has not placed, and the first
/// numbers, which decide whether some items show at all. Main thread only.
fn unplaced_items(app: &AppHandle) -> Vec<String> {
    let st = app.state::<AppState>();
    let bar = lock(&st.bar);
    let mut out = bar::unplaced_modules(&bar);
    if !bar.updated() {
        out.push("the first numbers".into());
    }
    drop(bar);
    out.extend(plugins::unplaced());
    out.extend(layouts::unplaced());
    out
}

/// Whether the allow-list may be let go to get an item placed: every 10 minutes at most, because it shows every hidden
/// icon and does not help when the bar is full.
fn may_lift() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = lock(&LAST);
    let may = last.is_none_or(|at| at.elapsed() >= Duration::from_secs(600));
    if may {
        *last = Some(Instant::now());
    }
    may
}

/// How long `hide_after_placed` waits. An item can stay out for good, because the bar is full: waiting ends when no
/// other one came in for a moment, and after 3 s in any case.
struct PlaceWait {
    since: Instant,
    /// The number of missing items, and when it last changed.
    missing: Option<(usize, Instant)>,
}

impl PlaceWait {
    fn new(now: Instant) -> Self {
        Self { since: now, missing: None }
    }

    fn over(&mut self, missing: usize, now: Instant) -> bool {
        if now.saturating_duration_since(self.since) >= Duration::from_secs(3) {
            return true;
        }
        let at = match self.missing {
            Some((n, at)) if n == missing => at,
            _ => now,
        };
        self.missing = Some((missing, at));
        missing == 0 || now.saturating_duration_since(at) >= Duration::from_millis(1200)
    }
}

/// What `watch_apps` remembers between its checks. Main thread only.
#[derive(Default)]
struct Watch {
    apps: hide::AppWatch,
    retry: hide::Retry,
    /// Monotonic and wall clock at the last check: a sleep shows as wall time with no monotonic time.
    last_tick: Option<(Instant, SystemTime)>,
    screens: Option<Vec<[f64; 4]>>,
    /// The picked apps that ran at the last look, with their process ids.
    picked: Vec<(String, i32)>,
    /// Until when every look applies hiding again: macOS takes a moment to list an app that started.
    fresh_until: Option<Instant>,
    /// New apps already named as hidden this session, so each is named once (#306).
    told: Vec<String>,
}

thread_local! {
    static WATCH: RefCell<Watch> = RefCell::new(Watch::default());
}

/// Bundle ids of the apps in the menu bar folders.
fn folder_apps(st: &AppState) -> Vec<String> {
    lock(&st.cfg).layouts.folders.iter().flat_map(|f| f.apps.iter().cloned()).collect()
}

/// The hide rules the menu bar applies: folder apps count as Always Hidden, so a reveal keeps them
/// in their folder (#72).
fn hide_rules(st: &AppState, rules: &HideSettings) -> HideSettings {
    moments::apply(hide::with_folder_apps(rules, &folder_apps(st)), &moments::now())
}

/// Applies hiding again in the mode it is in, after something it depends on changed. Any thread.
fn rehide(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let cfg = a.state::<AppState>().effective_cfg().hide.clone();
            if !cfg.enabled || hide::mode() == hide::Mode::All || !hide::is_active() && hide::settling() {
                return;
            }
            if let Err(e) = do_hide(&a, hide::mode(), &cfg, false) {
                eprintln!("topframe: hide: {e}");
            }
        })
    });
}

/// Icons that come back while they matter (`moments`), and Live Activities (`liveact`). Runs with every tick.
fn moments_tick(app: &AppHandle, cfg: &HideSettings, snap: &stats::Snapshot) {
    let wifi = || match &snap.wifi {
        Some(w) => w.on.then(|| w.connected()),
        None => crate::wifi::read().and_then(|w| w.on.then(|| w.connected())),
    };
    let mut changed = moments::look(cfg, snap.battery.as_ref(), wifi, &snap.ifaces);
    let a = app.clone();
    let may = cfg.enabled && cfg.live_activities;
    liveact::watch(may && hide::wants_list(), may, move || a.state::<AppState>().wake());
    let live = cfg.live_activities && liveact::running();
    changed |= hide::LIVE.swap(live, Relaxed) != live;
    if changed {
        debug(&format!("menu bar: {:?}, a Live Activity runs: {live}", moments::now()));
        rehide(app);
    }
}

/// Layouts that switch by themselves and icons with a condition of their own (`when`). Runs with every tick;
/// `needs` is what the sampler was asked to read for them. Returns the mode the rules ask for.
fn when_tick(app: &AppHandle, cfg: &Settings, snap: &stats::Snapshot, needs: when::Needs, call: bool) -> Option<modes::Mode> {
    /// Looking through every running app is not for each tick.
    static RUNNING: Mutex<(Option<Instant>, Vec<String>)> = Mutex::new((None, Vec::new()));
    let st = app.state::<AppState>();
    let mut running = lock(&RUNNING);
    if !needs.apps {
        *running = (None, Vec::new());
    } else if running.0.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
        *running = (Some(Instant::now()), hide::running_ids());
    }
    let front = needs.front.then(mouse::frontmost_id).flatten();
    let facts = when::Facts {
        front: front.as_deref(),
        fullscreen: needs.fullscreen && fullscreen_now(&st),
        battery: snap.battery.as_ref(),
        ssid: snap.wifi.as_ref().and_then(|w| w.ssid.as_deref()),
        vpn: snap.vpn.is_some(),
        external_display: needs.display && lid::external_displays() > 0,
        call,
        running: &running.1,
        now: history::unix_now(),
    };
    let before = layout_in_use(&st, cfg);
    let (icons, mode) = {
        let (mut rt, at) = (lock(&st.when), Instant::now());
        rt.observe_layout(&cfg.layouts.auto, &facts, at);
        (rt.observe_icons(&cfg.hide, hide::supported(), &facts, at), rt.observe_mode(&cfg.mode_when, &facts, at))
    };
    let icons_changed = moments::matter(icons);
    let after = layout_in_use(&st, cfg);
    if after.0 != before.0 {
        debug(&format!("menu bar layout: {:?} (by {:?})", after.0, after.1));
        rebuild_bar(app); // also hides again, with the lists of the new layout
    } else if icons_changed {
        rehide(app);
    }
    mode
}

/// Looks which display the pointer is on while one of them keeps every icon (`hide.show_on`): reveals there, and
/// hides again on the others. Three times a second, because nobody waits for icons; ends with the setting.
fn follow_displays(app: &AppHandle) {
    static RUNS: AtomicBool = AtomicBool::new(false);
    if !hide::supported() || lock(&app.state::<AppState>().cfg).hide.show_on.is_empty() || RUNS.swap(true, Relaxed) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last = None;
        loop {
            let st = app.state::<AppState>();
            let cfg = st.effective_cfg().hide.clone();
            let stop = cfg.show_on.is_empty() || !cfg.enabled;
            let at = if stop { None } else { mouse::pointer_display() };
            if stop || !st.dark.load(Relaxed) && moments::look_again(&last, at, &cfg.show_on) {
                last = at.map(|id| (id, cfg.show_on.clone()));
                let name = match at {
                    Some(id) => on_main(&app, move || bar::display_name(id)).await.unwrap_or_default(),
                    None => String::new(),
                };
                if moments::on_display(&name, &cfg.show_on) && cfg.enabled {
                    hide_to(&app, if moments::shown_here() { hide::Mode::Revealed } else { hide::Mode::Hidden });
                }
            }
            if stop {
                RUNS.store(false, Relaxed);
                return;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    });
}

/// Settings › Menu bar › Colour: draws what the settings and the moment ask for, or takes it away.
fn tint_update(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let st = a.state::<AppState>();
            let cfg = lock(&st.cfg).tint.clone();
            color::show(color::paint(&cfg, st.trouble.load(Relaxed)).as_ref());
        })
    });
}

/// The screen's colour picker, over whatever is in front.
fn pick_color(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| crate::platform::proc::autorelease(color::pick));
}

/// `topframe tint [off | on | COLOUR [COLOUR2]]`: one colour, or two that run into each other.
fn tint_cmd(tint: &mut TintSettings, arg: &str) -> Result<(), String> {
    let usage = || "use: topframe tint off | on | RRGGBB [RRGGBB]".to_string();
    let words: Vec<&str> = arg.split_whitespace().collect();
    match words.as_slice() {
        [] => {}
        ["off"] => tint.style = "off".into(),
        ["on"] => {
            if tint.style == "off" {
                tint.style = "solid".into();
            }
        }
        [one] => {
            tint.color = color::hex(one).ok_or_else(usage)?;
            tint.style = "solid".into();
        }
        [one, two] => {
            (tint.color, tint.color2) = (color::hex(one).ok_or_else(usage)?, color::hex(two).ok_or_else(usage)?);
            tint.style = "gradient".into();
        }
        _ => return Err(usage()),
    }
    Ok(())
}

/// Per-display bars (#265): when the menu-bar display changes, rebuild the items for the new
/// display's list. Nothing to do until a per-display list is set. Main thread, because AppKit
/// names a screen only there.
fn watch_display(app: &AppHandle) {
    if lock(&app.state::<AppState>().cfg).bar_displays.is_empty() {
        return;
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let st = a.state::<AppState>();
            if lock(&st.cfg).bar_displays.is_empty() {
                return;
            }
            let now = bar::active_display();
            if now.is_empty() {
                return;
            }
            // Swap under the lock, then rebuild after it is released: `rebuild_bar` locks `cfg`, not
            // `display`, but holding a guard across the call would be needless.
            if *lock(&st.display) == now {
                return;
            }
            *lock(&st.display) = now;
            rebuild_bar(&a);
        })
    });
}

/// Periodic reconcile of the hide state, every 2 s while hiding is on. Main thread.
/// - After a sleep or a display change macOS drops the menu bar items: they are rebuilt, and hiding
///   is applied again once they are placed.
/// - Hiding not all in place (`hide::unfinished`): applied again, backing off.
/// - A hidden icon that could not be brought back (`hide::stuck`): tried again, backing off.
/// - Apps launching or quitting (#73, #68): hiding is applied again once the change is seen twice. A picked
///   app that starts, or starts again, counts at the first look: macOS forgets the switch of an app it knows
///   by path when that app quits.
/// - Input Monitoring granted after start (#114): the mouse monitor is installed.
fn watch_apps(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let st = a.state::<AppState>();
            let cfg = st.effective_cfg();
            let now = Instant::now();
            let wall = SystemTime::now();
            let screens = mouse::screen_frames();
            let (woke, screens_changed) = WATCH.with(|w| {
                let mut w = w.borrow_mut();
                let woke = w
                    .last_tick
                    .replace((now, wall))
                    .is_some_and(|(mono, at)| hide::slept(now - mono, wall.duration_since(at).unwrap_or_default()));
                let changed = w.screens.as_ref().is_some_and(|old| *old != screens);
                w.screens = Some(screens);
                (woke, changed)
            });
            let meeting = active_mode(&st) == Some(modes::Mode::Meeting);
            if hide::stuck() && !meeting {
                if WATCH.with(|w| w.borrow().retry.due(now)) {
                    hide::deactivate();
                    WATCH.with(|w| w.borrow_mut().retry.attempted(now));
                    announce_problem();
                }
                if !woke && !screens_changed {
                    return;
                }
            }
            if !cfg.hide.enabled || !hide::supported() {
                return;
            }
            if woke || screens_changed {
                debug("menu bar: the Mac woke or the displays changed, rebuilding the items");
                rebuild_bar(&a);
                return;
            }
            if wants_mouse(&cfg.hide) && !mouse::live() && mouse::input_monitoring() {
                sync_mouse(&a, &cfg.hide);
            }
            if meeting {
                return;
            }
            let rules = hide_rules(&st, &cfg.hide);
            // Fresh installs leave every icon visible. There is nothing to reconcile until an icon is picked.
            if hide::hides_nothing(&rules) && !hide::holding() && !hide::unfinished() {
                return;
            }
            let running = hide::running();
            let picked = hide::picked(&rules, &running);
            let running = hide::ids_of(&running);
            let before = WATCH.with(|w| w.borrow().apps.seen().to_vec());
            let started = running.iter().filter(|id| !before.contains(id)).cloned().collect::<Vec<_>>();
            // Looked at in every mode, so the baseline is current when hiding starts again (#73).
            let apps_changed = WATCH.with(|w| {
                let mut w = w.borrow_mut();
                let restarted = picked.iter().any(|p| !w.picked.contains(p));
                w.picked = picked;
                let changed = w.apps.observe(running);
                if changed || restarted {
                    w.fresh_until = Some(now + Duration::from_secs(10));
                }
                changed
            });
            let mode = hide::mode();
            // Icons are still coming back after a release: `reapply_soon` hides again.
            if mode == hide::Mode::All || !hide::is_active() && hide::settling() {
                return;
            }
            if mode == hide::Mode::Hidden {
                announce_access(&a, &rules);
            }
            let unfinished = hide::unfinished();
            let (fresh, again) = WATCH.with(|w| {
                let mut w = w.borrow_mut();
                let fresh = w.fresh_until.is_some_and(|until| now < until);
                if fresh || !unfinished {
                    w.retry.settled();
                }
                (fresh, unfinished && w.retry.due(now))
            });
            if !fresh && !again {
                return;
            }
            debug("menu bar: running apps changed or hiding is not all in place, checking it");
            // The Dimble way hides every app not in Visible, so a new app is not on the list: a fresh assertion
            // makes sure its icon goes too (#73). Otherwise only a change is applied, so the bar is not re-laid
            // out, and open menus closed, every time an app starts or quits.
            let hidden = mode == hide::Mode::Hidden;
            after_put(&a, hide::apply(&rules, mode, hidden && apps_changed && rules.show_new == Some(false)));
            if again {
                WATCH.with(|w| w.borrow_mut().retry.attempted(now));
                announce_problem();
            }
            if hidden && apps_changed {
                announce_new_hidden(&a, &cfg, &rules, &started);
            }
        })
    });
}

/// Says once per run that macOS keeps icons from being hidden: nothing on the bar would tell.
fn announce_problem() {
    static TOLD: AtomicBool = AtomicBool::new(false);
    if let Some(why) = hide::problem() {
        if !TOLD.swap(true, Relaxed) {
            alerts::notify("Hide icons", &why);
        }
    }
}

/// Asks for macOS's switches when picked apps wait for them (`hide::asks`): the first time ever with the Settings window,
/// where one click allows it, later with a notice, and also when Top Frame had access before. macOS can tie that to one
/// build of an app without a developer's signature, so an update can end it. Once per run.
fn announce_access(app: &AppHandle, rules: &HideSettings) {
    static ASKED: AtomicBool = AtomicBool::new(false);
    static NOTED: AtomicBool = AtomicBool::new(false);
    let st = app.state::<AppState>();
    if hide::misplaced() {
        // The clock was to go and stays: said once per run, and the first time ever with the button that changes it.
        announce_problem();
        let told = st.data_dir.join("misplaced");
        if !told.exists() && std::fs::write(&told, "").is_ok() && st.ui_open.load(Relaxed) == 0 {
            ui::open_section(app, "hide");
        }
    }
    let file = st.data_dir.join("switch-access");
    if !hide::asks() {
        if !NOTED.swap(true, Relaxed) && !switches::no_access() {
            let _ = std::fs::write(&file, "yes");
        }
        return;
    }
    if ASKED.swap(true, Relaxed) {
        return;
    }
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let mut names = hide::status(rules).gone_too;
    let more = names.split_off(names.len().min(3)).len();
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    let title = if before == "yes" { "Allow Top Frame to hide icons again" } else { "One click before Top Frame can hide icons" };
    alerts::notify(
        title,
        &format!(
            "Without it macOS would also hide {}{more}. Click Allow in Settings › Hide icons, and only the icons you pick go.",
            names.join(", ")
        ),
    );
    // Someone who is in Settings already is asked there.
    if std::fs::write(&file, "no").is_ok() && before != "no" && st.ui_open.load(Relaxed) == 0 {
        ui::open_section(app, "hide");
    }
}

/// Opens macOS's panel that gives access to its switches, and hides the picked apps with them once it is allowed.
/// Main thread only.
fn ask_access(app: &AppHandle) -> Result<(), String> {
    let a = app.clone();
    switches::ask(move |answer| {
        let st = a.state::<AppState>();
        let cfg = st.effective_cfg().hide.clone();
        hide::DENIED.store(answer == Some(false), Relaxed);
        // In "Reveal all" there is nothing to hide now, and the next hide finds the access.
        if answer == Some(true) && cfg.enabled && hide::mode() != hide::Mode::All {
            if let Err(e) = do_hide(&a, hide::mode(), &cfg, false) {
                eprintln!("topframe: hide: {e}");
            }
        }
        st.wake();
    })
}

/// Says that settings from before 5.0.4 changed (see `settings::ONLY_PICKS_NOW`), once `saved` made the change last.
fn announce_only_picks(saved: impl FnOnce() -> bool) {
    if crate::settings::ONLY_PICKS_NOW.swap(false, Relaxed) && hide::supported() && saved() {
        alerts::notify(
            "Only the apps you picked are hidden now",
            "To hide every app that is not in Visible again, switch off Keep other apps visible in Settings › Hide icons.",
        );
    }
}

/// Names a new accessory app whose icon is held back because it is in no section, once per app
/// and session, and offers "Show <app>" in the menu (#306). Quiet hours and a mute hold the
/// notice back (Meeting mode never gets here); the menu entry is offered either way. Main thread.
fn announce_new_hidden(app: &AppHandle, cfg: &Settings, rules: &HideSettings, started: &[String]) {
    if started.is_empty() {
        return;
    }
    let told = WATCH.with(|w| w.borrow().told.clone());
    let named = hide::accessory_names(&hide::unsorted_hidden(rules, started, &told));
    let Some((id, name)) = named.last().cloned() else { return };
    WATCH.with(|w| w.borrow_mut().told.extend(named.iter().map(|(id, _)| id.clone())));
    let st = app.state::<AppState>();
    *lock(&st.hide_new) = Some((id, name.clone()));
    sync_show_new(app);
    let hour = chrono::Timelike::hour(&Local::now());
    if !alerts::quiet(hour, cfg.alerts.quiet_from, cfg.alerts.quiet_to) && !muted_at(st.mute_until.load(Relaxed), history::unix_now()) {
        let names = named.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
        alerts::notify(
            &format!("{names} started with the icon hidden"),
            &format!("New apps are hidden. Choose Show {name} in the Top Frame menu to keep it in the menu bar."),
        );
    }
}

/// Puts the "Show <app>" entry in the menu, or takes it out. Main thread.
fn sync_show_new(app: &AppHandle) {
    let st = app.state::<AppState>();
    let Some(m) = st.menu.get() else { return };
    let pending = lock(&st.hide_new).clone();
    if let Some((_, name)) = &pending {
        let _ = m.show_new.set_text(fmt::menu_text(&format!("Show {name} in the menu bar")));
    }
    let cfg = Arc::clone(&lock(&st.cfg));
    fill_menu(&m.menu, &m.all, &cfg, pending.is_some());
}

/// "Show <app>": moves the new app to Visible and hides again without it. Main thread.
fn hide_show_new(app: &AppHandle) {
    let st = app.state::<AppState>();
    let Some((id, _)) = lock(&st.hide_new).take() else { return };
    sync_show_new(app);
    if let Err(e) = update_cfg(&st, |c| {
        if !c.hide.visible.contains(&id) {
            c.hide.visible.push(id.clone());
        }
    }) {
        alerts::notify("Hide icons", &e);
        return;
    }
    if let Err(e) = do_hide(app, hide::mode(), &st.effective_cfg().hide, false) {
        eprintln!("topframe: hide: {e}");
    }
}

/// Reports a failed hide, and after a release (`hide::Applied::Released`) hides again once macOS
/// has put the icons back. Main thread.
fn after_put(app: &AppHandle, r: Result<hide::Applied, String>) {
    match r {
        Err(e) => eprintln!("topframe: hide: {e}"),
        Ok(hide::Applied::Released) => reapply_soon(app),
        Ok(hide::Applied::Done) => {}
    }
}

/// Hides again `hide::SETTLE` after a release, unless a newer hide action came first.
fn reapply_soon(app: &AppHandle) {
    let a = app.clone();
    let gen = app.state::<AppState>().hide_gen.load(Relaxed);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(hide::SETTLE).await;
        let a2 = a.clone();
        let _ = a.run_on_main_thread(move || {
            crate::platform::proc::autorelease(|| {
                let st = a2.state::<AppState>();
                if st.hide_gen.load(Relaxed) != gen || hide::is_active() && !hide::half_way() {
                    return;
                }
                let rules = hide_rules(&st, &st.effective_cfg().hide);
                let r = match hide::mode() {
                    _ if active_mode(&st) == Some(modes::Mode::Meeting) => hide::meeting(&rules),
                    hide::Mode::All if !hide::stuck() => return,
                    mode => hide::apply(&rules, mode, false),
                };
                after_put(&a2, r);
            })
        });
    });
}

/// Puts Top Frame's icons back if macOS dropped them while icons are hidden (after sleep, a
/// display change or a menu bar restart): seen twice in a row, rebuild once, at most every 10 min.
fn watch_icons(app: &AppHandle) {
    static STRIKES: AtomicU64 = AtomicU64::new(0);
    static LAST_FIX: AtomicU64 = AtomicU64::new(0);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let st = a.state::<AppState>();
            if !hide::is_active() || !bar::unplaced(&lock(&st.bar)) {
                STRIKES.store(0, Relaxed);
                return;
            }
            let now = history::unix_now();
            if STRIKES.fetch_add(1, Relaxed) >= 1 && now.saturating_sub(LAST_FIX.load(Relaxed)) >= 600 {
                STRIKES.store(0, Relaxed);
                LAST_FIX.store(now, Relaxed);
                debug("menu bar items were not placed: rebuilding them");
                rebuild_bar(&a);
            }
        })
    });
}

// ------------------------------------------------------------------ hide (Dimble)

/// Switches the menu bar to `mode`. Main thread only.
/// `force` puts a fresh assertion in place even when the allow-list did not change (a hide you asked for).
fn do_hide(app: &AppHandle, mode: hide::Mode, settings: &HideSettings, force: bool) -> Result<(), String> {
    let st = app.state::<AppState>();
    // Not while macOS is still placing Top Frame's own icons: an allow-list would keep them off the bar.
    let fresh = lock(&st.bar).fresh();
    if fresh && mode != hide::Mode::All && !hide::is_active() && !unplaced_items(app).is_empty() {
        hide_after_placed(app, mode);
        return Ok(());
    }
    let cfg = hide_rules(&st, settings);
    // Meeting mode's bare bar wins over every hide action until the meeting ends; before, a
    // rebuild or a re-hide put the normal hiding back in the middle of it.
    let result = if active_mode(&st) == Some(modes::Mode::Meeting) { hide::meeting(&cfg) } else { hide::apply(&cfg, mode, force) };
    if result == Ok(hide::Applied::Released) {
        reapply_soon(app);
    }
    if let Some(item) = st.menu.get().and_then(|m| m.hide.as_ref()) {
        let _ = item.set_checked(hide::mode() == hide::Mode::Hidden);
    }
    st.wake();
    result.map(|_| ())
}

/// Fire-and-forget hide of `mode`, for callers that are not delayed.
fn hide_post(app: &AppHandle, mode: hide::Mode) {
    hide_post_as(app, mode, app.state::<AppState>().hide_gen.load(Relaxed), true);
}

/// Hides to `mode` on the main thread, unless a newer hide action bumped `hide_gen` after `gen` was
/// taken. The check runs on the main thread, where hide actions are serialised, so a stale timer
/// cannot land after a later reveal or hide and undo it. `force`: see `do_hide`.
fn hide_post_as(app: &AppHandle, mode: hide::Mode, gen: u64, force: bool) {
    let cfg = app.state::<AppState>().effective_cfg().hide.clone();
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            if a.state::<AppState>().hide_gen.load(Relaxed) != gen {
                return;
            }
            if let Err(e) = do_hide(&a, mode, &cfg, force) {
                eprintln!("topframe: hide: {e}");
            }
        })
    });
}

/// After a reveal, hide again once the configured delay passes (unless overtaken).
fn schedule_rehide(app: &AppHandle, gen: u64, secs: u32) {
    if secs == 0 {
        return;
    }
    rehide_after(app, gen, secs, !mouse::notifications_open());
}

/// See `schedule_rehide`. `center`: wait for Notification Center to close, too. Not when its window was there before,
/// because then that is a notification on the screen, which can stay for long.
fn rehide_after(app: &AppHandle, gen: u64, secs: u32, center: bool) {
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(secs as u64)).await;
        // Hiding re-lays out the bar, which closes the menu of the icon you revealed to use: wait
        // while a menu is open, for a minute at most (a panel some app never closes must not stop it).
        let until = Instant::now() + Duration::from_secs(60);
        let open = || mouse::menu_open(&mouse::windows()) || center && mouse::notifications_open();
        while Instant::now() < until && a.state::<AppState>().hide_gen.load(Relaxed) == gen && open() {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        moments::show_alone(vec![], vec![]);
        hide_post_as(&a, hide::Mode::Hidden, gen, true);
    });
}

/// Seconds until an automatic re-hide, if the mode has one. Only a normal reveal is temporary:
/// Reveal all (`All`) stays until the next action (#113).
fn rehide_delay(mode: hide::Mode, secs: u32) -> Option<u32> {
    (mode == hide::Mode::Revealed && secs > 0).then_some(secs)
}

/// Goes to `mode`. A normal reveal hides again after the configured delay.
pub fn hide_to(app: &AppHandle, mode: hide::Mode) {
    if !hide::supported() {
        return;
    }
    let st = app.state::<AppState>();
    let secs = lock(&st.cfg).hide.auto_rehide_s;
    let gen = st.hide_gen.fetch_add(1, Relaxed) + 1;
    moments::show_alone(vec![], vec![]);
    hide_post(app, mode);
    if let Some(secs) = rehide_delay(mode, secs).filter(|_| !moments::shown_here()) {
        schedule_rehide(app, gen, secs);
    }
}

/// Shows these hidden icons and no others: apps by bundle id, macOS's own by number. They hide again like after a
/// normal reveal, after 10 s where that is switched off.
fn hide_show_alone(app: &AppHandle, apps: Vec<String>, system: Vec<i32>, secs: u32) {
    let st = app.state::<AppState>();
    let gen = st.hide_gen.fetch_add(1, Relaxed) + 1;
    moments::show_alone(apps, system);
    hide_post_as(app, hide::Mode::Hidden, gen, false);
    schedule_rehide(app, gen, if secs == 0 { 10 } else { secs });
}

/// Shows only what is in Always Hidden, or hides it again.
pub fn hide_toggle_always(app: &AppHandle) {
    let cfg = app.state::<AppState>().effective_cfg().hide.clone();
    if !cfg.enabled || cfg.always_hidden.is_empty() && cfg.system_always_hidden.is_empty() {
        ui::open_section(app, "hide");
    } else if hide::mode() == hide::Mode::Hidden && !moments::alone() {
        hide_show_alone(app, cfg.always_hidden, cfg.system_always_hidden, cfg.auto_rehide_s);
    } else {
        hide_to(app, hide::Mode::Hidden);
    }
}

/// The app or the item of macOS an icon id stands for (`settings::valid_icon_id`).
fn icon_parts(id: &str) -> Result<(String, Option<i32>), String> {
    if !crate::settings::valid_icon_id(id) {
        return Err(format!("no icon called {id}"));
    }
    Ok(match id.strip_prefix("sys:").and_then(|n| n.parse().ok()) {
        Some(n) => (String::new(), Some(n)),
        None => (id.to_string(), None),
    })
}

const CLOCK_ITEM: i32 = 2;
/// Seconds an icon that was brought back stays when nothing opened from it.
const ALONE_S: u32 = 10;

/// Opens the real menu of an icon: brings it back alone if it is hidden, clicks it, and hides it again once its menu
/// is closed. Without Accessibility nothing can click for you, so the icon only comes back for a moment.
async fn icon_open(app: &AppHandle, id: &str, right: bool) -> Result<String, String> {
    let (who, system) = icon_parts(id)?;
    if !hide::supported() {
        return Err("menu bar icons can be opened from here on macOS 27 and later only".into());
    }
    let hiding = lock(&app.state::<AppState>().cfg).hide.enabled;
    let alone = |app: &AppHandle| {
        let apps = if system.is_none() { vec![who.clone()] } else { vec![] };
        hide_show_alone(app, apps, system.into_iter().collect(), ALONE_S);
    };
    if !axbar::trusted() {
        static ASKED: AtomicBool = AtomicBool::new(false);
        // macOS's own question, once: the finder works without a yes, only less well.
        if !ASKED.swap(true, Relaxed) {
            axbar::ask();
        }
        let rules = hide_rules(&app.state::<AppState>(), &app.state::<AppState>().effective_cfg().hide);
        if hiding && hide::mode() == hide::Mode::Hidden && !hide::is_shown(&rules, &who, system) {
            alone(app);
            return Ok("The icon is back for a few seconds. Allow Accessibility for Top Frame and its menu opens from here".into());
        }
        if system.is_none() {
            crate::extras::open_app(&who)?;
        }
        return Ok("Allow Accessibility for Top Frame and the icon's menu opens from here".into());
    }
    let find = || {
        let who = who.clone();
        blocking(move || Ok::<_, String>(axbar::find(&axbar::icons()?, &who, system, axbar::pointer_area()).cloned()))
    };
    let mut at = find().await??;
    let brought = at.is_none();
    if brought {
        if !hiding || hide::mode() == hide::Mode::All {
            return Err("It has no icon on the menu bar right now".into());
        }
        alone(app);
        // Clicked only once it stays in one place: icons slide while the bar makes room.
        let until = Instant::now() + Duration::from_secs(5);
        let mut last: Option<axbar::Icon> = None;
        while at.is_none() {
            if Instant::now() > until {
                return Err("Its icon did not come back. The app may have none right now".into());
            }
            tokio::time::sleep(Duration::from_millis(90)).await;
            let now = find().await??;
            if now.is_some() && now.as_ref().map(|i| i.frame) == last.as_ref().map(|i| i.frame) {
                at = now;
            } else {
                last = now;
            }
        }
    }
    // The clock ignores every click while other items of macOS are hidden, so they come back for as long as it is open.
    let lifted = system == Some(CLOCK_ITEM) && hide::is_active();
    if lifted {
        app.state::<AppState>().hide_gen.fetch_add(1, Relaxed);
        on_main(app, hide::lift).await;
        tokio::time::sleep(Duration::from_millis(250)).await;
        at = find().await??.or(at);
    }
    let gen = app.state::<AppState>().hide_gen.load(Relaxed);
    let point = at.map(|i| i.middle()).ok_or("the icon is gone again")?;
    let clock = system == Some(CLOCK_ITEM);
    let was_open = clock && mouse::notifications_open();
    let clicked = blocking(move || axbar::click(point, right)).await?;
    // Nothing else tells whether macOS took the click. A notification on the screen has the same window as the open
    // panel, so with one there it only counts when the window goes.
    let mut is_open = was_open;
    for _ in 0..if clock && clicked { 15 } else { 0 } {
        tokio::time::sleep(Duration::from_millis(100)).await;
        is_open = mouse::notifications_open();
        if is_open != was_open {
            break;
        }
    }
    if brought || lifted {
        // Hides again soon after its menu or panel is closed.
        rehide_after(app, gen, 2, clock && !was_open);
    }
    match (was_open, is_open) {
        _ if !clicked => Err("a mouse button is held down".into()),
        (false, false) if clock => Err("macOS did not open Notification Center".into()),
        (true, false) => Ok("Closed".into()),
        (true, true) => Ok("Clicked".into()),
        _ => Ok("Opened".into()),
    }
}

/// The icons on the menu bar of the display in use, from left to right.
async fn icon_list() -> Result<Value, String> {
    let icons = blocking(|| {
        let all = axbar::icons()?;
        let shown = |i: &&axbar::Icon| axbar::id_of(i).is_some();
        let list: Vec<Value> = axbar::in_order(&all, axbar::pointer_area())
            .into_iter()
            .filter(shown)
            .map(|i| json!({ "id": axbar::id_of(i), "name": i.name, "own": i.app == hide::OWN_ID }))
            .collect();
        Ok::<_, String>(list)
    })
    .await??;
    to_json(json!({ "icons": icons }))
}

/// Puts one icon next to another with a ⌘-drag, the only way macOS moves an icon that is on the bar.
async fn icon_move(id: &str, next_to: &str, after: bool) -> Result<String, String> {
    let ((who, system), (other, other_system)) = (icon_parts(id)?, icon_parts(next_to)?);
    if id == next_to {
        return Err("pick two different icons".into());
    }
    if [system, other_system].contains(&Some(CLOCK_ITEM)) && (system == Some(CLOCK_ITEM) || after) {
        return Err("macOS keeps the clock at the right end".into());
    }
    if !axbar::trusted() {
        axbar::ask();
        return Err("Allow Accessibility for Top Frame first: icons are moved with a ⌘-drag".into());
    }
    blocking(move || {
        let area = axbar::pointer_area();
        let look = || -> Result<(axbar::Icon, axbar::Icon), String> {
            let all = axbar::icons()?;
            let find = |app: &str, system| axbar::find(&all, app, system, area).cloned();
            let gone = "Both icons have to be on the menu bar: reveal them first";
            Ok((find(&who, system).ok_or(gone)?, find(&other, other_system).ok_or(gone)?))
        };
        let placed = |a: &axbar::Icon, b: &axbar::Icon| (a.frame[0] > b.frame[0]) == after;
        let (from, to) = look()?;
        // Twice at most: a bar that was still moving can leave it one place off.
        for _ in 0..2 {
            let (from, to) = look()?;
            if !axbar::drag(from.middle(), axbar::drop_point(&from, &to, after)) {
                return Err("a mouse button is held down".into());
            }
            thread::sleep(Duration::from_millis(400));
            let (a, b) = look()?;
            let between = |i: &axbar::Icon| i.frame[0] > a.frame[0].min(b.frame[0]) && i.frame[0] < a.frame[0].max(b.frame[0]);
            if placed(&a, &b) && !axbar::icons()?.iter().any(|i| i.frame[1] == a.frame[1] && between(i)) {
                return Ok("Moved".to_string());
            }
        }
        let (a, b) = look()?;
        if placed(&a, &b) && !placed(&from, &to) {
            return Ok("Moved, but not right next to it".to_string());
        }
        Err("macOS did not take the move".to_string())
    })
    .await?
}

/// `icon_open` for clicks and shortcuts, where nobody reads the answer.
fn icon_open_now(app: &AppHandle, id: &str, right: bool) {
    let (a, id) = (app.clone(), id.to_string());
    tauri::async_runtime::spawn(async move {
        match icon_open(&a, &id, right).await {
            Ok(text) if ["Opened", "Closed", "Clicked"].contains(&text.as_str()) => {}
            Ok(text) | Err(text) => alerts::notify("Menu bar icon", &text),
        }
    });
}

/// Notification Center, by a click on the clock.
pub fn open_notifications(app: &AppHandle) {
    icon_open_now(app, &format!("sys:{CLOCK_ITEM}"), false);
}

/// Reads the list of an item with a menu of its own again, and shows it when it changed.
pub fn refresh_item_menu(app: &AppHandle, module: &str) {
    let (a, m) = (app.clone(), module.to_string());
    if module == bar::CHEVRON {
        thread::spawn(move || {
            if itemmenu::hidden(hidden_icons(&a)) {
                let b = a.clone();
                let _ = a.run_on_main_thread(move || bar::renew_menu(&b, &lock(&b.state::<AppState>().bar), &m));
            }
        });
        return;
    }
    itemmenu::read(module, move || {
        let b = a.clone();
        let _ = a.run_on_main_thread(move || bar::renew_menu(&b, &lock(&b.state::<AppState>().bar), &m));
    });
}

/// The icons the rules hide: running apps by name, then items of macOS. Not on the main thread: apps' pictures.
fn hidden_icons(app: &AppHandle) -> Vec<itemmenu::Hidden> {
    let st = app.state::<AppState>();
    let cfg = st.effective_cfg().hide.clone();
    if !cfg.enabled {
        return vec![];
    }
    let rules = hide_rules(&st, &cfg);
    let named = |id: &str, name: String| cfg.icon_names.get(id).cloned().unwrap_or(name);
    let apps = hide::running_apps().into_iter().filter(|a| a.id != hide::SYSTEM_UI_SERVER && !hide::is_shown(&rules, &a.id, None));
    let mut list: Vec<itemmenu::Hidden> = apps
        .map(|a| itemmenu::Hidden {
            png: itemmenu::picture(&a.id),
            name: named(&a.id, a.name),
            always: cfg.always_hidden.contains(&a.id),
            id: a.id,
        })
        .collect();
    list.extend(hide::ALL_SYSTEM_ITEMS.iter().filter(|n| !hide::is_shown(&rules, "", Some(**n))).map(|n| {
        let id = format!("sys:{n}");
        itemmenu::Hidden { name: named(&id, hide::system_name(*n).into()), png: None, always: cfg.system_always_hidden.contains(n), id }
    }));
    list
}

/// A click on the clock that macOS ignored, because an allow-list is held: opens Notification Center in its place.
fn pass_clock_click(app: &AppHandle, x: f64, y: f64, display: [f64; 4]) {
    if !hide::is_active() || !axbar::trusted() {
        return;
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let hit = blocking(move || axbar::icons().is_ok_and(|all| axbar::hits(&all, CLOCK_ITEM, (x, y), display)));
        // Also while a notification is on the screen. With the panel open no list is held, and this is not reached.
        if hit.await.unwrap_or(false) {
            open_notifications(&a);
        }
    });
}

/// Tells the user how to get the icons back, because Top Frame's own icons may be hidden too.
/// Once a minute at most; never for the automatic hide after a reveal.
fn announce_hidden(st: &AppState) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = history::unix_now();
    if now.saturating_sub(LAST.load(Relaxed)) >= 60 {
        LAST.store(now, Relaxed);
        let how = match accel_symbols(hotkey_of(&lock(&st.cfg), "toggle")) {
            keys if keys.is_empty() => "Run `topframe reveal`".to_string(),
            keys => format!("Press {keys} or run `topframe reveal`"),
        };
        alerts::notify("Menu bar icons hidden", &format!("{how} to bring them back."));
    }
}

/// The pointer is on the chevron.
static ON_CHEVRON: AtomicBool = AtomicBool::new(false);

pub fn chevron_hover(on: bool) {
    ON_CHEVRON.store(on, Relaxed);
}

/// With the bar or the list under the chevron, a pointer resting on it is about to click: "Reveal on
/// hover" must not bring the icons back under it.
fn hover_held(reveal_as: &str, on_chevron: bool) -> bool {
    on_chevron && reveal_as != "bar"
}

/// Whether a single click on the chevron now opens the bar of hidden icons.
pub fn chevron_opens_panel(app: &AppHandle) -> bool {
    let st = app.state::<AppState>();
    let cfg = st.effective_cfg().hide.clone();
    cfg.reveal_as == "panel"
        && cfg.enabled
        && hide::mode() == hide::Mode::Hidden
        && !moments::alone()
        && !hide::hides_nothing(&hide_rules(&st, &cfg))
}

/// The shortcut for the bar of hidden icons, whatever a click on the chevron does. Again, it closes the bar.
fn hidden_bar(app: &AppHandle) {
    let st = app.state::<AppState>();
    if !st.effective_cfg().hide.enabled {
        ui::open_section(app, "hide");
        return;
    }
    if let Some(at) = on_bar_now(app, |b| bar::chevron_rect(b).or_else(|| bar::anchor(b))).flatten() {
        ui::toggle_panel(app, at);
    }
}

/// A single click on the chevron. With `hide.reveal_as` "panel" the hidden icons show in a small bar
/// under it and the menu bar stays as it is; with icons already back it hides them, like any toggle.
pub fn chevron_click(app: &AppHandle, at: tauri::Rect) {
    if chevron_opens_panel(app) {
        ui::toggle_panel(app, at);
    } else {
        ui::close_panel(app);
        hide_toggle(app);
    }
}

/// Chevron click, menu item and ⌥⌘,: reveal when hidden, hide when revealed. The first use also
/// switches the feature on.
pub fn hide_toggle(app: &AppHandle) {
    if !hide::supported() {
        return;
    }
    let st = app.state::<AppState>();
    // The same effective hide configuration the hide path uses: a selected layout can replace the
    // hide lists, so checking the base settings could open Settings instead of toggling (Astra F49).
    let saved = st.effective_cfg().hide.clone();
    let rules = hide_rules(&st, &saved);
    if hide::hides_nothing(&rules) {
        // Nothing is picked to hide yet: a toggle would silently do nothing, so show where to pick.
        if !rules.enabled {
            hide_enable(app);
        }
        ui::open_section(app, "hide");
        return;
    }
    if !rules.enabled {
        hide_enable(app);
        announce_hidden(&st);
        return;
    }
    let to = if hide::mode() == hide::Mode::Hidden && !moments::alone() { hide::Mode::Revealed } else { hide::Mode::Hidden };
    if to == hide::Mode::Hidden {
        announce_hidden(&st);
    }
    hide_to(app, to);
}

/// First use of hiding: saves it as on, adds the chevron, starts the mouse monitor (click away,
/// hover, middle click), and hides once macOS has placed the new items.
fn hide_enable(app: &AppHandle) {
    let st = app.state::<AppState>();
    let cfg = update_cfg(&st, |c| {
        c.hide.enabled = true;
        c.hide.clone()
    })
    .unwrap_or_else(|e| {
        alerts::notify("Hiding not saved", &e);
        lock(&st.cfg).hide.clone()
    });
    st.hide_gen.fetch_add(1, Relaxed);
    rebuild_bar(app);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || sync_mouse(&a, &cfg));
    hide_after_placed(app, hide::Mode::Hidden);
}

const NOTHING_HIDDEN: &str = "Hiding is off, so no icon is hidden.";

/// Double-click on the chevron, ⌃⌥⌘, and the menu.
pub fn hide_reveal_all(app: &AppHandle) {
    if lock(&app.state::<AppState>().cfg).hide.enabled {
        hide_to(app, hide::Mode::All);
    } else {
        alerts::notify(
            "Nothing to reveal",
            "Hiding is off. Icons missing anyway are hidden by macOS (System Settings › Menu Bar) or do not fit next to the notch.",
        );
    }
}

fn on_mouse(app: &AppHandle, ev: mouse::Event) {
    let st = app.state::<AppState>();
    let cfg = st.effective_cfg().hide.clone();
    match ev {
        mouse::Event::Entered if cfg.hover && hide::mode() == hide::Mode::Hidden => {
            let gen = st.hover_gen.fetch_add(1, Relaxed) + 1;
            let a = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(cfg.hover_delay_ms as u64)).await;
                let held = hover_held(&cfg.reveal_as, ON_CHEVRON.load(Relaxed));
                if a.state::<AppState>().hover_gen.load(Relaxed) == gen && hide::mode() == hide::Mode::Hidden && !held {
                    hide_to(&a, hide::Mode::Revealed);
                }
            });
        }
        mouse::Event::Left => {
            st.hover_gen.fetch_add(1, Relaxed);
            // The chevron may have been made again under the pointer, which then never "left" it.
            chevron_hover(false);
        }
        mouse::Event::ClickAway(x, y) if cfg.click_away && (hide::mode() != hide::Mode::Hidden || moments::alone()) => {
            if !moments::shown_here() && mouse::plain_click((x, y), &mouse::windows()) {
                hide_to(app, hide::Mode::Hidden);
            }
        }
        mouse::Event::MiddleClick if cfg.middle_click && cfg.middle_click_all => {
            if hide::mode() == hide::Mode::All {
                hide_to(app, hide::Mode::Hidden);
            } else {
                hide_reveal_all(app);
            }
        }
        mouse::Event::MiddleClick if cfg.middle_click => hide_toggle(app),
        mouse::Event::BarClick(x, y, frame) => {
            if cfg.clock_click {
                pass_clock_click(app, x, y, frame);
            }
            if cfg.empty_click || cfg.empty_double {
                toggle_on_empty_bar(app, x, y, frame, cfg.empty_click, cfg.empty_double);
            }
        }
        mouse::Event::BarRightClick(x, y, frame) if cfg.empty_right_click => toggle_on_empty_bar(app, x, y, frame, true, false),
        _ => {}
    }
}

/// Reveals or hides after a click on empty menu bar space. App menus open on click, so the check
/// waits a moment: a click that opened one is not "empty".
/// `single`: one click counts. `double`: two reveal every icon.
fn toggle_on_empty_bar(app: &AppHandle, x: f64, y: f64, frame: [f64; 4], single: bool, double: bool) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let now = Instant::now();
    let second = {
        let mut last = lock(&LAST);
        let second = double && bar::double_click(*last, now, bar::double_click_time());
        *last = (!second).then_some(now);
        second
    };
    let a = app.clone();
    let _ = thread::Builder::new().name("bw-barclick".into()).stack_size(256 << 10).spawn(move || {
        thread::sleep(Duration::from_millis(220));
        if mouse::empty_space_on_screen((x, y), &mouse::windows(), frame) {
            if second {
                hide_reveal_all(&a);
            } else if single {
                hide_toggle(&a);
            }
        }
    });
}

/// A gesture that needs the global mouse monitor is switched on.
fn wants_mouse(cfg: &HideSettings) -> bool {
    cfg.hover || cfg.click_away || cfg.middle_click || cfg.empty_click || cfg.empty_double || cfg.empty_right_click || cfg.clock_click
}

/// Installs or removes the global mouse monitor to match the settings. Main thread only.
fn sync_mouse(app: &AppHandle, cfg: &HideSettings) {
    mouse::set_hover_width(cfg.hover_width);
    if hide::supported() && cfg.enabled && wants_mouse(cfg) {
        let a = app.clone();
        let ok = mouse::install(cfg.hover, move |ev| on_mouse(&a, ev));
        debug(&format!("mouse monitor installed: {ok}"));
    } else {
        mouse::uninstall();
    }
}

/// Runs `f` on the main thread and waits for the result. Never call from the main thread.
async fn on_main<T: Send + 'static>(app: &AppHandle, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let _ = tx.send(f());
        })
    })
    .ok()?;
    tokio::time::timeout(Duration::from_secs(5), rx).await.ok()?.ok()
}

/// `on_bar` for code that cannot wait in async: runs at once when already on the main thread.
pub(crate) fn on_bar_now<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&bar::Bar) -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let a = app.clone();
    app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let _ = tx.send(f(&lock(&a.state::<AppState>().bar)));
        })
    })
    .ok()?;
    rx.recv_timeout(Duration::from_secs(5)).ok()
}

/// Asks the status items something, on the main thread. Where an item sits is only answered there, so
/// a caller elsewhere would hold the item list while it waits for a main thread that may be waiting
/// for that list itself (the tick's `refresh`): `topframe doctor` could freeze the app.
async fn on_bar<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&bar::Bar) -> T + Send + 'static) -> Option<T> {
    let a = app.clone();
    on_main(app, move || f(&lock(&a.state::<AppState>().bar))).await
}

/// What the diagnostics report says about the status items: the list, and those macOS left off.
fn bar_report(b: &bar::Bar) -> (String, Vec<String>) {
    (bar::summary(b), bar::unplaced_modules(b))
}

// ------------------------------------------------------------------ commands (UI process, CLI -> here)

#[derive(Serialize)]
struct Dash {
    /// What this build can do on this OS; the dashboard shows the gaps instead of empty switches.
    platform: crate::platform::Capabilities,
    snap: Arc<stats::Snapshot>,
    ping: ping::View,
    paused: bool,
    /// The configured "marks the menu bar item as slow" threshold, sent so the dashboard's Ping
    /// tile can use the same number instead of a hardcoded one.
    ping_warn_ms: u32,
    loss_warn_pct: u32,
    loss_bad_pct: u32,
    battery_low_pct: u32,
    best_ping_target: Option<String>,
    theme_install: Option<Value>,
    version: &'static str,
    awake: bool,
    /// Seconds left of a timed session.
    awake_left: Option<u64>,
    /// Started by a trigger rather than by hand.
    awake_trigger: bool,
    /// Power bank mode is on (charging a phone from the Mac in a bag).
    powerbank: bool,
    /// The trigger that keeps it running, in words.
    awake_why: String,
    /// AI coding agents running now, and which of them work.
    agents: Vec<agents::AgentView>,
    /// (sessions, seconds awake in total) since Top Frame started.
    awake_stats: (u32, u64),
    timer: Option<(u64, u64)>,
    /// The newest finished keep-awake sessions, newest first.
    awake_log: Vec<history::AwakeSession>,
    /// The newest five; `drops_24h` counts all of the last 24 hours.
    outages: Vec<history::Outage>,
    drops_24h: usize,
    /// Share of time the network was up: (last 24 h, last 7 days).
    net_up: (f64, f64),
    hide: hide::Mode,
    /// Hiding is switched on in the settings; off, there is nothing for the Overview's switch to do.
    hide_on: bool,
    lid: LidView,
    /// Pomodoro rounds while they run.
    pomodoro: Option<Pomo>,
    /// The VPN's exit location, when it is known: "City, CC".
    vpn_geo: Option<String>,
    /// The public IP behind it, and how long the tunnel has carried the default route.
    vpn_ip: Option<String>,
    vpn_up_s: Option<u64>,
    /// The tunnel's MTU, from the interface list.
    vpn_mtu: Option<u32>,
    /// Next meeting / reminders / Focus for the bar's popover, from the background probe.
    personal: Value,
    /// Weather and its air quality, for the weather popover. `None` before the first reading.
    weather: Option<weather::Reading>,
    air: Option<weather::AirQuality>,
    /// Honest degradation: why the last weather / air-quality attempt failed, if it did.
    weather_error: Option<String>,
    air_error: Option<String>,
    /// Time Machine's last reading and how old a backup must be to count as stale.
    timemachine: Option<timemachine::Reading>,
    timemachine_stale_hours: u32,
    /// The VPN module's detail: configured services, the confirmed session, and tunnel bytes.
    vpn_detail: VpnDash,
    /// The Wi-Fi roaming log, newest first.
    wifi_roam: Vec<wifi::Roam>,
    /// The system insight pack is switched on: the dashboard shows its card and reads
    /// `system_insights` for the detail.
    insights: bool,
    /// Which power-helper backend is live: SMAppService, LaunchDaemon, or not installed (#B5).
    power_helper: tools::HelperStatus,
    /// The notice left when settings.json had bad values on load (#B9); `null` when clean.
    settings_bad: Option<String>,
}

/// The VPN popover's payload.
#[derive(Serialize, Default)]
struct VpnDash {
    services: Vec<vpn::Entry>,
    session: Option<vpn::Session>,
    /// Bytes (received, sent) on the tunnel interface.
    bytes: Option<(u64, u64)>,
}

/// `TOPFRAME_DEBUG=1` logs UI calls, which is how a headless run proves the web view loaded.
pub(crate) fn debug(msg: &str) {
    if std::env::var_os("TOPFRAME_DEBUG").is_some() {
        eprintln!("topframe ui: {msg}");
    }
}

fn restart_ping(st: &AppState, cfg: &Settings) {
    let mut tasks = lock(&st.tasks);
    tasks.drain(..).for_each(|t| t.abort());
    if powerbank_on(st) {
        ping::clear(&st.ping, cfg);
        return; // charging quietly: no network probes at all
    }
    match monitor_cost(st, active_mode(st)) {
        // Old samples must not stay: alerts, rules and the dashboard would take them for current ones.
        modes::Cost::Minimal => ping::clear(&st.ping, cfg),
        modes::Cost::Reduced => {
            let mut reduced = cfg.clone();
            reduced.loss_mode = "passive".into();
            reduced.dns_probe = false;
            reduced.captive_check = false;
            reduced.public_ip = false;
            *tasks = ping::start(&st.ping, &reduced);
        }
        modes::Cost::Normal => *tasks = ping::start(&st.ping, cfg),
    }
}

fn apply_settings(app: &AppHandle, st: &AppState, settings: Settings) -> Result<Settings, String> {
    let mut new = settings;
    new.sanitize();
    if lock(&st.cfg).alerts.weekly_restarts(&new.alerts) {
        new.alerts.weekly_sent.clear();
    }
    // Arming is runtime state: a settings page opened earlier must not overwrite it.
    new.lid.armed = lock(&st.cfg).lid.armed;
    #[cfg(not(target_os = "macos"))]
    {
        let c = lock(&st.cfg);
        new.awake.lid &= c.awake.lid;
        new.awake.agent_lid &= c.awake.agent_lid;
    }
    new.save(&st.cfg_path).map_err(|e| e.to_string())?;
    webhook::set_hooks(&new.webhooks);
    let old = {
        let mut g = lock(&st.cfg);
        // Armed or disarmed meanwhile (menu, CLI): keep that, and save it if it changed.
        if new.lid.armed != g.lid.armed {
            new.lid.armed = g.lid.armed;
            let _ = new.save(&st.cfg_path);
        }
        std::mem::replace(&mut *g, Arc::new(new.clone()))
    };
    let ping_changed = old.ping_hosts != new.ping_hosts
        || old.ping_interval_s != new.ping_interval_s
        || old.slow_probes_on_battery != new.slow_probes_on_battery
        || old.loss_window != new.loss_window
        || old.loss_mode != new.loss_mode
        || old.active_interval_s != new.active_interval_s
        || old.active_burst != new.active_burst
        || old.dns_probe != new.dns_probe
        || old.captive_check != new.captive_check
        || old.public_ip != new.public_ip;
    if ping_changed {
        restart_ping(st, &new);
    }
    if old.layouts != new.layouts
        || old.bar != new.bar
        || old.bar_mode != new.bar_mode
        || old.bar_displays != new.bar_displays
        || old.bar_overflow != new.bar_overflow
        || old.bar_priority != new.bar_priority
        || old.hide.enabled != new.hide.enabled
        || old.hide.chevron != new.hide.chevron
        || old.hide.chevron_right != new.hide.chevron_right
        || old.hide.reveal_as != new.hide.reveal_as
    {
        rebuild_bar(app);
    }
    if old.tint != new.tint {
        tint_update(app);
    }
    if old.hide != new.hide && hide::supported() {
        let (cfg, was_enabled) = (new.hide.clone(), old.hide.enabled);
        let picked = hide::picks_more(&old.hide, &new.hide);
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            crate::platform::proc::autorelease(|| {
                if cfg.enabled && !was_enabled {
                    // The chevron is being added: hide once macOS has placed it.
                    hide_after_placed(&a, hide::Mode::Hidden);
                } else if cfg.enabled && picked && hide::mode() == hide::Mode::All {
                    // Picking an icon to hide ends "Reveal all"; before, the pick did nothing.
                    hide_after_placed(&a, hide::Mode::Hidden);
                } else if cfg.enabled && picked && hide::mode() == hide::Mode::Revealed {
                    hide_to(&a, hide::Mode::Hidden);
                } else if !cfg.enabled || hide::mode() != hide::Mode::All {
                    // Re-applying while hidden picks up allow-list changes.
                    let lists = a.state::<AppState>().effective_cfg().hide.clone();
                    let _ = do_hide(&a, if cfg.enabled { hide::mode() } else { hide::Mode::All }, &lists, false);
                }
                sync_mouse(&a, &cfg);
                follow_displays(&a);
            })
        });
    }
    let names_wifi = |s: &Settings| !s.awake.wifi.is_empty() || when::names_wifi(s);
    if !names_wifi(&old) && names_wifi(&new) {
        let a = app.clone();
        thread::spawn(move || {
            if wifi::location::status() == "ask" {
                let _ = a.run_on_main_thread(wifi::location::request);
            }
        });
    }
    #[cfg(target_os = "macos")]
    if old.dock_icon != new.dock_icon {
        let _ = app.set_dock_visibility(new.dock_icon);
        if new.dock_icon {
            let _ = app.run_on_main_thread(crate::dock::watch);
        }
    }
    if old.menu_hide != new.menu_hide || old.menu_order != new.menu_order {
        let (a, cfg) = (app.clone(), new.clone());
        let _ = app.run_on_main_thread(move || {
            crate::platform::proc::autorelease(|| {
                let st = a.state::<AppState>();
                if let Some(m) = st.menu.get() {
                    fill_menu(&m.menu, &m.all, &cfg, lock(&st.hide_new).is_some());
                }
            })
        });
    }
    if old.hotkeys != new.hotkeys || old.layouts.folders != new.layouts.folders || old.hide.icon_keys != new.hide.icon_keys {
        // On the main thread, where the shortcuts are handled too: from here, a shortcut pressed while
        // they are registered would leave both threads waiting for each other.
        let (a, cfg) = (app.clone(), new.clone());
        let _ = app.run_on_main_thread(move || register_hotkeys(&a, &cfg));
        if let Some(m) = st.menu.get() {
            if let Some(h) = &m.hide {
                let _ = h.set_text(menu_label("Hide menu bar icons", hotkey_of(&new, "toggle")));
            }
            if let Some(r) = &m.reveal {
                let _ = r.set_text(menu_label("Reveal all icons", hotkey_of(&new, "reveal_all")));
            }
        }
    }
    tools::BETA.store(new.update_beta, Relaxed);
    sync_clipboard(app);
    if let Some(m) = st.menu.get() {
        sync_pause_menu(st);
        let _ = m.numbers.set_checked(new.bar_text_only);
        let _ = m.awake_lid.set_checked(new.awake.lid);
    }
    if old.schedule != new.schedule {
        schedule_settings_changed(st, &old.schedule, &new.schedule);
    }
    if old.lid.arm_at_time != new.lid.arm_at_time
        || old.lid.arm_time != new.lid.arm_time
        || old.lid.disarm_at_time != new.lid.disarm_at_time
        || old.lid.disarm_time != new.lid.disarm_time
    {
        // A new time may still come today: start the once-a-day bookkeeping over.
        {
            let mut rt = lock(&st.lid);
            rt.arm_day = None;
            rt.disarm_day = None;
        }
        if old.lid.arm_at_time != new.lid.arm_at_time || old.lid.arm_time != new.lid.arm_time {
            if new.lid.arm_at_time {
                lid_log(st, format!("arms every day at {}", schedule::clock(new.lid.arm_time)));
            } else {
                lid_log(st, "daily arm time off");
            }
        }
        if old.lid.disarm_at_time != new.lid.disarm_at_time || old.lid.disarm_time != new.lid.disarm_time {
            if new.lid.disarm_at_time {
                lid_log(st, format!("disarms every day at {}", schedule::clock(new.lid.disarm_time)));
            } else {
                lid_log(st, "daily disarm time off");
            }
        }
    }
    sync_lid_menu(st, false);
    sync_nosleep(app);
    sync_closed_lid_awake(st);
    st.wake();
    Ok(new)
}

fn to_json<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// The longest prefix of `text` that is at most `max` bytes and ends on a character boundary.
fn cut_prefix_utf8(text: &str, max: usize) -> &str {
    let end = text.char_indices().take_while(|(i, c)| i + c.len_utf8() <= max).last().map_or(0, |(i, c)| i + c.len_utf8());
    &text[..end]
}

/// The bundled changelog for Settings › About › What's new, capped at 24 KiB of text.
fn changelog_excerpt() -> &'static str {
    cut_prefix_utf8(include_str!("../../CHANGELOG.md"), 24_000)
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).ok_or_else(|| format!("missing argument `{key}`"))
}

fn bool_arg(args: &Value, key: &str) -> Result<bool, String> {
    args.get(key).and_then(Value::as_bool).ok_or_else(|| format!("missing argument `{key}`"))
}

fn index_arg(args: &Value, key: &str) -> Result<usize, String> {
    args.get(key).and_then(Value::as_u64).map(|n| n as usize).ok_or_else(|| format!("missing argument `{key}`"))
}

/// Opens a link, a file or a System Settings page with the user's default app.
fn open_with_system(arg: &str) -> Result<Value, String> {
    crate::platform::proc::open(arg).map(|_| Value::Null).map_err(|e| e.to_string())
}

/// Interactive selection saved to Downloads as a timestamped PNG and revealed in Finder; `clipboard`
/// also copies it. A cancelled selection writes no file and is not an error.
fn screenshot(clipboard: bool) -> Result<String, String> {
    let dir = crate::platform::proc::home().ok_or("no home folder")?.join("Downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("Screenshot {}.png", Local::now().format("%Y-%m-%d at %H.%M.%S")));
    let file = path.to_str().ok_or("unsupported Downloads folder path")?;
    // Without `-c`, which fills the clipboard instead of the file: the file is copied afterwards.
    std::process::Command::new("/usr/sbin/screencapture")
        .args(["-i", file])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if path.is_file() {
        // The path is an argument, not part of the script, so a quote in a folder name cannot break it.
        let copy = "on run argv\nset the clipboard to (read (POSIX file (item 1 of argv)) as \u{ab}class PNGf\u{bb})\nend run";
        let copied = clipboard && tools::run_ok("/usr/bin/osascript", &["-e", copy, file], 15).is_some();
        crate::platform::proc::reveal(&path);
        Ok(match (clipboard, copied) {
            (true, true) => format!("Saved {} and copied it", path.display()),
            (true, false) => format!("Saved {}, but the clipboard is unavailable", path.display()),
            (false, _) => format!("Saved {}", path.display()),
        })
    } else {
        Ok("Screen capture cancelled".into())
    }
}

fn system_utility(program: &str, args: &[&str], success: &'static str) -> Result<&'static str, String> {
    let status = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(success)
    } else {
        Err(format!("{} exited with {status}", program.rsplit('/').next().unwrap_or(program)))
    }
}

fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Result<T, String>> {
    let h = tauri::async_runtime::spawn_blocking(f);
    async move { h.await.map_err(|e| e.to_string()) }
}

/// Runs the charge limit tool off the async workers.
async fn charge_json(args: &[&str]) -> Result<Value, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    to_json(blocking(move || charge::run(&args.iter().map(String::as_str).collect::<Vec<_>>())).await??)
}

/// Runs every rule whose condition just held long enough, off the sampler thread. Each action is
/// fire-and-forget: a slow shell command or a DNS authorization dialog must not stall sampling.
/// A blocked command rule still notifies, so a silent non-action is impossible.
fn run_rules(app: &AppHandle, st: &AppState, snap: &stats::Snapshot, view: &ping::View, allow_commands: bool) {
    let env = rules::Env { external_displays: lid::external_displays() as u32 };
    let fired = lock(&st.rules).check(history::unix_now(), snap, view, allow_commands, env);
    for f in fired {
        webhook::fire("rule", json!({"id": f.id, "name": f.name, "action": f.action, "arg": f.arg, "body": f.body, "allowed": f.allowed}));
        if !f.allowed {
            alerts::notify(&format!("Rule: {}", f.name), &format!("{} — command actions are off, so this was not run.", f.body));
            continue;
        }
        match f.action.as_str() {
            "command" => {
                let cmd = f.arg.clone();
                thread::spawn(move || {
                    let _ = crate::platform::proc::shell(&cmd).status();
                });
            }
            "charge_limit" => {
                let (a, arg) = (app.clone(), f.arg.clone());
                thread::spawn(move || {
                    if charge::run(&["set", arg.as_str()]).is_err() {
                        return;
                    }
                    // Remembered like a limit set by hand, or the drift watch reports it as someone else's.
                    if let Ok(limit) = arg.trim().parse::<u32>() {
                        let _ = update_cfg(&a.state::<AppState>(), |c| c.charge_limit = limit.clamp(80, 100));
                    }
                });
            }
            "dns" => {
                let arg = f.arg.clone();
                thread::spawn(move || {
                    let _ = dns::set(&arg);
                });
            }
            "mode" => {
                let _ = mode_action(st, &f.arg);
                let now = modes::Mode::parse(&f.arg).map_or("The mode is off".into(), |m| format!("{} mode is on", m.label()));
                alerts::notify(&format!("Rule: {}", f.name), &format!("{} {now}.", f.body));
            }
            _ => alerts::notify(&format!("Rule: {}", f.name), &f.body),
        }
    }
}

/// The smart-charging state for the settings page and scripts.
fn charge_status(st: &AppState) -> Value {
    let cfg = lock(&st.cfg).clone();
    let rt = lock(&st.charge).clone();
    let now = Local::now();
    let temp = st.snapshot().battery.as_ref().and_then(|b| b.temp_c);
    let state = if !cfg.charge_smart {
        "off"
    } else if rt.paused {
        "paused"
    } else if rt.topping {
        "topping"
    } else {
        "holding"
    };
    // The label of the next top-up, reusing the schedule module's day wording.
    let start_min = (cfg.charge_full_by + 1440 - charge::TOPUP_LEAD_MIN) % 1440;
    let next =
        schedule::next(now, start_min, "daily").map(|t| format!("{} at {}", schedule::day_label(now, t), schedule::clock(start_min)));
    json!({
        "smart": cfg.charge_smart,
        "full_by": schedule::clock(cfg.charge_full_by),
        "hot_pause": cfg.charge_hot_pause,
        "state": state,
        "temp": temp,
        "hot": temp.is_some_and(|t| t >= charge::HOT_C),
        "next": next,
        "presets": charge::PRESETS.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>(),
    })
}

fn parse_mode(s: &str) -> Result<hide::Mode, String> {
    match s {
        "hidden" => Ok(hide::Mode::Hidden),
        "revealed" => Ok(hide::Mode::Revealed),
        "all" => Ok(hide::Mode::All),
        other => Err(format!("unknown mode `{other}`")),
    }
}

/// The battery line of the diagnostic report. A missing cycle count is "unknown", not 0 (a new battery).
fn battery_text(percent: f32, cycles: Option<u32>) -> String {
    match cycles {
        Some(c) => format!("{percent:.0}%, {c} cycles"),
        None => format!("{percent:.0}%, cycles unknown"),
    }
}

fn diagnostics(st: &AppState, (items, unplaced): (String, Vec<String>)) -> String {
    let (s, cfg) = (st.snapshot(), lock(&st.cfg).clone());
    let v = lock(&st.ping).view();
    let b = s.battery.as_ref().map_or("no battery".to_string(), |b| battery_text(b.percent, b.cycles));
    // A target without a reply has no latency: "lost", not 0 ms (#118).
    let net = v
        .targets
        .iter()
        .map(|t| {
            let rtt = if t.last.is_none() { "lost".to_string() } else { format!("avg {}", fmt::ms(t.avg)) };
            format!("{} {} loss {:.0}%", t.host, rtt, t.loss)
        })
        .collect::<Vec<_>>()
        .join("; ");
    let held = hide::hidden_now(&cfg.hide);
    let mut out = format!(
        "Top Frame {}\n{} on {}\nCPU {:.0}% (user {:.0} / system {:.0}), {}\nMemory {} of {} (app {}, wired {}, compressed {}), swap {}\nDisk {} of {}\nBattery {}\nNetwork ↓ {}/s ↑ {}/s, {}\nHide icons: {} in settings, live {:?} (supported: {}, input monitoring: {}{})\nMenu bar items: {}\nHeld back now: {} apps, {} system items\nAlert notices: {}",
        env!("CARGO_PKG_VERSION"),
        s.os,
        s.host,
        s.cpu,
        s.cpu_user,
        s.cpu_system,
        s.core_names.map_or_else(
            || format!("{} P + {} E cores", s.pcores, s.ecores),
            |[fast, slow]| format!("{} {fast} + {} {slow} cores", s.pcores, s.ecores)
        ),
        fmt::gb(s.mem_used),
        fmt::gb(s.mem_total),
        fmt::gb(s.mem_app),
        fmt::gb(s.mem_wired),
        fmt::gb(s.mem_compressed),
        fmt::gb(s.swap_used),
        fmt::gb(s.disk_used),
        fmt::gb(s.disk_total),
        b,
        fmt::rate(s.net_down),
        fmt::rate(s.net_up),
        if net.is_empty() { "no ping data".to_string() } else { net },
        if cfg.hide.enabled { "on" } else { "off" },
        hide::mode(),
        hide::supported(),
        mouse::input_monitoring(),
        hide::problem().map_or(String::new(), |why| format!(", problem: {why}")),
        if items.is_empty() { "none".to_string() } else { items },
        held.apps_hidden,
        held.system_hidden,
        alerts::last_failure().map_or("delivered".to_string(), |e| format!("last one not delivered ({e})")),
    );
    if !unplaced.is_empty() {
        out.push_str(&format!(
            "\n\n⚠ macOS left {} menu bar item(s) off the bar — the menu bar is full ({}). Turn on Menu Bar › Overflow priority or remove items.",
            unplaced.len(),
            unplaced.join(", ")
        ));
    }
    out
}

/// The `bar_fit` reply (#B13): the item list with estimated widths, which macOS left off, the screen
/// width and the estimated fit. The screen width is read on the main thread — AppKit names screens
/// only there — so off it the width is 0 and the estimate claims every item is dropped.
async fn bar_fit(app: &AppHandle, st: &AppState) -> Value {
    let cfg = lock(&st.cfg).clone();
    let screen = on_main(app, crate::mouse::screen_frames).await.unwrap_or_default().first().map(|f| f[2]).unwrap_or(0.0);
    let unplaced = on_bar(app, bar::unplaced_modules).await.unwrap_or_default();
    bar::fit_json(&cfg, screen, &unplaced)
}

/// `defaults` keys macOS reads for the gap between status items.
fn icon_spacing(px: Option<u32>) -> Result<Value, String> {
    let run = |args: &[&str]| std::process::Command::new("/usr/bin/defaults").args(args).status().map(|s| s.success()).unwrap_or(false);
    let ok = match px {
        Some(n) => {
            let n = n.clamp(1, 28).to_string();
            // Both keys or neither: if the second write fails, put the first back before reporting.
            let prior = std::process::Command::new("/usr/bin/defaults")
                .args(["-currentHost", "read", "-globalDomain", "NSStatusItemSpacing"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            if !run(&["-currentHost", "write", "-globalDomain", "NSStatusItemSpacing", "-int", &n]) {
                false
            } else if run(&["-currentHost", "write", "-globalDomain", "NSStatusItemSelectionPadding", "-int", &n]) {
                true
            } else {
                let restored = match prior {
                    Some(v) => run(&["-currentHost", "write", "-globalDomain", "NSStatusItemSpacing", "-int", &v]),
                    None => run(&["-currentHost", "delete", "-globalDomain", "NSStatusItemSpacing"]),
                };
                let msg = if restored {
                    "could not change the icon spacing (the first value was restored)"
                } else {
                    "could not change the icon spacing, and restoring the first value also failed"
                };
                return Err(msg.into());
            }
        }
        None => {
            let a = run(&["-currentHost", "delete", "-globalDomain", "NSStatusItemSpacing"]);
            let b = run(&["-currentHost", "delete", "-globalDomain", "NSStatusItemSelectionPadding"]);
            a || b
        }
    };
    if ok {
        to_json("Saved. Log out and back in (or restart your menu bar apps) to apply.")
    } else {
        Err("could not change the icon spacing".into())
    }
}

/// A compact, machine-readable summary of the last sample. This is the `system_snapshot`
/// primitive the planned agent bridge (1.0) will expose: stable, additive-only field names.
fn snapshot_json(s: &stats::Snapshot) -> Value {
    json!({
        "host": s.host,
        "os": s.os,
        "uptime": s.uptime,
        "cpu": s.cpu,
        "cpu_user": s.cpu_user,
        "cpu_system": s.cpu_system,
        "load": s.load,
        "mem_used": s.mem_used,
        "mem_total": s.mem_total,
        "mem_pressure": s.mem_pressure,
        "swap_used": s.swap_used,
        "disk_used": s.disk_used,
        "disk_total": s.disk_total,
        "net_down": s.net_down,
        "net_up": s.net_up,
        "today_down": s.today_down,
        "today_up": s.today_up,
        "data_plan": s.plan,
        "gpu": s.gpu,
        "cpu_temp": s.cpu_temp,
        "thermal": s.thermal,
        "low_power": s.low_power,
        "battery": s.battery.as_ref().map(|b| json!({
            "percent": b.percent, "charging": b.charging, "plugged": b.plugged,
            "full": b.full, "minutes": b.minutes, "health": b.health, "cycles": b.cycles,
        })),
        "wifi": s.wifi.as_ref().map(|w| json!({
            "on": w.on, "ssid": w.ssid, "rssi": w.rssi, "band": w.band,
            "bssid": w.bssid, "channel": w.channel, "phy": w.phy, "tx_rate": w.tx_rate, "noise": w.noise,
        })),
        "vpn": s.vpn.as_ref().map(|(iface, address)| json!({ "iface": iface, "address": address })),
    })
}

/// What a plugin with the data permission finds in `TOPFRAME_STATUS`: the snapshot and ping of
/// `topframe status`, and the fans (rpm) and CPU temperature, read now when the last sample did not
/// hold them. `None` before the first sample.
fn plugin_status(st: &AppState) -> Option<Value> {
    let snap = st.snapshot();
    if snap.mem_total == 0 {
        return None;
    }
    let mut out =
        json!({ "version": env!("CARGO_PKG_VERSION"), "snapshot": snapshot_json(&snap), "ping": ping_json(&lock(&st.ping).view()) });
    let fans = snap.sensors.as_ref().map_or_else(stats::read_fans, |s| s.fans.clone());
    out["fans"] = json!(fans.iter().map(|f| f.rpm.round() as u32).collect::<Vec<_>>());
    out["cpu_temp"] = json!(snap.cpu_temp.or_else(stats::read_cpu_temp));
    Some(out)
}

/// Preserve the summary fields while exposing every configured target.
fn ping_json(p: &ping::View) -> Value {
    p.targets
        .iter()
        .filter(|t| t.last.is_some())
        .min_by(|a, b| a.loss.total_cmp(&b.loss).then_with(|| a.last.unwrap_or_default().total_cmp(&b.last.unwrap_or_default())))
        .or_else(|| p.targets.first())
        .map_or(Value::Null, |t| {
            json!({ "host": t.host, "last": t.last, "loss": t.loss, "samples": t.samples, "via_tcp": t.via_tcp,
            "targets": p.targets })
        })
}

fn save_export(name: &str, text: &str) -> Result<String, String> {
    use std::io::Write;
    let valid = (1..=80).contains(&name.len())
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && [".csv", ".json", ".txt", ".md", ".html"].iter().any(|e| name.ends_with(e));
    if !valid || text.len() > 8 << 20 {
        return Err("unsupported export file name or size".into());
    }
    let dir = crate::platform::proc::home().ok_or("no home folder")?.join("Downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (stem, ext) = name.rsplit_once('.').ok_or("missing file extension")?;
    for n in 0..100 {
        let path = dir.join(if n == 0 { name.to_owned() } else { format!("{stem}-{n}.{ext}") });
        match crate::platform::proc::with_mode(std::fs::OpenOptions::new().write(true).create_new(true), 0o600).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(text.as_bytes()) {
                    let _ = std::fs::remove_file(&path);
                    return Err(e.to_string());
                }
                crate::platform::proc::reveal(&path);
                return Ok(path.display().to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("too many exports with this name".into())
}

async fn dvr_json(path: PathBuf, minutes: u64, days: u64) -> Result<Value, String> {
    to_json(blocking(move || dvr::timeline(&path, history::unix_now(), minutes, days)).await?.map_err(|e| e.to_string())?)
}

fn process_rss() -> Option<u64> {
    crate::platform::proc::peak_rss()
}

fn folder_action(app: &AppHandle, st: &AppState, arg: &str) -> Result<Value, String> {
    let cfg = lock(&st.cfg).clone();
    let folders = &cfg.layouts.folders;
    if matches!(arg, "" | "list") {
        return to_json(folders);
    }
    let folder = if arg == "cycle" && !folders.is_empty() {
        folders.get(st.folder_index.fetch_add(1, Relaxed) % folders.len())
    } else {
        let name = arg.strip_prefix("open ").unwrap_or(arg);
        folders.iter().find(|f| f.name.eq_ignore_ascii_case(name))
    }
    .ok_or("folder not found")?;
    *lock(&st.search_q) = format!("folder:{}", folder.name);
    ui::open_section_popover(app, "search");
    to_json(folder)
}

/// The layout in use, for `topframe snapshot status`, `topframe status` and Settings. `by` says who picked it:
/// `hand`, `rule`, `display`, or nobody (the saved settings).
fn layout_view(st: &AppState) -> Value {
    let cfg = lock(&st.cfg).clone();
    let (name, by) = layout_in_use(st, &cfg);
    json!({ "name": name, "by": by })
}

/// Switches to a layout by hand, or back to the automatic choice (`None`). No setting changes.
fn use_layout(app: &AppHandle, st: &AppState, name: Option<&str>) -> Result<Value, String> {
    let cfg = lock(&st.cfg).clone();
    if name.is_some_and(|n| !cfg.layouts.snapshots.contains_key(n)) {
        return Err("snapshot not found".into());
    }
    let before = layout_in_use(st, &cfg).0;
    lock(&st.when).by_hand = name.map(str::to_owned);
    if layout_in_use(st, &cfg).0 != before {
        rebuild_bar(app);
    }
    to_json(layout_view(st))
}

fn snapshot_action(app: &AppHandle, st: &AppState, arg: &str) -> Result<Value, String> {
    let cfg = lock(&st.cfg).clone();
    if matches!(arg, "" | "list") {
        return to_json(&cfg.layouts.snapshots);
    }
    if matches!(arg, "auto" | "use auto" | "status") {
        return if arg == "status" { to_json(layout_view(st)) } else { use_layout(app, st, None) };
    }
    let (op, name) =
        arg.split_once(' ').ok_or("use: topframe snapshot list|save NAME|restore NAME|delete NAME|use NAME|use auto|status")?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 32 || name.chars().any(char::is_control) {
        return Err("snapshot name must be 1–32 characters".into());
    }
    let mut next = (*cfg).clone();
    match op {
        "save" => {
            next.layouts.snapshots.insert(name.into(), layouts::Snapshot::capture(&cfg));
        }
        "use" => return use_layout(app, st, Some(name)),
        "restore" => {
            let layout = cfg.layouts.snapshots.get(name).ok_or("snapshot not found")?;
            layout.apply(&mut next);
        }
        "delete" => {
            next.layouts.snapshots.remove(name).ok_or("snapshot not found")?;
        }
        _ => return Err("unknown snapshot action".into()),
    }
    to_json(apply_settings(app, st, next)?.layouts.snapshots)
}

/// `topframe awake` argument. An unreadable value is an error, not a default session.
#[derive(Debug, PartialEq)]
enum AwakeCmd {
    On,
    Off,
    Toggle,
    Minutes(u64),
}

fn awake_cmd(arg: &str) -> Result<AwakeCmd, String> {
    match arg {
        "" | "on" => Ok(AwakeCmd::On),
        "off" => Ok(AwakeCmd::Off),
        "toggle" => Ok(AwakeCmd::Toggle),
        a => match a.parse::<u64>() {
            Ok(m) if (1..=1440).contains(&m) => Ok(AwakeCmd::Minutes(m)),
            _ => Err("use: topframe awake [minutes 1-1440] | on | off | toggle".into()),
        },
    }
}

/// `topframe powerbank` argument: true for on. Anything else is an error, so no word turns it on by mistake.
fn powerbank_cmd(arg: &str) -> Result<bool, String> {
    match arg {
        "" | "on" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        _ => Err("use: topframe powerbank on|off".into()),
    }
}

/// `topframe timer` argument. Only an empty argument or `stop` stops the timer.
#[derive(Debug, PartialEq)]
enum TimerCmd {
    Start(u64),
    Stop,
    Status,
}

fn timer_cmd(arg: &str) -> Result<TimerCmd, String> {
    match arg {
        "" | "stop" => Ok(TimerCmd::Stop),
        "status" => Ok(TimerCmd::Status),
        a => match a.parse::<u64>() {
            Ok(m) if (1..=1440).contains(&m) => Ok(TimerCmd::Start(m)),
            _ => Err("use: topframe timer [minutes 1-1440] | stop | status | pause | resume".into()),
        },
    }
}

/// The argument a link stands for: its values one after another, `after` and `before` with their word.
/// `?icon=Tailscale&after=Bluetooth` is `Tailscale after Bluetooth`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn link_arg(pairs: impl Iterator<Item = (String, String)>) -> String {
    let word = |(k, v): (String, String)| if matches!(k.as_str(), "after" | "before") { format!("{k} {v}") } else { v };
    pairs.map(word).collect::<Vec<_>>().join(" ")
}

/// Where a new separator goes among your items, or which one goes away: `after cpu`, `before mem`, or the end.
fn separator_at(bar: &[String], arg: &str, remove: bool) -> Result<usize, String> {
    let near = arg.strip_prefix("after ").map(|m| (m, 1)).or_else(|| arg.strip_prefix("before ").map(|m| (m, 0)));
    let is = |i: usize| bar.get(i).is_some_and(|m| m.starts_with("sep:"));
    let none = || "there is no separator to remove".to_string();
    let Some((module, offset)) = near else {
        return if remove { bar.iter().rposition(|m| m.starts_with("sep:")).ok_or_else(none) } else { Ok(bar.len()) };
    };
    let module = module.trim().to_ascii_lowercase();
    let at = bar.iter().position(|m| *m == module).ok_or_else(|| format!("no item called {module}. Yours: {}", bar.join(", ")))?;
    match (remove, offset) {
        (false, offset) => Ok(at + offset),
        (true, 1) => Some(at + 1).filter(|i| is(*i)).ok_or_else(none),
        (true, _) => at.checked_sub(1).filter(|i| is(*i)).ok_or_else(none),
    }
}

/// `Tailscale after Wi-Fi` as (icon, after, neighbour).
fn order_cmd(arg: &str) -> Option<(String, bool, String)> {
    let (at, after, word) = [(" before ", false), (" after ", true)]
        .into_iter()
        .filter_map(|(word, after)| Some((arg.to_ascii_lowercase().find(word)?, after, word.len())))
        .min()?;
    let (who, other) = (arg[..at].trim(), arg[at + word..].trim());
    (!who.is_empty() && !other.is_empty()).then(|| (who.to_string(), after, other.to_string()))
}

/// macOS's items by the names a command can use.
const SYSTEM_NAMES: [(&str, i32); 13] = [
    ("battery", 0),
    ("bluetooth", 1),
    ("bt", 1),
    ("clock", CLOCK_ITEM),
    ("displays", 3),
    ("keyboard", 4),
    ("sound", 5),
    ("volume", 5),
    ("wi-fi", 6),
    ("wifi", 6),
    ("screen mirroring", 7),
    ("control center", 8),
    ("cc", 8),
];

/// The icon somebody means by `name`: your own short name for it, an item of macOS, a running app or a bundle id.
async fn icon_named(app: &AppHandle, st: &AppState, name: &str) -> Result<String, String> {
    let w = name.trim().to_lowercase();
    if w.is_empty() {
        return Err("which icon? Give an app's name, a bundle id, or for example wifi".into());
    }
    if let Some(id) = lock(&st.cfg).hide.icon_names.iter().find(|(_, short)| short.to_lowercase() == w).map(|(id, _)| id.clone()) {
        return Ok(id);
    }
    if let Some((_, n)) = SYSTEM_NAMES.iter().find(|(s, _)| *s == w) {
        return Ok(format!("sys:{n}"));
    }
    let apps = on_main(app, hide::running_apps).await.unwrap_or_default();
    let found = apps.iter().find(|a| a.id.to_lowercase() == w || a.name.to_lowercase() == w).map(|a| a.id.clone());
    found
        .or_else(|| (w.contains('.') || w.starts_with("sys:")).then(|| name.trim().to_string()))
        .filter(|id| crate::settings::valid_icon_id(id))
        .ok_or_else(|| format!("no running app called {name}"))
}

/// `topframe pomodoro` lengths: minutes of work and break, and rounds; 25 / 5 / 4 where left out. A word
/// that is no number is an error, not a default session.
fn pomodoro_cmd(arg: &str) -> Result<(u64, u64, u32), String> {
    let usage = || "use: topframe pomodoro [work 1-240] [break 1-60] [rounds 1-12] | skip | off".to_string();
    let n = arg.split_whitespace().map(str::parse::<u64>).collect::<Result<Vec<_>, _>>().map_err(|_| usage())?;
    let (work, rest, rounds) = (n.first().map_or(25, |v| *v), n.get(1).map_or(5, |v| *v), n.get(2).map_or(4, |v| *v));
    let fits = n.len() <= 3 && (1..=240).contains(&work) && (1..=60).contains(&rest) && (1..=12).contains(&rounds);
    fits.then_some((work, rest, rounds as u32)).ok_or_else(usage)
}

/// Applies a layout file. A section the file leaves out keeps its current contents.
fn apply_layout(hide: &mut HideSettings, v: &Value) {
    let list = |k: &str| {
        v.get(k).map(|a| {
            a.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect::<Vec<String>>()).unwrap_or_default()
        })
    };
    if let Some(l) = list("visible") {
        hide.visible = l;
    }
    if let Some(l) = list("always_hidden") {
        hide.always_hidden = l;
    }
    if let Some(l) = list("hidden") {
        hide.hidden = l;
    }
}

async fn cli_action(app: &AppHandle, action: &str, arg: &str) -> Result<Value, String> {
    let st = app.state::<AppState>();
    // Refuse cleanly on a platform that cannot do it yet, instead of failing somewhere deeper.
    if let Some(msg) = crate::platform::unsupported_action(action) {
        return Err(msg);
    }
    match action {
        "toggle" => hide_toggle(app),
        "hide" => {
            announce_hidden(&st);
            if hide::supported() && !st.effective_cfg().hide.enabled {
                hide_enable(app);
            } else {
                hide_to(app, hide::Mode::Hidden)
            }
        }
        "reveal" | "show" => hide_to(app, hide::Mode::Revealed),
        "reveal-all" | "show-all" => hide_to(app, hide::Mode::All),
        "open" | "dashboard" => ui::open(app, "popover", None),
        "settings" => ui::open(app, "settings", None),
        "pause" | "resume" => set_paused(app, action == "pause"),
        "stats" => return to_json(stats_text(&st)),
        // System insight pack (F22-F29), the same JSON as the `system_insights` RPC. Boxed: dispatch
        // reaches cli_action itself, so the future has to be indirect.
        "insights" => return Box::pin(dispatch(app, "system_insights", Value::Null)).await,
        // Battery insights (F15-F19), the same JSON as the `battery_insights` RPC. Boxed: dispatch
        // reaches cli_action itself, so the future has to be indirect.
        "battery-insights" => return Box::pin(dispatch(app, "battery_insights", Value::Null)).await,
        "bar-rects" | "bar_rects" => return to_json(on_bar(app, bar::rects).await.unwrap_or_default()),
        "plugin-rects" | "plugin_rects" => return to_json(on_main(app, plugins::rects).await.unwrap_or_default()),
        "theme" => {
            let source = arg.strip_prefix("install ").ok_or("use: topframe theme install ID|URL")?;
            return theme_install(app, &st, source).await;
        }
        "folder" => return folder_action(app, &st, arg),
        "snapshot" => return snapshot_action(app, &st, arg),
        "doctor" => {
            let start = Instant::now();
            let report = diagnostics(&st, on_bar(app, bar_report).await.unwrap_or_default());
            let fit = bar_fit(app, &st).await;
            return to_json(json!({
                "report":report,"query_us":start.elapsed().as_micros(),"pid":std::process::id(),
                "peak_resident_bytes": process_rss(),
                "external_displays":lid::external_displays(),
                "power_helper": tools::helper_status(),
                "bar": fit,
            }));
        }
        "plugin" => {
            let (sub, rest) = arg.split_once(' ').unwrap_or((arg, ""));
            let cmd = match sub {
                "" | "list" => "plugin_list",
                "gallery" => "plugin_gallery",
                "store" => "plugin_store",
                "readme" => "plugin_readme",
                "install" => "plugin_install",
                "enable" | "disable" => "plugin_set_enabled",
                "run" => "plugin_run",
                "open" => "plugin_open",
                "remove" => "plugin_remove",
                "clear-cache" => "plugin_clear_cache",
                _ => return Err("use: topframe plugin store|list|install|enable|disable|run|open|remove|clear-cache".into()),
            };
            return plugin_action(st.data_dir.clone(), cmd, json!({"id":rest,"source":rest,"enabled":sub == "enable"})).await;
        }
        "mode" => return mode_action(&st, arg),
        "color" => pick_color(app),
        "tint" => {
            let mut tint = lock(&st.cfg).tint.clone();
            tint_cmd(&mut tint, arg)?;
            update_cfg(&st, |c| c.tint = tint.clone())?;
            tint_update(app);
            return to_json(match tint.style.as_str() {
                "solid" => format!("solid {}", tint.color),
                "gradient" => format!("gradient {} {}", tint.color, tint.color2),
                _ => "off".into(),
            });
        }
        "dvr" => {
            let minutes = if arg.is_empty() { 1440 } else { arg.parse().map_err(|_| "use: topframe dvr [minutes]")? };
            let days = u64::from(lock(&st.cfg).dvr_keep_days);
            return dvr_json(st.data_dir.clone(), minutes, days).await;
        }
        "awake" => match awake_cmd(arg)? {
            AwakeCmd::On => awake_set(app, true),
            AwakeCmd::Off => awake_set(app, false),
            AwakeCmd::Toggle => awake_toggle(app),
            AwakeCmd::Minutes(m) => awake_start(app, Some(m * 60), false),
        },
        "powerbank" => powerbank_set(app, powerbank_cmd(arg)?),
        "helper" => {
            blocking(tools::helper_install).await??;
        }
        "timer" if arg == "pause" => {
            if !timer_pause(app) {
                return Err("No timer is running.".into());
            }
        }
        "timer" if arg == "resume" => {
            if !timer_resume(app) {
                return Err("No paused timer.".into());
            }
        }
        "timer" => match timer_cmd(arg)? {
            TimerCmd::Start(min) => timer_start(app, min * 60),
            TimerCmd::Stop => timer_stop(&st),
            TimerCmd::Status => return to_json(json!({"timer_left": timer_left(&st).map(|t| t.0)})),
        },
        // `pomodoro [work [break [rounds]]]` in minutes; 25 / 5 / 4 by default.
        "pomodoro" => {
            if arg == "off" || arg == "stop" {
                timer_stop(&st);
            } else if arg == "skip" {
                pomo_skip(app)?;
            } else {
                let (work, rest, rounds) = pomodoro_cmd(arg)?;
                pomodoro_start(app, work * 60, rest * 60, rounds);
            }
        }
        // Dimble's `search?q=`: the dashboard's menu bar app finder with the text typed in.
        "search" => {
            *lock(&st.search_q) = arg.chars().filter(|c| !c.is_control()).take(64).collect();
            ui::open_section_popover(app, "search");
        }
        // Top Frame's own separators: `separator add` | `separator remove`, each also `after` or `before` an item.
        "separator" | "add-separator" | "remove-separator" => {
            let word = arg.split_whitespace().next().unwrap_or("");
            let remove = action == "remove-separator" || word == "remove";
            let place = if matches!(word, "add" | "remove") { arg[word.len()..].trim() } else { arg };
            let mut new = (**lock(&st.cfg)).clone();
            let at = separator_at(&new.bar, place, remove)?;
            if remove {
                new.bar.remove(at);
            } else {
                let n = (1..1000).find(|n| !new.bar.contains(&format!("sep:{n}"))).unwrap_or(999);
                new.bar.insert(at, format!("sep:{n}"));
            }
            apply_settings(app, &st, new)?;
        }
        // Explicit command from a shell or script: quits without asking (the menu asks; see `quit_from_menu`).
        "quit" => app.exit(0),
        "schedule" => return schedule_cli(app, &st, arg),
        "lid" => match arg {
            "off" => lid_disarm(app, "from the command line"),
            "skip" => lid_skip(app, true),
            "cancel" => lid_cancel(app),
            "status" => {}
            "report" => return to_json(lid_report(&st)),
            "preview" => {
                let cfg = lock(&st.cfg).lid.clone();
                lid_countdown(app, &cfg, true);
            }
            t if t == "test" || t.starts_with("test ") => {
                let secs = t[4..].trim().parse::<u64>().unwrap_or(20);
                if !(1..=300).contains(&secs) {
                    return Err("use: topframe lid test [1-300 seconds]".into());
                }
                lid_test(app, secs)?;
            }
            "on" | "" => lid_arm(app, None)?,
            a => match a.parse::<u64>() {
                Ok(m) if (1..=10_080).contains(&m) => lid_arm(app, Some(m * 60))?,
                _ => return Err("use: topframe lid on|off|<minutes>|skip|cancel|status|test [s]|preview|report".into()),
            },
        },
        "update" => {
            return to_json(match update_now(app).await? {
                Some(tag) => format!("updated to {tag}, restarting"),
                None => format!("up to date ({})", env!("CARGO_PKG_VERSION")),
            })
        }
        "charge" => {
            let st = app.state::<AppState>();
            return match arg {
                "" | "status" => charge_json(&["get"]).await,
                "full" => charge_json(&["full"]).await,
                "off" => charge_set_json(&st, "100").await,
                p if p.parse::<u8>().is_ok_and(|p| (80..=100).contains(&p)) => charge_set_json(&st, p).await,
                _ => Err("use: topframe charge <80-100>|off|full|status".into()),
            };
        }
        // Machine-readable state for scripts and the planned agent bridge (1.0): the modes plus a
        // compact system snapshot. Field names are stable and only ever grow.
        "status" => {
            let snap = st.snapshot();
            let ping = lock(&st.ping).view();
            let paused = lock(&st.cfg).paused;
            return to_json(json!({
                "version": env!("CARGO_PKG_VERSION"),
                "platform": crate::platform::capabilities(),
                "hide": hide::mode(),
                "hide_supported": hide::supported(),
                "layout": layout_view(&st),
                "paused": paused,
                "awake": awake_on(&st),
                "awake_left": awake_left(&st),
                "awake_error": lock(&st.awake_rt).start_error.clone(),
                "powerbank": powerbank_on(&st),
                "lid": lid_view(&st),
                "timer_left": timer_left(&st).map(|t| t.0),
                "timer_paused": lock(&st.timer_paused).is_some(),
                "snapshot": snapshot_json(snap.as_ref()),
                "ping": ping_json(&ping),
            }));
        }
        // Dimble's Get / Set Menu Bar Layout: the sections as JSON, from text or a file.
        "layout" => {
            if arg.is_empty() || arg == "get" {
                let h = lock(&st.cfg).hide.clone();
                return to_json(json!({ "visible": h.visible, "hidden": h.hidden, "always_hidden": h.always_hidden }));
            }
            let text = arg.strip_prefix("set ").unwrap_or(arg).trim();
            let text = if text.starts_with('{') {
                text.to_string()
            } else {
                // A regular, small file only: `/dev/zero` or a FIFO would never end.
                let m = std::fs::metadata(text).map_err(|e| format!("{text}: {e}"))?;
                if !m.is_file() || m.len() > 256 * 1024 {
                    return Err(format!("{text}: not a layout file"));
                }
                std::fs::read_to_string(text).map_err(|e| format!("{text}: {e}"))?
            };
            let v: Value = serde_json::from_str(&text).map_err(|e| format!("not a layout: {e}"))?;
            let mut new = (**lock(&st.cfg)).clone();
            apply_layout(&mut new.hide, &v);
            apply_settings(app, &st, new)?;
        }
        // `show-icon <app>`: only that icon, for a moment. `open-icon <app>`: its menu.
        "show-icon" | "open-icon" => {
            let id = icon_named(app, &st, arg).await?;
            if action == "open-icon" {
                return to_json(icon_open(app, &id, false).await?);
            }
            let (who, system) = icon_parts(&id)?;
            if !lock(&st.cfg).hide.enabled {
                return Err(NOTHING_HIDDEN.into());
            }
            let apps = if system.is_none() { vec![who] } else { vec![] };
            hide_show_alone(app, apps, system.into_iter().collect(), ALONE_S);
        }
        "notification-center" => return to_json(icon_open(app, &format!("sys:{CLOCK_ITEM}"), false).await?),
        "reveal-always" => hide_toggle_always(app),
        "bar" => hidden_bar(app),
        "icons" => return icon_list().await,
        // Whether hovering or a click on empty space brings the icons back: `reveal-on hover off`.
        "reveal-on" => {
            let (what, on) = arg.split_once(' ').unwrap_or((arg, ""));
            let mut new = (**lock(&st.cfg)).clone();
            let slot = match what {
                "hover" => &mut new.hide.hover,
                "click" => &mut new.hide.empty_click,
                _ => return Err("use: topframe reveal-on hover|click [on|off]".into()),
            };
            *slot = match on {
                "on" => true,
                "off" => false,
                "" => !*slot,
                _ => return Err("use: topframe reveal-on hover|click [on|off]".into()),
            };
            apply_settings(app, &st, new)?;
        }
        // `move <app> before|after <app>` puts the real icons in order.
        "move" if order_cmd(arg).is_some() => {
            let (who, after, other) = order_cmd(arg).unwrap_or_default();
            let (a, b) = (icon_named(app, &st, &who).await?, icon_named(app, &st, &other).await?);
            return to_json(icon_move(&a, &b, after).await?);
        }
        // `move <app name or bundle id> visible|hidden|always-hidden|forget`, like `dimble://move`.
        // `forget` takes the app out of every section, so it follows "Keep other apps visible" again.
        "move" => {
            let (who, to) = arg.rsplit_once(' ').ok_or("use: topframe move <app> visible|hidden|always-hidden|forget")?;
            // A plugin's status item is Top Frame's own. Re-create just that one item, so macOS
            // sees it appear (and places it) instead of leaving a never-placed, invisible item.
            // Never rebuild the built-in items here: a burst of destroy/create is what wedged
            // macOS 27's menu bar agent.
            let path = st.data_dir.join("plugins");
            if let Ok(list) = blocking(move || plugins::bar_list(&path)).await {
                let found = list.as_array().and_then(|all| {
                    all.iter().find(|p| {
                        p["id"].as_str().is_some_and(|v| v.eq_ignore_ascii_case(who))
                            || p["name"].as_str().is_some_and(|v| v.eq_ignore_ascii_case(who))
                    })
                });
                if let Some(plugin) = found {
                    let id = plugin["id"].as_str().unwrap_or("").to_string();
                    if !plugin["enabled"].as_bool().unwrap_or(false) {
                        return Err(format!("plugin {id} is disabled"));
                    }
                    if !matches!(plugin["render"].as_str().unwrap_or("both"), "menu-bar" | "both") {
                        return Err(format!("plugin {id} does not render in the menu bar"));
                    }
                    if to != "visible" {
                        return Err("a plugin's own item can only be moved to visible".into());
                    }
                    let a = app.clone();
                    let gone = id.clone();
                    let removed = on_main(app, move || plugins::remove_one(&a, &gone)).await.unwrap_or(false);
                    // A short settle between the one removal and the one addition; a synchronous
                    // burst is what the menu bar agent chokes on.
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let a = app.clone();
                    let (wanted, list) = (id.clone(), list.clone());
                    let placed = on_main(app, move || plugins::place_one(&a, &list, &wanted)).await;
                    return match placed {
                        Some(Ok(true)) => to_json(json!({"plugin": id, "section": "visible", "recreated": removed})),
                        Some(Ok(false)) => Err(format!("{id} has no menu bar line to place")),
                        Some(Err(e)) => Err(format!("move {id}: {e}")),
                        None => Err("the menu bar did not answer".into()),
                    };
                }
            }
            let apps = on_main(app, hide::running_apps).await.unwrap_or_default();
            let w = who.to_lowercase();
            let bundle = apps
                .iter()
                .find(|a| a.id.to_lowercase() == w || a.name.to_lowercase() == w)
                .map(|a| a.id.clone())
                .or_else(|| (who.contains('.') && crate::settings::valid_module(&format!("app:{who}"))).then(|| who.to_string()))
                .ok_or_else(|| format!("no running app called {who}"))?;
            let mut new = (**lock(&st.cfg)).clone();
            let sorted =
                new.hide.visible.contains(&bundle) || new.hide.hidden.contains(&bundle) || new.hide.always_hidden.contains(&bundle);
            new.hide.visible.retain(|b| *b != bundle);
            new.hide.always_hidden.retain(|b| *b != bundle);
            new.hide.hidden.retain(|b| *b != bundle);
            match to {
                "visible" => new.hide.visible.push(bundle),
                "always-hidden" | "always_hidden" => new.hide.always_hidden.push(bundle),
                "hidden" => new.hide.hidden.push(bundle),
                "forget" if sorted => {}
                "forget" => return Err(format!("{bundle} is not in any section")),
                _ => return Err("the section is visible, hidden, always-hidden or forget".into()),
            }
            // As in Settings: putting an app out of sight switches hiding on.
            new.hide.enabled |= hide::supported() && !matches!(to, "visible" | "forget");
            apply_settings(app, &st, new)?;
        }
        // F38: read-only views a script or a `topframe://` link can ask for.
        "rules" => return Box::pin(dispatch(app, "rules", Value::Null)).await,
        "webhooks" => return Box::pin(dispatch(app, "webhook_list", Value::Null)).await,
        other => return Err(format!("unknown action `{other}`")),
    }
    to_json(json!({
        "platform": crate::platform::capabilities(),
        "hide": hide::mode(),
        "hide_supported": hide::supported(),
        "paused": lock(&st.cfg).paused,
        "awake": awake_on(&st),
        "awake_left": awake_left(&st),
        "awake_error": lock(&st.awake_rt).start_error.clone(),
        "powerbank": powerbank_on(&st),
        "lid": lid_view(&st),
        "timer_left": timer_left(&st).map(|t| t.0),
        "timer_paused": lock(&st.timer_paused).is_some(),
    }))
}

/// A pid `proc_quit` may signal: in `i32` range (a wrapped 4294967295 is -1, which signals every
/// process of this user), not launchd and not Top Frame itself.
fn quit_target(pid: i64) -> Option<i32> {
    i32::try_from(pid).ok().filter(|p| *p > 1 && i64::from(*p) != i64::from(std::process::id()))
}

/// `topframe://` links can be opened by any web page or app. They must not arm the lid action
/// (it powers the Mac off on lid close), start power bank mode (it keeps a closed Mac running in a
/// bag), ask for the administrator password or change the battery charge limit; disarming, skipping
/// and cancelling stay allowed.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn url_allowed(action: &str, arg: &str) -> bool {
    match action {
        // Not from a web page: an install-and-restart, or a layout read from a file path.
        "charge" | "update" | "quit" | "dvr" | "timeline" | "mcp" | "plugin" | "theme" | "snapshot" | "schedule" => false,
        // Profiles change system settings (Spotlight, Time Machine, ...): never from a web page.
        "profiles" | "profile_set" | "profile_restore" => false,
        // Installs a root helper: the password dialog is only ever answered for something you started.
        "helper" => false,
        // A click on an icon can do anything that icon's app does.
        "open-icon" => false,
        "powerbank" => powerbank_cmd(arg) == Ok(false),
        "mode" => matches!(arg, "work" | "off" | "status" | "list"),
        "layout" => arg.trim_start_matches("set ").trim_start().starts_with('{') || matches!(arg, "" | "get"),
        "lid" => matches!(arg, "off" | "skip" | "cancel"),
        _ => true,
    }
}

async fn mcp_call(app: &AppHandle, st: &AppState, name: &str, args: &Value) -> Result<Value, String> {
    let snap = st.snapshot();
    match name {
        "system_snapshot" | "thermal_state" => {
            if !powerbank_on(st) {
                st.mcp_detail_until.store(st.now_ms() + 1000, Relaxed);
                st.wake();
                for _ in 0..10 {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    if !Arc::ptr_eq(&snap, &st.snapshot()) {
                        break;
                    }
                }
            }
            let snap = st.snapshot();
            if name == "system_snapshot" {
                let ping = lock(&st.ping).view();
                return to_json(json!({"snapshot": snap, "ping": ping_json(&ping)}));
            }
            to_json(json!({"pressure":snap.thermal,"cpu_temp":snap.cpu_temp,"gpu_temp":snap.gpu_temp,
                "temperatures":snap.temps,"fans":snap.sensors.as_ref().map(|s| &s.fans)}))
        }
        "battery_history" => {
            let path = st.data_dir.clone();
            let days = blocking(move || dvr::battery(&path)).await?.map_err(|e| e.to_string())?;
            to_json(json!({"battery":snap.battery, "cycles":snap.cycles, "history":days}))
        }
        "network_summary" => {
            if lock(&st.cfg).dns_probe && ping::want_dns() {
                // Not measured lately: give the first new results a moment.
                tokio::time::sleep(Duration::from_millis(1500)).await;
            }
            let ping = lock(&st.ping).view();
            let now = history::unix_now();
            let up = lock(&st.outages);
            to_json(json!({"targets":ping.targets,"dns":ping.dns,"captive":ping.captive,"vpn":snap.vpn,
                "up_24h":up.up_pct(now,86_400),"up_7d":up.up_pct(now,7*86_400)}))
        }
        "agent_sessions" => {
            let cfg = lock(&st.cfg).clone();
            let idle = agent_idle(&cfg.awake);
            if !cfg.agent_history && !cfg.awake.agents && !powerbank_on(st) {
                let table = blocking(agents::scan).await?;
                let mut once = agents::Agents::default();
                once.update(&table, &cfg.awake.agent_names, idle);
                return to_json(json!({"active":once.view(idle), "recent":[]}));
            }
            let rt = lock(&st.awake_rt);
            to_json(json!({"active":rt.agents.view(idle), "recent":rt.agents.recent().collect::<Vec<_>>()}))
        }
        "keep_awake_status" => {
            let (end, by_trigger, why) = {
                let rt = lock(&st.awake_rt);
                (rt.end, rt.by_trigger, rt.why.clone())
            };
            let active = awake_on(st);
            // Unix seconds, from the monotonic deadline; null for a session with no limit.
            let ends_at = end.filter(|_| active).map(|e| history::unix_now() + e.saturating_duration_since(Instant::now()).as_secs());
            // Only trigger sessions (apps, agents, downloads) are told apart; the rest count as manual.
            let trigger = if by_trigger { "trigger" } else { "manual" };
            to_json(json!({"active":active, "ends_at":ends_at, "trigger":trigger, "reason":if by_trigger { why } else { String::new() }}))
        }
        "set_keep_awake" | "set_powerbank" | "set_mode" | "start_timer" => {
            let token = st.data_dir.join("mcp.token");
            if !lock(&st.cfg).mcp_writes || !mcp::authorized(&token, args["token"].as_str()) {
                return Err("Top Frame MCP write access is disabled or the token is invalid".into());
            }
            let (tool, input) = (name.to_string(), args["input"].clone());
            blocking(move || mcp::approve(&tool, &input)).await??;
            if !lock(&st.cfg).mcp_writes || !mcp::authorized(&token, args["token"].as_str()) {
                return Err("Top Frame MCP write access was revoked".into());
            }
            let input = &args["input"];
            match name {
                "set_keep_awake" => {
                    let on = bool_arg(input, "on")?;
                    match mcp::keep_awake_minutes(input)? {
                        Some(m) if on => awake_start(app, Some(m * 60), false),
                        _ => awake_set(app, on),
                    }
                }
                "set_powerbank" => powerbank_set(app, bool_arg(input, "on")?),
                "set_mode" => return mode_action(st, str_arg(input, "name")?),
                _ => timer_start(app, input["secs"].as_u64().ok_or("invalid timer length")?),
            }
            Ok(json!({"applied":true}))
        }
        _ => Err("unknown MCP tool".into()),
    }
}

async fn theme_install(app: &AppHandle, st: &AppState, source: &str) -> Result<Value, String> {
    let source = source.trim().to_owned();
    let mut theme = blocking(move || plugins::resolve_theme(&source)).await??;
    theme["installed_at"] = json!(history::unix_now_ms());
    let mut next = (**lock(&st.cfg)).clone();
    next.theme_install = Some(theme);
    to_json(apply_settings(app, st, next)?.theme_install)
}

async fn plugin_action(path: PathBuf, cmd: &str, args: Value) -> Result<Value, String> {
    let cmd = cmd.to_owned();
    let root = path.join("plugins");
    let done = blocking(move || match cmd.as_str() {
        "plugin_list" => plugins::list(&root),
        "plugin_gallery" => plugins::gallery_status(&root),
        "plugin_store" => Ok(plugins::store_entries()),
        "plugin_readme" => plugins::readme(str_arg(&args, "id")?),
        "plugin_install" => plugins::install(&root, str_arg(&args, "source")?),
        "plugin_code_preview" => plugins::code_preview(str_arg(&args, "code")?),
        "plugin_update" => plugins::update(&root, str_arg(&args, "source")?),
        "plugin_export" => plugins::export(&root, str_arg(&args, "id")?),
        "plugin_move" => plugins::move_plugin(&root, str_arg(&args, "id")?, bool_arg(&args, "up")?),
        "plugin_set_enabled" => plugins::set_enabled(&root, str_arg(&args, "id")?, bool_arg(&args, "enabled")?),
        "plugin_run" => plugins::run(&root, str_arg(&args, "id")?),
        "plugin_preview" => plugins::preview(&root, str_arg(&args, "id")?),
        "plugin_set_env" => plugins::set_env(&root, str_arg(&args, "id")?, &args["values"]),
        "plugin_open" => match plugins::open_target(&root, str_arg(&args, "id")?)? {
            Some(url) => open_with_system(&url),
            None => Err("this plugin has nothing to open".into()),
        },
        "plugin_remove" => plugins::remove(&root, str_arg(&args, "id")?),
        "plugin_clear_cache" => plugins::clear_cache(&root, str_arg(&args, "id")?),
        _ => Err("unknown plugin command".into()),
    });
    let done = done.await?;
    if plugins::changed() {
        PLUGINS_WAKE.notify_one();
    }
    done
}

/// Every request from the UI process and the command line lands here.
pub async fn dispatch(app: &AppHandle, cmd: &str, args: Value) -> Result<Value, String> {
    let st = app.state::<AppState>();
    match cmd {
        "ping" => to_json("pong"),
        "bootstrap" => {
            let settings = lock(&st.cfg).clone();
            let dash = Box::pin(dispatch(app, "dash", Value::Null)).await?;
            to_json(json!({"dash":dash,"settings":settings}))
        }
        "plugin_list"
        | "plugin_gallery"
        | "plugin_store"
        | "plugin_readme"
        | "plugin_install"
        | "plugin_set_enabled"
        | "plugin_run"
        | "plugin_remove"
        | "plugin_set_env"
        | "plugin_open"
        | "plugin_clear_cache"
        | "plugin_code_preview"
        | "plugin_update"
        | "plugin_export"
        | "plugin_preview" => plugin_action(st.data_dir.clone(), cmd, args).await,
        "plugin_move" => {
            let out = plugin_action(st.data_dir.clone(), cmd, args).await?;
            // One sync of the status items, so the new order shows at once rather than on the next tick.
            let path = st.data_dir.join("plugins");
            if let Ok(list) = blocking(move || plugins::bar_list(&path)).await {
                sync_plugin_trays(app, list);
            }
            Ok(out)
        }
        "theme_install" => theme_install(app, &st, str_arg(&args, "source")?).await,
        "mode" => mode_action(&st, args["name"].as_str().unwrap_or("status")),
        // Focus / energy profiles (#293): list the state, apply one by name, or restore.
        "profiles" => {
            let a = app.clone();
            blocking(move || profile_json(&a.state::<AppState>())).await?
        }
        "profile_set" | "profile_restore" => {
            let profile = match if cmd == "profile_restore" { "restore" } else { str_arg(&args, "name")? } {
                "off" | "none" | "restore" => None,
                name => Some(profiles::Profile::parse(name).ok_or_else(|| format!("unknown profile `{name}`"))?),
            };
            let a = app.clone();
            blocking(move || {
                let st = a.state::<AppState>();
                let outcome = profile_switch(&st, profile);
                to_json(json!({ "outcome": outcome, "status": profile_json(&st)? }))
            })
            .await?
        }
        // F3/F4: ask macOS for Calendar or Reminders access. The prompt belongs to the system; the
        // cache is cleared so the next background probe reads the real status.
        "personal_request" => {
            // `personal::request(true)` asks for Calendar/events, `false` for Reminders.
            let entity_is_event = match str_arg(&args, "kind")? {
                "events" => true,
                "reminders" => false,
                _ => return Err("kind must be `events` or `reminders`".into()),
            };
            app.run_on_main_thread(move || personal::request(entity_is_event)).map_err(|e| e.to_string())?;
            if let Ok(mut c) = st.personal.try_lock() {
                c.at = None;
            }
            st.wake();
            to_json("asked")
        }
        "folder" => folder_action(app, &st, str_arg(&args, "action")?),
        "layout_now" => to_json(layout_view(&st)),
        "layout_use" => use_layout(app, &st, args["name"].as_str()),
        "snapshot" => snapshot_action(app, &st, str_arg(&args, "action")?),
        "mcp_token" => {
            if !lock(&st.cfg).mcp_writes {
                return Err("enable MCP writes in Top Frame Settings first".into());
            }
            std::fs::create_dir_all(&st.data_dir).map_err(|e| e.to_string())?;
            to_json(mcp::issue_token(&st.data_dir.join("mcp.token")).map_err(|e| e.to_string())?)
        }
        "mcp_validate" => to_json(lock(&st.cfg).mcp_writes && mcp::authorized(&st.data_dir.join("mcp.token"), args["token"].as_str())),
        "mcp_call" => {
            let name = str_arg(&args, "name")?;
            let result = mcp_call(app, &st, name, &args["args"]).await;
            let mut audit = lock(&st.mcp_audit);
            if audit.len() >= 200 {
                audit.pop_front();
            }
            audit.push_back(mcp::Audit { ts: history::unix_now(), tool: name.chars().take(50).collect(), success: result.is_ok() });
            result
        }
        "mcp_audit" => to_json(&*lock(&st.mcp_audit)),
        "agent_sessions" => mcp_call(app, &st, "agent_sessions", &Value::Null).await,
        "settings_defaults" => to_json(Settings::default()),
        "dvr" => {
            let days = u64::from(lock(&st.cfg).dvr_keep_days);
            dvr_json(st.data_dir.clone(), args["minutes"].as_u64().unwrap_or(1440), days).await
        }
        // Timeline replay (#288): a scrubbable window over the recorded gauges. Disabled means an
        // empty, explicitly-off reply and no disk read at all.
        "timeline" => {
            let path = st.data_dir.clone();
            let enabled = lock(&st.cfg).timeline_enabled;
            let (from, to) = timeline::range(args["from"].as_u64(), args["to"].as_u64(), args["minutes"].as_u64(), history::unix_now());
            to_json(blocking(move || timeline::window(&path, from, to, enabled)).await?.map_err(|e| e.to_string())?)
        }
        // Sends one sample to the saved webhook and reports the result (the page saves first).
        "alert_webhook_test" => {
            let url = lock(&st.cfg).alerts.webhook_url.clone();
            if url.is_empty() {
                return Err("Enter an https:// address first.".into());
            }
            let at = history::unix_now();
            blocking(move || alerts::webhook_send(&url, "Top Frame test", "Your alert webhook works.", at)).await??;
            to_json(Value::Null)
        }
        "alert_history" => to_json(lock(&st.alert_log).newest_first()),
        "alert_history_clear" => {
            lock(&st.alert_log).clear();
            to_json(Value::Null)
        }
        "outages_export" => {
            let text = history::outages_csv(&lock(&st.outages).log, history::unix_now());
            to_json(blocking(move || save_export("topframe-outages.csv", &text)).await??)
        }
        // Started by the Disks card's button. The cancel flag is shared, so the UI runs one scan at a time.
        "folders_scan" => {
            let path = args["path"].as_str().ok_or("missing folder")?.to_owned();
            if !std::path::Path::new(&path).is_dir() {
                return Err("not a folder".into());
            }
            stats::FOLDER_SCAN_CANCEL.store(false, Relaxed);
            to_json(blocking(move || stats::large_folders(std::path::Path::new(&path), 20, &stats::FOLDER_SCAN_CANCEL)).await?)
        }
        "folders_cancel" => {
            stats::FOLDER_SCAN_CANCEL.store(true, Relaxed);
            to_json(true)
        }
        "reveal_path" => {
            let path = str_arg(&args, "path")?;
            if !std::path::Path::new(path).is_absolute() || !std::path::Path::new(path).exists() {
                return Err("that item no longer exists".into());
            }
            // Selects the item in the file manager rather than opening it.
            crate::platform::proc::reveal(std::path::Path::new(path));
            Ok(Value::Null)
        }
        "battery_history" => {
            let path = st.data_dir.clone();
            to_json(blocking(move || dvr::battery(&path)).await?.map_err(|e| e.to_string())?)
        }
        // Battery insights (F15-F19): the charger, the charge-rate graph, sleep/wake diagnostics, the
        // overnight drain and the aging forecast. File reads plus one cached `pmset -g log`, off-thread.
        "battery_insights" => {
            let path = st.data_dir.clone();
            let (recording, power_log, minutes, eol_pct) = {
                let c = lock(&st.cfg);
                (c.dvr_enabled || c.timeline_enabled, c.battery.power_log, c.battery.graph_minutes, c.battery.eol_pct)
            };
            let minutes = args["minutes"].as_u64().map_or(minutes as u64, |m| m.clamp(60, 1440)) as u32;
            let now = history::unix_now();
            let batt = iokit::battery();
            to_json(blocking(move || battins::report(&path, batt, recording, power_log, minutes, eol_pct, now)).await?)
        }
        // Clipboard history (F10). The file is private and holds copied text: never echoed to logs.
        // It can hold megabytes, so it is read and written off the async workers.
        "clipboard_list" | "clipboard_search" | "clipboard_clear" => {
            let (dir, clear) = (st.data_dir.clone(), cmd == "clipboard_clear");
            let q = args["q"].as_str().unwrap_or("").to_string();
            to_json(
                blocking(move || {
                    if clear {
                        clipboard::clear(&dir);
                    }
                    clipboard::search(&clipboard::load(&dir), &q)
                })
                .await?,
            )
        }
        // `at` is the time of the entry on screen, so a copy made since does not shift the click.
        "clipboard_copy" => {
            let (dir, index, at) = (st.data_dir.clone(), index_arg(&args, "index")?, args["at"].as_u64());
            to_json(blocking(move || clipboard::copy_back(&dir, index, at)).await??)
        }
        "clipboard_pin" => {
            let (dir, index, at) = (st.data_dir.clone(), index_arg(&args, "index")?, args["at"].as_u64());
            let pinned = bool_arg(&args, "pinned")?;
            to_json(blocking(move || clipboard::set_pin(&dir, index, at, pinned)).await??)
        }
        // Scratchpad (F11): one plain-text note, trimmed and capped on save.
        "scratchpad_get" => to_json(scratchpad::read(&st.data_dir)),
        "scratchpad_set" => to_json(json!({"bytes": scratchpad::save(&st.data_dir, str_arg(&args, "text")?)?})),
        // Countdowns (F12) for the bar item's popover: nearest first, `days` negative once past.
        "countdown_list" => {
            let list = lock(&st.cfg).countdowns.clone();
            let rows: Vec<Value> = crate::countdown::list_with_days(&list, crate::countdown::today())
                .into_iter()
                .map(|(c, days)| json!({ "label": c.label, "date": c.date, "days": days }))
                .collect();
            to_json(rows)
        }
        // Which apps are draining the battery since the last unplug (#289).
        "energy" => to_json(lock(&st.energy).report()),
        // Battery calibration: the log, a manual stamp, an export and the charge-limit handoff.
        "calibration" => {
            let path = st.data_dir.clone();
            let entries = blocking(move || calibration::history(&path)).await?.map_err(|e| e.to_string())?;
            let days = lock(&st.cfg).alerts.battery_calibration_days;
            let last = entries.iter().max_by_key(|e| e.ts);
            to_json(json!({"entries":entries, "days":days, "last":last,
                "due":calibration::due(last, days, history::unix_now())}))
        }
        "calibration_stamp" => {
            let path = st.data_dir.clone();
            let entry = blocking(move || calibration::stamp(&path, history::unix_now())).await?.map_err(|e| e.to_string())?;
            to_json(json!({"stamped":true, "entry":entry}))
        }
        "calibration_export" => {
            let format = args["format"].as_str().unwrap_or("json").to_string();
            let path = st.data_dir.clone();
            let entries = blocking(move || calibration::history(&path)).await?.map_err(|e| e.to_string())?;
            to_json(json!({"format":format, "data":calibration::export(&entries, &format)?}))
        }
        "calibration_full" => {
            // Lift the charge limit for one cycle. macOS's own override returns to the limit after.
            let info = blocking(|| charge::run(&["full"])).await??;
            to_json(json!({"charge":info}))
        }
        // Rules (#287): list, create, delete, toggle, and a dry run of what WOULD fire now.
        "rules" => {
            let allow_commands = lock(&st.cfg).rules_allow_commands;
            to_json(json!({
                "rules": lock(&st.rules).rules(),
                "allow_commands": allow_commands,
                "metrics": rules::METRICS,
                "actions": rules::ACTIONS,
                "choices": rules::choices(),
                "templates": rules::templates(),
            }))
        }
        "rules_add" => {
            let rule: rules::Rule = serde_json::from_value(args["rule"].clone()).map_err(|e| e.to_string())?;
            let added = lock(&st.rules).add(rule).map_err(|e| e.to_string())?;
            to_json(json!({"rule": added, "rules": lock(&st.rules).rules()}))
        }
        "rules_delete" => {
            let removed = lock(&st.rules).delete(str_arg(&args, "id")?).map_err(|e| e.to_string())?;
            to_json(json!({"removed": removed, "rules": lock(&st.rules).rules()}))
        }
        "rules_toggle" => {
            let enabled = bool_arg(&args, "enabled")?;
            let found = lock(&st.rules).set_enabled(str_arg(&args, "id")?, enabled).map_err(|e| e.to_string())?;
            to_json(json!({"found": found, "rules": lock(&st.rules).rules()}))
        }
        // Outgoing webhooks (F39): the list never echoes a secret, only whether one is set.
        "webhook_list" => to_json(webhook::list_json(&lock(&st.cfg).webhooks)),
        "webhook_test" => {
            let url = str_arg(&args, "url")?.trim().to_string();
            if !webhook::valid_url(&url) {
                return Err("a webhook URL must start with http:// or https:// and carry a host".into());
            }
            let hook =
                webhook::from_args(&url, args["secret"].as_str().unwrap_or(""), &args["events"], args["enabled"].as_bool().unwrap_or(true));
            to_json(blocking(move || webhook::test(&hook)).await?)
        }
        "rules_dry_run" => {
            let allow_commands = lock(&st.cfg).rules_allow_commands;
            let snap = st.snapshot();
            let view = lock(&st.ping).view();
            let env = rules::Env { external_displays: lid::external_displays() as u32 };
            let would_fire = lock(&st.rules).dry_run(history::unix_now(), &snap, &view, allow_commands, env);
            to_json(json!({"would_fire": would_fire, "allow_commands": allow_commands}))
        }
        "disk_history" => {
            let path = st.data_dir.clone();
            to_json(blocking(move || dvr::disk_history(&path)).await?.map_err(|e| e.to_string())?)
        }
        "bar_fit" => to_json(bar_fit(app, &st).await),
        // The bundled changelog, for Settings › About › What's new. At most 24 KiB of text.
        "changelog" => to_json(changelog_excerpt()),
        // Dismiss the "settings were reset" notice (#B9). The .bad copy of the file is kept.
        "settings_clear_bad" => {
            crate::settings::Settings::clear_bad_note(&st.cfg_path);
            to_json(Value::Null)
        }
        // Bytes the DVR segments hold (#B6), for the Settings page.
        "dvr_usage" => to_json(dvr::usage_bytes(&st.data_dir)),
        "dash" => {
            debug("dash");
            let (outages, drops_24h, net_up) = {
                let o = lock(&st.outages);
                let now = history::unix_now();
                let drops = history::outages_since(&o.log, now.saturating_sub(86_400), now).0;
                (o.log.iter().rev().take(5).cloned().collect::<Vec<_>>(), drops, (o.up_pct(now, 86_400), o.up_pct(now, 7 * 86_400)))
            };
            let idle = agent_idle(&lock(&st.cfg).awake);
            let (awake_trigger, awake_stats, awake_why, agents) = {
                let rt = lock(&st.awake_rt);
                let running = rt.started.filter(|_| rt.active).map_or(0, |t| t.elapsed().as_secs());
                (rt.by_trigger, (rt.sessions, rt.total_secs + running), rt.why.clone(), rt.agents.view(idle))
            };
            // One statement per lock: guards made inside the struct literal below would live to the
            // end of it, and `lid_view` locks `cfg` again (a self-deadlock that froze the dashboard).
            let snap = st.snapshot();
            ping::want_dns();
            let ping = lock(&st.ping).view();
            let cfg = lock(&st.cfg).clone();
            let best_ping_target = network_tools::best_target(&ping).map(|p| p.host.clone());
            // The tunnel's own numbers, read before the reply is built. A guard made inside the
            // `Dash` literal would live until the end of it, and this reply also takes `cfg` and
            // `lid`: the sampler takes those too and then wants `vpn_geo`, so that ordering is a
            // deadlock. Every lock here is one statement, cloned out, released.
            let (vpn_geoplace, vpn_ip) = {
                let g = lock(&st.vpn_geo);
                (g.value.clone(), g.ip.clone())
            };
            // Never wait for the uptime: a missing number is fine, a frozen sampler is not.
            let vpn_up_s = snap.vpn.as_ref().and_then(|(i, a)| {
                let g = st.vpn_since.try_lock().ok()?;
                g.as_ref().filter(|(si, sa, _)| (si, sa) == (i, a)).map(|(_, _, at)| at.elapsed().as_secs())
            });
            let vpn_mtu = snap.vpn.as_ref().and_then(|(i, _)| snap.ifaces.iter().find(|f| &f.name == i).and_then(|f| f.mtu));
            let personal = {
                let c = lock(&st.personal);
                let on = |m: &str| cfg.bar.iter().any(|b| b == m);
                c.view.report(on("meeting"), on("reminders"), on("focus"), history::unix_now() as i64)
            };
            // Weather / air quality / Time Machine / VPN detail, and the Wi-Fi roaming log. Each
            // lock is one statement, cloned out, so no guard outlives this literal.
            let (weather, air, weather_error, air_error) = st
                .weather
                .try_lock()
                .ok()
                .map_or((None, None, None, None), |rt| (rt.reading.clone(), rt.air.clone(), rt.error.clone(), rt.air_error.clone()));
            let tm = st.tm.try_lock().ok().and_then(|rt| rt.reading.clone());
            let vpn_detail = st.vpn_detail.try_lock().ok().map_or_else(VpnDash::default, |d| VpnDash {
                services: d.list.clone(),
                session: d.session.clone(),
                bytes: d.bytes,
            });
            let wifi_roam = st.wifi_roam.try_lock().map(|log| log.recent()).unwrap_or_default();
            let awake_log = lock(&st.awake_log).recent(20);
            let pomodoro = *lock(&st.pomo);
            let lid = lid_view(&st);
            to_json(Dash {
                platform: crate::platform::capabilities(),
                snap,
                best_ping_target,
                theme_install: cfg.theme_install.clone(),
                ping,
                paused: cfg.paused,
                ping_warn_ms: cfg.ping_warn_ms,
                loss_warn_pct: cfg.loss_warn_pct,
                loss_bad_pct: cfg.loss_bad_pct,
                // The keep-awake end level is not a low-battery warning: only the alert's own level counts.
                battery_low_pct: if cfg.alerts.battery_low > 0 { cfg.alerts.battery_low } else { 20 },
                version: env!("CARGO_PKG_VERSION"),
                awake: awake_on(&st),
                awake_left: awake_left(&st),
                awake_trigger,
                powerbank: powerbank_on(&st),
                awake_why,
                agents,
                awake_stats,
                timer: timer_left(&st),
                awake_log,
                outages,
                drops_24h,
                net_up,
                hide: hide::mode(),
                hide_on: cfg.hide.enabled,
                lid,
                pomodoro,
                vpn_geo: vpn_geoplace,
                vpn_ip,
                vpn_up_s,
                vpn_mtu,
                personal,
                weather,
                air,
                weather_error,
                air_error,
                timemachine: tm,
                timemachine_stale_hours: cfg.timemachine.stale_hours,
                vpn_detail,
                wifi_roam,
                insights: cfg.insights.enabled,
                power_helper: tools::helper_status(),
                settings_bad: crate::settings::Settings::bad_note(&st.cfg_path),
            })
        }
        "system_insights" | "insights" => {
            debug("system_insights");
            let cfg = lock(&st.cfg).clone();
            if !cfg.insights.enabled {
                return Err("System insights are off".into());
            }
            let now = history::unix_now();
            let ins = cfg.insights.clone();
            let dir = st.data_dir.clone();
            let disk = {
                let snap = st.snapshot();
                (snap.disk_total, snap.disk_total.saturating_sub(snap.disk_used))
            };
            // The in-memory half, cloned out so no lock is held across the shell-outs.
            let (thermal, memory_leaks) = {
                let rt = lock(&st.insights);
                let live = rt.live(now, ins.thermal_history, ins.memory_leaks);
                (live.thermal, live.memory_leaks)
            };
            // Every probe that forks or scans a folder, on the blocking pool.
            let ins2 = ins.clone();
            let shell = blocking(move || insights::collect(&dir, &ins2, disk, now)).await?;
            // Fold the reading into the port watch here, so opens and closes come from real looks.
            let ports = if ins.ports {
                lock(&st.insights).ports.observe(now, &shell.ports, shell.ports_error.clone())
            } else {
                insights::PortView::default()
            };
            to_json(insights::Report {
                generated: now,
                disk_forecast: shell.forecast,
                smart: shell.smart,
                thermal,
                memory_leaks,
                crash_digest: shell.crash,
                ports,
                notes: shell.notes,
            })
        }
        // ---- 0.16: the Mac toolbox, network tools, media, exports
        "search_take" => to_json(std::mem::take(&mut *lock(&st.search_q))),
        "sys_action" => {
            let id = str_arg(&args, "id")?.to_string();
            if id == "pick_color" && cfg!(target_os = "macos") {
                pick_color(app);
                return to_json("Click any colour on screen");
            }
            to_json(blocking(move || system::action(&id)).await??)
        }
        "sys_toggles" => to_json(blocking(system::toggles).await?),
        "net_extra" => {
            let gw = blocking(system::gateway).await?;
            let snap = st.snapshot();
            let ifaces = snap.ifaces.clone();
            let iface = blocking(move || system::route_iface(&ifaces)).await?;
            // Thermal state is only read on native platforms; elsewhere null, not a default "Normal".
            let native = crate::platform::capabilities().native;
            to_json(
                json!({ "gateway": gw, "iface": iface, "vpn": snap.vpn, "thermal": native.then(|| system::thermal_name(snap.thermal)), "low_power": native.then_some(snap.low_power) }),
            )
        }
        "net_connections" => {
            let pid = args["pid"].as_u64().and_then(|n| u32::try_from(n).ok());
            to_json(
                blocking(move || match pid {
                    Some(pid) => network_tools::connections_for_app(pid),
                    None => network_tools::connections(None),
                })
                .await??,
            )
        }
        // Names for remote addresses of a process's connections; off unless the setting is on.
        "net_names" => {
            let on = lock(&st.cfg).ptr_lookups;
            let ips: Vec<std::net::IpAddr> =
                args["ips"].as_array().map_or_else(Vec::new, |a| a.iter().filter_map(|v| v.as_str()?.parse().ok()).collect());
            let names = if on { blocking(move || network_tools::reverse_names(&ips)).await? } else { vec![] };
            to_json(names.into_iter().collect::<std::collections::BTreeMap<_, _>>())
        }
        "proc_resumes" => {
            to_json(network_tools::pending_resumes().into_iter().map(|(pid, secs)| json!({"pid": pid, "secs": secs})).collect::<Vec<_>>())
        }
        "dns_benchmark" => {
            if st.metered.load(Relaxed) || powerbank_on(&st) {
                return Err("DNS benchmarks are paused on this connection or in power bank mode".into());
            }
            let host = args["host"].as_str().unwrap_or("example.com").to_owned();
            let custom = lock(&st.cfg).dns_custom.clone();
            to_json(blocking(move || network_tools::benchmark_dns(&host, &custom)).await??)
        }
        "tls_expiry" => {
            let target = crate::settings::normalize_target(str_arg(&args, "target")?)
                .filter(|t| lock(&st.cfg).ping_hosts.contains(t))
                .ok_or("select a configured HTTPS target")?;
            let url = tauri::Url::parse(&target).map_err(|e| e.to_string())?;
            if url.scheme() != "https" {
                return Err("select a configured HTTPS target".into());
            }
            let host = url.host_str().ok_or("missing HTTPS host")?.to_owned();
            let port = url.port().unwrap_or(443);
            to_json(blocking(move || network_tools::tls_expiry(&host, port)).await??)
        }
        "proc_signal" | "proc_renice" => {
            let pid = args["pid"].as_i64().and_then(quit_target).ok_or("refusing to control that process")? as u32;
            if cmd == "proc_signal" {
                let signal = match str_arg(&args, "signal")? {
                    "term" => crate::platform::proc::SIGTERM,
                    "kill" => crate::platform::proc::SIGKILL,
                    "stop" => crate::platform::proc::SIGSTOP,
                    "cont" => crate::platform::proc::SIGCONT,
                    _ => return Err("use term, kill, stop or cont".into()),
                };
                // Only the dashboard sends `resume_after`: its stop comes back on its own, a CLI stop does not.
                let resume_after = args["resume_after"].as_u64();
                blocking(move || match (signal, resume_after) {
                    (crate::platform::proc::SIGSTOP, Some(secs)) => network_tools::pause_with_resume(pid, secs),
                    (crate::platform::proc::SIGCONT, _) => {
                        network_tools::cancel_pause(pid);
                        network_tools::signal_process(pid, signal)
                    }
                    _ => network_tools::signal_process(pid, signal),
                })
                .await??;
            } else {
                let nice = args["nice"].as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("missing priority")?;
                blocking(move || network_tools::renice(pid, nice)).await??;
            }
            to_json("Process updated")
        }
        "copy_spec" => {
            let snap = st.snapshot();
            let line = format!(
                "{} · {} · {} logical cores · {} RAM",
                snap.host,
                snap.os,
                snap.cores.len().max((snap.pcores + snap.ecores) as usize),
                fmt::gb(snap.mem_total)
            );
            if blocking(move || tools::copy_text(&line)).await? {
                to_json("System specs copied")
            } else {
                Err("clipboard unavailable".into())
            }
        }
        "screenshot" => {
            let clipboard = lock(&st.cfg).screenshot_clipboard;
            to_json(blocking(move || screenshot(clipboard)).await??)
        }
        "quicklook_reset" => {
            to_json(blocking(|| system_utility("/usr/bin/qlmanage", &["-r", "cache"], "Quick Look cache cleared")).await??)
        }
        "bluetooth_set" => {
            let on = bool_arg(&args, "on")?;
            let blueutil = ["/opt/homebrew/bin/blueutil", "/usr/local/bin/blueutil"]
                .into_iter()
                .find(|p| std::path::Path::new(p).is_file())
                .ok_or("Bluetooth control needs blueutil. You can also switch it in macOS Control Centre.")?;
            to_json(
                blocking(move || {
                    system_utility(
                        blueutil,
                        &["--power", if on { "1" } else { "0" }],
                        if on { "Bluetooth is on" } else { "Bluetooth is off" },
                    )
                })
                .await??,
            )
        }
        // Bluetooth peripheral batteries (`btbatt`): the popover and settings ask for the full list
        // on demand. The sampler's cached read is used when the module is on; otherwise a fresh
        // one runs here. `system_profiler` takes about a second, so it never runs on the sampler
        // thread's blocking path. A read that fails says so instead of looking like "Bluetooth off".
        "bt_batteries" => {
            let cached = st.snapshot().btbatt.clone();
            let report = if cached.is_some() { cached } else { blocking(btbatt::read).await? };
            let available = report.is_some();
            let r = report.unwrap_or_default();
            to_json(json!({ "available": available, "on": r.on, "devices": r.devices }))
        }
        // Audio output (`audio`): the current device with its volume, mute state and the devices
        // there are to switch to. Read on demand, off the sampler thread.
        "audio_output" => {
            let cached = st.snapshot().audio.clone();
            let out = if cached.is_some() { cached } else { blocking(audio::read).await? };
            to_json(match out {
                Some(a) => json!({ "available": true, "name": a.name, "volume": a.volume, "muted": a.muted, "devices": a.devices }),
                None => json!({ "available": false, "devices": [] }),
            })
        }
        // Switching the default output changes it for the whole Mac. An error means CoreAudio
        // refused: the UI then opens Sound Settings and says so.
        "audio_set_output" => {
            let name = str_arg(&args, "name")?.to_string();
            let applied = blocking(move || audio::set_output(&name)).await??;
            st.wake();
            to_json(json!({ "name": applied }))
        }
        "audio_set_mute" => {
            let muted = bool_arg(&args, "muted")?;
            blocking(move || audio::set_mute(muted)).await??;
            st.wake();
            to_json(json!({ "muted": muted }))
        }
        "port_check" => {
            let host = crate::settings::normalize_host(str_arg(&args, "host")?).ok_or("not a host name or address")?;
            let port = args["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).ok_or("the port is 1-65535")?;
            to_json(blocking(move || system::port_check(&host, port)).await??)
        }
        "dns_lookup" => {
            let host = crate::settings::normalize_host(str_arg(&args, "host")?).ok_or("not a host name")?;
            to_json(blocking(move || system::dns_lookup(&host)).await??)
        }
        "wake_on_lan" => {
            let mac = str_arg(&args, "mac")?.to_string();
            blocking(move || system::wake_on_lan(&mac)).await??;
            to_json("Magic packet sent")
        }
        "time_machine" => to_json(blocking(system::time_machine).await?),
        "startup_items" => to_json(blocking(crate::startup::launch_items).await?),
        "login_items" => to_json(blocking(crate::startup::login_items).await??),
        "open_login_settings" => open_with_system("x-apple.systempreferences:com.apple.LoginItems-Settings.extension"),
        "now_playing" => to_json(blocking(system::now_playing).await?),
        "media" => {
            let (a, act) = (str_arg(&args, "app")?.to_string(), str_arg(&args, "action")?.to_string());
            blocking(move || system::media(&a, &act)).await??;
            to_json(Value::Null)
        }
        "pomodoro_start" => {
            let m = |k: &str, d: u64, max: u64| args[k].as_u64().unwrap_or(d).clamp(1, max);
            pomodoro_start(app, m("work", 25, 240) * 60, m("rest", 5, 60) * 60, m("rounds", 4, 12) as u32);
            to_json(Value::Null)
        }
        // A CSV or JSON the page made (history, a snapshot) saved to Downloads and shown in Finder.
        "export_file" => {
            let name = str_arg(&args, "name")?.to_owned();
            let text = str_arg(&args, "text")?.to_owned();
            to_json(blocking(move || save_export(&name, &text)).await??)
        }
        "dvr_export" => {
            let ts = args["ts"].as_u64().ok_or("missing incident timestamp")?;
            let span = args["span"].as_u64().unwrap_or(300);
            let format = args["format"].as_str().unwrap_or("md").to_owned();
            let dir = st.data_dir.clone();
            let days = u64::from(lock(&st.cfg).dvr_keep_days);
            to_json(
                blocking(move || {
                    let text = dvr::incident(&dir, history::unix_now(), ts, span, &format, days)?;
                    save_export(&format!("topframe-incident-{ts}.{format}"), &text)
                })
                .await??,
            )
        }
        "hotkeys_default" => to_json(
            crate::settings::HOTKEYS.iter().map(|(id, d, what)| json!({ "id": id, "default": d, "what": what })).collect::<Vec<_>>(),
        ),
        "settings_get" => {
            debug("settings_get");
            to_json(lock(&st.cfg).clone())
        }
        "settings_set" => {
            let new: Settings = serde_json::from_value(args["settings"].clone()).map_err(|e| e.to_string())?;
            to_json(apply_settings(app, &st, new)?)
        }
        // The battery record as one self-contained HTML page, saved to Downloads.
        "battery_report" => {
            let snap = st.snapshot();
            let r = snap.cycles.clone().ok_or("no battery history yet: give it a few hours")?;
            let health = snap.battery.as_ref().and_then(|b| b.health);
            let today = history::local_date(history::unix_now());
            let html = cycles::report_html(&r, health, &today);
            to_json(blocking(move || save_export(&format!("topframe-battery-{today}.html"), &html)).await??)
        }
        // Starts the cycle totals over for a new pack; the sampler applies it at its next reading.
        "battery_cycles_reset" => {
            cycles::request_reset();
            to_json(Value::Null)
        }
        "settings_export" => to_json(serde_json::to_string_pretty(&*lock(&st.cfg)).map_err(|e| e.to_string())?),
        "settings_import" => {
            let path = st.cfg_path.clone();
            let backup = blocking(move || Settings::backup(&path)).await?.map_err(|e| format!("settings backup failed: {e}"))?;
            // Per key, as the file load does: one wrong-typed value falls back to its default and the rest is kept.
            let (new, reset, _unknown) =
                crate::settings::parse_per_key(str_arg(&args, "json")?).map_err(|e| format!("not a Top Frame settings file: {e}"))?;
            apply_settings(app, &st, new)?;
            announce_only_picks(|| true);
            // The page names the backup it kept, so the user can find the old settings again.
            to_json(json!({ "reset": reset, "backup": backup.map(|p| p.display().to_string()) }))
        }
        // The settings on disk are copied to the backups first; if that fails, nothing is reset.
        "settings_reset" => {
            let path = st.cfg_path.clone();
            let backup = blocking(move || Settings::backup(&path)).await?.map_err(|e| format!("settings backup failed: {e}"))?;
            apply_settings(app, &st, Settings::default())?;
            to_json(json!({ "backup": backup.map(|p| p.display().to_string()) }))
        }
        "settings_backups" => to_json(Settings::backups(&st.cfg_path)),
        "settings_restore_backup" => {
            let path = st.cfg_path.clone();
            let name = str_arg(&args, "name")?.to_owned();
            let restored = blocking(move || Settings::restore_backup(&path, &name)).await?.map_err(|e| format!("restore failed: {e}"))?;
            let applied = apply_settings(app, &st, restored)?;
            announce_only_picks(|| true);
            to_json(applied)
        }
        "settings_adjusted" => {
            let fields: Vec<Value> =
                Settings::adjusted().into_iter().map(|(field, value)| json!({"field": field, "value": value})).collect();
            to_json(fields)
        }
        // About 20 ms of process table reading: off the two async workers the ping probes time on.
        "procs" => {
            let a = app.clone();
            let rows = blocking(move || {
                let st = a.state::<AppState>();
                let mut guard = lock(&st.procs);
                if guard.is_none() {
                    *guard = Some(stats::Procs::new()?);
                }
                guard.as_mut().map(|p| p.top(6)).ok_or_else(|| "process sampler unavailable".to_string())
            })
            .await?;
            match rows {
                Ok(rows) => to_json(rows),
                Err(err) => {
                    let mut rows = to_json(stats::TopProcs::default())?;
                    rows["error"] = json!(err);
                    Ok(rows)
                }
            }
        }
        "procs_stop" => {
            *lock(&st.procs) = None;
            st.trim_in.store(1, Relaxed);
            Ok(Value::Null)
        }
        "top_net" => to_json(blocking(tools::top_net).await?),
        // Live per-process bandwidth for #290: a rolling nettop window, so a poll gets a rate
        // without the two-second wait `top_net` spends inside one call. While the per-app history
        // is on, each report also files one compact sample (#F32) — so history only accrues while
        // the monitor is reporting, and never exists unless the setting was switched on.
        "net_mon" => {
            let enabled = lock(&st.cfg).net_apps_history;
            let dir = st.data_dir.clone();
            to_json(
                blocking(move || {
                    // History is fed from consecutive counter snapshots (actual bytes per minute),
                    // not from the rolling window's rate delta (Astra A1 F12 / A2 F11).
                    if enabled {
                        netmon::report_with_history(&dir)
                    } else {
                        netmon::report()
                    }
                })
                .await?,
            )
        }
        // Per-app bandwidth history (#F32): hourly buckets over the stored samples. Off or empty
        // answers with an empty, explicitly-off result and no disk read. Reading is gated by the
        // feature itself: turning the live monitor off stops recording but still shows the past.
        "net_apps_history" => {
            let path = st.data_dir.clone();
            let enabled = lock(&st.cfg).net_apps_history;
            let hours = args["hours"].as_u64().unwrap_or(24);
            to_json(blocking(move || nethist::history(&path, history::unix_now(), hours, enabled)).await?.map_err(|e| e.to_string())?)
        }
        "top_energy" => to_json(blocking(tools::top_energy).await?),
        "smart" => {
            // `diskutil` per dashboard open was the slowest call of its start; SMART rarely changes.
            static SMART: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
            if let Some((at, v)) = lock(&SMART).clone() {
                if at.elapsed() < Duration::from_secs(3600) {
                    return to_json(v);
                }
            }
            let v = blocking(tools::smart_status).await?;
            // Only a successful read is held for the hour; a failed one is retried on the next request.
            *lock(&SMART) = v.as_ref().map(|_| (Instant::now(), v.clone()));
            to_json(v)
        }
        "traceroute" => {
            let host = str_arg(&args, "host")?.to_string();
            to_json(blocking(move || tools::traceroute(&host)).await??)
        }
        "traceroute_hops" => to_json(tools::traceroute_hops()),
        "traceroute_cancel" => {
            tools::traceroute_cancel();
            Ok(Value::Null)
        }
        "speed_test" => {
            let ssid = st.snapshot().wifi.as_ref().and_then(|w| w.ssid.clone());
            let force = args["force"].as_bool().unwrap_or(false);
            if let Some(why) = tools::speed_refusal(st.metered.load(Relaxed), powerbank_on(&st), force, ssid.as_deref()) {
                return Err(why);
            }
            let (down, up) = {
                let c = lock(&st.cfg);
                (c.plan_down_mbps, c.plan_up_mbps)
            };
            let speed = blocking(move || tools::speed_test(down, up)).await??;
            let _ = speed_log_add(&st.cfg_path.with_file_name(SPEED_LOG), &speed, history::unix_now());
            to_json(speed)
        }
        "speed_log" => to_json(speed_rows_kept(speed_log_read(&st.cfg_path.with_file_name(SPEED_LOG)), history::unix_now())),
        "speed_log_clear" => match std::fs::remove_file(st.cfg_path.with_file_name(SPEED_LOG)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("could not clear the speed test history: {e}")),
            _ => to_json("speed test history cleared"),
        },
        "speed_test_cancel" => to_json(tools::speed_test_cancel()),
        "wifi_power" => {
            let on = bool_arg(&args, "on")?;
            // `minutes` on an off request switches Wi-Fi back on by itself after that time.
            match args["minutes"].as_u64().filter(|_| !on) {
                Some(m) => blocking(move || tools::wifi_off_for(m * 60)).await??,
                None => blocking(move || tools::wifi_power(on)).await??,
            }
            st.wake();
            Ok(Value::Null)
        }
        // Connect or disconnect a configured VPN service. The refusal message is surfaced.
        "vpn_set" => {
            let name = str_arg(&args, "name")?.to_string();
            let connect = bool_arg(&args, "connect")?;
            to_json(blocking(move || vpn::set_active(&name, connect)).await??)
        }
        "wifi_timer" => to_json(tools::wifi_timer_status().map(|(left, error)| json!({"left": left, "error": error}))),
        // Nearby networks, from the Scan button only: the sampler never scans (see wifi::scan).
        "wifi_scan" => to_json(blocking(wifi::scan).await??),
        // Low Power Mode for `minutes`, then back to its previous state; no `minutes` cancels the timer.
        "low_power_timer" => {
            let file = st.data_dir.join("low-power-timer.json");
            match args["minutes"].as_u64() {
                Some(m) => blocking(move || tools::low_power_for(m * 60, &file)).await??,
                None => blocking(move || tools::low_power_cancel(&file)).await?,
            }
            Ok(Value::Null)
        }
        // Lets Top Frame read the Wi-Fi network name: the system prompt, or the settings pane
        // once it was answered (or Location Services are off).
        "wifi_name_access" => {
            let status = blocking(wifi::location::status).await?;
            if status == "ask" {
                on_main(app, wifi::location::request).await;
                to_json("asked")
            } else if status == "allowed" {
                to_json("allowed")
            } else {
                open_with_system(wifi::location::SETTINGS_URL)?;
                to_json("settings")
            }
        }
        // Location Services as it stands, read without asking for access (the Permissions group shows it).
        "location_status" => to_json(blocking(wifi::location::status).await?),
        // The System Settings panes the Permissions group opens: a fixed list, never a free-form address.
        "open_privacy_pane" => match str_arg(&args, "pane")? {
            "input" => open_with_system("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"),
            "accessibility" => open_with_system("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
            "disk" => open_with_system("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"),
            "location" => open_with_system(wifi::location::SETTINGS_URL),
            "calendars" => open_with_system(personal::CALENDAR_SETTINGS),
            "reminders" => open_with_system(personal::REMINDERS_SETTINGS),
            _ => Err("unknown privacy pane".into()),
        },
        "update_check" => to_json(blocking(|| tools::check_update(env!("CARGO_PKG_VERSION"))).await??),
        "update_install" => to_json(update_now(app).await?.unwrap_or_else(|| "up to date".into())),
        "dns_info" => to_json(blocking(dns::info).await.unwrap_or_default()),
        "dns_set" => {
            let preset = str_arg(&args, "preset")?.to_string();
            let p2 = preset.clone();
            let msg = blocking(move || dns::set(&p2)).await??;
            *lock(&st.dns_applied) = Some(preset);
            *lock(&st.dns_restore) = None; // a choice made during a portal wins over the automatic restore
            to_json(msg)
        }
        "dns_set_custom" => {
            let servers = str_arg(&args, "servers")?.to_string();
            let s2 = servers.clone();
            let msg = blocking(move || dns::set_custom(&s2)).await??;
            *lock(&st.dns_applied) = Some(format!("custom:{servers}"));
            *lock(&st.dns_restore) = None;
            to_json(msg)
        }
        "dns_flush" => {
            blocking(dns::flush).await??;
            to_json("DNS cache flushed")
        }
        "hide_status" => to_json(hide::status(&st.effective_cfg().hide)),
        // Per-display bars (#265): each attached display with its item list, so the settings page
        // can offer one bar per screen. `items` is the display's own list or the global `bar`.
        "displays" => {
            let cfg = lock(&st.cfg).clone();
            let active = lock(&st.display).clone();
            let names = on_main(app, bar::screen_names).await.unwrap_or_default();
            to_json(
                names
                    .iter()
                    .map(|name| {
                        json!({
                            "name": name,
                            "active": name.as_str() == active.as_str(),
                            "custom": cfg.bar_displays.contains_key(name),
                            "items": bar::display_bar(&cfg, name),
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        }
        // Shows macOS's Input Monitoring prompt while it is undecided; the result is read back from
        // `hide_status.input_monitoring` (#114).
        "request_input_monitoring" => {
            on_main(app, mouse::request_input_monitoring).await.ok_or("timed out talking to the menu bar")?;
            to_json(hide::status(&st.effective_cfg().hide))
        }
        // Opens macOS's own panel for the switches in System Settings › Menu Bar and answers at once: whether it was
        // allowed is read back from `hide_status.switch_access`.
        "hide_access" => {
            if !hide::supported() {
                return Err(hide::status(&st.effective_cfg().hide).note);
            }
            let a = app.clone();
            on_main(app, move || ask_access(&a)).await.ok_or("timed out talking to the menu bar")??;
            to_json(hide::status(&st.effective_cfg().hide))
        }
        "move_to_applications" => {
            #[cfg(target_os = "macos")]
            {
                move_to_applications(app).await?;
                Ok(Value::Null)
            }
            #[cfg(not(target_os = "macos"))]
            Err("only macOS needs this".into())
        }
        "hide_mode" => {
            if !hide::supported() {
                return Err(hide::status(&st.effective_cfg().hide).note);
            }
            let mode = parse_mode(str_arg(&args, "mode")?)?;
            if !lock(&st.cfg).hide.enabled {
                if mode != hide::Mode::Hidden {
                    return Err(NOTHING_HIDDEN.into());
                }
                hide_enable(app);
                return to_json(hide::status(&st.effective_cfg().hide));
            }
            // With the lists of the layout that applies to the displays now.
            let cfg = st.effective_cfg().hide.clone();
            // Bumps the generation first, so a hide still queued by `rebuild_bar` or `hide_enable` cannot fire over this (#119).
            let gen = st.hide_gen.fetch_add(1, Relaxed) + 1;
            let (a, secs) = (app.clone(), cfg.auto_rehide_s);
            on_main(app, move || do_hide(&a, mode, &cfg, true)).await.ok_or("timed out talking to the menu bar")??;
            if let Some(secs) = rehide_delay(mode, secs) {
                schedule_rehide(app, gen, secs);
            }
            // macOS answers a few milliseconds later, and a refusal belongs in this reply.
            tokio::time::sleep(Duration::from_millis(100)).await;
            to_json(hide::status(&st.effective_cfg().hide))
        }
        // Kept for older UI code: `on = true` hides, `false` reveals everything.
        "hide_set" => {
            let mode = if bool_arg(&args, "on")? { "hidden" } else { "all" };
            Box::pin(dispatch(app, "hide_mode", json!({ "mode": mode }))).await
        }
        // The real menu of one icon: `id` is a bundle id, or `sys:N` for an item of macOS.
        "icon_open" => {
            let right = args.get("right").and_then(Value::as_bool).unwrap_or(false);
            to_json(icon_open(app, str_arg(&args, "id")?, right).await?)
        }
        "icon_list" => icon_list().await,
        // For the bar under the chevron (ui/panel.js): what is hidden now, with the apps' pictures.
        "hidden_list" => {
            let a = app.clone();
            let list = blocking(move || Ok::<_, String>(hidden_icons(&a))).await??;
            let item = |h: itemmenu::Hidden| {
                let icon = h.png.map(|png| format!("data:image/png;base64,{}", hide::base64(&png)));
                json!({ "id": h.id, "name": h.name, "icon": icon, "always": h.always })
            };
            to_json(json!({ "items": list.into_iter().map(item).collect::<Vec<_>>() }))
        }
        // The bar was started as the pointer came to the chevron, and waits for the click.
        "panel_wait" => to_json(ui::panel_wait(app).await),
        // `icon_open` for that bar, which closes at once: a failure is told in a notification.
        "hidden_open" => {
            let right = args.get("right").and_then(Value::as_bool).unwrap_or(false);
            let id = str_arg(&args, "id")?;
            icon_parts(id)?;
            icon_open_now(app, id, right);
            to_json("Opening")
        }
        "icon_move" => {
            let after = bool_arg(&args, "after")?;
            to_json(icon_move(str_arg(&args, "id")?, str_arg(&args, "next_to")?, after).await?)
        }
        "accessibility" => {
            let ask = args.get("ask").and_then(Value::as_bool).unwrap_or(false);
            to_json(json!({ "allowed": if ask { axbar::ask() } else { axbar::trusted() } }))
        }
        "launch_app" => {
            let id = str_arg(&args, "id")?;
            if !crate::settings::valid_bundle_id(id) {
                return Err("invalid app bundle ID".into());
            }
            crate::extras::open_app(id)?;
            to_json("Opening app")
        }
        "running_apps_light" => to_json(on_main(app, hide::running_apps).await.ok_or("timed out listing running apps")?),
        "bluetooth_names" => to_json(json!({ "names": bt_connected_names() })),
        // Name and icon of apps, running or not. Asked for once their list is on screen, because macOS can
        // take seconds to draw an icon; `app_icon` then falls back to the one inside the app.
        "app_icons" => {
            let ids = args.get("ids").and_then(Value::as_array).ok_or("missing ids")?;
            let ids: Vec<String> = ids
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| crate::settings::valid_bundle_id(id))
                .take(200)
                .map(str::to_owned)
                .collect();
            let icons = blocking(move || {
                let icon = |id: String| {
                    let (name, png) = crate::extras::app_icon(&id, 64)?;
                    Some((id, json!({ "name": name, "icon": format!("data:image/png;base64,{}", hide::base64(&png)) })))
                };
                ids.into_iter().filter_map(icon).collect::<serde_json::Map<_, _>>()
            })
            .await?;
            st.trim_in.store(2, Relaxed); // the icons are big, short-lived allocations
            to_json(icons)
        }
        // Restarts the system's own menu bar items so a new icon spacing shows at once.
        "menubar_restart" => {
            blocking(|| std::process::Command::new("/usr/bin/killall").args(["ControlCenter", "SystemUIServer"]).status())
                .await?
                .map_err(|e| e.to_string())?;
            to_json("Restarted the system's menu bar items. Other apps pick up the spacing when they restart.")
        }
        "proc_quit" => {
            let pid = args.get("pid").and_then(Value::as_i64).ok_or("missing pid")?;
            let pid = quit_target(pid).ok_or("refusing to quit that process")?;
            // SAFETY: a plain SIGTERM; the kernel refuses processes this user does not own.
            if crate::platform::proc::kill(pid, crate::platform::proc::SIGTERM) == 0 {
                to_json("asked to quit")
            } else {
                Err(std::io::Error::last_os_error().to_string())
            }
        }
        "power_action" => {
            let action = str_arg(&args, "action")?.to_string();
            to_json(blocking(move || tools::power_now(&action)).await??)
        }
        "awake_start" => {
            let m = args.get("minutes").and_then(Value::as_u64).unwrap_or(0).min(1440);
            awake_start(app, (m > 0).then_some(m * 60), false);
            to_json(awake_on(&st))
        }
        "awake_extend" => {
            awake_extend(app);
            to_json(awake_on(&st))
        }
        // The dashboard process reports when it hides (kept ready) and shows again.
        "ui_state" => {
            let shown = bool_arg(&args, "shown")?;
            let was_hidden = st.pop_hidden.swap(!shown, Relaxed);
            if shown && was_hidden {
                st.ui_open.fetch_add(1, Relaxed);
            } else if !shown && !was_hidden {
                st.pop_ready.store(true, Relaxed);
                st.ui_open.fetch_sub(1, Relaxed);
                st.closed_at.store(st.now_ms(), Relaxed);
                *lock(&st.procs) = None;
                st.trim_in.store(1, Relaxed);
            }
            st.wake();
            Ok(Value::Null)
        }
        "ui_take" => to_json(lock(&st.ui_req).take()),
        // A dashboard started ahead of the click is ready: whatever was clicked meanwhile is its answer.
        "ui_ready" => {
            let mut req = lock(&st.ui_req);
            st.pop_ready.store(true, Relaxed);
            to_json(req.take())
        }
        // Saved daily totals (today's running numbers are in the snapshot).
        "usage_history" => {
            let u = history::Usage::load(&st.data_dir.join("usage.json"));
            to_json(json!({ "days": u.days, "app_days": u.app_days }))
        }
        "charge_get" => {
            // `saved` is what Top Frame last set; the card compares it with macOS's `limit`.
            let mut v = charge_json(&["get"]).await?;
            v["saved"] = json!(lock(&st.cfg).charge_limit);
            v["holding"] = json!(lock(&st.charge).held);
            Ok(v)
        }
        "charge_set" => {
            let p = args.get("limit").and_then(Value::as_u64).filter(|p| (80..=100).contains(p)).ok_or("limit: 80-100")?.to_string();
            charge_set_json(&st, &p).await
        }
        "charge_full" => charge_json(&["full"]).await,
        "charge_status" => to_json(charge_status(&st)),
        "charge_preset" => {
            let name = str_arg(&args, "preset")?.to_string();
            let (_, smart, by, hot) = charge::preset(&name).ok_or_else(|| format!("no preset `{name}`"))?;
            update_cfg(&st, |c| (c.charge_smart, c.charge_full_by, c.charge_hot_pause) = (smart, by, hot))?;
            to_json(charge_status(&st))
        }
        "lid_status" => to_json(lid_view(&st)),
        "lid_arm" | "lid_disarm" | "lid_skip" | "lid_cancel" | "lid_preview" | "lid_test" => {
            match cmd {
                "lid_arm" => {
                    let m = args.get("minutes").and_then(Value::as_u64).unwrap_or(0).min(10_080);
                    lid_arm(app, (m > 0).then_some(m * 60))?;
                }
                "lid_disarm" => lid_disarm(app, "from Top Frame"),
                "lid_skip" => lid_skip(app, bool_arg(&args, "on")?),
                "lid_cancel" => lid_cancel(app),
                "lid_preview" => {
                    let cfg = lock(&st.cfg).lid.clone(); // a guard held across the call would deadlock `lid_countdown`
                    lid_countdown(app, &cfg, true);
                }
                _ => lid_test(app, args.get("seconds").and_then(Value::as_u64).unwrap_or(20).clamp(1, 300))?,
            }
            to_json(lid_view(&st))
        }
        "lid_report" => to_json(lid_report(&st)),
        "schedule_status" => to_json(schedule_view(&st)),
        "schedule_enable" => {
            schedule_set_enabled(app, bool_arg(&args, "enabled")?)?;
            to_json(schedule_view(&st))
        }
        "schedule_cancel" => {
            schedule_user_cancel(&st, "from Top Frame");
            to_json(schedule_view(&st))
        }
        "schedule_postpone" => {
            schedule_postpone(app, schedule::POSTPONE_MIN)?;
            to_json(schedule_view(&st))
        }
        "schedule_skip" => {
            schedule_set_skip(app, bool_arg(&args, "on")?)?;
            to_json(schedule_view(&st))
        }
        "schedule_report" => to_json(schedule_report(&st)),
        "lid_helper_install" => {
            blocking(tools::helper_install).await??;
            lid_log(&st, "power helper installed: no more password prompts");
            *lock(&st.nosleep) = None;
            sync_nosleep(app);
            to_json(lid_view(&st))
        }
        "lid_helper_remove" => {
            lid_disarm(app, "the power helper was removed");
            let _ = std::fs::remove_file(lid_auto_file(&st));
            blocking(tools::helper_uninstall).await??;
            lid_log(&st, "power helper removed");
            *lock(&st.nosleep) = None;
            to_json(lid_view(&st))
        }
        // Trial run from the settings: the real script, no power action, TOPFRAME_LID_TEST=1.
        "lid_hook_test" => {
            let path = str_arg(&args, "path")?.to_string();
            let secs = args.get("timeout").and_then(Value::as_u64).unwrap_or(5).clamp(1, 30) as u32;
            let action = lock(&st.cfg).lid.action.clone();
            let msg = blocking(move || tools::run_hook(&path, &action, secs, true)).await??;
            lid_log(&st, format!("hook test {msg}"));
            to_json(format!("The script {msg}."))
        }
        "awake_lid_set" => {
            let (on, agents) = (bool_arg(&args, "on")?, args.get("agents").and_then(Value::as_bool).unwrap_or(false));
            let a = app.clone();
            to_json(blocking(move || set_awake_lid(&a, agents, on)).await??)
        }
        "awake_set" => {
            awake_set(app, bool_arg(&args, "on")?);
            to_json(awake_on(&st))
        }
        "powerbank_set" => {
            powerbank_set(app, bool_arg(&args, "on")?);
            to_json(powerbank_on(&st))
        }
        "powerbank_get" => to_json(powerbank_on(&st)),
        // (Re)install the root power helper; asks for the password once. Used to pick up a helper
        // that gained commands, such as `lowpowermode`, after an update.
        "helper_install" => {
            blocking(tools::helper_install).await??;
            to_json("the power helper was installed or updated")
        }
        "timer_start" => {
            let secs = args
                .get("secs")
                .and_then(Value::as_u64)
                .filter(|s| (1..=86_400).contains(s))
                .ok_or("timer length must be 1 second to 24 hours")?;
            timer_start(app, secs);
            to_json(true)
        }
        "timer_stop" => {
            timer_stop(&st);
            Ok(Value::Null)
        }
        "icon_spacing_set" => {
            let px = args.get("px").and_then(Value::as_u64).map(|n| n as u32);
            blocking(move || icon_spacing(px)).await?
        }
        // `null`: not set, macOS's own spacing.
        "icon_spacing_get" => to_json(
            tools::run_timeout("/usr/bin/defaults", &["-currentHost", "read", "-globalDomain", "NSStatusItemSpacing"], 5)
                .and_then(|s| s.trim().parse::<u32>().ok()),
        ),
        "diagnostics" => to_json(diagnostics(&st, on_bar(app, bar_report).await.unwrap_or_default())),
        "autostart_get" => to_json(app.autolaunch().is_enabled().map_err(|e| e.to_string())?),
        "autostart_set" => {
            let on = bool_arg(&args, "on")?;
            let a = app.autolaunch();
            (if on { a.enable() } else { a.disable() }).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "open_url" => {
            let url = str_arg(&args, "url")?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("only http(s) links can be opened".into());
            }
            open_with_system(url)
        }
        // macOS 26+ asks you to allow each app's menu bar items in System Settings.
        "open_activity_monitor" => open_with_system("/System/Applications/Utilities/Activity Monitor.app"),
        "open_menubar_settings" => open_with_system("x-apple.systempreferences:com.apple.ControlCenter-Settings.extension"),
        // The audio popover falls back to this when CoreAudio refuses to switch the output device.
        "open_sound_settings" => open_with_system("x-apple.systempreferences:com.apple.Sound-Settings.extension"),
        "open_settings" => {
            match args.get("section").and_then(Value::as_str).filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase())) {
                Some(section) => ui::open_section(app, section),
                None => ui::open(app, "settings", None),
            }
            Ok(Value::Null)
        }
        // The pointer rests on the dashboard's Settings button.
        "settings_soon" => {
            ui::warm_settings(app);
            Ok(Value::Null)
        }
        // Asked by a settings window started that way: the section to open on, once the click comes.
        "settings_wait" => to_json(ui::settings_wait().await),
        "open_welcome" => {
            ui::welcome(app);
            Ok(Value::Null)
        }
        "cli" => cli_action(app, str_arg(&args, "action")?, args.get("arg").and_then(Value::as_str).unwrap_or("")).await,
        // The RPC quit (the CLI and the URL scheme) does not ask, unlike the menu: see `quit_from_menu`.
        "quit" => {
            app.exit(0);
            Ok(Value::Null)
        }
        other => Err(format!("unknown command `{other}`")),
    }
}

// ------------------------------------------------------------------ entry

/// Re-points the login item at this copy. launchd keeps the path it loaded until the agent is
/// reloaded, so reload it, but only when the plist changed. The reload runs in its own process
/// group because `bootout` stops this process when launchd started it.
#[cfg(target_os = "macos")]
fn relink_login_item(auto: &tauri_plugin_autostart::AutoLaunchManager) {
    use std::os::unix::process::CommandExt;
    // Label and file name are the `app_name` given to the autostart plugin in `run` ("TopFrame":
    // renaming it would leave a second, stale login item behind on every existing install).
    let Some(home) = std::env::var_os("HOME") else { return };
    let plist = PathBuf::from(home).join("Library/LaunchAgents/TopFrame.plist");
    let before = std::fs::read(&plist).ok();
    if auto.enable().is_err() || std::fs::read(&plist).ok() == before {
        return;
    }
    let relink = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "uid=$(/usr/bin/id -u); /bin/launchctl bootout gui/$uid/TopFrame; /bin/launchctl bootstrap gui/$uid \"$0\"",
            &plist.to_string_lossy(),
        ])
        .process_group(0)
        .spawn();
    if let Ok(mut c) = relink {
        thread::spawn(move || c.wait());
    }
}

/// Quits properly when something ends the app with a signal (`kill`, the install script, Ctrl-C): the switches of
/// the hidden apps outlive this process and have to go back on first.
#[cfg(target_os = "macos")]
fn quit_on_signals(app: &AppHandle) {
    use tokio::signal::unix::{signal, SignalKind};
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else { return };
        tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
        a.exit(0);
        // The main thread may be stuck. Then the icons come back from here, and the process ends all the same.
        tokio::time::sleep(Duration::from_secs(3)).await;
        let _ = tokio::time::timeout(Duration::from_secs(2), tokio::task::spawn_blocking(switches::release)).await;
        std::process::exit(0);
    });
}

pub fn run() {
    // One tray process per user: a second launch just exits. On Windows and Linux it opens the dashboard first:
    // the tray icon can be tucked away there, or have no place at all (GNOME without the extension).
    if rpc::another_instance_running() {
        #[cfg(not(target_os = "macos"))]
        let _ = rpc::call_blocking("cli", json!({ "action": "open", "arg": "" }));
        return;
    }
    // Two workers are plenty for a handful of ping/DNS tasks and keep the thread count low.
    let rt =
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("bw-async").enable_all().build().expect("tokio runtime");
    tauri::async_runtime::set(rt.handle().clone()); // `rt` lives until the process exits

    #[cfg(target_os = "linux")]
    glib::set_application_name("Top Frame");
    let app = tauri::Builder::default()
        // Preserve the existing launch-at-login registration across the app rename.
        .plugin(tauri_plugin_autostart::Builder::new().app_name("TopFrame").build())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let data_dir = if let Some(path) = std::env::var_os("TOPFRAME_CONFIG_DIR") {
                PathBuf::from(path)
            } else {
                handle.path().app_config_dir()?
            };
            let cfg_path = data_dir.join("settings.json");
            switches::init(&data_dir.join("menu-bar-off.json"));
            #[cfg(target_os = "macos")]
            quit_on_signals(&handle);
            let usage_checkpoint = Arc::new(Mutex::new(history::Usage::load(&data_dir.join("usage.json"))));
            let first_run = !cfg_path.exists();
            let cfg = Settings::load(&cfg_path);
            webhook::set_hooks(&cfg.webhooks);
            tools::BETA.store(cfg.update_beta, Relaxed);
            #[cfg(not(target_os = "macos"))]
            let cfg = {
                let mut cfg = cfg;
                if (cfg.awake.lid || cfg.awake.agent_lid) && !tools::helper_installed() {
                    (cfg.awake.lid, cfg.awake.agent_lid) = (false, false);
                    let _ = cfg.save(&cfg_path);
                }
                cfg
            };
            let shared = Arc::new(Mutex::new(ping::Shared::default()));
            let tasks = ping::start(&shared, &cfg);
            app.manage(AppState {
                cfg: Mutex::new(Arc::new(cfg.clone())),
                cfg_path,
                usage_checkpoint,
                snap: std::sync::RwLock::new(Arc::new(stats::Snapshot::default())),
                ping: shared,
                tasks: Mutex::new(tasks),
                ui_open: AtomicUsize::new(0),
                dark: AtomicBool::new(false),
                closed_at: AtomicU64::new(0),
                // Trim start-up garbage back to the OS after the first few ticks.
                trim_in: AtomicU32::new(3),
                pop_pid: Mutex::new(None),
                pop_hidden: AtomicBool::new(false),
                pop_ready: AtomicBool::new(false),
                ui_req: Mutex::new(None),
                set_pid: Mutex::new(None),
                panel_pid: Mutex::new(None),
                panel_closed: AtomicU64::new(0),
                sampler: OnceLock::new(),
                procs: Mutex::new(None),
                energy: Mutex::new(energy::Tracker::default()),
                menu: OnceLock::new(),
                hide_new: Mutex::default(),
                bar: Mutex::new(bar::Bar::default()),
                hide_gen: AtomicU64::new(0),
                hover_gen: AtomicU64::new(0),
                timer: Mutex::new(None),
                timer_paused: Mutex::new(None),
                mute_until: AtomicU64::new(0),
                awake_log: Mutex::new(history::AwakeLog::load(&data_dir.join("keep-awake-log.json"))),
                awake: Mutex::new(None),
                #[cfg(target_os = "macos")]
                closed_lid_awake: Mutex::default(),
                awake_rt: Mutex::new(AwakeRt::default()),
                powerbank: AtomicBool::new(false),
                powerbank_prev: Mutex::new(None),
                modes: Mutex::default(),
                mode_effects: Mutex::default(),
                profiles: Mutex::default(),
                derived_cfg: Mutex::new(None),
                external_layout: AtomicBool::new(lid::external_displays() > 0),
                when: Mutex::default(),
                // Read here, on the setup thread (main): AppKit will not name a screen elsewhere.
                display: Mutex::new(bar::active_display()),
                metered: AtomicBool::new(false),
                folder_index: AtomicUsize::new(0),
                mcp_audit: Mutex::default(),
                mcp_detail_until: AtomicU64::new(0),
                lid: Mutex::new(LidRt::default()),
                schedule: Mutex::new(ScheduleRt::load(&data_dir.join("schedule-state.json"))),
                charge: Mutex::new(charge::Rt::default()),
                vpn_geo: Mutex::new(VpnGeo::default()),
                vpn_since: Mutex::new(None),
                personal: Mutex::new(personal::Cache::default()),
                weather: Mutex::new(WeatherRt::default()),
                tm: Mutex::new(TmRt::default()),
                vpn_detail: Mutex::new(VpnDetailRt::default()),
                wifi_roam: Mutex::new(wifi::RoamLog::default()),
                insights: Mutex::new(insights::Rt::default()),
                nosleep: Mutex::new(None),
                helper_starting: AtomicBool::new(false),
                alerts: Mutex::new(alerts::Engine::default()),
                rules: Mutex::new(rules::Store::load(&data_dir.join("rules.json"))),
                alert_log: Mutex::new(alerts::History::default()),
                outages: Mutex::new(history::Outages::load(&data_dir.join("outages.json"))),
                trouble: AtomicBool::new(false),
                dns_applied: Mutex::new(None),
                dns_restore: Mutex::new(None),
                data_dir,
                started: Instant::now(),
                pomo: Mutex::new(None),
                search_q: Mutex::default(),
            });

            let parts = build_menu(&handle, &cfg)?;
            let st = handle.state::<AppState>();
            // Plugin items first: macOS puts each new status item at the left end, so creating
            // them before the built-ins keeps them out of the overflow when the bar is full.
            let store = st.data_dir.join("plugins");
            plugins::tidy(&store);
            if let Err(e) = plugins::sync_trays(&handle, &plugins::bar_list(&store)) {
                eprintln!("topframe: plugin menu: {e}");
            }
            bar::rebuild(&handle, &mut lock(&st.bar), &mode_cfg(&st, Arc::new(cfg.clone())), &parts.menu)?;
            layouts::sync_tray(&handle, &cfg.layouts, true)?;
            let _ = st.menu.set(parts);
            sync_schedule_menu(&st, true);
            handle.on_menu_event(|app, ev| on_menu(app, ev.id().as_ref()));
            rpc::serve(handle.clone());
            // The login item stores the app's path: re-point it at this copy, which may have moved.
            let auto = handle.autolaunch();
            if std::env::var_os("TOPFRAME_ISOLATED").is_none() && auto.is_enabled().unwrap_or(false) {
                #[cfg(target_os = "macos")]
                relink_login_item(&auto);
                #[cfg(not(target_os = "macos"))]
                let _ = auto.enable();
            }
            // Before the first tick, which tells the helper that sleep is allowed: a timer still running
            // from before the restart keeps its Low Power Mode through that.
            #[cfg(target_os = "macos")]
            tools::resume_low_power_timer(&st.data_dir.join("low-power-timer.json"));
            spawn_sampler(handle.clone());
            watch_pause(&handle);
            sync_clipboard(&handle);
            spawn_updater(&handle);
            spawn_speed_schedule(&handle);
            spawn_charge_watch(&handle);
            let a = handle.clone();
            let _ = plugins::STATUS.set(Box::new(move || plugin_status(&a.state::<AppState>())));
            spawn_plugins(&handle, store);
            #[cfg(target_os = "macos")]
            if cfg.dock_icon {
                let _ = handle.set_dock_visibility(true);
            }

            {
                use tauri_plugin_global_shortcut::ShortcutState;
                handle.plugin(
                    tauri_plugin_global_shortcut::Builder::new()
                        .with_handler(move |app, sc, ev| {
                            if ev.state() == ShortcutState::Pressed {
                                let id = lock(&HOTKEYS_ON).iter().find(|(k, _)| k.id() == sc.id()).map(|(_, id)| id.clone());
                                if let Some(id) = id {
                                    hotkey_action(app, &id);
                                }
                            }
                        })
                        .build(),
                )?;
                register_hotkeys(&handle, &cfg);
                if cfg.hide.enabled && hide::supported() {
                    hide_after_placed(&handle, hide::Mode::Hidden);
                    sync_mouse(&handle, &cfg.hide);
                    follow_displays(&handle);
                    announce_only_picks(|| cfg.save(&st.cfg_path).is_ok());
                } else {
                    // What a run that crashed left switched off.
                    hide::deactivate();
                }
            }
            // First launch: write the defaults (so this happens once) and say hello.
            if first_run && std::env::var_os("TOPFRAME_NO_WELCOME").is_none() {
                let _ = cfg.save(&st.cfg_path);
                ui::welcome(&handle);
            } else if !crate::platform::capabilities().tray_hosting {
                // No tray host: the dashboard is the only way in, so it opens once (its note says why).
                ui::open(&handle, "popover", None);
            }
            // Off by default: the lid action arms at launch only when `arm_at_launch` was switched on in
            // Settings › Lid action and the power helper is installed. Otherwise a leftover armed flag
            // from the last session is dropped.
            let auto = cfg.lid.arm_at_launch && tools::helper_installed();
            if auto {
                match lid_arm(&handle, None) {
                    Ok(()) if !cfg.lid.armed => alerts::notify(
                        "Lid action armed",
                        &format!("Closing the lid will {}. Disarm it from the menu bar.", lid_action_name(&cfg.lid.action)),
                    ),
                    Ok(()) => {}
                    Err(e) => eprintln!("topframe: lid action: {e}"),
                }
            } else if cfg.lid.armed {
                lid_save_armed(&st, false);
                sync_lid_menu(&st, true);
            }
            timer_restore(&handle);
            if cfg.awake.start_at_launch {
                awake_set(&handle, true);
            }
            // `--show` opens the settings window right away (handy for CLI launches).
            if std::env::args().any(|a| a == "--show") {
                ui::open(&handle, "settings", None);
                if std::env::var_os("TOPFRAME_DEBUG").is_some() {
                    // Memory measurements: close the window again to prove the web view is freed.
                    let h = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(14)).await;
                        ui::close_all(&h);
                    });
                }
            }
            Ok(())
        })
        .build(crate::context())
        .expect("failed to build Top Frame");

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Ready => {
            if lock(&app.state::<AppState>().cfg).dock_icon {
                crate::dock::watch();
            }
        }
        // Never quit just because no window is open.
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        RunEvent::Exit => {
            // First, because it takes milliseconds and some steps below wait for a password: the switches of the
            // hidden apps outlive this process. Letting go of the allow-list is polite; macOS drops it with us.
            hide::quit();
            liveact::watch(false, false, || {});
            // Dashboard stops that Top Frame would undo are continued now, not left frozen.
            network_tools::resume_all();
            let st = app.state::<AppState>();
            // The keep-awake child (caffeinate / systemd-inhibit / --keep-awake) must not outlive
            // the app on any platform (Astra F19).
            awake_kill(&st);
            // Put back what a profile changed, so quitting does not leave Spotlight or Time Machine
            // paused with no Restore button left (#B1).
            lock(&st.profiles).restore_on_quit(&profiles::Os);
            // "Wi-Fi off for an hour" has nobody left to end it: switch it on now.
            if tools::wifi_timer_status().is_some_and(|(left, _)| left > 0) {
                let _ = tools::wifi_power(true);
            }
            // A hold for a hot pack too: nobody is left to give the limit back later.
            let charge = lock(&st.charge).clone();
            if charge.held {
                let _ = charge::perform(charge::Act::Release, &charge, lock(&st.cfg).charge_limit);
            }
            let _ = lock(&st.usage_checkpoint).save(&st.data_dir.join("usage.json"));
            cycles::flush();
            if lock(&st.cfg).clipboard_clear_on_quit {
                clipboard::clear(&st.data_dir);
            }
            // A session still running is recorded as ended at quit.
            awake_finish(&st, "Top Frame quit.");
            lock(&st.mode_effects).clear();
            modes::unhide_others();
            ui::close_all(app);
            let _ = std::fs::remove_file(rpc::socket_path());
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => ui::open(app, "popover", None),
        // `topframe://toggle`, `topframe://reveal-all`, `topframe://timer?minutes=25`, ...
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            // `barwatch://` is the name these links had before Top Frame; both stay registered.
            for url in urls.iter().filter(|u| matches!(u.scheme(), "topframe" | "barwatch")) {
                let action = url.host_str().unwrap_or("").to_string();
                // Every query value, in order: `move?icon=Tailscale&to=hidden` is "Tailscale hidden".
                let arg = link_arg(url.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())));
                if !url_allowed(&action, &arg) {
                    alerts::notify(
                        "Link ignored",
                        &format!("topframe://{action} links are off for safety. Use the menu or `topframe {action}`."),
                    );
                    continue;
                }
                let a = app.clone();
                tauri::async_runtime::spawn(async move {
                    if action == "awake" {
                        let _ = awake_link(&a, &arg);
                    } else {
                        let _ = cli_action(&a, &action, &arg).await;
                    }
                });
            }
        }
        _ => {
            let _ = app;
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn tint_takes_off_on_one_colour_or_two() {
        let mut t = TintSettings::default();
        super::tint_cmd(&mut t, "on").unwrap();
        assert_eq!((t.style.as_str(), t.color.as_str()), ("solid", "#0a84ff"));
        super::tint_cmd(&mut t, "FF0000 #00ff00").unwrap();
        assert_eq!((t.style.as_str(), t.color.as_str(), t.color2.as_str()), ("gradient", "#ff0000", "#00ff00"));
        super::tint_cmd(&mut t, "on").unwrap();
        assert_eq!(t.style, "gradient", "on keeps what was chosen");
        super::tint_cmd(&mut t, "off").unwrap();
        super::tint_cmd(&mut t, "#123456").unwrap();
        assert_eq!(t.style, "solid");
        let before = t.clone();
        assert!(super::tint_cmd(&mut t, "#000000 green").is_err() && super::tint_cmd(&mut t, "a b c").is_err());
        assert_eq!(t, before, "a wrong word changes nothing");
    }

    use super::*;

    #[test]
    fn resting_on_the_chevron_holds_hover_only_when_a_click_keeps_the_bar_as_it_is() {
        assert!(hover_held("panel", true) && hover_held("list", true));
        assert!(!hover_held("bar", true), "there the click and the hover want the same");
        assert!(!hover_held("panel", false), "resting elsewhere reveals as before");
    }

    #[test]
    fn separators_go_where_you_say() {
        let bar = ["cpu", "sep:1", "mem", "ping"].map(String::from);
        assert_eq!(separator_at(&bar, "", false), Ok(4));
        assert_eq!(separator_at(&bar, "after MEM", false), Ok(3));
        assert_eq!(separator_at(&bar, "before cpu", false), Ok(0));
        assert_eq!(separator_at(&bar, "", true), Ok(1));
        assert_eq!(separator_at(&bar, "after cpu", true), Ok(1));
        assert_eq!(separator_at(&bar, "before mem", true), Ok(1));
        assert!(separator_at(&bar, "after mem", true).is_err() && separator_at(&bar, "before cpu", true).is_err());
        assert!(separator_at(&bar, "after disk", false).unwrap_err().contains("cpu, sep:1, mem, ping"));
        let link = |q: &[(&str, &str)]| link_arg(q.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        assert_eq!(link(&[("icon", "Tailscale"), ("after", "Bluetooth")]), "Tailscale after Bluetooth");
        assert_eq!(link(&[("icon", "Tailscale"), ("to", "hidden")]), "Tailscale hidden");
        assert_eq!(link(&[("after", "cpu")]), "after cpu");
        assert_eq!(link(&[("minutes", "25")]), "25");
    }

    #[test]
    fn icons_can_be_named_and_put_in_order_by_command() {
        assert_eq!(order_cmd("Tailscale after Wi-Fi"), Some(("Tailscale".into(), true, "Wi-Fi".into())));
        assert_eq!(order_cmd("My App before com.b"), Some(("My App".into(), false, "com.b".into())));
        assert_eq!(order_cmd("Tailscale hidden"), None);
        assert_eq!(order_cmd(" after Wi-Fi"), None);
        assert_eq!(icon_parts("sys:6"), Ok((String::new(), Some(6))));
        assert_eq!(icon_parts("com.a.b"), Ok(("com.a.b".into(), None)));
        assert!(icon_parts("sys:9").is_err() && icon_parts("rm -rf").is_err());
        assert!(!url_allowed("open-icon", "Tailscale"), "a web page may not click for you");
        assert!(url_allowed("show-icon", "Tailscale"));
    }

    #[test]
    fn the_menu_keeps_its_frame_whatever_order_you_choose() {
        let groups = ["", "", "stats", "stats", "", "", "copy", "hide", SHOW_NEW_GROUP, "awake", "", "timer", "", ""];
        let named = |order: &[&str]| {
            let order: Vec<String> = order.iter().map(|s| s.to_string()).collect();
            menu_order(&groups, &order).into_iter().map(|i| groups[i]).collect::<Vec<_>>()
        };
        assert_eq!(named(&[]), groups, "nothing chosen: as it always was");
        let all = named(&["timer", "hide"]);
        assert_eq!(all[..5], ["", "", "timer", "hide", SHOW_NEW_GROUP]);
        assert_eq!(all[5..9], ["stats", "stats", "copy", "awake"], "the rest follows in its own order");
        assert!(all[9..].iter().all(|g| g.is_empty()));
    }

    #[test]
    fn bluetooth_device_trigger_holds_for_the_grace_period() {
        let grace = Duration::from_secs(60);
        let t0 = Instant::now();
        let mut seen = None;
        assert!(!bt_device_hold(&mut seen, false, t0, grace), "nothing connected yet");
        assert!(bt_device_hold(&mut seen, true, t0, grace), "connects: the session starts");
        assert!(bt_device_hold(&mut seen, false, t0 + Duration::from_secs(30), grace), "gone 30 s: still held");
        assert!(!bt_device_hold(&mut seen, false, t0 + Duration::from_secs(60), grace), "gone a full minute: ends");
        assert!(bt_device_hold(&mut seen, true, t0 + Duration::from_secs(70), grace), "reconnects: held again");
        assert!(bt_device_hold(&mut seen, false, t0 + Duration::from_secs(100), grace), "the grace runs from the last sighting");
    }

    #[test]
    fn only_a_normal_reveal_hides_again_by_itself() {
        assert_eq!(rehide_delay(hide::Mode::Revealed, 10), Some(10));
        assert_eq!(rehide_delay(hide::Mode::Revealed, 0), None, "re-hide set to never");
        assert_eq!(rehide_delay(hide::Mode::All, 10), None, "reveal all stays until the next action (#113)");
        assert_eq!(rehide_delay(hide::Mode::Hidden, 10), None);
    }

    #[test]
    fn closed_lid_assertion_ends_with_the_keep_awake_session() {
        let mut awake = Settings::default().awake;
        awake.lid = true;
        assert!(closed_lid_awake_needed(&awake, true, false, false, false));
        assert!(!closed_lid_awake_needed(&awake, false, false, false, false), "timer-ended sessions must release it");
        assert!(!closed_lid_awake_needed(&awake, true, false, false, true), "power bank uses its separate power path");

        awake.lid = false;
        awake.agents = true;
        awake.agent_lid = true;
        assert!(closed_lid_awake_needed(&awake, true, true, true, false));
        assert!(!closed_lid_awake_needed(&awake, true, true, false, false), "agent sessions release it when work ends");
    }

    #[test]
    fn notices_share_the_master_quiet_hours_and_meeting_gate() {
        let mut cfg = Settings::default();
        cfg.alerts.enabled = true;
        cfg.alerts.quiet_from = 22;
        cfg.alerts.quiet_to = 7;
        assert!(notifiable(&cfg, None, 12));
        assert!(!notifiable(&cfg, None, 23));
        assert!(!notifiable(&cfg, None, 6));
        assert!(!notifiable(&cfg, Some(modes::Mode::Meeting), 12));
        cfg.alerts.enabled = false;
        assert!(!notifiable(&cfg, None, 12));
    }

    #[test]
    fn timer_wakes_only_when_its_minute_label_changes() {
        assert_eq!(timer_tick_secs(125), 5);
        assert_eq!(timer_tick_secs(120), 60);
        assert_eq!(timer_tick_secs(1), 1);
        assert_eq!(timer_tick_secs(3 * 3600), 60);
    }

    #[test]
    fn saved_timer_is_restored_paused_running_ended_or_dropped() {
        let running = br#"{"total":1500,"end_unix":1100,"left":null}"#;
        assert_eq!(restored_timer(running, 1000), Restored::Running { secs: 100, total: 1500 });
        assert_eq!(restored_timer(running, 1200), Restored::Ended);
        let paused = br#"{"total":1500,"end_unix":null,"left":300}"#;
        assert_eq!(restored_timer(paused, 9999), Restored::Paused { secs: 300, total: 1500 });
        assert_eq!(restored_timer(b"not json", 0), Restored::Corrupt);
        assert_eq!(restored_timer(br#"{"total":0,"end_unix":5,"left":null}"#, 0), Restored::Corrupt);
    }

    #[test]
    fn mute_holds_notices_only_until_its_deadline() {
        assert!(muted_at(100, 99));
        assert!(!muted_at(100, 100));
        assert!(!muted_at(0, 5), "no mute is set");
    }

    #[test]
    fn skipping_a_break_starts_the_next_focus_round() {
        let mut p = Pomo { work: 1500, rest: 300, round: 1, rounds: 2, on_break: true };
        let (secs, title, body) = pomo_next(&mut p).unwrap();
        assert_eq!((secs, title.as_str(), body.as_str()), (1500, "Break over", "Focus round 2 of 2."));
        assert!(!p.on_break && p.round == 2);
    }

    #[test]
    fn pomodoro_lengths_are_numbers_or_an_error() {
        assert_eq!(pomodoro_cmd(""), Ok((25, 5, 4)));
        assert_eq!(pomodoro_cmd("50"), Ok((50, 5, 4)));
        assert_eq!(pomodoro_cmd("50 10 2"), Ok((50, 10, 2)));
        for arg in ["status", "25m", "50 ten", "0", "25 61", "25 5 13", "25 5 4 1", "-5"] {
            assert!(pomodoro_cmd(arg).is_err(), "{arg}");
        }
    }

    #[test]
    fn a_schedule_switched_on_after_its_time_has_missed_nothing() {
        use chrono::TimeZone as _;
        // Monday, 14 December 2026, 10:00 local; the schedule says 09:00 every day.
        let now = Local.with_ymd_and_hms(2026, 12, 14, 10, 0, 0).single().unwrap();
        let mut rt = ScheduleRt {
            last: Some("2026-12-01 09:00".into()),
            skipped: Some("2026-12-02 09:00".into()),
            once_at: Some("2026-12-02 09:00".into()),
            ..ScheduleRt::default()
        };
        rt.restart(now);
        let handled = |t: DateTime<Local>| rt.last.as_deref().is_some_and(|l| schedule::key(t).as_str() <= l);
        assert!(handled(schedule::today(now, 9 * 60, "daily").unwrap()), "this morning's is not reported as missed");
        assert!(!handled(schedule::next(now, 9 * 60, "daily").unwrap()), "tomorrow's still runs");
        assert!(!handled(schedule::next(now, 10 * 60 + 1, "daily").unwrap()), "and so does one a minute away");
        assert_eq!((rt.skipped, rt.once_at), (None, None));
    }

    #[test]
    fn another_place_starts_the_weather_over() {
        let mut w = crate::settings::WeatherSettings { refresh_min: 30, air_quality: true, air_refresh_min: 60, ..Default::default() };
        let mut rt = WeatherRt::default();
        assert_eq!(rt.plan("", &w, 1000), (false, false), "no place: nothing is asked");
        assert_eq!(rt.plan("Oslo", &w, 1000), (true, true));
        assert_eq!(rt.plan("Oslo", &w, 1001), (false, false), "both are on their way");
        (rt.at, rt.air_at, rt.busy, rt.air_busy) = (1000, 1000, false, false);
        assert_eq!(rt.plan("Oslo", &w, 1000 + 1799), (false, false));
        assert_eq!(rt.plan("Bergen", &w, 1001), (true, true), "a new place does not wait for the old one's clock");
        (rt.at, rt.busy, rt.error) = (2000, false, Some("offline".into()));
        assert_eq!(rt.plan("Bergen", &w, 2000 + WEATHER_RETRY_S), (true, false), "a failed look is repeated soon");
        w.air_quality = false;
        rt.plan("Bergen", &w, 2200);
        assert!(rt.air.is_none() && rt.air_at == 0);
    }

    #[test]
    fn a_reading_is_due_by_the_wall_clock() {
        assert!(due_again(0, 300, 10), "never read");
        assert!(!due_again(100, 300, 399) && due_again(100, 300, 400));
        assert!(due_again(5000, 300, 100), "the clock was set back");
    }

    #[test]
    fn weekly_summary_has_three_lines() {
        assert_eq!(
            weekly_lines(98.6, (2, 754), Some((94.0, 93.0))),
            "Network up 98.6% of the week.\n2 outages, the longest 13 min.\nBattery health 94% → 93% this week."
        );
        assert_eq!(
            weekly_lines(100.0, (0, 0), None),
            "Network up 100.0% of the week.\nNo outages this week.\nBattery health: no reading this week."
        );
    }

    #[test]
    fn mode_notices_show_the_default_groups_per_mode() {
        let groups = Settings::default().alerts.mode_groups;
        assert!(mode_allows(&groups, Some(modes::Mode::Gaming), "thermal"));
        assert!(mode_allows(&groups, Some(modes::Mode::Gaming), "battery"));
        assert!(!mode_allows(&groups, Some(modes::Mode::Gaming), "network"));
        assert!(!mode_allows(&groups, Some(modes::Mode::Gaming), "other"));
        assert!(!mode_allows(&groups, Some(modes::Mode::Meeting), "battery"));
        assert!(!mode_allows(&groups, Some(modes::Mode::Meeting), "other"));
        assert!(mode_allows(&groups, Some(modes::Mode::Work), "network"));
        assert!(mode_allows(&groups, None, "other"));
    }

    #[test]
    fn proc_quit_never_signals_everything() {
        assert_eq!(quit_target(4_294_967_295), None, "wraps to -1: every process of this user");
        assert_eq!(quit_target(4_294_967_296), None, "wraps to 0: our process group");
        assert_eq!(quit_target(-1), None);
        assert_eq!(quit_target(1), None);
        assert_eq!(quit_target(i64::from(std::process::id())), None);
        assert_eq!(quit_target(4242), Some(4242));
    }

    #[test]
    fn only_a_session_you_started_yourself_may_ask_for_the_password() {
        let mine = AwakeRt { active: true, ..Default::default() };
        assert!(may_install_helper(true, &mine));
        assert!(!may_install_helper(false, &mine), "the lid option is off");
        assert!(!may_install_helper(true, &AwakeRt { from_link: true, ..mine }), "a web page may not bring up the dialog");
        assert!(!may_install_helper(true, &AwakeRt { active: true, by_trigger: true, ..Default::default() }));
        assert!(!may_install_helper(true, &AwakeRt::default()), "no session");
    }

    #[test]
    fn links_cannot_arm_the_lid_action() {
        for (action, arg) in [
            ("lid", ""),
            ("lid", "on"),
            ("lid", "60"),
            ("lid", "preview"),
            ("charge", "80"),
            ("charge", ""),
            ("update", ""),
            ("quit", ""),
            ("timeline", ""),
            ("layout", "set /dev/zero"),
            ("layout", "/etc/hosts"),
            ("helper", ""),
            ("powerbank", ""),
            ("powerbank", "on"),
        ] {
            assert!(!url_allowed(action, arg), "{action} {arg}");
        }
        for (action, arg) in [
            ("lid", "off"),
            ("lid", "cancel"),
            ("powerbank", "off"),
            ("toggle", ""),
            ("timer", "25"),
            ("move", "Tailscale hidden"),
            ("layout", "set {\"visible\":[]}"),
        ] {
            assert!(url_allowed(action, arg), "{action} {arg}");
        }
    }

    #[test]
    fn hiding_waits_for_every_own_item_but_not_for_one_that_does_not_fit() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert!(PlaceWait::new(start).over(0, at(0)), "nothing to wait for");
        let mut wait = PlaceWait::new(start);
        assert!(!wait.over(3, at(50)), "the first item is there, CPU and memory are not");
        assert!(!wait.over(2, at(1200)), "one more came in");
        assert!(!wait.over(1, at(2300)));
        assert!(wait.over(0, at(2350)), "all are there");
        let mut full = PlaceWait::new(start);
        assert!(!full.over(2, at(0)));
        assert!(!full.over(2, at(1100)));
        assert!(full.over(2, at(1200)), "the bar is full: the rest does not come");
        let mut slow = PlaceWait::new(start);
        assert!(!slow.over(4, at(1000)) && !slow.over(3, at(2000)));
        assert!(slow.over(2, at(3000)), "never longer than 3 s");
    }

    #[test]
    fn timer_status_and_invalid_arguments_do_not_request_a_stop() {
        assert_eq!(timer_cmd("status"), Ok(TimerCmd::Status));
        for arg in ["0", "1441", "-1", "25m", "25 stop", "off"] {
            assert!(timer_cmd(arg).is_err(), "{arg}");
        }
        for arg in ["", "stop"] {
            assert_eq!(timer_cmd(arg), Ok(TimerCmd::Stop));
        }
        for minutes in [1, 25, 1440] {
            assert_eq!(timer_cmd(&minutes.to_string()), Ok(TimerCmd::Start(minutes)));
        }
    }

    #[test]
    fn reading_an_ended_timer_keeps_it_for_the_finishing_task() {
        let ended = Mutex::new(SystemTime::now().checked_sub(Duration::from_secs(1)).map(|end| (end, 60)));
        assert_eq!(timer_left_of(&ended), Some((0, 60)));
        assert!(lock(&ended).is_some(), "a sampler tick between the end and the wake-up must not swallow the alert");
        let running = Mutex::new(Some((SystemTime::now() + Duration::from_secs(90), 120)));
        assert!(matches!(timer_left_of(&running), Some((89..=90, 120))));
    }

    #[test]
    fn spans_read_naturally() {
        assert_eq!((span(45), span(1500), span(7200), span(5400)), ("1 min".into(), "25 min".into(), "2 h".into(), "1 h 30 min".into()));
    }

    #[test]
    fn a_failed_settings_save_is_returned_not_dropped() {
        let dir = std::env::temp_dir().join(format!("topframe-save-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("not-a-folder");
        std::fs::write(&blocker, b"x").unwrap();
        let mut cfg = Arc::new(Settings::default());
        let r = update_cfg_at(&mut cfg, &blocker.join("settings.json"), |c| c.paused = true);
        assert!(r.is_err(), "a save under a plain file cannot succeed");
        assert_eq!(update_cfg_at(&mut cfg, &dir.join("settings.json"), |c| c.paused).ok(), Some(true));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn keep_awake_ends_the_time_only_at_its_deadline() {
        let end = Instant::now() + Duration::from_secs(60);
        assert!(reached_deadline(end, Some(end)), "exits at the deadline");
        assert!(!reached_deadline(end - Duration::from_secs(1), Some(end)), "one second early is a stop, not the time");
        assert!(reached_deadline(end + Duration::from_secs(10), Some(end)), "late still counts as the time");
        assert!(!reached_deadline(end, None), "no deadline, no time's up");
    }

    #[test]
    fn held_notices_expire_instead_of_arriving_late() {
        let held = history::unix_now();
        assert!(still_relevant(held, held + 29 * 60));
        assert!(!still_relevant(held, held + 8 * 3600), "an outage from the night is not news at 07:00");
    }

    #[test]
    fn countdown_waits_on_the_wall_clock_in_short_steps() {
        use chrono::TimeZone;
        let t = Local.with_ymd_and_hms(2026, 1, 1, 9, 0, 0).unwrap();
        let before = |s: i64| t - chrono::Duration::seconds(s);
        assert_eq!(countdown_step(t, before(30)), Some(Duration::from_secs(5)));
        assert_eq!(countdown_step(t, before(2)), Some(Duration::from_secs(2)));
        assert_eq!(countdown_step(t, t), None, "the target is reached");
        assert_eq!(countdown_step(t, t + chrono::Duration::seconds(3600)), None, "a sleep that ran past it");
    }

    #[test]
    fn span_has_one_rounding_rule_across_the_hour() {
        let got: Vec<String> = [59, 60, 3599, 3600, 3601, 3659, 7200].iter().map(|&s| span(s)).collect();
        assert_eq!(got, ["1 min", "1 min", "1 h", "1 h", "1 h 1 min", "1 h 1 min", "2 h"]);
    }

    #[test]
    fn menu_rows_describe_one_target_with_one_loss_figure() {
        let down = ping::Summary { host: "down.example".into(), loss: 100.0, samples: 4, hist: vec![None; 4], ..Default::default() };
        let up = ping::Summary {
            host: "up.example".into(),
            last: Some(12.0),
            avg: 12.0,
            loss: 1.6,
            samples: 4,
            hist: vec![Some(12.0); 4],
            ..Default::default()
        };
        let v = ping::View { targets: vec![down, up], ..Default::default() };
        let rows = menu_rows(&Settings::default(), &stats::Snapshot::default(), &v);
        assert_eq!(rows.len(), 9);
        assert!(rows[6].contains("up.example") && rows[6].contains("loss 1.6%"), "{}", rows[6]);
        assert!(rows[7].contains("avg"), "graph follows the Ping row's target: {}", rows[7]);
        assert!(rows[8].starts_with("Loss    1.6%"), "{}", rows[8]);
        assert_eq!(rows_text(&rows).lines().count(), rows.len(), "copied stats keep every row");
    }

    #[test]
    fn powerbank_uses_the_stricter_temperature_limit() {
        assert_eq!(temp_limit(false, 90, 85), 90);
        assert_eq!(temp_limit(false, 0, 85), 0);
        assert_eq!(temp_limit(true, 0, 85), 85);
        assert_eq!(temp_limit(true, 70, 0), 70);
        assert_eq!(temp_limit(true, 0, 0), 0);
        assert_eq!(temp_limit(true, 70, 85), 70);
        assert_eq!(temp_limit(true, 95, 85), 85);
    }

    #[test]
    fn changelog_is_a_valid_utf8_prefix() {
        let out = changelog_excerpt();
        assert!(out.starts_with("# Changelog"));
        assert!(out.len() <= 24_000);
        assert!(out.is_char_boundary(out.len()));
        assert!(to_json(out).unwrap().is_string(), "changelog returns a JSON string");
        // A multibyte character straddling the limit is left out whole, never sliced.
        assert_eq!(cut_prefix_utf8("ééé", 0), "");
        assert_eq!(cut_prefix_utf8("ééé", 1), "");
        assert_eq!(cut_prefix_utf8("ééé", 2), "é");
        assert_eq!(cut_prefix_utf8("ééé", 4), "éé");
        assert_eq!(cut_prefix_utf8("ééé", 6), "ééé");
        assert_eq!(cut_prefix_utf8("abc", 1), "a");
        assert_eq!(cut_prefix_utf8("", 10), "");
    }

    #[test]
    fn status_snapshot_is_machine_readable() {
        let s = stats::Snapshot { cpu: 42.5, mem_total: 16 * 1024 * 1024 * 1024, uptime: 7200, thermal: 1, ..Default::default() };
        let v = snapshot_json(&s);
        assert!((v["cpu"].as_f64().unwrap() - 42.5).abs() < 0.001);
        assert_eq!(v["mem_total"].as_u64(), Some(16 * 1024 * 1024 * 1024));
        assert_eq!(v["uptime"].as_u64(), Some(7200));
        assert_eq!(v["thermal"].as_u64(), Some(1));
        assert!(v["battery"].is_null(), "no battery reports null, not a missing key");
        assert!(v.get("wifi").is_some(), "the wifi key is always present");
        assert!(ping_json(&ping::View::default()).is_null(), "no targets -> null");
    }

    #[test]
    fn menu_labels_show_the_registered_shortcut() {
        assert_eq!(menu_label("Reveal all icons", "Ctrl+Alt+Cmd+Comma"), "Reveal all icons    ⌃⌥⌘,");
        assert_eq!(menu_label("Hide menu bar icons", "Cmd+Alt+KeyK"), "Hide menu bar icons    ⌥⌘K");
        assert_eq!(menu_label("Hide menu bar icons", ""), "Hide menu bar icons", "a cleared shortcut shows none");
        assert_eq!(accel_symbols("Shift+Cmd+Digit7"), "⇧⌘7");
    }

    #[test]
    fn battery_report_says_when_cycles_are_unknown() {
        assert_eq!(battery_text(100.0, None), "100%, cycles unknown");
        assert_eq!(battery_text(87.4, Some(312)), "87%, 312 cycles");
        assert_eq!(battery_text(50.0, Some(0)), "50%, 0 cycles");
    }

    #[test]
    fn the_daily_arm_and_disarm_times_are_read_at_the_right_minute() {
        use chrono::TimeZone;
        let at = |h, m| Local.with_ymd_and_hms(2026, 12, 14, h, m, 0).unwrap();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        let lid = LidSettings { arm_at_time: true, arm_time: 22 * 60, disarm_at_time: true, disarm_time: 7 * 60, ..Default::default() };
        // The arm time is the minute itself, in the same 30 s grace as scheduled power; never late.
        assert_eq!(lid_arm_occurrence(&lid, at(21, 59)), None);
        assert_eq!(lid_arm_occurrence(&lid, at(22, 0)), Some(at(22, 0)));
        assert_eq!(lid_arm_occurrence(&lid, at(22, 0) + chrono::Duration::seconds(30)), Some(at(22, 0)), "the grace still counts");
        assert_eq!(lid_arm_occurrence(&lid, at(22, 1)), None, "a time slept through is not armed late");
        // The disarm holds for the rest of the disarmed stretch: 07:00 until the 22:00 arm time.
        assert_eq!(lid_disarm_due(&lid, at(6, 59)), None);
        assert_eq!(lid_disarm_due(&lid, at(7, 0)), Some(day));
        assert_eq!(lid_disarm_due(&lid, at(12, 0)), Some(day), "a disarm slept through still holds later that day");
        assert_eq!(lid_disarm_due(&lid, at(22, 0)), None, "the evening arm time ends it, so arming again keeps it");
        // Same-day pair: 08:00 arm, 23:00 disarm.
        let lid = LidSettings { arm_at_time: true, arm_time: 8 * 60, disarm_at_time: true, disarm_time: 23 * 60, ..Default::default() };
        assert_eq!(lid_disarm_due(&lid, at(7, 0)), None);
        assert_eq!(lid_disarm_due(&lid, at(12, 0)), None);
        assert_eq!(lid_disarm_due(&lid, at(23, 0)), Some(day));
        // Arm only, disarm only.
        let arm_only = LidSettings { arm_at_time: true, arm_time: 8 * 60, ..Default::default() };
        assert_eq!(lid_arm_occurrence(&arm_only, at(8, 0)), Some(at(8, 0)));
        assert_eq!(lid_disarm_due(&arm_only, at(23, 0)), None);
        let off_only = LidSettings { disarm_at_time: true, disarm_time: 7 * 60, ..Default::default() };
        assert_eq!((lid_disarm_due(&off_only, at(7, 0)), lid_disarm_due(&off_only, at(6, 59))), (Some(day), None));
        assert_eq!(lid_arm_occurrence(&off_only, at(22, 0)), None);
        // The next time to wake the sampler for: the nearer of the two, today or tomorrow.
        let now = at(10, 0);
        assert_eq!(lid_daily_next(&lid, now), Some(Local.with_ymd_and_hms(2026, 12, 14, 23, 0, 0).unwrap()));
        assert_eq!(lid_daily_next(&arm_only, now), Some(Local.with_ymd_and_hms(2026, 12, 15, 8, 0, 0).unwrap()));
        assert_eq!(lid_daily_next(&LidSettings::default(), now), None);
    }

    #[test]
    fn clock_entries_end_at_the_hour_and_drop_once_it_passes() {
        use chrono::TimeZone;
        let at = |h, m| Local.with_ymd_and_hms(2026, 6, 1, h, m, 0).unwrap();
        assert_eq!(secs_to_clock(at(16, 0), 17), Some(3600));
        assert_eq!(secs_to_clock(at(16, 59), 17), Some(60));
        assert_eq!(secs_to_clock(at(17, 0), 17), None, "the hour itself has passed");
        assert_eq!(secs_to_clock(at(18, 30), 17), None);
        assert_eq!(secs_to_clock(at(9, 0), 19), Some(10 * 3600));
    }

    #[test]
    fn quit_names_what_it_would_stop_and_stays_silent_when_idle() {
        assert_eq!(quit_warning(false, false, false), None);
        assert_eq!(quit_warning(true, false, false).unwrap(), "Quitting now stops keep-awake.");
        let all = quit_warning(true, true, true).unwrap();
        assert!(all.contains("keep-awake") && all.contains("the timer") && all.contains("the armed lid action"), "{all}");
    }

    #[test]
    fn speed_log_keeps_a_week_newest_last_and_capped() {
        let now = 10 * SPEED_WEEK_S;
        let row = |t: u64| SpeedRow { t, down: 100.0, up: None, grade: None };
        let kept = speed_rows_kept(vec![row(now), row(now - SPEED_WEEK_S - 1), row(now - 5)], now);
        assert_eq!(kept.iter().map(|r| r.t).collect::<Vec<_>>(), [now - 5, now]);
        let many: Vec<SpeedRow> = (0..(SPEED_LOG_MAX as u64 + 5)).map(|i| row(now - i)).collect();
        let capped = speed_rows_kept(many, now);
        assert_eq!(capped.len(), SPEED_LOG_MAX);
        assert_eq!(capped.last().unwrap().t, now, "the newest rows are the ones kept");
    }

    #[test]
    fn awake_timer_and_powerbank_reject_unreadable_arguments() {
        assert_eq!(awake_cmd(""), Ok(AwakeCmd::On));
        assert_eq!(awake_cmd("on"), Ok(AwakeCmd::On));
        assert_eq!(awake_cmd("toggle"), Ok(AwakeCmd::Toggle));
        assert_eq!(awake_cmd("90"), Ok(AwakeCmd::Minutes(90)));
        for bad in ["2h", "0", "2000"] {
            assert!(awake_cmd(bad).is_err(), "{bad} must be a usage error, not a default session");
        }
        assert_eq!(timer_cmd(""), Ok(TimerCmd::Stop));
        assert_eq!(timer_cmd("stop"), Ok(TimerCmd::Stop));
        assert_eq!(timer_cmd("status"), Ok(TimerCmd::Status), "status must not stop a timer");
        assert_eq!(timer_cmd("25"), Ok(TimerCmd::Start(25)));
        assert!(timer_cmd("0").is_err() && timer_cmd("25m").is_err());
        assert_eq!(powerbank_cmd("off"), Ok(false));
        assert_eq!(powerbank_cmd("no"), Ok(false));
        assert_eq!(powerbank_cmd("0"), Ok(false));
        assert_eq!(powerbank_cmd("on"), Ok(true));
        assert!(powerbank_cmd("disable").is_err());
    }

    #[test]
    fn a_partial_layout_keeps_the_sections_it_leaves_out() {
        let mut hide = Settings::default().hide;
        hide.visible = vec!["Dropbox".into()];
        hide.always_hidden = vec!["Slack".into()];
        hide.hidden = vec!["Zoom".into()];
        apply_layout(&mut hide, &json!({"hidden": ["Slack"]}));
        assert_eq!(hide.hidden, vec!["Slack".to_string()]);
        assert_eq!(hide.visible, vec!["Dropbox".to_string()], "an absent key keeps its section");
        assert_eq!(hide.always_hidden, vec!["Slack".to_string()]);
    }

    /// `cargo test -- --ignored --nocapture bench_glue`: per-call time of what the sampler does
    /// around `stats::Sampler::tick`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn bench_glue() {
        fn t<R>(name: &str, n: u32, mut f: impl FnMut() -> R) {
            let mut run = || crate::platform::proc::autorelease(|| _ = std::hint::black_box(f()));
            run();
            let t0 = Instant::now();
            (0..n).for_each(|_| run());
            println!("glue {name}: {:.3} ms", t0.elapsed().as_secs_f64() * 1e3 / f64::from(n));
        }
        let (cfg, snap, view) = (Settings::default(), stats::Snapshot::default(), ping::View::default());
        t("hidden_now", 200, || hide::hidden_now(&cfg.hide));
        t("display_asleep", 200, system::display_asleep);
        t("screen_locked", 200, system::screen_locked);
        t("menu_rows", 1000, || menu_rows(&cfg, &snap, &view));
        t("windows", 100, mouse::windows);
        t("external_displays", 100, lid::external_displays);
        t("camera_mic", 100, || (system::camera_in_use(), system::mic_in_use()));
        t("helper_installed", 20, tools::helper_installed);
        t("low_power_state", 10, tools::low_power_state);
    }
}
