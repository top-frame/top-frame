//! The dashboard and settings windows live in a second, short-lived process of this binary
//! (`topframe --ui popover|settings`). The tray process spawns it on demand and never loads
//! a web view itself, so idle memory stays flat no matter how often the UI was opened.

use crate::{
    app::{self, AppState},
    bar,
    ping::lock,
    rpc,
};
use serde_json::Value;
#[cfg(unix)]
use std::sync::atomic::AtomicI32;
use std::{
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Mutex,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Manager, PhysicalPosition, Rect, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const POP_W: f64 = 440.0;
const POP_H: f64 = 720.0;
const POP_MIN: (f64, f64) = (380.0, 520.0);

/// Where the dashboard's size (logical px, "WxH") is kept between opens once you resize it.
fn pop_size_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    std::env::var_os("TOPFRAME_CONFIG_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| app.path().app_config_dir().ok())
        .map(|d| d.join("popover_size"))
}

fn parse_pop_size(s: &str) -> Option<(f64, f64)> {
    let (w, h) = s.trim().split_once('x')?;
    let (w, h): (f64, f64) = (w.parse().ok()?, h.parse().ok()?);
    ((POP_MIN.0..=8000.0).contains(&w) && (POP_MIN.1..=8000.0).contains(&h)).then_some((w, h))
}

// ------------------------------------------------------------------ tray process side

/// `x,y,w,h` in physical pixels: the clicked status item.
pub fn parse_anchor(s: &str) -> Option<[f64; 4]> {
    let v: Vec<f64> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    (v.len() == 4 && v.iter().all(|n| n.is_finite())).then(|| [v[0], v[1], v[2], v[3]])
}

/// Opens the dashboard (`popover`) or the settings window. The dashboard toggles; opening
/// settings again restarts it, which brings it to the front.
pub fn open(app: &AppHandle, kind: &'static str, anchor: Option<Rect>) {
    open_with(app, kind, anchor, false, None);
}

/// Opens the dashboard on one card or panel (`search`, `cpu`, ...).
pub fn open_section_popover(app: &AppHandle, focus: &str) {
    open_with(app, "popover", None, false, Some(focus));
}

/// Opens the settings window on one section (`lid`, `awake`, ...).
pub fn open_section(app: &AppHandle, section: &str) {
    open_with(app, "settings", None, false, Some(section));
}

/// First launch: the settings window with a short welcome on top.
pub fn welcome(app: &AppHandle) {
    open_with(app, "settings", None, true, None);
}

/// A click on a menu bar item: the dashboard opens on that module's card.
pub fn open_at(app: &AppHandle, anchor: Rect, module: &str) {
    open_with(app, "popover", Some(anchor), false, Some(module));
}

/// What a kept dashboard shows when it comes back: (anchor, module to focus).
pub type Reopen = (Option<[f64; 4]>, Option<String>);

fn anchor_arr(r: Rect) -> [f64; 4] {
    let (p, s): (PhysicalPosition<f64>, tauri::PhysicalSize<f64>) = (r.position.to_physical(1.0), r.size.to_physical(1.0));
    [p.x, p.y, s.width, s.height]
}

/// Held while a dashboard is started, woken or cleaned up, so a click and a warm start never race.
static STARTING: Mutex<()> = Mutex::new(());
/// Bumped when the pointer comes to a status item or leaves it, so an older warm start gives up.
static POINTER: AtomicU64 = AtomicU64::new(0);
/// How long the pointer rests on a status item before its dashboard is started out of sight: a pointer
/// that only passes by starts nothing.
const WARM_DWELL: Duration = Duration::from_millis(70);
/// How long a dashboard started that way waits for the click before it frees its memory again.
const WARM_WAIT: Duration = Duration::from_secs(8);

/// The pointer is on a status item that opens the dashboard. WebKit needs most of the time an open
/// takes, so it starts now, hidden, and the click only has to show the window.
pub fn pointer_on(app: &AppHandle) {
    warm_after(app, WARM_DWELL);
}

/// The button went down on it: the click counts when it comes up again, which leaves a little time too.
pub fn pointer_down(app: &AppHandle) {
    warm_after(app, Duration::ZERO);
}

fn warm_after(app: &AppHandle, wait: Duration) {
    after_dwell(app, wait, warm);
}

/// Runs `start` after `wait`, unless the pointer has come or gone again by then.
fn after_dwell(app: &AppHandle, wait: Duration, start: impl FnOnce(&AppHandle) + Send + 'static) {
    let turn = POINTER.fetch_add(1, Relaxed) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        if POINTER.load(Relaxed) == turn {
            start(&app);
        }
    });
}

pub fn pointer_off() {
    POINTER.fetch_add(1, Relaxed);
}

/// Whether a dashboard may be started before the click. "Keep the dashboard ready" set to Off, and
/// the modes that save power, ask for no hidden window. Windows cannot wake one (no SIGUSR1).
fn may_warm(keep_s: u32, powerbank: bool, running: bool) -> bool {
    cfg!(unix) && keep_s > 0 && !powerbank && !running
}

/// Starts the dashboard hidden, unless one is there already.
pub fn warm(app: &AppHandle) {
    let _one = lock(&STARTING);
    let st = app.state::<AppState>();
    let running = lock(&st.pop_pid).is_some();
    if may_warm(st.effective_cfg().ui_keep_s, app::powerbank_on(&st), running) {
        start(app, "popover", None, false, None, true);
    }
}

/// The settings window that was started ahead of the click on the dashboard's Settings button.
#[derive(Debug, PartialEq)]
enum Early {
    /// None, or it is on screen by now.
    No,
    /// It loads, or rests out of sight.
    Waiting,
    /// The click came: the section it shall open on, for "settings_wait" to collect.
    Asked(Option<String>),
}

static EARLY: Mutex<Early> = Mutex::new(Early::No);
static EARLY_ASKED: tokio::sync::Notify = tokio::sync::Notify::const_new();

impl Early {
    /// Takes the click, if a window waits for one. A second one before it is on screen starts nothing.
    fn ask(&mut self, focus: Option<&str>) -> bool {
        let waits = *self != Self::No;
        if waits {
            *self = Self::Asked(focus.map(str::to_owned));
        }
        waits
    }

    /// The click, if it came: the section, "" for none.
    fn take(&mut self) -> Option<String> {
        match std::mem::replace(self, Self::No) {
            Self::Asked(focus) => Some(focus.unwrap_or_default()),
            other => {
                *self = other;
                None
            }
        }
    }
}

/// The pointer rests on the dashboard's Settings button: the settings window starts loading out of sight.
pub fn warm_settings(app: &AppHandle) {
    let _one = lock(&STARTING);
    let st = app.state::<AppState>();
    let running = lock(&st.set_pid).is_some();
    if may_warm(st.effective_cfg().ui_keep_s, app::powerbank_on(&st), running) {
        start(app, "settings", None, false, None, true);
    }
}

/// "settings_wait": answers when the click comes, with the section to open on, or `None` after `WARM_WAIT`.
pub async fn settings_wait() -> Option<String> {
    let end = tokio::time::Instant::now() + WARM_WAIT;
    loop {
        if let Some(section) = lock(&EARLY).take() {
            return Some(section);
        }
        if tokio::time::timeout_at(end, EARLY_ASKED.notified()).await.is_err() {
            let mut early = lock(&EARLY);
            let late = early.take();
            *early = Early::No; // from here on a click starts a new window
            return late;
        }
    }
}

/// The dashboard closed a moment ago, by the same click that now asks for it. `closed_at` is 0 until it
/// closed once: the dashboard that opens at launch without a tray must not be taken for such a click.
fn just_closed(st: &AppState) -> bool {
    recent(st.closed_at.load(Relaxed), st.now_ms())
}

fn recent(closed_at: u64, now: u64) -> bool {
    closed_at != 0 && now.saturating_sub(closed_at) < 250
}

fn open_with(app: &AppHandle, kind: &'static str, anchor: Option<Rect>, welcome: bool, focus: Option<&str>) {
    // Asked before any lock here: only the main thread knows where an item is, and it may be waiting for `STARTING`
    // or for the items. Asking from another thread with either held froze the app (`topframe toggle`).
    let anchor = anchor.or_else(|| crate::app::on_bar_now(app, bar::anchor).flatten()).map(anchor_arr);
    let _one = lock(&STARTING);
    let st = app.state::<AppState>();
    rpc::check_socket();
    // A dashboard kept ready after closing, or started ahead of the click: wake it instead of starting WebKit again.
    let kept = kind == "popover" && st.pop_hidden.load(Relaxed);
    if kept {
        if just_closed(&st) {
            return;
        }
        let pid = *lock(&st.pop_pid);
        if let Some(pid) = pid {
            let a = anchor;
            // Under the lock of `ui_req`, like "ui_ready": either the dashboard is ready and gets the
            // signal, or it finds this request when it reports ready.
            let ready = {
                let mut req = lock(&st.ui_req);
                *req = Some((a, focus.map(str::to_owned)));
                st.pop_ready.load(Relaxed)
            };
            // Windows has no SIGUSR1: the kill fails and the dashboard is started again instead.
            if !ready || crate::platform::proc::kill(pid as i32, crate::platform::proc::SIGUSR1) == 0 {
                return;
            }
            *lock(&st.ui_req) = None;
        }
    }
    // The settings window started ahead of the click only has to be shown.
    if kind == "settings" && !welcome && lock(&st.set_pid).is_some() && lock(&EARLY).ask(focus) {
        EARLY_ASKED.notify_one();
        return;
    }
    let slot = pid_slot(&st, kind);
    if let Some(pid) = lock(slot).take() {
        terminate(pid);
        // A click on a visible dashboard closes it; a kept one that could not be woken is replaced.
        if kind == "popover" && !kept {
            return;
        }
    }
    // A click on the status item while the dashboard is open first blurs (closes) it; do not reopen.
    if kind == "popover" && just_closed(&st) {
        return;
    }
    start(app, kind, anchor, welcome, focus, false);
}

/// Starts the UI process. `warm`: the window loads out of sight and waits for the click.
fn start(app: &AppHandle, kind: &'static str, anchor: Option<[f64; 4]>, welcome: bool, focus: Option<&str>, warm: bool) {
    let st = app.state::<AppState>();
    let Ok(exe) = std::env::current_exe() else { return };
    let mut cmd = Command::new(exe);
    cmd.arg("--ui").arg(kind).env("TOPFRAME_SOCK", rpc::socket_path()).stdin(Stdio::null()).stdout(Stdio::null());
    if welcome {
        cmd.arg("--welcome");
    }
    if warm {
        cmd.arg("--warm");
    }
    if let Some(f) = focus {
        cmd.arg("--focus").arg(f);
    }
    if kind == "popover" {
        cmd.arg("--keep").arg(st.effective_cfg().ui_keep_s.to_string());
    }
    if let Some([x, y, w, h]) = anchor {
        cmd.arg("--anchor").arg(format!("{x},{y},{w},{h}"));
    }
    let Ok(mut child) = cmd.spawn() else { return };
    let pid = child.id();
    *lock(pid_slot(&st, kind)) = Some(pid);
    if kind == "popover" {
        *lock(&st.ui_req) = None;
        st.pop_ready.store(false, Relaxed);
    } else {
        *lock(&EARLY) = if warm { Early::Waiting } else { Early::No };
    }
    if warm && kind == "popover" {
        st.pop_hidden.store(true, Relaxed);
    } else {
        st.ui_open.fetch_add(1, Relaxed);
    }
    st.wake();
    let app = app.clone();
    let _ = thread::Builder::new().name("bw-ui-wait".into()).stack_size(128 * 1024).spawn(move || {
        let _ = child.wait();
        let one = lock(&STARTING);
        let st = app.state::<AppState>();
        let current = {
            let mut g = lock(pid_slot(&st, kind));
            let current = *g == Some(pid);
            if current {
                *g = None;
            }
            current
        };
        // A hidden (kept ready) dashboard was already taken off the count, and its end is not a close:
        // the next click must not be taken for the one that closed it.
        let hidden = kind == "popover" && st.pop_hidden.swap(false, Relaxed);
        if !hidden {
            st.ui_open.fetch_sub(1, Relaxed);
        }
        if kind == "popover" && !hidden {
            st.closed_at.store(st.now_ms(), Relaxed);
        }
        *lock(&st.procs) = None;
        st.trim_in.store(3, Relaxed);
        st.wake();
        // It ended with a click still waiting for it (its time ran out at that moment): open a new one.
        let missed = if hidden && current { lock(&st.ui_req).take() } else { None };
        if let Some((anchor, focus)) = missed {
            start(&app, "popover", anchor, false, focus.as_deref(), false);
        }
        let missed = if kind == "settings" && current { lock(&EARLY).take() } else { None };
        if let Some(section) = missed {
            start(&app, "settings", None, false, Some(&section).filter(|s| !s.is_empty()).map(String::as_str), false);
        }
        drop(one);
    });
}

// ------------------------------------------------------------------ the bar of hidden icons

/// The bar that was started ahead of the click on the chevron, like the settings window.
static PANEL_EARLY: Mutex<Early> = Mutex::new(Early::No);
static PANEL_ASKED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Takes the bar away. True when there was one.
fn end_panel(st: &AppState) -> bool {
    *lock(&PANEL_EARLY) = Early::No;
    let pid = lock(&st.panel_pid).take();
    pid.map(terminate).is_some()
}

pub fn close_panel(app: &AppHandle) {
    end_panel(&app.state::<AppState>());
}

/// The pointer is on the chevron while a click there opens the bar: its process starts now, out of sight.
pub fn panel_pointer_on(app: &AppHandle, anchor: Rect) {
    after_dwell(app, WARM_DWELL, move |app| {
        let _one = lock(&STARTING);
        let st = app.state::<AppState>();
        let running = lock(&st.panel_pid).is_some();
        if may_warm(st.effective_cfg().ui_keep_s, app::powerbank_on(&st), running) {
            start_panel(app, anchor_arr(anchor), true);
        }
    });
}

/// A click on the chevron with `hide.reveal_as` "panel": shows the bar of hidden icons under it, or takes
/// it away. A process of its own, like the dashboard, so the tray keeps no web view.
pub fn toggle_panel(app: &AppHandle, anchor: Rect) {
    let _one = lock(&STARTING);
    let st = app.state::<AppState>();
    // One started ahead of the click only has to be shown.
    if lock(&st.panel_pid).is_some() && lock(&PANEL_EARLY).ask(None) {
        PANEL_ASKED.notify_one();
        return;
    }
    // The click that now asks for it may have just closed it, by taking the focus away.
    if end_panel(&st) || recent(st.panel_closed.load(Relaxed), st.now_ms()) {
        return;
    }
    rpc::check_socket();
    start_panel(app, anchor_arr(anchor), false);
}

/// Starts the bar's process. `warm`: it draws out of sight and waits for the click. Under `STARTING`.
fn start_panel(app: &AppHandle, anchor: [f64; 4], warm: bool) {
    let st = app.state::<AppState>();
    let Ok(exe) = std::env::current_exe() else { return };
    let [x, y, w, h] = anchor;
    let mut cmd = Command::new(exe);
    cmd.args(["--ui", "panel", "--anchor"]).arg(format!("{x},{y},{w},{h}"));
    if warm {
        cmd.arg("--warm");
    }
    cmd.env("TOPFRAME_SOCK", rpc::socket_path()).stdin(Stdio::null()).stdout(Stdio::null());
    let Ok(mut child) = cmd.spawn() else { return };
    let pid = child.id();
    *lock(&st.panel_pid) = Some(pid);
    *lock(&PANEL_EARLY) = if warm { Early::Waiting } else { Early::No };
    let app = app.clone();
    let _ = thread::Builder::new().name("bw-panel-wait".into()).stack_size(128 * 1024).spawn(move || {
        let _ = child.wait();
        let _one = lock(&STARTING);
        let st = app.state::<AppState>();
        {
            let mut slot = lock(&st.panel_pid);
            if *slot != Some(pid) {
                return;
            }
            *slot = None;
        }
        // Read on its own line: a `match` on the lock would hold it while `start_panel` takes it again.
        let early = std::mem::replace(&mut *lock(&PANEL_EARLY), Early::No);
        match early {
            // Never asked for: its end is not a close, and the next click must not be taken for it.
            Early::Waiting => {}
            // It ended with a click still waiting for it: start a new one.
            Early::Asked(_) => start_panel(&app, anchor, false),
            Early::No => st.panel_closed.store(st.now_ms(), Relaxed),
        }
    });
}

/// "panel_wait": true when the click comes. False after `WARM_WAIT`, and the bar's process is ended.
pub async fn panel_wait(app: &AppHandle) -> bool {
    let end = tokio::time::Instant::now() + WARM_WAIT;
    loop {
        if lock(&PANEL_EARLY).take().is_some() {
            return true;
        }
        if tokio::time::timeout_at(end, PANEL_ASKED.notified()).await.is_err() {
            let _one = lock(&STARTING);
            if lock(&PANEL_EARLY).take().is_some() {
                return true;
            }
            end_panel(&app.state::<AppState>());
            return false;
        }
    }
}

fn pid_slot<'a>(st: &'a AppState, kind: &str) -> &'a Mutex<Option<u32>> {
    if kind == "popover" {
        &st.pop_pid
    } else {
        &st.set_pid
    }
}

fn terminate(pid: u32) {
    // A plain signal to a child process we spawned; a stale pid just fails with ESRCH.
    crate::platform::proc::kill(pid as i32, crate::platform::proc::SIGTERM);
}

/// Closes any open UI process (used on quit).
pub fn close_all(app: &AppHandle) {
    let st = app.state::<AppState>();
    for slot in [&st.pop_pid, &st.set_pid, &st.panel_pid] {
        if let Some(pid) = lock(slot).take() {
            terminate(pid);
        }
    }
}

// ------------------------------------------------------------------ UI process side

#[tauri::command]
async fn rpc(cmd: String, args: Option<Value>) -> Result<Value, String> {
    rpc::call(&cmd, args.unwrap_or(Value::Null)).await
}

/// Pinned from the dashboard's header: clicking elsewhere no longer closes it.
static PINNED: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn set_pinned(on: bool) {
    PINNED.store(on, Relaxed);
}

#[tauri::command]
fn close_window(w: tauri::WebviewWindow) {
    CLOSING.store(true, Relaxed);
    dismiss(&w);
}

/// Set once the page has flushed its pending settings save, so the next close request goes through.
static CLOSING: AtomicBool = AtomicBool::new(false);

/// Settings › Appearance: draw this window light or dark whatever macOS uses ("" follows macOS).
/// WebKit's `prefers-color-scheme` follows the window, so every style sheet switches with it.
#[tauri::command]
fn set_theme(w: tauri::WebviewWindow, mode: String) {
    let theme = match mode.as_str() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    };
    let _ = w.set_theme(theme);
}

/// Seconds a closed dashboard stays ready (`--keep`); 0 closes it for real.
static KEEP_S: AtomicU64 = AtomicU64::new(0);
/// Bumped on every show, so an older "free it now" timer can tell it was overtaken.
static SHOWN_GEN: AtomicU64 = AtomicU64::new(0);
/// The dashboard's size after a resize, until it is saved.
static SIZE: Mutex<Option<String>> = Mutex::new(None);
/// Dismissed and kept ready: late "show now" fallbacks must not bring it back.
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Started ahead of the click (`--warm`), and its page is not drawn yet.
static WARM: AtomicBool = AtomicBool::new(false);
/// Write end of the pipe the SIGUSR1 handler pokes.
#[cfg(unix)]
static WAKE_FD: AtomicI32 = AtomicI32::new(-1);

#[cfg(unix)]
extern "C" fn on_usr1(_: libc::c_int) {
    let fd = WAKE_FD.load(Relaxed);
    if fd >= 0 {
        // SAFETY: write(2) is async-signal-safe; one byte into our own pipe.
        unsafe {
            libc::write(fd, [1u8].as_ptr().cast(), 1);
        }
    }
}

/// A web view configuration without accelerated drawing. With it, every repaint (the dashboard
/// updates once a second) made "Top Frame Graphics and Media" hold about 200 MB of Metal memory
/// for as long as the window was open; without it the GPU process stays near 10 MB (a little more
/// CPU while the dashboard is open). Turns `corner-shape` on where a WebKit has it but leaves it off (style.css draws
/// every corner with it). Also lifts WebKit's cap near 60 fps, so ProMotion displays
/// draw drags and other page-driven motion at their full rate. Do NOT turn off `UseGPUProcessForDOMRenderingEnabled`
/// instead: the window then paints nothing on screen (5.0.0-beta.2). Uses WebKit's feature SPI,
/// checked at runtime: if a macOS release drops it, the default configuration is used.
#[cfg(target_os = "macos")]
fn lean_webview_config() -> Option<objc2::rc::Retained<objc2_web_kit::WKWebViewConfiguration>> {
    use objc2::{msg_send, rc::Retained, runtime::AnyClass, runtime::AnyObject, sel, MainThreadMarker};
    use objc2_foundation::NSString;
    let mtm = MainThreadMarker::new()?;
    let class = AnyClass::get(c"WKPreferences")?;
    // SAFETY: documented WKWebViewConfiguration API, then WKPreferences' `_features` /
    // `_setEnabled:forFeature:` SPI, each guarded by respondsToSelector:.
    unsafe {
        let cfg = objc2_web_kit::WKWebViewConfiguration::new(mtm);
        let prefs = cfg.preferences();
        let can: bool = msg_send![class, respondsToSelector: sel!(_features)];
        let can_set: bool = msg_send![&*prefs, respondsToSelector: sel!(_setEnabled:forFeature:)];
        if !can || !can_set {
            return Some(cfg);
        }
        let features: Option<Retained<AnyObject>> = msg_send![class, _features];
        let features = features?;
        let n: usize = msg_send![&*features, count];
        for i in 0..n {
            let f: *mut AnyObject = msg_send![&*features, objectAtIndex: i];
            let key: Option<Retained<NSString>> = msg_send![f, key];
            let on = match key.map(|k| k.to_string()).as_deref() {
                Some("AcceleratedDrawingEnabled" | "PreferPageRenderingUpdatesNear60FPSEnabled") => false,
                Some("CSSCornerShapeEnabled") => true,
                _ => continue,
            };
            let _: () = msg_send![&*prefs, _setEnabled: on, forFeature: f];
        }
        Some(cfg)
    }
}

/// Starts WebKit's page process while Tauri is still setting up, not when the page is about to load, so a
/// first open waits less. WebKit's SPI, checked at runtime: without it the process starts as before.
#[cfg(target_os = "macos")]
fn warm_webkit() {
    use objc2::{msg_send, runtime::AnyObject, sel, MainThreadMarker};
    let Some(mtm) = MainThreadMarker::new() else { return };
    // SAFETY: documented WKWebViewConfiguration API, then `_warmInitialProcess`, guarded by respondsToSelector:.
    unsafe {
        let cfg = objc2_web_kit::WKWebViewConfiguration::new(mtm);
        let pool: *mut AnyObject = msg_send![&*cfg, processPool];
        let can: bool = msg_send![pool, respondsToSelector: sel!(_warmInitialProcess)];
        if can {
            let _: () = msg_send![pool, _warmInitialProcess];
            // The page's configuration uses the same pool.
            std::mem::forget(cfg);
        }
    }
}

/// Closes the dashboard, or hides it and keeps it ready for `KEEP_S` seconds.
fn dismiss(w: &tauri::WebviewWindow) {
    let keep = KEEP_S.load(Relaxed);
    if keep == 0 || w.label() != "popover" {
        let _ = w.close();
        return;
    }
    if !w.is_visible().unwrap_or(false) {
        return;
    }
    HIDDEN.store(true, Relaxed);
    let _ = w.hide();
    let _ = w.eval("window.__hidden=true");
    tauri::async_runtime::spawn(async { rpc::call("ui_state", serde_json::json!({ "shown": false })).await });
    let gen = SHOWN_GEN.load(Relaxed);
    later(w, "bw-keep", Duration::from_secs(keep), move |w| {
        if SHOWN_GEN.load(Relaxed) == gen {
            let _ = w.close();
        }
    });
}

/// A small detached thread: the UI process keeps a few short-lived ones.
fn spawn_small(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = thread::Builder::new().name(name.into()).stack_size(64 * 1024).spawn(f);
}

/// After `delay`, runs `f` on the main thread.
fn later(w: &tauri::WebviewWindow, name: &str, delay: Duration, f: impl FnOnce(tauri::WebviewWindow) + Send + 'static) {
    let w = w.clone();
    spawn_small(name, move || {
        thread::sleep(delay);
        let w2 = w.clone();
        let _ = w.run_on_main_thread(move || f(w2));
    });
}

/// Module ids are short lowercase words; anything else never reaches the page script.
fn valid_focus(f: &str) -> bool {
    (1..=12).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_lowercase())
}

/// Windows and Linux: top edge of the dashboard, inside the part of the monitor the taskbar leaves free.
/// Under the tray icon when it fits there, else above it: the Windows taskbar is at the bottom.
#[cfg(any(not(target_os = "macos"), test))]
fn popover_y(icon_y: f64, icon_h: f64, win_h: f64, area_y: f64, area_h: f64, gap: f64) -> f64 {
    let (top, bottom) = (area_y + gap, area_y + area_h - win_h - gap);
    let under = icon_y + icon_h + gap;
    let y = if under <= bottom { under } else { icon_y - win_h - gap };
    y.min(bottom).max(top)
}

/// Puts the dashboard next to the tray icon that was clicked, kept clear of the taskbar.
#[cfg(not(target_os = "macos"))]
fn place(w: &tauri::WebviewWindow, a: [f64; 4]) {
    let mon = w.monitor_from_point(a[0] + a[2] / 2.0, a[1]).ok().flatten().or_else(|| w.current_monitor().ok().flatten());
    let Some(mon) = mon else { return };
    // The icon's monitor can have another scale than the one the window was made on: it is resized on the way.
    let (now, scale) = (w.scale_factor().unwrap_or(1.0), mon.scale_factor());
    let (pw, ph) = w.outer_size().map_or((POP_W * scale, POP_H * scale), |s| (s.width as f64 / now * scale, s.height as f64 / now * scale));
    let area = mon.work_area();
    let (ax, ay) = (f64::from(area.position.x), f64::from(area.position.y));
    let (aw, ah) = (f64::from(area.size.width), f64::from(area.size.height));
    let gap = 8.0 * scale;
    let _ = w.set_position(PhysicalPosition::new(popover_x(a[0], a[2], pw, ax, aw, gap), popover_y(a[1], a[3], ph, ay, ah, gap)));
}

/// Puts the dashboard under its status item, kept on the monitor.
#[cfg(target_os = "macos")]
fn place(w: &tauri::WebviewWindow, a: [f64; 4]) {
    place_wide(w, a, None);
}

/// `place` with the width in logical px when the window was only just resized.
#[cfg(target_os = "macos")]
fn place_wide(w: &tauri::WebviewWindow, a: [f64; 4], wide: Option<f64>) {
    let scale = w.scale_factor().unwrap_or(1.0);
    // The status item's monitor, not the window's: with two displays they differ.
    let mon = w.monitor_from_point(a[0] + a[2] / 2.0, a[1]).ok().flatten().or_else(|| w.current_monitor().ok().flatten());
    let (mx, mw) = mon.map_or((0.0, f64::MAX / 4.0), |m| (m.position().x as f64, m.size().width as f64));
    let width = wide.map_or_else(|| w.outer_size().map_or(POP_W * scale, |s| s.width as f64), |w| w * scale);
    let x = popover_x(a[0], a[2], width, mx, mw, 8.0 * scale);
    let _ = w.set_position(PhysicalPosition::new(x, a[1] + a[3] + 4.0 * scale));
}

/// Windows: nothing listens. The tray starts a new dashboard instead of signalling a kept one.
#[cfg(not(unix))]
fn listen_for_reopen(_app: tauri::AppHandle) {}

/// SIGUSR1 from the tray process: show the kept dashboard again, where and how it asks.
#[cfg(unix)]
fn listen_for_reopen(app: tauri::AppHandle) {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: plain pipe(2) and signal(2); the handler only writes one byte.
    unsafe {
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            return;
        }
        WAKE_FD.store(fds[1], Relaxed);
        libc::signal(libc::SIGUSR1, on_usr1 as *const () as libc::sighandler_t);
    }
    let _ = thread::Builder::new().name("bw-reopen".into()).stack_size(128 * 1024).spawn(move || loop {
        let mut b = [0u8; 1];
        // SAFETY: reading into a one-byte buffer from our own pipe.
        if unsafe { libc::read(fds[0], b.as_mut_ptr().cast(), 1) } != 1 {
            return;
        }
        let req = tauri::async_runtime::block_on(rpc::call("ui_take", Value::Null)).ok();
        reopen(&app, req.and_then(asked).unwrap_or((None, None)));
    });
}

/// The tray's answer to "ui_take" and "ui_ready": what to show, or nothing.
fn asked(v: Value) -> Option<Reopen> {
    serde_json::from_value::<Option<Reopen>>(v).ok().flatten()
}

/// Shows the hidden dashboard under `anchor`, on the card of `focus`.
fn reopen(app: &AppHandle, (anchor, focus): Reopen) {
    let focus = focus.filter(|f| valid_focus(f)).unwrap_or_default();
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::platform::proc::autorelease(|| {
            let Some(w) = a.get_webview_window("popover") else { return };
            SHOWN_GEN.fetch_add(1, Relaxed);
            HIDDEN.store(false, Relaxed);
            if let Some(r) = anchor {
                place(&w, r);
            }
            tauri::async_runtime::spawn(async { rpc::call("ui_state", serde_json::json!({ "shown": true })).await });
            // The page refreshes, then shows the window (popover_ready); the timer is a fallback.
            let _ = w.eval(format!("window.__reopen && window.__reopen('{focus}')"));
            later(&w, "bw-show", Duration::from_millis(400), popover_ready);
        })
    });
}

/// A window started ahead of the click has built its page: it rests until the click, which may
/// have come already.
fn rest(w: &tauri::WebviewWindow) {
    if w.label() == "settings" {
        return rest_settings(w.clone());
    }
    let _ = w.eval("window.__hidden=true");
    let app = w.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        if let Some(req) = rpc::call("ui_ready", Value::Null).await.ok().and_then(asked) {
            reopen(&app, req);
        }
    });
}

/// The settings window waits for the click, then shows the section it asks for. Without one it ends.
fn rest_settings(w: tauri::WebviewWindow) {
    tauri::async_runtime::spawn(async move {
        let click = rpc::call("settings_wait", Value::Null).await.ok().and_then(|v| v.as_str().map(str::to_owned));
        let w2 = w.clone();
        let _ = w.run_on_main_thread(move || {
            let Some(section) = click else {
                let _ = w2.close();
                return;
            };
            HIDDEN.store(false, Relaxed);
            let section = Some(section).filter(|s| valid_focus(s)).unwrap_or_default();
            // The page goes to the section, then shows the window (popover_ready); the timer is a fallback.
            let _ = w2.eval(format!("window.__reopen && window.__reopen('{section}')"));
            later(&w2, "bw-show", Duration::from_millis(400), popover_ready);
        });
    });
}

/// The window stays hidden until its page is built (no white flash); the page calls this then. Idempotent, so the start-up fallback below can call it too.
#[tauri::command]
fn popover_ready(w: tauri::WebviewWindow) {
    if WARM.swap(false, Relaxed) {
        return rest(&w);
    }
    if HIDDEN.load(Relaxed) || w.is_visible().unwrap_or(true) {
        return;
    }
    let _ = w.show();
    let _ = w.set_focus();
    #[cfg(target_os = "macos")]
    {
        // The shadow follows the drawn shape, so refresh it once the first frame is on screen.
        later(&w, "bw-shadow", Duration::from_millis(120), |w| invalidate_shadow(&w));
    }
}

/// Corner radius of the dashboard window. The page itself has square corners: the window clips it.
const POP_RADIUS: f64 = 26.0;

/// Clear window with a shadow, so nothing shows outside the rounded page.
#[cfg(target_os = "macos")]
fn apply_material(w: &tauri::WebviewWindow, radius: f64) {
    use objc2::{
        class, msg_send,
        runtime::{AnyObject, Bool},
    };
    if let Ok(ptr) = w.ns_window() {
        // SAFETY: live NSWindow on the main thread (the setup closure); documented setters only.
        unsafe {
            let win = ptr.cast::<AnyObject>();
            let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![win, setOpaque: Bool::NO];
            let _: () = msg_send![win, setBackgroundColor: clear];
            let _: () = msg_send![win, setHasShadow: Bool::YES];
        }
    }
    round_corners(w, radius);
}

/// Opaque page, rounded window: a clear window whose layer-backed content view clips to a rounded
/// rectangle. Cheap: an opaque page keeps the WebKit GPU process small.
#[cfg(target_os = "macos")]
fn round_corners(w: &tauri::WebviewWindow, radius: f64) {
    use objc2::{
        msg_send,
        runtime::{AnyObject, Bool},
    };
    let Ok(ptr) = w.ns_window() else { return };
    // SAFETY: live NSWindow on the main thread; documented NSView / CALayer setters only.
    unsafe {
        let view: *mut AnyObject = msg_send![ptr.cast::<AnyObject>(), contentView];
        if view.is_null() {
            return;
        }
        let _: () = msg_send![view, setWantsLayer: Bool::YES];
        let layer: *mut AnyObject = msg_send![view, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer, setCornerRadius: radius];
            // kCACornerCurveContinuous (macOS 10.15): the corner macOS gives its own windows.
            let _: () = msg_send![layer, setCornerCurve: &*objc2_foundation::NSString::from_str("continuous")];
            let _: () = msg_send![layer, setMasksToBounds: Bool::YES];
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn apply_material(_: &tauri::WebviewWindow, _: f64) {}

#[cfg(target_os = "macos")]
fn invalidate_shadow(w: &tauri::WebviewWindow) {
    use objc2::{msg_send, runtime::AnyObject};
    if let Ok(ptr) = w.ns_window() {
        // SAFETY: main thread (run_on_main_thread), live NSWindow.
        unsafe {
            let _: () = msg_send![ptr.cast::<AnyObject>(), invalidateShadow];
        }
    }
}

/// Left edge of the dashboard: centred under the status item, kept `margin` inside the monitor.
pub fn popover_x(anchor_x: f64, anchor_w: f64, win_w: f64, mon_x: f64, mon_w: f64, margin: f64) -> f64 {
    (anchor_x + anchor_w / 2.0 - win_w / 2.0).clamp(mon_x + margin, (mon_x + mon_w - win_w - margin).max(mon_x + margin))
}

pub fn run_child(kind: &str, anchor: Option<[f64; 4]>, welcome: bool, focus: Option<&str>, keep_s: u64, warm: bool) {
    if kind == "panel" {
        return run_panel(anchor, warm);
    }
    KEEP_S.store(keep_s.min(120), Relaxed);
    WARM.store(warm, Relaxed);
    HIDDEN.store(warm, Relaxed);
    let focus = focus.filter(|f| valid_focus(f)).map(str::to_owned);
    // Never outlive the tray process (it may be killed without a chance to clean up).
    let parent = crate::platform::proc::parent_pid();
    spawn_small("bw-watchdog", move || loop {
        thread::sleep(Duration::from_secs(2));
        if crate::platform::proc::parent_pid() != parent {
            std::process::exit(0);
        }
    });
    // Tauri's default runtime starts a worker per CPU core (16 on an M3 Max) for a window that
    // only relays a few requests: two start faster and use less memory.
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("bw-ui-async")
        .enable_all()
        .build()
        .expect("tokio runtime");
    let initial = rt.block_on(async {
        tokio::time::timeout(Duration::from_millis(150), rpc::call("bootstrap", Value::Null))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(Value::Null)
    });
    #[cfg(target_os = "macos")]
    warm_webkit();
    tauri::async_runtime::set(rt.handle().clone());
    let popover = kind == "popover";
    let builder = tauri::Builder::default();
    // Started while the pointer only rests on the status item: the app in front keeps the keyboard.
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(!warm);
    let tauri_app = builder
        .invoke_handler(tauri::generate_handler![rpc, close_window, popover_ready, set_pinned, set_theme])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let label = if popover { "popover" } else { "settings" };
            let script = format!(
                "window.__VIEW='{label}';window.__INITIAL_STATE__={initial};{}{}{}",
                if welcome { "window.__WELCOME=true;" } else { "" },
                focus.as_deref().map(|f| format!("window.__FOCUS='{f}';")).unwrap_or_default(),
                // Always opaque: Liquid Glass and the frosted blur were removed in 0.9 (about 200 MB more graphics memory while open).
                if popover { "window.__MATERIAL='solid';" } else { "" }
            );
            let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into())).initialization_script(&script);
            #[cfg(target_os = "macos")]
            let builder = match lean_webview_config() {
                Some(cfg) => builder.with_webview_configuration(cfg),
                None => builder,
            };
            let w = if popover {
                // Resizable from any edge; the last size comes back on the next open.
                let (pw, ph) = pop_size_file(app.handle())
                    .and_then(|f| std::fs::read_to_string(f).ok())
                    .and_then(|s| parse_pop_size(&s))
                    .unwrap_or((POP_W, POP_H));
                builder
                    .title("Top Frame")
                    .inner_size(pw, ph)
                    .min_inner_size(POP_MIN.0, POP_MIN.1)
                    .resizable(true)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .visible(false)
                    // Clear until the page's first frame, so a cold open never shows a white rectangle.
                    .transparent(true)
                    .build()?
            } else {
                // The native file-drop handler would swallow the layout editor's in-page drag and drop.
                // Hidden until the page has drawn (popover_ready), like the dashboard.
                let builder = builder
                    .title("Top Frame")
                    .inner_size(900.0, 660.0)
                    .min_inner_size(660.0, 460.0)
                    .center()
                    .disable_drag_drop_handler()
                    .visible(false);
                // The sidebar carries the name (macOS-only builder option).
                #[cfg(target_os = "macos")]
                let builder = builder.hidden_title(true);
                builder.build()?
            };
            if popover {
                listen_for_reopen(app.handle().clone());
                apply_material(&w, POP_RADIUS);
                if let Some(a) = anchor {
                    place(&w, a);
                }
                let w2 = w.clone();
                let size_file = pop_size_file(app.handle());
                w.on_window_event(move |e| {
                    if let (WindowEvent::Resized(s), Some(f)) = (e, &size_file) {
                        let k = w2.scale_factor().unwrap_or(1.0);
                        let text = format!("{}x{}", (s.width as f64 / k).round(), (s.height as f64 / k).round());
                        // A drag fires many resizes: one thread waits until they pause and writes the last.
                        if lock(&SIZE).replace(text).is_none() {
                            let f = f.clone();
                            spawn_small("bw-size", move || {
                                let mut seen = None;
                                loop {
                                    thread::sleep(Duration::from_millis(300));
                                    let mut size = lock(&SIZE);
                                    if *size == seen {
                                        *size = None;
                                        break;
                                    }
                                    seen.clone_from(&size);
                                }
                                let _ = std::fs::create_dir_all(f.parent().unwrap_or(&f));
                                let _ = std::fs::write(&f, seen.unwrap_or_default());
                            });
                        }
                    }
                    // TOPFRAME_KEEP_OPEN=1 keeps it open (memory measurements, screenshots).
                    if let (WindowEvent::Focused(false), None, false) = (e, std::env::var_os("TOPFRAME_KEEP_OPEN"), PINNED.load(Relaxed)) {
                        dismiss(&w2);
                    }
                });
                if warm {
                    // No click came: free the memory again.
                    later(&w, "bw-warm", WARM_WAIT, |w| {
                        if HIDDEN.load(Relaxed) && SHOWN_GEN.load(Relaxed) == 0 {
                            let _ = w.close();
                        }
                    });
                }
                // The page shows the window once it has drawn; if it never does (script error), show it anyway.
                later(&w, "bw-show", Duration::from_millis(2000), popover_ready);
            } else {
                later(&w, "bw-show", Duration::from_millis(2000), popover_ready);
                // Closing the settings window must not lose a save that is still debounced or in flight:
                // hold the close, let the page flush (it calls close_window), and give up waiting after 2 s.
                let w2 = w.clone();
                w.on_window_event(move |e| {
                    if let WindowEvent::CloseRequested { api, .. } = e {
                        if !CLOSING.swap(true, Relaxed) {
                            api.prevent_close();
                            let _ =
                                w2.eval("window.__flushAndClose ? window.__flushAndClose() : window.__TAURI__.core.invoke('close_window')");
                            later(&w2, "bw-close", Duration::from_secs(2), |w| {
                                let _ = w.close();
                            });
                        }
                    }
                });
            }
            Ok(())
        })
        .build(crate::context())
        .expect("failed to build the Top Frame UI");
    // The process ends when its only window closes.
    tauri_app.run(|_, _| {});
}

/// The bar of hidden icons is never wider or taller than this (logical px); its page scrolls past it.
const PANEL_MAX: (f64, f64) = (560.0, 440.0);
const PANEL_RADIUS: f64 = 16.0;
/// Where the chevron is, for when the bar knows its size.
static PANEL_AT: Mutex<Option<[f64; 4]>> = Mutex::new(None);

/// The size the page measured, kept within bounds.
fn panel_size(width: f64, height: f64) -> (f64, f64) {
    let fit = |v: f64, least: f64, most: f64| if v.is_finite() { v.ceil().clamp(least, most) } else { most };
    (fit(width, 120.0, PANEL_MAX.0), fit(height, 48.0, PANEL_MAX.1))
}

/// The page of the bar has drawn its icons: size the window to them, put it under the chevron, show it.
#[tauri::command]
fn panel_ready(w: tauri::WebviewWindow, width: f64, height: f64) {
    if w.label() != "panel" {
        return;
    }
    let (width, height) = panel_size(width, height);
    let _ = w.set_size(tauri::LogicalSize::new(width, height));
    if let Some(a) = *lock(&PANEL_AT) {
        #[cfg(target_os = "macos")]
        place_wide(&w, a, Some(width));
        #[cfg(not(target_os = "macos"))]
        place(&w, a);
    }
    popover_ready(w);
}

fn run_panel(anchor: Option<[f64; 4]>, warm: bool) {
    *lock(&PANEL_AT) = anchor;
    let parent = crate::platform::proc::parent_pid();
    spawn_small("bw-watchdog", move || loop {
        thread::sleep(Duration::from_secs(2));
        if crate::platform::proc::parent_pid() != parent {
            std::process::exit(0);
        }
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("bw-ui-async")
        .enable_all()
        .build()
        .expect("tokio runtime");
    tauri::async_runtime::set(rt.handle().clone());
    let builder = tauri::Builder::default();
    // Started while the pointer only rests on the chevron: the app in front keeps the keyboard.
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(!warm);
    let app =
        builder
            .invoke_handler(tauri::generate_handler![rpc, close_window, panel_ready, set_theme])
            .setup(move |app| {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                let builder = WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("panel.html".into()))
                    .initialization_script(if warm { "window.__WARM=true;" } else { "" });
                #[cfg(target_os = "macos")]
                let builder = match lean_webview_config() {
                    Some(cfg) => builder.with_webview_configuration(cfg),
                    None => builder,
                };
                let w = builder
                    .title("Hidden icons")
                    .inner_size(PANEL_MAX.0, 120.0)
                    .resizable(false)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .visible(false)
                    .transparent(true)
                    .build()?;
                apply_material(&w, PANEL_RADIUS);
                let w2 = w.clone();
                w.on_window_event(move |e| {
                    // Only one on screen: a bar that still waits for its click has no focus to lose.
                    if let (WindowEvent::Focused(false), None, true) =
                        (e, std::env::var_os("TOPFRAME_KEEP_OPEN"), w2.is_visible().unwrap_or(false))
                    {
                        let _ = w2.close();
                    }
                });
                // A page that never draws (script error) leaves nothing behind. It gets a while, because macOS can take
                // seconds to draw an app's icon the first time; a warm one waits for its click first.
                let patience = Duration::from_secs(8) + if warm { WARM_WAIT } else { Duration::ZERO };
                later(&w, "bw-panel", patience, |w| {
                    if !w.is_visible().unwrap_or(false) {
                        let _ = w.close();
                    }
                });
                Ok(())
            })
            .build(crate::context())
            .expect("failed to build the bar of hidden icons");
    app.run(|_, _| {});
}

/// The Lid Page (from Lidkill): `url` in a window locked to its site, with the countdown and a
/// Cancel button on top. A short-lived process of its own, ended by the tray when the countdown
/// stops; Cancel asks the tray to stop it. `label` is the action's name, or "preview".
pub fn run_lidpage(url: &str, secs: u64, label: &str) {
    let (Ok(start), true) = (url.parse::<tauri::Url>(), crate::settings::valid_page_url(url)) else { return };
    let host = start.host_str().unwrap_or_default().to_string();
    let end = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) + secs * 1000;
    let label = serde_json::to_string(label).unwrap_or_default();
    let script = format!(
        r#"(()=>{{const end={end},act={label};const add=()=>{{if(document.getElementById("__bwlid"))return;const q=CSS.supports("corner-shape:squircle")?1.8:1;const d=document.createElement("div");d.id="__bwlid";d.style.cssText="position:fixed;z-index:2147483647;left:50%;top:14px;transform:translateX(-50%);background:rgba(24,24,27,.94);color:#fff;font:600 15px -apple-system,system-ui;padding:9px 10px 9px 16px;corner-shape:squircle;border-radius:"+12*q+"px;display:flex;gap:14px;align-items:center;box-shadow:0 8px 28px rgba(0,0,0,.4)";const t=document.createElement("span");const b=document.createElement("button");b.textContent="Cancel lid action";b.style.cssText="font:600 14px -apple-system,system-ui;padding:7px 12px;corner-shape:squircle;border-radius:"+8*q+"px;border:0;background:#ff453a;color:#fff;cursor:pointer";b.onclick=()=>{{location.href="topframe-lid://cancel"}};d.append(t,b);(document.body||document.documentElement).append(d);const tick=()=>{{const s=Math.max(0,Math.ceil((end-Date.now())/1000));t.textContent=act==="preview"?"Preview: lid action in "+s+" s":"Top Frame will "+act+" in "+s+" s"}};tick();setInterval(tick,250)}};if(document.readyState==="loading")document.addEventListener("DOMContentLoaded",add);else add()}})();"#
    );
    let app = tauri::Builder::default()
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let host = host.clone();
            let w = WebviewWindowBuilder::new(app, "lidpage", WebviewUrl::External(start.clone()))
                .title("Lid action")
                .inner_size(980.0, 700.0)
                .center()
                .always_on_top(true)
                .initialization_script(&script)
                .on_navigation(move |u| {
                    if u.scheme() == "topframe-lid" {
                        thread::spawn(|| {
                            let _ = rpc::call_blocking("lid_cancel", Value::Null);
                            std::process::exit(0);
                        });
                        return false;
                    }
                    // The configured site and its subdomains only.
                    let h = u.host_str().unwrap_or_default();
                    u.scheme() == "about" || h == host || h.ends_with(&format!(".{host}"))
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .build()?;
            let _ = w.set_focus();
            Ok(())
        })
        .build(crate::context())
        .expect("failed to build the lid page");
    app.run(|_, _| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_parsing() {
        assert_eq!(parse_anchor("1570,0,206.5,66"), Some([1570.0, 0.0, 206.5, 66.0]));
        assert_eq!(parse_anchor("1,2,3"), None);
        assert_eq!(parse_anchor("a,b,c,d"), None);
        assert_eq!(parse_anchor("1,2,3,inf"), None);
    }

    #[test]
    fn the_bar_of_hidden_icons_stays_within_its_bounds() {
        assert_eq!(panel_size(346.4, 92.0), (347.0, 92.0));
        assert_eq!(panel_size(10.0, 10.0), (120.0, 48.0));
        assert_eq!(panel_size(9000.0, 9000.0), PANEL_MAX);
        assert_eq!(panel_size(f64::NAN, f64::INFINITY), PANEL_MAX);
    }

    #[test]
    fn a_warm_start_respects_the_memory_choices() {
        assert_eq!(may_warm(5, false, false), cfg!(unix));
        assert!(!may_warm(0, false, false), "kept ready: Off, and the power-saving modes");
        assert!(!may_warm(5, true, false), "power bank mode");
        assert!(!may_warm(5, false, true), "one dashboard at a time");
    }

    #[test]
    fn the_answer_of_the_tray_is_a_request_or_nothing() {
        assert_eq!(asked(serde_json::json!([[1.0, 0.0, 20.0, 24.0], "cpu"])), Some((Some([1.0, 0.0, 20.0, 24.0]), Some("cpu".into()))));
        assert_eq!(asked(serde_json::json!([null, null])), Some((None, None)));
        assert_eq!(asked(Value::Null), None, "no click yet: it stays hidden");
    }

    #[test]
    fn a_settings_window_started_early_takes_one_click() {
        let mut early = Early::No;
        assert!(!early.ask(None), "none waits: the click starts one");
        early = Early::Waiting;
        assert_eq!(early.take(), None, "no click yet");
        assert_eq!(early, Early::Waiting, "looking does not end the wait");
        assert!(early.ask(Some("lid")));
        assert!(early.ask(Some("awake")), "a second click before it is there: the last one counts");
        assert_eq!(early.take(), Some("awake".into()));
        assert!(!early.ask(None), "it is on screen: a click starts it again, as ever");
        early = Early::Waiting;
        early.ask(None);
        assert_eq!(early.take(), Some(String::new()), "a click without a section");
    }

    #[test]
    fn a_dashboard_that_never_closed_did_not_just_close() {
        assert!(!recent(0, 40), "at launch");
        assert!(recent(5_000, 5_100));
        assert!(!recent(5_000, 5_250));
    }

    #[test]
    fn popover_stays_on_screen() {
        // centred under a mid-screen item
        assert_eq!(popover_x(1000.0, 100.0, 400.0, 0.0, 3000.0, 10.0), 850.0);
        // item near the right edge: pushed back inside
        assert_eq!(popover_x(2950.0, 50.0, 400.0, 0.0, 3000.0, 10.0), 2590.0);
        // item near the left edge
        assert_eq!(popover_x(0.0, 40.0, 400.0, 0.0, 3000.0, 10.0), 10.0);
        // monitor narrower than the window: never panics
        assert_eq!(popover_x(100.0, 10.0, 400.0, 0.0, 300.0, 10.0), 10.0);
    }

    #[test]
    fn popover_opens_above_a_taskbar_at_the_bottom() {
        // 1920x1080 with a 48 px taskbar at the bottom: the icon is in it, the dashboard ends above it.
        assert_eq!(popover_y(1040.0, 32.0, 720.0, 0.0, 1032.0, 8.0), 304.0);
        // A panel at the top (the area starts under it): the dashboard hangs from it.
        assert_eq!(popover_y(4.0, 24.0, 720.0, 32.0, 1048.0, 8.0), 40.0);
        // A taskbar on the side: next to the icon, never past the bottom edge.
        assert_eq!(popover_y(900.0, 32.0, 720.0, 0.0, 1080.0, 8.0), 172.0);
        // A second monitor above the first.
        assert_eq!(popover_y(-40.0, 32.0, 720.0, -1080.0, 1032.0, 8.0), -776.0);
        // Too tall for the screen: the top edge stays in view.
        assert_eq!(popover_y(740.0, 32.0, 900.0, 0.0, 728.0, 8.0), 8.0);
    }
}

#[cfg(test)]
mod pop_size_tests {
    use super::parse_pop_size;
    #[test]
    fn parses_and_bounds() {
        assert_eq!(parse_pop_size("900x700\n"), Some((900.0, 700.0)));
        assert_eq!(parse_pop_size("100x700"), None);
        assert_eq!(parse_pop_size("garbage"), None);
    }
}
