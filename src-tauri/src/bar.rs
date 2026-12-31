//! Menu bar presence, Stats style: one status item per enabled module. Each item is a single
//! compact widget image (see `widget`): a two-line label and value, plus an optional mini
//! chart, ring or capsule. Nothing here creates a window or web view.

#[cfg(not(target_os = "macos"))]
use crate::platform::tray_number;
use crate::{
    app, fmt, hide, ping,
    settings::Settings,
    stats::Snapshot,
    timemachine, ui, weather,
    widget::{self, Part},
};
use std::{
    borrow::Cow,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::image::Image;
use tauri::{
    menu::Menu,
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Wry,
};

/// Tooltips are for accessibility and mouse-over; refreshing them every tick would be wasted work.
const TIP_EVERY: Duration = Duration::from_secs(8);
// Debug counters (TOPFRAME_DEBUG): time spent in status item calls, nanoseconds and call counts.
static ICON_NS: AtomicU64 = AtomicU64::new(0);
static ICON_N: AtomicU64 = AtomicU64::new(0);
// Tooltip ticks (one per item and update) and the writes they led to, for TOPFRAME_DEBUG.
static TIP_TICKS: AtomicU64 = AtomicU64::new(0);
static TIP_WRITES: AtomicU64 = AtomicU64::new(0);
/// Item id used for the single combined item and as the app-glyph fallback.
const MAIN: &str = "main";
/// The hide/reveal chevron.
pub const CHEVRON: &str = "chevron";

const LABELS: [(&str, &str); 28] = [
    ("cpu", "CPU"),
    ("mem", "RAM"),
    ("gpu", "GPU"),
    ("disk", "SSD"),
    ("net", ""),
    ("batt", "BAT"),
    ("ping", "PING"),
    ("temp", "TEMP"),
    ("wifi", "WI-FI"),
    ("clock", "TIME"),
    ("timer", "TIMER"),
    ("awake", "AWAKE"),
    ("power", "PWR"),
    ("fan", "FAN"),
    ("date", ""),
    ("today", "TODAY"),
    ("load", "LOAD"),
    ("privacy", ""),
    ("vpn", "VPN"),
    ("meeting", "NEXT"),
    ("reminders", "DUE"),
    ("focus", "FOCUS"),
    ("btbatt", "BT"),
    ("audio", ""),
    ("weather", "WX"),
    ("timemachine", "TM"),
    ("countdown", "DUE"),
    ("hotspot", "HOTSPOT"),
];

/// Everything besides the samples that a face can depend on.
#[derive(Default, Clone)]
pub struct Ctx {
    /// (seconds left, seconds in total) while the timer runs.
    pub timer: Option<(u64, u64)>,
    /// Icons are currently revealed (chevron points the other way).
    pub hide_open: bool,
    /// (label, `HH:MM`) of the clock module.
    pub clock: (String, String),
    /// Keep awake: `None` off, `Some(None)` on until stopped, `Some(Some(s))` seconds left.
    pub awake: Option<Option<u64>>,
    /// (camera, microphone) in use by some app, for the privacy indicator.
    pub privacy: (bool, bool),
    /// The VPN's exit location, when it is known: "City, CC".
    pub vpn_geo: Option<String>,
    /// Next meeting, reminders and Focus, from the background probe (`app::personal_tick`).
    pub personal: crate::personal::View,
    /// The connected VPN service's name, when macOS confirms one, and how long it has been up.
    pub vpn_name: Option<String>,
    pub vpn_up: Option<u64>,
    /// Weather's last good reading, and the air quality when it is switched on.
    pub weather: Option<weather::Reading>,
    pub air: Option<weather::AirQuality>,
    /// Time Machine's last reading.
    pub tm: Option<timemachine::Reading>,
    /// Icons the bar holds back right now (apps and system items), shown in the chevron's tooltip.
    pub hidden_icons: usize,
}

/// Dimble-style extras: launchers, buttons and separators with their own item even in the
/// single-item layout, and never part of the combined picture.
pub fn is_extra(m: &str) -> bool {
    SIMPLE_EXTRAS.contains(&m) || m.starts_with("app:") || m.starts_with("sc:") || m.starts_with("sep:")
}

/// Items of Top Frame's own that do something instead of showing a number.
pub const SIMPLE_EXTRAS: [&str; 8] =
    ["airdrop", "lock", "siri", "quicknote", "media", "notifications", crate::itemmenu::SHORTCUTS, crate::itemmenu::USERS];

/// Runs an extra's click; false for anything else.
fn click_extra(module: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        use crate::extras;
        if let Some(b) = module.strip_prefix("app:") {
            let _ = extras::open_app(b);
        } else if let Some(n) = module.strip_prefix("sc:") {
            extras::run_shortcut(n);
        } else if module == "airdrop" {
            extras::airdrop();
        } else if module == "lock" {
            extras::lock_screen();
        } else if module == "siri" {
            extras::siri();
        } else if module == "quicknote" {
            extras::quick_note();
        } else {
            return is_extra(module);
        }
        true
    }
    #[cfg(not(target_os = "macos"))]
    is_extra(module)
}

/// What one status item shows: the widget parts and a plain-text description.
pub struct Face {
    pub parts: Vec<Part>,
    pub tip: String,
}

fn label_of(module: &str) -> &'static str {
    LABELS.iter().find(|(m, _)| *m == module).map_or("", |(_, l)| *l)
}

/// The highest finite reading in a history (lost samples are NaN), or 0.
fn peak(hist: &[f32]) -> f32 {
    hist.iter().copied().filter(|v| v.is_finite()).fold(0.0, f32::max)
}

/// Label above the value, or just the value when labels are switched off.
fn block(cfg: &Settings, label: &str, value: String, reserve: impl Into<Cow<'static, str>>) -> Part {
    let reserve = reserve.into();
    if cfg.bar_labels && !label.is_empty() {
        Part::Mini { label: label.into(), value, reserve }
    } else {
        Part::Value { text: value, reserve }
    }
}

/// Columns of a module's bar chart: the user's `bar_history` or the 12 of the original design.
fn history_cols(cfg: &Settings, module: &str) -> usize {
    cfg.bar_history.get(module).map_or(12, |c| (*c as usize).clamp(6, 36))
}

/// A gauge's fraction of its full scale. Values above the scale draw a full gauge (`quantize_frac`
/// clamps), while the printed number keeps its true value.
fn gauge(value: f32, full: u32) -> f32 {
    value / full.max(1) as f32
}

/// Whether two tooltips differ only in their numbers. A change of words (offline, charging, slow)
/// is a state change and is not held back by `TIP_EVERY`.
fn same_shape(a: &str, b: &str) -> bool {
    a.chars().filter(|c| !c.is_ascii_digit()).eq(b.chars().filter(|c| !c.is_ascii_digit()))
}

/// Whether a tooltip is written now: at once for a state change, otherwise once `TIP_EVERY` has passed.
fn tip_due(shown: &str, new: &str, since: Duration) -> bool {
    shown != new && (since >= TIP_EVERY || !same_shape(shown, new))
}

/// The data plan, as one more line under today's traffic.
fn plan_tip(s: &Snapshot) -> String {
    s.plan.as_ref().map_or_else(String::new, |p| {
        let days = if p.days_left == 1 { "1 day".into() } else { format!("{} days", p.days_left) };
        format!("\nData plan: {} of {}, {days} left", fmt::gb(p.used), crate::plan::whole_gb(p.limit))
    })
}

fn power_tip(s: &Snapshot, w: f32, full: u32) -> String {
    let mut t = format!("Mac power draw {w:.1} W (gauge full at {full} W)");
    if let Some(x) = &s.sensors {
        for (n, v) in &x.cpu_mhz {
            t += &format!("\n{n}: {v:.0} MHz");
        }
        if let Some(g) = x.gpu_mhz {
            t += &format!("\nGPU: {g:.0} MHz");
        }
    }
    t
}

/// The responsive host with the lowest latency, or the first host with samples when all are down.
/// Every piece of the menu-bar widget uses this same target so its value, history and loss agree.
fn ping_target(v: &ping::View) -> Option<&ping::Summary> {
    v.targets
        .iter()
        .filter(|t| t.last.is_some())
        .min_by(|a, b| a.last.unwrap_or(f32::INFINITY).total_cmp(&b.last.unwrap_or(f32::INFINITY)))
        .or_else(|| v.targets.iter().find(|t| t.samples > 0))
        .or_else(|| v.targets.first())
}

/// Latency for the menu bar: the fastest host's last reply, `offline` when every host failed.
pub fn ping_text(cfg: &Settings, v: &ping::View) -> Option<String> {
    if v.targets.is_empty() {
        return None;
    }
    if v.targets.iter().all(|t| t.samples == 0) {
        return Some("…".into());
    }
    match ping_target(v).and_then(|t| t.last).filter(|ms| ms.is_finite()) {
        Some(ms) => Some(format!("{}{}", if ms >= cfg.ping_warn_ms as f32 { "⚠ " } else { "" }, fmt::ms(ms))),
        None => Some("offline".into()),
    }
}

fn default_style(module: &str) -> &'static str {
    match module {
        "cpu" | "gpu" | "ping" | "wifi" => "bars",
        "mem" | "disk" | "batt" | "temp" => "gauge",
        "timer" => "ring",
        _ => "text",
    }
}

pub fn style_of<'a>(cfg: &'a Settings, module: &str) -> &'a str {
    if cfg.bar_text_only {
        return "text";
    }
    cfg.widgets.get(module).map_or_else(|| default_style(module), String::as_str)
}

fn quantize_frac(frac: f32) -> f32 {
    if !frac.is_finite() {
        return 0.0;
    }
    (frac.clamp(0.0, 1.0) * 200.0).round() / 200.0
}

/// Adds the chart, capsule or ring for `style` next to `block`. Styles that need a history fall
/// back to a capsule for modules that have none.
fn styled(style: &str, cols: usize, block: Part, hist: &Arc<[f32]>, max: f32, frac: f32) -> Vec<Part> {
    let style = if hist.is_empty() && matches!(style, "bars" | "line") { "gauge" } else { style };
    let frac = quantize_frac(frac);
    match style {
        "text" => vec![block],
        "line" => vec![block, Part::Line { vals: hist.clone(), max, cols }],
        "gauge" => vec![block, Part::Capsule(frac)],
        "ring" => vec![Part::Ring(frac), block],
        "pie" => vec![Part::Pie(frac), block],
        _ => vec![block, Part::Bars { vals: hist.clone(), max, cols }],
    }
}

/// PingBar's colour levels: latency for the centre, packet loss for the ring.
pub fn ping_levels(cfg: &Settings, v: &ping::View) -> (u8, u8) {
    let target = ping_target(v);
    let lat = if v.captive.state == "portal" {
        4
    } else {
        match target.and_then(|t| t.last).filter(|ms| ms.is_finite()) {
            None => 5,
            Some(ms) => {
                let warn = cfg.ping_warn_ms as f32;
                if ms >= warn * 2.0 {
                    3
                } else if ms >= warn {
                    2
                } else if ms >= warn / 2.0 {
                    1
                } else {
                    0
                }
            }
        }
    };
    let samples = target.map_or(0, |t| t.samples);
    let loss = target.map_or(0.0, |t| t.loss);
    let ring = if (samples as u32) < cfg.loss_window.min(10) {
        3
    } else if loss >= cfg.loss_bad_pct as f32 {
        2
    } else if loss >= cfg.loss_warn_pct as f32 {
        1
    } else {
        0
    };
    (lat, ring)
}

/// Local time in the first configured zone as (label, `HH:MM`); local time when none or unknown.
pub fn clock(cfg: &Settings) -> (String, String) {
    use chrono::{Local, Utc};
    if let Some(tz) = cfg.clocks.first().and_then(|z| z.parse::<chrono_tz::Tz>().ok()) {
        let city = cfg.clocks[0].rsplit('/').next().unwrap_or("").replace('_', " ").to_uppercase();
        return (city, clock_text(Utc::now().with_timezone(&tz), cfg.clock_12h));
    }
    ("TIME".into(), clock_text(Local::now(), cfg.clock_12h))
}

/// `9:41 AM` in 12-hour mode (the period keeps 09:41 and 21:41 apart), `21:41` otherwise.
fn clock_text<Tz: chrono::TimeZone>(t: chrono::DateTime<Tz>, h12: bool) -> String
where
    Tz::Offset: std::fmt::Display,
{
    t.format(if h12 { "%-I:%M %p" } else { "%H:%M" }).to_string()
}

/// `Sep 30` in the system's own month and day order (the `MMMd` template of the user's locale).
fn month_day(t: &chrono::DateTime<chrono::Local>) -> String {
    #[cfg(target_os = "macos")]
    {
        if let Some(text) = ns_month_day(t.timestamp() as f64, None) {
            return text;
        }
    }
    t.format("%b %-d").to_string()
}

/// `month_day` through NSDateFormatter. `locale` None is the user's language.
#[cfg(target_os = "macos")]
fn ns_month_day(epoch: f64, locale: Option<&str>) -> Option<String> {
    use objc2_foundation::{NSDate, NSDateFormatter, NSLocale, NSString};
    let loc = locale.map(|id| NSLocale::localeWithLocaleIdentifier(&NSString::from_str(id)));
    let pattern = NSDateFormatter::dateFormatFromTemplate_options_locale(&NSString::from_str("MMMd"), 0, loc.as_deref())?;
    let f = NSDateFormatter::new();
    f.setDateFormat(Some(&pattern));
    if let Some(loc) = &loc {
        f.setLocale(Some(loc));
    }
    Some(f.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(epoch)).to_string())
}

/// The widest month and day of the user's locale, so the date item keeps one width all year.
/// Computed once: the language does not change while the app runs.
fn date_reserve() -> String {
    static RESERVE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RESERVE
        .get_or_init(|| {
            use chrono::TimeZone;
            (1..=12)
                .filter_map(|m| chrono::Local.with_ymd_and_hms(2026, m, 28, 12, 0, 0).single())
                .map(|t| month_day(&t))
                .max_by_key(|text| text.chars().count())
                .unwrap_or_else(|| "Sep 30".into())
        })
        .clone()
}

/// The cores a load is measured against. Intel Macs do not report performance and efficiency cores (0).
fn load_cores(reported: u32) -> u32 {
    static ALL: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    match reported {
        0 => *ALL.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get() as u32)),
        n => n,
    }
}

/// `month_day` of the current day. The formatter behind it is slow to make, and the text changes once a day.
fn today_text(now: &chrono::DateTime<chrono::Local>) -> String {
    static TODAY: std::sync::Mutex<Option<(chrono::NaiveDate, String)>> = std::sync::Mutex::new(None);
    let day = now.date_naive();
    let mut today = ping::lock(&TODAY);
    match &*today {
        Some((d, text)) if *d == day => text.clone(),
        _ => today.insert((day, month_day(now))).1.clone(),
    }
}

/// Bytes moved today, short enough for the menu bar: `850M`, `12.4G`.
fn short_size(b: u64) -> String {
    let g = b as f64 / 1_073_741_824.0;
    if g >= 99.95 {
        format!("{g:.0}G")
    } else if g >= 1.0 {
        format!("{g:.1}G")
    } else {
        format!("{:.0}M", b as f64 / 1_048_576.0)
    }
}

/// `25:00`, or `1:00:00` from an hour up (a 1 h timer used to read `60:00`).
fn mmss(secs: u64) -> String {
    match secs / 3600 {
        0 => format!("{}:{:02}", secs / 60, secs % 60),
        h => format!("{h}:{:02}:{:02}", secs % 3600 / 60, secs % 60),
    }
}

/// Compact time left for the menu bar: `25m`, `1h05`.
pub fn left_short(secs: u64) -> String {
    let m = secs.div_ceil(60);
    if m >= 60 {
        format!("{}h{:02}", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

/// Widget parts and description for one module. A module with nothing to show yet reads `—`.
fn base_face(module: &str, cfg: &Settings, s: &Snapshot, v: &ping::View, ctx: &Ctx) -> Face {
    let (style, label, cols) = (style_of(cfg, module), label_of(module), history_cols(cfg, module));
    // Load percentages reserve `99%`: a `100%` reserve left a blank digit after every usual
    // two-digit reading, which read as extra space between items. Only a full 100% widens the item.
    let pct = fmt::pct;
    // A reading that prints as `100%` is one digit wider than the usual two. Reserving it only while
    // the recent history reached it keeps the item narrow normally, yet a load hovering at 99–100 %
    // no longer resizes the item (and shifts every icon to its left) on each update.
    let simple = |value: String, hist: &Arc<[f32]>, max: f32, frac: f32, tip: String| Face {
        parts: styled(
            style,
            cols,
            block(cfg, label, value, if frac >= 0.995 || peak(hist) >= 99.5 { "100%" } else { "99%" }),
            hist,
            max,
            frac,
        ),
        tip,
    };
    let empty = Arc::<[f32]>::default();
    let dash = |tip: &str| Face { parts: styled(style, cols, block(cfg, label, "—".into(), "99%"), &empty, 1.0, 0.0), tip: tip.into() };
    match module {
        "cpu" => simple(pct(s.cpu), &s.cpu_hist, 100.0, s.cpu / 100.0, format!("CPU {}", pct(s.cpu))),
        "mem" => {
            let p = 100.0 * s.mem_used as f32 / s.mem_total.max(1) as f32;
            simple(pct(p), &s.mem_hist, 100.0, p / 100.0, format!("Memory {} of {}", fmt::gb(s.mem_used), fmt::gb(s.mem_total)))
        }
        "gpu" => match s.gpu {
            Some(g) => simple(pct(g), &s.gpu_hist, 100.0, g / 100.0, format!("GPU {}", pct(g))),
            None => dash("GPU unavailable"),
        },
        "disk" => {
            let p = 100.0 * s.disk_used as f32 / s.disk_total.max(1) as f32;
            simple(pct(p), &empty, 100.0, p / 100.0, format!("Disk {} of {}", fmt::gb(s.disk_used), fmt::gb(s.disk_total)))
        }
        "net" => {
            let top = s.down_hist.iter().copied().fold(1024.0, f32::max);
            let rows = Part::Rows { up: fmt::rate(s.net_up), down: fmt::rate(s.net_down) };
            let parts = match style {
                "bars" => vec![rows, Part::Bars { vals: s.down_hist.clone(), max: top, cols }],
                "line" => vec![rows, Part::Line { vals: s.down_hist.clone(), max: top, cols }],
                _ => vec![rows],
            };
            Face { parts, tip: format!("Network ↓ {}/s ↑ {}/s", fmt::rate(s.net_down), fmt::rate(s.net_up)) }
        }
        "batt" => match &s.battery {
            Some(b) => {
                let value = pct(b.percent);
                let parts = match style {
                    "text" => vec![block(cfg, label, value.clone(), "100%")],
                    "ring" => vec![Part::Ring(b.percent / 100.0), Part::Value { text: value.clone(), reserve: "100%".into() }],
                    _ => vec![
                        Part::Battery { frac: b.percent / 100.0, charging: b.charging },
                        Part::Value { text: value.clone(), reserve: "100%".into() },
                    ],
                };
                Face { parts, tip: format!("Battery {value}{}", if b.charging { ", charging" } else { "" }) }
            }
            None => dash("No battery"),
        },
        "ping" if style == "status" => {
            let (lat, loss) = ping_levels(cfg, v);
            let target = ping_target(v);
            let tip = ping_text(cfg, v).map_or_else(|| "Ping off".into(), |t| format!("Ping {t}"));
            let loss_pct = target.map_or(0.0, |t| t.loss);
            let host = target.map_or_else(String::new, |t| format!(" · {}", t.host));
            Face { parts: vec![Part::Status { lat, loss }], tip: format!("{tip}{host} · loss {loss_pct:.0}%") }
        }
        "ping" => match ping_text(cfg, v) {
            Some(text) => {
                // A lost probe is NaN ("no sample"), drawn as a gap; 0 would read as a 0 ms reply (#117).
                let target = ping_target(v);
                let hist: Arc<[f32]> = target.map(|t| t.hist.iter().map(|h| h.unwrap_or(f32::NAN)).collect()).unwrap_or_default();
                let loss = target.map_or(0.0, |t| t.loss);
                let host = target.map_or_else(String::new, |t| format!(" · {}", t.host));
                let warn = text.starts_with('⚠');
                let (value, name) = if text == "offline" {
                    ("—".to_string(), "OFFLINE")
                } else {
                    (text.trim_start_matches("⚠ ").to_string(), if warn { "SLOW" } else { label })
                };
                // Loss after the latency when it is above zero; a host with only lost probes reads `— 100%`.
                // Room for as many digits as the slowest reply in the recent history: a ping that
                // wavers around 100 ms would otherwise resize the item on every probe.
                let digits = match peak(&hist) {
                    ms if ms >= 999.5 => "9999ms",
                    ms if ms >= 99.5 => "999ms",
                    _ => "99ms",
                };
                let (value, reserve) = match cfg.ping_loss_in_bar {
                    true if loss > 0.0 => (format!("{value} {loss:.0}%"), format!("{digits} 100%")),
                    true => (value, format!("{digits} 100%")),
                    false => (value, digits.to_string()),
                };
                Face {
                    parts: styled(style, cols, block(cfg, name, value, reserve), &hist, cfg.ping_warn_ms as f32, loss / 100.0),
                    tip: format!("Ping {text}{host} · loss {loss:.0}%"),
                }
            }
            None => dash("Ping off"),
        },
        "temp" => match s.cpu_temp {
            Some(t) => Face {
                parts: styled(style, cols, block(cfg, label, format!("{t:.0}°"), "99°"), &empty, 1.0, gauge(t, cfg.temp_full_c)),
                tip: format!("CPU temperature {t:.0} °C (gauge full at {} °C)", cfg.temp_full_c),
            },
            None => dash("No temperature sensor"),
        },
        "power" => match s.sensors.as_ref().and_then(|x| x.system_w) {
            Some(w) => Face {
                parts: styled(style, cols, block(cfg, label, format!("{w:.0}W"), "199W"), &empty, 1.0, gauge(w, cfg.power_full_w)),
                tip: power_tip(s, w, cfg.power_full_w),
            },
            None => dash("No power sensor on this Mac"),
        },
        "fan" => match s.sensors.as_ref().map(|x| &x.fans[..]).filter(|f| !f.is_empty()) {
            Some(f) => {
                // Rounded to 50 rpm: the picture (and its redraw) only changes when the speed does.
                let rpm = (f.iter().map(|f| f.rpm).fold(0.0, f32::max) / 50.0).round() * 50.0;
                let frac = f.iter().map(|f| if f.max > 0.0 { f.rpm / f.max } else { 0.0 }).fold(0.0, f32::max);
                Face {
                    parts: styled(style, cols, block(cfg, label, format!("{rpm:.0}"), "9999"), &empty, 1.0, frac),
                    tip: f.iter().enumerate().map(|(i, f)| format!("Fan {}: {:.0} rpm", i + 1, f.rpm)).collect::<Vec<_>>().join("\n"),
                }
            }
            None => dash("No fans on this Mac"),
        },
        "wifi" => match &s.wifi {
            Some(w) if w.connected() => {
                let band = match w.band {
                    2 => "2.4 GHz",
                    5 => "5 GHz",
                    6 => "6 GHz",
                    _ => "band not reported",
                };
                let channel = if w.channel > 0 { w.channel.to_string() } else { "not reported".into() };
                let phy = if w.phy.is_empty() { "mode not reported" } else { w.phy };
                Face {
                    parts: vec![Part::Signal(w.bars()), block(cfg, label, w.rssi.to_string(), "-100")],
                    tip: format!(
                        "Wi-Fi {}{} dBm · {} · ch {} · {}\nTx rate {:.0} Mbit/s · noise {} dBm",
                        w.ssid.as_deref().map(|n| format!("{n} · ")).unwrap_or_default(),
                        w.rssi,
                        band,
                        channel,
                        phy,
                        w.tx_rate,
                        w.noise
                    ),
                }
            }
            Some(w) if w.on => {
                Face { parts: vec![Part::Signal(0), block(cfg, label, "—".into(), "-100")], tip: "Wi-Fi is on, not connected".into() }
            }
            Some(_) => Face { parts: vec![Part::Signal(0), block(cfg, label, "Off".into(), "-100")], tip: "Wi-Fi is off".into() },
            None => Face { parts: vec![Part::Signal(0), block(cfg, label, "—".into(), "-100")], tip: "No Wi-Fi".into() },
        },
        "clock" => {
            let (city, time) = &ctx.clock;
            Face { parts: vec![block(cfg, city, time.clone(), "12:00 PM")], tip: format!("{city} {time}") }
        }
        "timer" => {
            let (value, frac) = ctx.timer.map_or(("—".to_string(), 0.0), |(left, total)| (mmss(left), left as f32 / total.max(1) as f32));
            Face {
                parts: styled(style, cols, block(cfg, label, value.clone(), "23:59:59"), &empty, 1.0, frac),
                tip: format!("Timer {value}"),
            }
        }
        "awake" => {
            let on = ctx.awake.is_some();
            let mut parts = vec![Part::Glyph { style: "cup".into(), open: on }];
            let tip = match ctx.awake {
                None => "Keep awake is off. Click to keep the Mac awake".to_string(),
                Some(None) => "Keeping the Mac awake until you stop it. Click to stop".to_string(),
                Some(Some(left)) => {
                    parts.push(Part::Value { text: left_short(left), reserve: "24h00".into() });
                    format!("Keeping the Mac awake, {} left. Click to stop", left_short(left))
                }
            };
            Face { parts, tip }
        }
        "date" => {
            use chrono::{Datelike, Local};
            let now = Local::now();
            let day = now.format("%a").to_string().to_uppercase();
            Face {
                parts: vec![block(cfg, &day, today_text(&now), date_reserve())],
                tip: format!("{} · week {}", now.format("%A, %-d %B %Y"), now.iso_week().week()),
            }
        }
        "today" => {
            let total = s.today_down + s.today_up;
            Face {
                parts: vec![block(cfg, label, short_size(total), "99.9G")],
                tip: format!("Today: ↓ {} ↑ {}{}", fmt::gb(s.today_down), fmt::gb(s.today_up), plan_tip(s)),
            }
        }
        "load" => {
            let l = s.load[0] as f32;
            let cores = load_cores(s.pcores + s.ecores) as f32;
            Face {
                parts: styled(style, cols, block(cfg, label, format!("{l:.2}"), "99.99"), &empty, 1.0, l / cores),
                tip: format!("Load average {:.2} · {:.2} · {:.2} (1, 5, 15 min)", s.load[0], s.load[1], s.load[2]),
            }
        }
        // Shown only while an app uses the camera or the microphone (Dimble's camera/mic pill).
        "privacy" => match ctx.privacy {
            (false, false) => Face { parts: vec![], tip: String::new() },
            (cam, mic) => {
                let what = match (cam, mic) {
                    (true, true) => "CAM · MIC",
                    (true, false) => "CAM",
                    _ => "MIC",
                };
                Face {
                    parts: vec![Part::Value { text: format!("● {what}"), reserve: "".into() }],
                    tip: format!("In use: {}", what.replace("CAM", "camera").replace("MIC", "microphone")),
                }
            }
        },
        "vpn" => match &s.vpn {
            Some((iface, ip)) => {
                let place = ctx.vpn_geo.clone();
                let code = place.as_deref().and_then(country_code).unwrap_or_else(|| "ON".into());
                // With a named session the bar shows that name; otherwise the exit country or ON.
                let value = ctx.vpn_name.as_deref().map_or(code, |n| n.chars().take(12).collect());
                let mut tip = match &ctx.vpn_name {
                    Some(name) => format!("VPN \u{201c}{name}\u{201d} on {iface} ({ip})"),
                    None => format!("VPN on {iface} ({ip})"),
                };
                if let Some(up) = ctx.vpn_up {
                    tip += &format!(" · up {}", timemachine::age_short(up));
                }
                if let Some(p) = &place {
                    tip += &format!(" · exit {p}");
                }
                Face { parts: vec![block(cfg, "VPN", value, "OFF")], tip }
            }
            None => Face { parts: vec![block(cfg, "VPN", "OFF".into(), "OFF")], tip: "No VPN tunnel on the default route".into() },
        },
        // F3: minutes to the next event above its short title; `—` when Calendar access is missing.
        "meeting" => match crate::personal::meeting_bar(&ctx.personal.meeting, crate::history::unix_now() as i64) {
            Some((title, value)) => {
                let tip = ctx
                    .personal
                    .meeting
                    .next
                    .as_ref()
                    .map_or_else(|| "Next meeting".to_string(), |e| format!("{} · {} · {}", e.title, value, e.calendar));
                Face { parts: vec![block(cfg, &title, value, "99m")], tip }
            }
            None => {
                let m = &ctx.personal.meeting;
                let tip = if m.access.granted() {
                    "No more events today".to_string()
                } else {
                    crate::personal::probe_message(m.access, crate::personal::CALENDAR_MESSAGE)
                };
                dash(&tip)
            }
        },
        // F4: overdue / due-today count; `—` when Reminders access is missing.
        "reminders" => {
            let r = &ctx.personal.reminders;
            if r.access.granted() {
                Face {
                    parts: vec![block(cfg, label, crate::personal::reminders_bar(r), "99/99")],
                    tip: format!("{} overdue · {} due today", r.overdue, r.due_today),
                }
            } else {
                dash(&crate::personal::probe_message(r.access, crate::personal::REMINDERS_MESSAGE))
            }
        }
        // F5: the Focus mode's name, or a moon when none is on or the state cannot be read.
        "focus" => {
            let f = &ctx.personal.focus;
            if f.state == crate::personal::FocusState::Active && !f.name.is_empty() {
                let until = crate::personal::until_hhmm(f.until);
                let tip = until.map_or_else(|| format!("{} is on", f.name), |t| format!("{} until {t}", f.name));
                Face { parts: vec![block(cfg, label, f.name.clone(), "Focus")], tip }
            } else {
                let tip = if f.state == crate::personal::FocusState::Off {
                    "No Focus mode is on".to_string()
                } else {
                    crate::personal::focus_message(f.state)
                };
                Face { parts: vec![Part::Value { text: "☾".into(), reserve: "☾".into() }], tip }
            }
        }
        // Bluetooth peripheral batteries: the lowest level a connected device reports, or the one
        // chosen in the settings. A device with no battery never reads as 0%.
        "btbatt" => match &s.btbatt {
            Some(r) if !r.on => Face { parts: vec![block(cfg, label, "off".into(), "99%")], tip: "Bluetooth is off".into() },
            Some(r) => match r.pick(cfg.bt_device.as_str()) {
                Some(d) if d.connected && d.percent.is_some() => {
                    let pct = d.percent.unwrap_or(0);
                    Face {
                        parts: vec![
                            Part::Battery { frac: pct as f32 / 100.0, charging: false },
                            block(cfg, label, format!("{pct}%"), "99%"),
                        ],
                        tip: format!("{}: {pct}%", d.name),
                    }
                }
                _ => dash(if r.devices.iter().any(|d| d.connected) { "No battery reported" } else { "No Bluetooth devices" }),
            },
            None => dash("Bluetooth unavailable"),
        },
        // Audio output: the device's short name with its volume, or a mute glyph.
        "audio" => match &s.audio {
            Some(a) => {
                let name = crate::audio::short_name(&a.name);
                let value = if a.muted { "🔇".to_string() } else { a.volume.map_or("—".to_string(), |v| format!("{v}%")) };
                let tip = match (a.volume, a.muted) {
                    (_, true) => format!("{} · muted", a.name),
                    (Some(v), false) => format!("{} · {v}%", a.name),
                    (None, false) => format!("{} · no volume control", a.name),
                };
                Face { parts: vec![block(cfg, &name, value, "100%")], tip }
            }
            None => dash("No audio output"),
        },
        "weather" => {
            let unit = cfg.weather.unit.as_str();
            match &ctx.weather {
                Some(r) => {
                    // `+ 0.0`: just below zero rounds to minus zero, which would print as `-0°C`.
                    let t = weather::convert(r.temp_c, unit).round() + 0.0;
                    // Temperature and condition, the two things the bar is for; the rest is detail.
                    let cond: String = r.condition.chars().take(14).collect();
                    let value = format!("{t:.0}{} {cond}", weather::degree(unit));
                    let now = crate::history::unix_now();
                    let mut tip = format!("{}: {:.0}{} · {}", r.place, t, weather::degree(unit), r.condition);
                    // The last good reading is kept, so a stale one says so instead of blanking.
                    if r.age_secs(now) > weather::stale_after(cfg.weather.refresh_min) {
                        tip += &format!("\nStale: last reading {} ago", timemachine::age_short(r.age_secs(now)));
                    }
                    if cfg.weather.air_quality {
                        if let Some(aq) = &ctx.air {
                            tip += &format!("\nAir quality: {} AQI ({})", aq.aqi, aq.band);
                            if aq.age_secs(now) > weather::stale_after(cfg.weather.air_refresh_min) {
                                tip += &format!(", stale {} ago", timemachine::age_short(aq.age_secs(now)));
                            }
                        }
                    }
                    // One face by default; with air quality switched on, its AQI rides along as a
                    // second part, the way net's up/down sit side by side.
                    let mut parts = vec![block(cfg, label, value, "100°F Overcast")];
                    if cfg.weather.air_quality {
                        if let Some(aq) = &ctx.air {
                            parts.push(block(cfg, "AQI", aq.aqi.to_string(), "300"));
                        }
                    }
                    Face { parts, tip }
                }
                None => Face {
                    parts: vec![block(cfg, label, "—".into(), "100°F Overcast")],
                    tip: if cfg.weather.location.trim().is_empty() {
                        "Weather: set a location in Settings \u{203a} Menu bar".into()
                    } else {
                        "Weather: no reading yet".into()
                    },
                },
            }
        }
        "timemachine" => {
            let now = crate::history::unix_now();
            match &ctx.tm {
                Some(r) if r.off => {
                    Face { parts: vec![block(cfg, label, "Off".into(), "")], tip: "Time Machine: no destinations configured".into() }
                }
                Some(r) if r.running => {
                    let value = r.percent.map_or_else(|| "…".to_string(), |p| format!("{p:.0}%"));
                    let tip = match r.phase.is_empty() {
                        true => "Time Machine backup running".into(),
                        false => format!("Time Machine backup running ({})", r.phase),
                    };
                    Face { parts: vec![block(cfg, label, value, "100%")], tip }
                }
                Some(r) => {
                    let age = r.last.map(|l| timemachine::age_short(now.saturating_sub(l)));
                    let stale = r.stale(now, cfg.timemachine.stale_hours);
                    let value = match (age.as_deref(), stale) {
                        (Some(a), true) => format!("⚠ {a}"),
                        (Some(a), false) => a.to_string(),
                        (None, _) => "—".into(),
                    };
                    let tip = match (&age, stale) {
                        (Some(a), true) => format!("Time Machine: last backup {a} ago (stale)"),
                        (Some(a), false) => format!("Time Machine: last backup {a} ago"),
                        (None, _) => "Time Machine: last backup unknown".into(),
                    };
                    Face { parts: vec![block(cfg, label, value, "999d")], tip }
                }
                None => Face { parts: vec![block(cfg, label, "—".into(), "999d")], tip: "Time Machine: reading…".into() },
            }
        }
        // The nearest upcoming countdown (F12); past ones drop off, so the item hides itself.
        "countdown" => match crate::countdown::nearest(&cfg.countdowns, crate::countdown::today()) {
            Some((c, days)) => Face {
                parts: vec![block(cfg, label, crate::countdown::bar_text(days), "9999d")],
                tip: format!("{} · {} ({})", c.label, c.date, crate::countdown::bar_text(days)),
            },
            None => Face { parts: vec![], tip: String::new() },
        },
        // Phone hotspot: the data used on it, hidden whenever the Mac is not on one.
        "hotspot" => match &s.hotspot {
            Some(h) => {
                let up = crate::timemachine::age_short(crate::history::unix_now().saturating_sub(h.since));
                let mut tip = format!(
                    "Phone hotspot via {} ({up}) · ↓ {} ↑ {} · ↓ {}/s ↑ {}/s",
                    h.iface,
                    fmt::rate(h.down as f64),
                    fmt::rate(h.up as f64),
                    fmt::rate(h.rate_down),
                    fmt::rate(h.rate_up)
                );
                if let Some(w) = h.drain_w {
                    tip += &format!(" · Mac −{w:.1} W");
                }
                Face { parts: vec![block(cfg, label, short_size(h.down + h.up), "99.9G")], tip }
            }
            None => Face { parts: vec![], tip: String::new() },
        },
        "airdrop" => Face { parts: vec![Part::Value { text: "AirDrop".into(), reserve: "".into() }], tip: "Open AirDrop".into() },
        "lock" => Face { parts: vec![Part::Value { text: "Lock".into(), reserve: "".into() }], tip: "Lock the screen".into() },
        "siri" => symbols(&["siri"], "Open Siri"),
        "quicknote" => symbols(&["note.text.badge.plus"], "New Quick Note"),
        "media" => symbols(&["backward.fill", "playpause.fill", "forward.fill"], "Previous, play or pause, next"),
        "notifications" => symbols(&["bell"], "Open Notification Center"),
        crate::itemmenu::SHORTCUTS => symbols(&["square.stack.3d.up"], "Your Shortcuts"),
        crate::itemmenu::USERS => symbols(&["person.crop.circle"], "Switch to another account, or lock the screen"),
        m if m.starts_with("sep:") => Face { parts: vec![Part::Rule(cfg.sep_opacity.clamp(10, 100) as u8)], tip: String::new() },
        m if m.starts_with("sc:") => {
            let name: String = m[3..].chars().take(16).collect();
            Face {
                parts: vec![Part::Value { text: name, reserve: "".into() }],
                tip: format!("Run the Shortcut \u{201c}{}\u{201d}", &m[3..]),
            }
        }
        // Drawn once from the app's icon in `rebuild`.
        m if m.starts_with("app:") => Face { parts: vec![], tip: String::new() },
        CHEVRON => Face {
            parts: vec![Part::Glyph { style: cfg.hide.chevron_style.clone(), open: ctx.hide_open }],
            tip: match ctx.hidden_icons {
                0 => "Reveal or hide menu bar icons".into(),
                1 => "1 icon hidden. Reveal or hide menu bar icons".into(),
                n => format!("{n} icons hidden. Reveal or hide menu bar icons"),
            },
        },
        _ => dash(""),
    }
}

/// Whether an item that can hide itself (`settings::ONLY_ACTIVE`) has nothing to say right now.
fn idle(module: &str, s: &Snapshot, ctx: &Ctx) -> bool {
    match module {
        "focus" => ctx.personal.focus.state != crate::personal::FocusState::Active,
        "timemachine" => !ctx.tm.as_ref().is_some_and(|r| r.running),
        "timer" => ctx.timer.is_none(),
        "awake" => ctx.awake.is_none(),
        "vpn" => s.vpn.is_none(),
        _ => false,
    }
}

pub fn face(module: &str, cfg: &Settings, s: &Snapshot, v: &ping::View, ctx: &Ctx) -> Face {
    if idle(module, s, ctx) && cfg.bar_only_active.iter().any(|m| m == module) {
        return Face { parts: vec![], tip: String::new() };
    }
    let mut face = base_face(module, cfg, s, v, ctx);
    // An item that hides itself (no camera in use, no hotspot) stays hidden: an icon or a template only
    // changes how it looks.
    if face.parts.is_empty() {
        return face;
    }
    // F13: a custom icon replaces the module's drawn face, keeping its tooltip.
    if let Some(icon) = cfg.bar_icons.get(module).filter(|i| crate::settings::valid_icon(i)) {
        face.parts = vec![Part::Icon { text: icon.clone(), symbol: crate::settings::icon_is_symbol(icon) }];
        return face;
    }
    if let Some(template) = cfg.bar_templates.get(module) {
        let default = face
            .parts
            .iter()
            .find_map(|part| match part {
                Part::Mini { value, .. } | Part::Value { text: value, .. } => Some(value.as_str()),
                _ => None,
            })
            .unwrap_or(&face.tip);
        let pct = match module {
            "cpu" => Some(s.cpu),
            "mem" if s.mem_total > 0 => Some(100.0 * s.mem_used as f32 / s.mem_total as f32),
            "gpu" => s.gpu,
            "disk" if s.disk_total > 0 => Some(100.0 * s.disk_used as f32 / s.disk_total as f32),
            "batt" => s.battery.as_ref().map(|b| b.percent),
            _ => None,
        };
        let values = [
            ("value", default.to_string()),
            ("label", label_of(module).to_string()),
            ("pct", pct.map_or("—".into(), |n| format!("{n:.0}"))),
            ("temp", s.cpu_temp.map_or("—".into(), |n| format!("{n:.0}"))),
            ("down", fmt::rate(s.net_down)),
            ("up", fmt::rate(s.net_up)),
        ];
        // `{pct}% | 99%`: the text after the separator is only measured for the width, never drawn.
        let (shown, reserve) = match template.split_once('|') {
            Some((shown, reserve)) => (shown.trim_end(), fill(reserve.trim(), &values)),
            None => (template.as_str(), String::new()),
        };
        face.parts = vec![Part::Value { text: fill(shown, &values).chars().take(112).collect(), reserve: reserve.into() }];
    } else if cfg.bar_thresholds {
        let level = match module {
            "cpu" if cfg.alerts.cpu_pct > 0 && s.cpu >= cfg.alerts.cpu_pct as f32 => 2,
            "mem" if s.mem_pressure >= 2 => s.mem_pressure,
            "batt"
                if cfg.alerts.battery_low > 0
                    && s.battery.as_ref().is_some_and(|b| !b.on_ac && !b.charging && b.percent <= cfg.alerts.battery_low as f32) =>
            {
                3
            }
            "temp" if s.thermal >= 2 => s.thermal,
            "ping" => ping_target(v).map_or(0, |target| {
                ping_levels(cfg, v).0.max(if target.loss >= cfg.loss_bad_pct as f32 {
                    3
                } else if target.loss >= cfg.loss_warn_pct as f32 {
                    2
                } else {
                    0
                })
            }),
            _ => 0,
        };
        if level >= 2 && !face.parts.iter().any(|p| matches!(p, Part::Status { .. })) {
            face.parts.push(Part::Status { lat: level, loss: 0 });
        }
    }
    face
}

/// Every enabled module side by side in one image (single-item mode).
pub fn combined(cfg: &Settings, s: &Snapshot, v: &ping::View, ctx: &Ctx) -> Face {
    let faces: Vec<Face> =
        cfg.bar.iter().filter(|m| !is_extra(m)).map(|m| face(m, cfg, s, v, ctx)).filter(|f| !f.parts.is_empty()).collect();
    let tip = faces.iter().map(|f| f.tip.clone()).collect::<Vec<_>>().join(" · ");
    let mut parts = vec![];
    for (i, f) in faces.into_iter().enumerate() {
        if i > 0 {
            parts.push(Part::Separator);
        }
        parts.extend(f.parts);
    }
    if parts.is_empty() {
        parts.push(Part::Glyph { style: "dots".into(), open: false });
    }
    Face { parts, tip }
}

/// Which status items exist for these settings, left to right.
///
/// Order rule (#85, #104): the bar follows the order of the Settings list. `items` mode gives
/// each listed module its own item. `single` mode puts the one combined item where the first
/// stat module is listed (at the front when none is), and every extra keeps its listed place
/// around it. The chevron is always the leftmost item, in both modes.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn item_modules(cfg: &Settings) -> Vec<String> {
    let mut modules: Vec<String> = if cfg.bar_mode == "items" && !cfg.bar.is_empty() {
        cfg.bar.clone()
    } else {
        let (before, after) = cfg.bar.split_at(cfg.bar.iter().position(|m| !is_extra(m)).unwrap_or(0));
        before.iter().cloned().chain([MAIN.to_string()]).chain(after.iter().filter(|m| is_extra(m)).cloned()).collect()
    };
    if cfg.hide.enabled && cfg.hide.chevron && hide::supported() {
        modules.insert(if cfg.hide.chevron_right { modules.len() } else { 0 }, CHEVRON.to_string());
    }
    if cfg.bar_overflow {
        // F14: macOS keeps the right end of the bar and drops the left one. Probed here: 46 status
        // items, and the ~20 created first keep a real frame while the newest (leftmost) get height
        // 0 (see `by_priority`). `rebuild` creates the list last-to-first, so the highest priority
        // must sit at the END of this list to be created first and land rightmost.
        let chevron = modules.iter().any(|m| m == CHEVRON);
        modules.retain(|m| m != CHEVRON);
        let mut ordered = by_priority(&modules, &cfg.bar_priority);
        if chevron {
            ordered.insert(if cfg.hide.chevron_right { ordered.len() } else { 0 }, CHEVRON.to_string());
        }
        modules = ordered;
    }
    modules
}

/// F14: `modules` with the highest-priority ones last — created first, so they sit at the right end
/// of the bar, where macOS is least likely to drop them (its trimming starts from the left).
///
/// Probed on this Mac: 46 `NSStatusItem`s, each created after the last. Items keep the placement
/// rule "newest is leftmost", and when the bar fills up the ones that lose their frame are the
/// newest (leftmost) ones — the ~20 created first stayed, the rest read `h=0`:
/// ```text
/// created  0: x=889 h=33      (oldest, rightmost, kept)
/// created  7: x=844 h=33
/// created 19: x=0   h=33      (kept)
/// created 20: x=0   h=0       (first dropped)
/// created 45: x=0   h=0       (newest, leftmost, dropped)
/// ```
/// Modules named in `priority` (highest first) are placed highest last; anything not named keeps
/// its listed order at the front, so it is dropped first.
pub fn by_priority(modules: &[String], priority: &[String]) -> Vec<String> {
    let mut out = modules.to_vec();
    out.sort_by_key(|m| priority.iter().position(|p| p == m).map_or(0, |i| priority.len() - i));
    out
}

/// The item list one display shows (#265): its own list when the settings name it, else the global
/// `bar`. A display that is not named (a new screen) follows `bar`, so nothing changes until a
/// per-display list is set for it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn display_bar<'a>(cfg: &'a Settings, display: &str) -> &'a [String] {
    cfg.bar_displays.get(display).map_or(cfg.bar.as_slice(), Vec::as_slice)
}

/// The display hosting the menu bar right now, by name (#265). Empty off the main thread (AppKit
/// names a screen only there) or when the name is unknown; callers then keep the global `bar`.
/// AppKit has no API to put one status item on one screen, so this is the display whose list the
/// whole bar follows, not a separate bar per screen.
#[cfg(target_os = "macos")]
pub fn active_display() -> String {
    use objc2::MainThreadMarker;
    let Some(mtm) = MainThreadMarker::new() else { return String::new() };
    objc2_app_kit::NSScreen::mainScreen(mtm).map(|s| s.localizedName().to_string()).unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
pub fn active_display() -> String {
    String::new()
}

/// The name AppKit gives the display with this CoreGraphics number. Main thread only; empty elsewhere.
#[cfg(target_os = "macos")]
pub fn display_name(id: u32) -> String {
    let Some(mtm) = objc2::MainThreadMarker::new() else { return String::new() };
    let key = objc2_foundation::NSString::from_str("NSScreenNumber");
    let screens = objc2_app_kit::NSScreen::screens(mtm);
    let found = screens.iter().find(|s| {
        // SAFETY: documented AppKit: the device description holds the display's number under this key.
        unsafe {
            let info: objc2::rc::Retained<objc2::runtime::AnyObject> = objc2::msg_send![&**s, deviceDescription];
            let number: Option<objc2::rc::Retained<objc2_foundation::NSNumber>> = objc2::msg_send![&*info, objectForKey: &*key];
            number.is_some_and(|n| n.unsignedIntValue() == id)
        }
    });
    found.map(|s| s.localizedName().to_string()).unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
pub fn display_name(_: u32) -> String {
    String::new()
}

/// Names of every attached display, as AppKit lists them (#265). Main thread only; empty elsewhere.
#[cfg(target_os = "macos")]
pub fn screen_names() -> Vec<String> {
    use objc2::MainThreadMarker;
    let Some(mtm) = MainThreadMarker::new() else { return Vec::new() };
    objc2_app_kit::NSScreen::screens(mtm).iter().map(|s| s.localizedName().to_string()).collect()
}

#[cfg(not(target_os = "macos"))]
pub fn screen_names() -> Vec<String> {
    Vec::new()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct Item {
    module: String,
    tray: TrayIcon<Wry>,
    /// What the picture was drawn from: unchanged parts skip the AppKit drawing entirely.
    parts: Vec<Part>,
    picture: u64,
    /// The picture has white ink for a dark menu bar. Only one with a coloured part does; macOS tints the others.
    dark: bool,
    tip: String,
    tip_at: Instant,
    /// The number drawn as the icon, `None` for the logo.
    #[cfg(not(target_os = "macos"))]
    number: Option<(u8, bool)>,
}

#[derive(Default)]
pub struct Bar {
    items: Vec<Item>,
    /// `update` drew them since they were made. Before that an item can seem to have nothing to show.
    updated: bool,
    /// When the last status item was made.
    made: Option<Instant>,
}

impl Bar {
    pub fn updated(&self) -> bool {
        self.updated
    }

    /// Whether a status item was made within the last 3 s, so macOS may still be about to place it.
    pub fn fresh(&self) -> bool {
        self.made.is_some_and(|at| at.elapsed() < Duration::from_secs(3))
    }
}

#[cfg(any(test, target_os = "macos", target_os = "linux"))]
fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Whether a left click on this status item opens the dashboard; the others act on their own.
fn opens_dashboard(module: &str) -> bool {
    !matches!(module, "awake" | CHEVRON) && !is_extra(module)
}

fn click_handler(module: String) -> impl Fn(&TrayIcon<Wry>, TrayIconEvent) + Send + Sync + 'static {
    move |tray, ev| {
        let app = tray.app_handle();
        // The list may have changed since: read again while the pointer comes for it.
        if crate::itemmenu::has(&module) && matches!(ev, TrayIconEvent::Enter { .. }) {
            app::refresh_item_menu(app, &module);
        }
        if module == CHEVRON {
            match ev {
                TrayIconEvent::Enter { rect, .. } => {
                    app::chevron_hover(true);
                    if app::chevron_opens_panel(app) {
                        ui::panel_pointer_on(app, rect);
                    }
                }
                TrayIconEvent::Leave { .. } => {
                    app::chevron_hover(false);
                    ui::pointer_off();
                }
                _ => {}
            }
        }
        if opens_dashboard(&module) {
            match ev {
                TrayIconEvent::Enter { .. } => ui::pointer_on(app),
                TrayIconEvent::Leave { .. } => ui::pointer_off(),
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Down, .. } => ui::pointer_down(app),
                _ => {}
            }
        }
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, position, .. } = ev {
            if module == "media" {
                let (x, w) = match (rect.position, rect.size) {
                    (tauri::Position::Physical(p), tauri::Size::Physical(s)) => (f64::from(p.x), f64::from(s.width)),
                    (tauri::Position::Logical(p), tauri::Size::Logical(s)) => (p.x, s.width),
                    _ => (0.0, 0.0),
                };
                let button = media_button(if w > 0.0 { (position.x - x) / w } else { 0.5 });
                #[cfg(target_os = "macos")]
                crate::extras::media(button);
                #[cfg(not(target_os = "macos"))]
                let _ = button;
            } else if module == "notifications" {
                app::open_notifications(app);
            } else if click_extra(&module) {
            } else if module == CHEVRON && option_held() {
                ui::close_panel(app);
                app::hide_toggle_always(app);
            } else if module == CHEVRON {
                // tray-icon reports no double clicks on macOS: the second click of one reveals all.
                let mut last = ping::lock(&CHEVRON_CLICK);
                let now = Instant::now();
                if double_click(*last, now, double_click_time()) {
                    *last = None;
                    ui::close_panel(app);
                    app::hide_reveal_all(app);
                } else {
                    *last = Some(now);
                    app::chevron_click(app, rect);
                }
            } else if module == "awake" {
                app::awake_toggle(app);
            } else {
                ui::open_at(app, rect, &module);
            }
        }
    }
}

/// Time of the chevron's last single click.
static CHEVRON_CLICK: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// The system's double-click time (System Settings › Accessibility › Pointer Control).
pub(crate) fn double_click_time() -> Duration {
    #[cfg(target_os = "macos")]
    return Duration::from_secs_f64(objc2_app_kit::NSEvent::doubleClickInterval().clamp(0.15, 5.0));
    #[cfg(not(target_os = "macos"))]
    Duration::from_millis(500)
}

/// Whether ⌥ is held down.
fn option_held() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: a documented NSEvent class method that returns the modifier flags as an integer.
        let flags: usize = unsafe { objc2::msg_send![objc2::class!(NSEvent), modifierFlags] };
        flags & (1 << 19) != 0
    }
    #[cfg(not(target_os = "macos"))]
    false
}

pub(crate) fn double_click(last: Option<Instant>, now: Instant, within: Duration) -> bool {
    last.is_some_and(|t| now.saturating_duration_since(t) <= within)
}

/// The two-letter country at the end of "City, CC", for a compact menu bar label.
fn country_code(place: &str) -> Option<String> {
    let code = place.rsplit(", ").next()?.trim();
    (code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic())).then(|| code.to_ascii_uppercase())
}

/// Fills `{key}` placeholders from `values`. Unknown keys are kept as written.
fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut remainder = template;
    let mut text = String::new();
    while let Some((before, rest)) = remainder.split_once('{') {
        text.push_str(before);
        let Some((key, after)) = rest.split_once('}') else {
            text.push('{');
            remainder = rest;
            break;
        };
        if let Some((_, value)) = values.iter().find(|(id, _)| *id == key) {
            text.push_str(value);
        } else {
            text.push('{');
            text.push_str(key);
            text.push('}');
        }
        remainder = after;
    }
    text.push_str(remainder);
    text
}

/// A face made of SF Symbols only.
fn symbols(names: &[&str], tip: &str) -> Face {
    Face { parts: names.iter().map(|n| Part::Icon { text: (*n).into(), symbol: true }).collect(), tip: tip.into() }
}

/// Which of the three media buttons is at this share of the item's width.
fn media_button(share: f64) -> &'static str {
    if share < 0.36 {
        "previous"
    } else if share < 0.64 {
        "playpause"
    } else {
        "next"
    }
}

fn face_for(module: &str, cfg: &Settings, s: &Snapshot, v: &ping::View, ctx: &Ctx) -> Face {
    if module == MAIN {
        combined(cfg, s, v, ctx)
    } else {
        face(module, cfg, s, v, ctx)
    }
}

/// Removes every status item and creates them again for `cfg`. Main thread.
///
/// macOS puts the newest item leftmost, so items are created last to first. Each one opens the same native menu on a
/// right click, except those with a menu of their own.
#[cfg(target_os = "macos")]
pub fn rebuild(app: &AppHandle, bar: &mut Bar, cfg: &Settings, menu: &Menu<Wry>) -> tauri::Result<()> {
    for it in bar.items.drain(..) {
        app.remove_tray_by_id(it.tray.id().as_ref());
    }
    (bar.updated, bar.made) = (false, Some(Instant::now()));
    let modules = item_modules(cfg);
    let (snap, view, ctx) = (
        Snapshot::default(),
        ping::View::default(),
        Ctx { clock: clock(cfg), hide_open: hide::mode() != hide::Mode::Hidden, ..Ctx::default() },
    );
    crate::itemmenu::chevron_lists(cfg.hide.reveal_as == "list");
    for module in modules.iter().rev() {
        let mut f = face_for(module, cfg, &snap, &view, &ctx);
        // An empty face (an idle camera light) is a hidden item.
        let hidden = f.parts.is_empty() && !module.starts_with("app:");
        let img = widget::compose(if f.parts.is_empty() { &[Part::Separator] } else { &f.parts });
        let key = hash(&img.rgba);
        let mut builder = TrayIconBuilder::with_id(format!("bar-{module}"))
            .show_menu_on_left_click(false)
            .on_tray_icon_event(click_handler(module.clone()));
        #[cfg(target_os = "macos")]
        let icon = module.strip_prefix("app:").and_then(|b| crate::extras::app_icon(b, 36));
        #[cfg(not(target_os = "macos"))]
        let icon: Option<(String, Vec<u8>)> = None;
        builder = match icon.as_ref().and_then(|(name, png)| Some((name, Image::from_bytes(png).ok()?))) {
            Some((name, img)) => {
                f.tip = format!("Open {name}");
                builder.icon(img.to_owned())
            }
            None => {
                if let Some(b) = module.strip_prefix("app:") {
                    f.parts = vec![Part::Value { text: b.rsplit('.').next().unwrap_or(b).to_string(), reserve: "".into() }];
                    let img = widget::compose(&f.parts);
                    builder.icon_templated(Image::new_owned(img.rgba, img.w, img.h))
                } else if img.template {
                    builder.icon_templated(Image::new_owned(img.rgba, img.w, img.h))
                } else {
                    builder.icon(Image::new_owned(img.rgba, img.w, img.h))
                }
            }
        };
        builder = builder.tooltip(&f.tip);
        if crate::itemmenu::has(module) {
            builder = builder.menu(&crate::itemmenu::menu(app, module)?).show_menu_on_left_click(true);
            app::refresh_item_menu(app, module);
        } else {
            builder = builder.menu(menu);
        }
        let tray = builder.build(app)?;
        if hidden {
            let _ = tray.set_visible(false);
        }
        bar.items.push(Item {
            module: module.clone(),
            tray,
            parts: f.parts,
            picture: key,
            dark: false,
            tip: f.tip,
            tip_at: Instant::now(),
        });
    }
    bar.items.reverse();
    Ok(())
}

/// Pushes fresh widgets. Main thread (AppKit drawing and status item calls). Only touches an
/// item when its picture changed. `paused`: only the items that show no measurement are fresh, the
/// others read `paused`. Returns whether an item came back that had nothing to show: that is a new status item.
#[cfg(target_os = "macos")]
pub fn update(bar: &mut Bar, cfg: &Settings, s: &Snapshot, v: &ping::View, ctx: &Ctx, paused: bool) -> bool {
    let mut came = false;
    bar.updated = true;
    // Status-item updates share one AppKit composition pass.
    let transaction = objc2::runtime::AnyClass::get(c"CATransaction");
    // SAFETY: CATransaction is a system class, on the main thread with a paired commit below.
    if let Some(class) = transaction {
        unsafe {
            let _: () = objc2::msg_send![class, begin];
            let _: () = objc2::msg_send![class, setDisableActions: true];
        }
    }
    for it in &mut bar.items {
        if it.module.starts_with("app:") || paused && paused_item(&it.module) {
            continue;
        }
        let f = face_for(&it.module, cfg, s, v, ctx);
        if f.parts.is_empty() != it.parts.is_empty() {
            let _ = it.tray.set_visible(!f.parts.is_empty());
            if !f.parts.is_empty() {
                came = true;
                bar.made = Some(Instant::now());
            }
        }
        if f.parts.is_empty() {
            it.parts = f.parts;
            // Shown again it is a new status item with the first icon it ever had: draw it then,
            // also when the picture is the one drawn last (the camera light had none the second time).
            it.picture = 0;
            continue;
        }
        let dark = widget::mixed(&f.parts) && on_dark(&it.tray);
        if f.parts != it.parts || dark != it.dark {
            let img = widget::compose_on(&f.parts, dark);
            let key = hash(&img.rgba);
            if key != it.picture {
                let t0 = Instant::now();
                set_picture(&it.tray, img);
                ICON_NS.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
                ICON_N.fetch_add(1, Relaxed);
                it.picture = key;
            }
            (it.parts, it.dark) = (f.parts, dark);
        }
        TIP_TICKS.fetch_add(1, Relaxed);
        if tip_due(&it.tip, &f.tip, it.tip_at.elapsed()) {
            let _ = it.tray.set_tooltip(Some(f.tip.as_str()));
            TIP_WRITES.fetch_add(1, Relaxed);
            it.tip = f.tip;
            it.tip_at = Instant::now();
        }
    }
    if paused {
        mark_paused(bar);
    }
    if let Some(class) = transaction {
        // SAFETY: pairs the transaction we opened above.
        unsafe {
            let _: () = objc2::msg_send![class, commit];
        }
    }
    came
}

/// Whether the menu bar is dark where this item sits. macOS decides by the wallpaper, not only by Dark Mode, and
/// the item's button knows. Main thread.
#[cfg(target_os = "macos")]
fn on_dark(tray: &TrayIcon) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
    tray.with_inner_tray_icon(|t| {
        let button = t.ns_status_item()?.button(MainThreadMarker::new()?)?;
        // SAFETY: AppKit defines both constants as immutable appearance names.
        let (aqua, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let best = button.effectiveAppearance().bestMatchFromAppearancesWithNames(&objc2_foundation::NSArray::from_slice(&[aqua, dark]))?;
        Some(&*best == dark)
    })
    .ok()
    .flatten()
    .unwrap_or(false)
}

/// Puts a new picture on a status item. Main thread. The image goes straight onto the
/// item's button (no PNG round trip); tray-icon's own path is the fallback.
#[cfg(target_os = "macos")]
pub fn set_picture(tray: &TrayIcon, img: widget::Img) {
    use objc2::MainThreadMarker;
    let done = tray.with_inner_tray_icon(move |t| {
        let (Some(item), Some(mtm)) = (t.ns_status_item(), MainThreadMarker::new()) else { return Err(img) };
        match (item.button(mtm), widget::to_nsimage(&img)) {
            (Some(button), Some(image)) => {
                button.setImage(Some(&image));
                Ok(())
            }
            _ => Err(img),
        }
    });
    if let Ok(Err(img)) = done {
        let _ = if img.template {
            tray.set_icon_templated(Some(Image::new_owned(img.rgba, img.w, img.h)))
        } else {
            tray.set_icon(Some(Image::new_owned(img.rgba, img.w, img.h)))
        };
    }
}

/// Windows and Linux: one tray icon that carries the bar as its tooltip. A click opens the
/// dashboard and the right-click menu is the same one macOS shows. Main thread.
#[cfg(not(target_os = "macos"))]
pub fn rebuild(app: &AppHandle, bar: &mut Bar, _cfg: &Settings, menu: &Menu<Wry>) -> tauri::Result<()> {
    for it in bar.items.drain(..) {
        app.remove_tray_by_id(it.tray.id().as_ref());
    }
    (bar.updated, bar.made) = (false, Some(Instant::now()));
    let mut builder = TrayIconBuilder::with_id(format!("bar-{MAIN}"))
        .show_menu_on_left_click(false)
        .on_tray_icon_event(click_handler(MAIN.to_string()))
        .tooltip("Top Frame")
        .menu(menu);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let tray = builder.build(app)?;
    bar.items.push(Item {
        module: MAIN.to_string(),
        tray,
        parts: Vec::new(),
        picture: 0,
        dark: false,
        tip: "Top Frame".into(),
        tip_at: Instant::now(),
        number: None,
    });
    Ok(())
}

/// The readings as one line of text, for the label Linux desktops can show beside a tray icon.
#[cfg(any(target_os = "linux", test))]
fn label_text(parts: &[Part]) -> String {
    let mut out: Vec<String> = Vec::new();
    for part in parts {
        match part {
            Part::Mini { label, value, .. } => out.push(format!("{label} {value}")),
            Part::Value { text, .. } => out.push(text.clone()),
            Part::Rows { up, down } => out.push(format!("↓{down} ↑{up}")),
            _ => {}
        }
    }
    out.join("  ")
}

/// Windows and Linux: refreshes the tooltip with the bar's text, throttled like macOS's tips. A Linux tray
/// has no tooltip; there the text stands beside the icon.
#[cfg(not(target_os = "macos"))]
pub fn update(bar: &mut Bar, cfg: &Settings, s: &Snapshot, v: &ping::View, ctx: &Ctx, paused: bool) -> bool {
    bar.updated = true;
    let Some(it) = bar.items.first_mut() else { return false };
    let f = if paused { Face { parts: Vec::new(), tip: "Top Frame: monitoring is paused".into() } } else { face_for(MAIN, cfg, s, v, ctx) };
    if tip_due(&it.tip, &f.tip, it.tip_at.elapsed()) {
        // Windows caps a tooltip at 127 characters.
        let tip: String = f.tip.chars().take(120).collect();
        let _ = it.tray.set_tooltip(Some(tip.as_str()));
        it.tip = f.tip;
        it.tip_at = Instant::now();
    }
    let number = if paused { None } else { tray_number::reading(cfg, s) };
    if number != it.number {
        let side = tray_number::SIDE as u32;
        let icon = match number {
            Some(n) => Some(Image::new_owned(tray_number::draw(n), side, side)),
            None => it.tray.app_handle().default_window_icon().cloned(),
        };
        if it.tray.set_icon(icon).is_ok() {
            it.number = number;
        }
    }
    #[cfg(target_os = "linux")]
    if f.parts != it.parts {
        let text = label_text(&f.parts);
        let key = hash(text.as_bytes());
        if key != it.picture {
            let _ = it.tray.set_title(Some(text.as_str()));
            it.picture = key;
        }
        it.parts = f.parts;
    }
    false
}

/// Gives an item with a menu of its own (`itemmenu`) the list as it is now. Main thread.
pub fn renew_menu(app: &AppHandle, bar: &Bar, module: &str) {
    if let (Some(it), Ok(menu)) = (bar.items.iter().find(|it| it.module == module), crate::itemmenu::menu(app, module)) {
        let _ = it.tray.set_menu(Some(menu));
    }
}

/// Screen rectangle of the leftmost status item macOS placed, to anchor the dashboard when it is
/// opened from the menu, a hotkey or Finder rather than from a click. An unplaced item sits at the
/// bottom of the screen, and a dashboard under it would open off-screen; with none placed the
/// window keeps its default position.
pub fn anchor(bar: &Bar) -> Option<tauri::Rect> {
    bar.items.iter().filter(|it| placed(it)).find_map(|it| it.tray.rect().ok().flatten())
}

/// Where the chevron is, if macOS placed it.
pub fn chevron_rect(bar: &Bar) -> Option<tauri::Rect> {
    bar.items.iter().filter(|it| it.module == CHEVRON && placed(it)).find_map(|it| it.tray.rect().ok().flatten())
}

/// Whether macOS left one of our items off the bar: an item it never placed sits at the bottom
/// of the screen with no height. Happens to items (re)created while icons are hidden.
pub fn unplaced(bar: &Bar) -> bool {
    !unplaced_modules(bar).is_empty()
}

/// Whether an item asks for a slot on the bar. An item hidden by its own rules (empty parts) never
/// asked, so it must not count as "unplaced".
fn draws(it: &Item) -> bool {
    !it.parts.is_empty() || it.module.starts_with("app:")
}

/// Whether macOS actually placed this item: a placed item has a real frame with height, never the
/// bottom-of-screen `x = 0` a dropped item gets. An unknown rect variant counts as placed.
fn placed(it: &Item) -> bool {
    tray_placed(&it.tray)
}

/// See `placed`.
pub fn tray_placed(tray: &TrayIcon) -> bool {
    tray.rect().ok().flatten().is_some_and(|r| {
        let (h, x) = match (r.size, r.position) {
            (tauri::Size::Physical(s), tauri::Position::Physical(p)) => (s.height as f64, p.x as f64),
            (tauri::Size::Logical(s), tauri::Position::Logical(p)) => (s.height, p.x),
            _ => return true,
        };
        h > 0.0 && x != 0.0
    })
}

/// Modules macOS left off the bar, in bar order (#B13): it never placed them, because the bar is
/// full. The doctor names them and the `bar_fit` reply lists them.
pub fn unplaced_modules(bar: &Bar) -> Vec<String> {
    bar.items.iter().filter(|it| draws(it) && !placed(it)).map(|it| it.module.clone()).collect()
}

/// One line per status item with its on-screen rectangle (`TOPFRAME_DEBUG=1`), the only way
/// to check the layout without screen-recording permission.
pub fn debug_rects(bar: &Bar) -> String {
    let avg = ICON_NS.load(Relaxed) as f64 / ICON_N.load(Relaxed).max(1) as f64 / 1e6;
    let items = bar
        .items
        .iter()
        .map(|it| {
            let r = it.tray.rect().ok().flatten().map_or("not on screen".to_string(), |r| format!("{:?} {:?}", r.position, r.size));
            format!("{}: \"{}\" {r}", it.module, it.tip)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (writes, ticks) = (TIP_WRITES.load(Relaxed), TIP_TICKS.load(Relaxed));
    format!("set_icon {} calls avg {avg:.2} ms\ntooltip writes {writes} for {ticks} ticks\n{items}", ICON_N.load(Relaxed))
}

/// Items that show measurements, so they read `paused` while sampling is paused. Chevron, extras
/// and the time-only items keep working.
#[cfg(target_os = "macos")]
fn paused_item(module: &str) -> bool {
    module != CHEVRON
        && !is_extra(module)
        && !matches!(module, "clock" | "date" | "timer" | "awake" | "privacy" | "meeting" | "reminders" | "focus")
}

/// Shows `paused` on every measurement item while sampling is paused, so no live number is
/// left on the bar. Items hidden by their own rules stay hidden. Main thread. `update` replaces
/// these again once monitoring resumes, because the parts no longer match.
#[cfg(target_os = "macos")]
fn mark_paused(bar: &mut Bar) {
    for it in bar.items.iter_mut().filter(|i| paused_item(&i.module) && !i.parts.is_empty()) {
        let parts = vec![Part::Value { text: "paused".into(), reserve: "paused".into() }];
        if parts == it.parts {
            continue;
        }
        let img = widget::compose(&parts);
        let key = hash(&img.rgba);
        if key != it.picture {
            set_picture(&it.tray, img);
            it.picture = key;
        }
        it.parts = parts;
        // The tooltip repeats the numbers, so it has to stop too.
        if it.tip != PAUSED_TIP {
            let _ = it.tray.set_tooltip(Some(PAUSED_TIP));
            it.tip = PAUSED_TIP.into();
            it.tip_at = Instant::now();
        }
    }
}

#[cfg(target_os = "macos")]
const PAUSED_TIP: &str = "Monitoring is paused";

/// Where AppKit actually put each status item, for diagnostics.
pub fn rects(bar: &Bar) -> Vec<serde_json::Value> {
    bar.items
        .iter()
        .map(|it| {
            let r = it.tray.rect().ok().flatten();
            serde_json::json!({
                "module": it.module,
                "parts": it.parts.len(),
                "rect": r.and_then(|r| serde_json::to_value(r).ok())
            })
        })
        .collect()
}

/// One entry per status item, in order, for `doctor`: the module and whether it draws now.
pub fn summary(bar: &Bar) -> String {
    bar.items
        .iter()
        .map(|it| format!("{} {}", it.module, if it.parts.is_empty() { "hidden" } else { "shown" }))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The app menu (left) and the system status items (right) share the bar with us. Assume they hold a
/// share of the width so the fit estimate warns a little early rather than after macOS drops an item.
const SYSTEM_BAR_SHARE: f64 = 0.35;

/// What macOS adds around each item's picture, in points: its standard gap between status items.
const ITEM_GAP: f64 = 16.0;

/// The room an item takes on the bar, in points: a picture is drawn larger than it is shown, at 22
/// points high.
fn bar_width(w: u32, h: u32) -> f64 {
    f64::from(w) * 22.0 / f64::from(h.max(1)) + ITEM_GAP
}

/// Estimated on-bar width of each item in points, in `item_modules` order (left to right) (#B13).
/// Drawing the same picture `rebuild` draws is the closest estimate available without a real frame; a
/// hidden item still reserves a separator's width.
pub fn estimated_widths(cfg: &Settings) -> Vec<(String, f64)> {
    let (snap, view) = (Snapshot::default(), ping::View::default());
    let ctx = Ctx { clock: clock(cfg), hide_open: hide::mode() != hide::Mode::Hidden, ..Ctx::default() };
    item_modules(cfg)
        .into_iter()
        .map(|module| {
            let f = face_for(&module, cfg, &snap, &view, &ctx);
            let img = widget::compose(if f.parts.is_empty() { &[Part::Separator] } else { &f.parts });
            (module, bar_width(img.w, img.h))
        })
        .collect()
}

/// How many of `widths` fit in `available` points, keeping the right end: macOS drops the leftmost
/// items first and `item_modules` lists left to right, so we count from the back. Pure, so the
/// truncation test drives it with fixed widths on a narrow, notched display.
pub fn count_that_fits(widths: &[f64], available: f64) -> usize {
    let mut left = available;
    let mut n = 0;
    for w in widths.iter().rev() {
        if *w > left {
            break;
        }
        left -= *w;
        n += 1;
    }
    n
}

/// The `bar_fit` reply (#B13): every item with its estimated width and whether macOS dropped it, the
/// screen width, and how many the estimate says fit. `items` is in bar order, left to right.
pub fn fit_json(cfg: &Settings, screen_width: f64, unplaced: &[String]) -> serde_json::Value {
    let widths = estimated_widths(cfg);
    let usable = (screen_width * (1.0 - SYSTEM_BAR_SHARE)).max(0.0);
    let px: Vec<f64> = widths.iter().map(|(_, w)| *w).collect();
    let total: f64 = px.iter().sum();
    let fits = count_that_fits(&px, usable);
    serde_json::json!({
        "items": widths
            .iter()
            .map(|(module, w)| serde_json::json!({"module": module, "width_px": w, "unplaced": unplaced.contains(module)}))
            .collect::<Vec<_>>(),
        "unplaced": unplaced,
        "screen_width": screen_width,
        "usable_width": usable,
        "total_width": total,
        "estimated_fit": fits,
        "estimated_dropped": widths.len().saturating_sub(fits),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_takes_its_shown_width_and_the_gap() {
        // 36 pixels high is shown 22 points high, so 72 pixels wide is 44 points, plus the gap.
        assert_eq!(bar_width(72, 36), 44.0 + ITEM_GAP);
        assert!(bar_width(10, 0).is_finite());
    }

    #[test]
    fn timer_shows_hours() {
        assert_eq!(mmss(1500), "25:00");
        assert_eq!(mmss(3600), "1:00:00");
        assert_eq!(mmss(86_399), "23:59:59");
    }

    #[test]
    fn today_size_stays_within_its_reserve() {
        let gib = |g: f64| (g * 1_073_741_824.0) as u64;
        assert_eq!(short_size(gib(99.96)), "100G");
        assert_eq!(short_size(gib(99.94)), "99.9G");
        assert_eq!(short_size(gib(1.25)), "1.2G");
    }

    fn snap() -> Snapshot {
        Snapshot {
            cpu: 12.4,
            mem_used: 8,
            mem_total: 16,
            net_down: 1536.0,
            net_up: 0.0,
            cpu_hist: Arc::from([5.0, 12.4]),
            cpu_temp: Some(52.4),
            ..Default::default()
        }
    }

    fn view(last: Option<f32>) -> ping::View {
        ping::View {
            targets: vec![ping::Summary { host: "1.1.1.1".into(), last, samples: 3, hist: vec![last], ..Default::default() }],
            ..Default::default()
        }
    }

    fn mini(label: &str, value: &str, reserve: &'static str) -> Part {
        Part::Mini { label: label.into(), value: value.into(), reserve: reserve.into() }
    }

    /// `cargo test -- --ignored --nocapture bench_face`: per-call time of `combined` (three
    /// default modules) and of the hash `update` takes of every new picture.
    #[test]
    #[ignore]
    fn bench_face() {
        let (cfg, ctx, s, v) = (Settings::default(), Ctx::default(), snap(), view(Some(14.2)));
        let img = widget::compose(&combined(&cfg, &s, &v, &ctx).parts);
        for (name, f) in [
            ("combined", &(|| drop(std::hint::black_box(combined(&cfg, &s, &v, &ctx)))) as &dyn Fn()),
            ("hash", &(|| _ = std::hint::black_box(hash(&img.rgba)))),
        ] {
            (0..100).for_each(|_| f());
            let t0 = Instant::now();
            (0..5000).for_each(|_| f());
            println!("{name}: {:.4} ms per call", t0.elapsed().as_secs_f64() * 1e3 / 5000.0);
        }
    }

    #[test]
    fn default_widgets() {
        let (cfg, ctx) = (Settings::default(), Ctx::default());
        let cpu = face("cpu", &cfg, &snap(), &view(None), &ctx);
        assert_eq!(cpu.parts[0], mini("CPU", "12%", "99%"));
        assert!(matches!(cpu.parts[1], Part::Bars { .. }));
        let mem = face("mem", &cfg, &snap(), &view(None), &ctx);
        assert_eq!(mem.parts[0], mini("RAM", "50%", "99%"));
        assert_eq!(mem.parts[1], Part::Capsule(0.5));
        assert_eq!(mem.tip, "Memory 0.0 GB of 0.0 GB");
        let net = face("net", &cfg, &snap(), &view(None), &ctx);
        assert_eq!(net.parts, vec![Part::Rows { up: "0B".into(), down: "1.5K".into() }]);
    }

    #[test]
    fn labels_off_gives_single_line_values() {
        let cfg = Settings { bar_labels: false, ..Settings::default() };
        let f = face("cpu", &cfg, &snap(), &view(None), &Ctx::default());
        assert_eq!(f.parts[0], Part::Value { text: "12%".into(), reserve: "99%".into() });
    }

    #[test]
    fn ping_states() {
        let (cfg, ctx) = (Settings::default(), Ctx::default());
        assert_eq!(ping_text(&cfg, &view(Some(250.0))).as_deref(), Some("⚠ 250ms"));
        assert_eq!(ping_text(&cfg, &view(None)).as_deref(), Some("offline"));
        assert_eq!(ping_text(&cfg, &view(Some(f32::NAN))).as_deref(), Some("offline"));
        assert_eq!(ping_levels(&cfg, &view(Some(f32::NAN))).0, 5);
        assert_eq!(ping_text(&cfg, &ping::View::default()), None);
        let slow = face("ping", &cfg, &snap(), &view(Some(250.0)), &ctx);
        assert_eq!(slow.parts[0], mini("SLOW", "250ms", "999ms"), "a three-digit reply reserves three digits");
        let down = face("ping", &cfg, &snap(), &view(None), &ctx);
        assert_eq!(down.parts[0], mini("OFFLINE", "—", "99ms"));
        assert_eq!(face("ping", &cfg, &snap(), &view(Some(14.2)), &ctx).parts[0], mini("PING", "14ms", "99ms"));
    }

    #[test]
    fn ping_widget_keeps_latency_history_and_loss_on_the_same_host() {
        let cfg = Settings::default();
        let v = ping::View {
            targets: vec![
                ping::Summary {
                    host: "lossy.example".into(),
                    last: Some(50.0),
                    loss: 90.0,
                    samples: 10,
                    hist: vec![Some(40.0), None],
                    ..Default::default()
                },
                ping::Summary {
                    host: "fast.example".into(),
                    last: Some(10.0),
                    loss: 0.0,
                    samples: 10,
                    hist: vec![Some(12.0), Some(10.0)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let bars_face = face("ping", &cfg, &snap(), &v, &Ctx::default());
        assert_eq!(bars_face.parts[0], mini("PING", "10ms", "99ms"));
        assert!(bars_face
            .parts
            .iter()
            .any(|part| matches!(part, Part::Bars { vals, .. } if vals.len() == 2 && vals[0] == 12.0 && vals[1] == 10.0)));
        assert!(bars_face.tip.contains("fast.example") && bars_face.tip.contains("loss 0%"));

        let status_cfg = Settings { widgets: [("ping".into(), "status".into())].into_iter().collect(), ..cfg };
        let status = face("ping", &status_cfg, &snap(), &v, &Ctx::default());
        assert_eq!(status.parts, vec![Part::Status { lat: 0, loss: 0 }]);
        assert!(status.tip.contains("fast.example") && status.tip.contains("loss 0%"));
    }

    #[test]
    fn missing_data_reads_as_dash() {
        let (cfg, ctx) = (Settings::default(), Ctx::default());
        for m in ["batt", "gpu", "temp"] {
            let f = face(m, &cfg, &Snapshot::default(), &ping::View::default(), &ctx);
            assert!(f.parts.iter().any(|p| matches!(p, Part::Mini { value, .. } if value == "—")), "{m}: {:?}", f.parts);
        }
    }

    #[test]
    fn wifi_face_states() {
        use crate::wifi::Wifi;
        let (cfg, ctx) = (Settings::default(), Ctx::default());
        let value = |w: Option<Wifi>| {
            let s = Snapshot { wifi: w, ..Snapshot::default() };
            let f = face("wifi", &cfg, &s, &ping::View::default(), &ctx);
            let v = f.parts.iter().find_map(|p| match p {
                Part::Mini { value, .. } | Part::Value { text: value, .. } => Some(value.clone()),
                _ => None,
            });
            (v.unwrap_or_default(), f.parts.contains(&Part::Signal(0)))
        };
        assert_eq!(value(Some(Wifi { on: true, rssi: -50, ..Wifi::default() })), ("-50".to_string(), false));
        assert_eq!(value(Some(Wifi { on: true, ..Wifi::default() })), ("—".to_string(), true));
        assert_eq!(value(Some(Wifi::default())), ("Off".to_string(), true));
        assert_eq!(value(None), ("—".to_string(), true));
    }

    #[test]
    fn keep_awake_face_follows_the_session() {
        let (cfg, mut ctx) = (Settings::default(), Ctx::default());
        assert_eq!(face("awake", &cfg, &snap(), &view(None), &ctx).parts, vec![Part::Glyph { style: "cup".into(), open: false }]);
        ctx.awake = Some(None);
        assert_eq!(face("awake", &cfg, &snap(), &view(None), &ctx).parts.len(), 1);
        ctx.awake = Some(Some(3900));
        let f = face("awake", &cfg, &snap(), &view(None), &ctx);
        assert!(matches!(&f.parts[1], Part::Value { text, .. } if text == "1h05"), "{:?}", f.parts);
        assert_eq!((left_short(59), left_short(1500)), ("1m".to_string(), "25m".to_string()));
    }

    #[test]
    fn widget_styles_pick_the_parts() {
        let (mut cfg, ctx) = (Settings::default(), Ctx::default());
        cfg.widgets.insert("cpu".into(), "text".into());
        assert_eq!(face("cpu", &cfg, &snap(), &view(None), &ctx).parts.len(), 1);
        cfg.widgets.insert("cpu".into(), "ring".into());
        assert!(matches!(face("cpu", &cfg, &snap(), &view(None), &ctx).parts[0], Part::Ring(_)));
        cfg.widgets.insert("cpu".into(), "line".into());
        assert!(matches!(face("cpu", &cfg, &snap(), &view(None), &ctx).parts[1], Part::Line { .. }));
        // a style that needs history degrades to a capsule for a module without one
        cfg.widgets.insert("mem".into(), "line".into());
        assert!(matches!(face("mem", &cfg, &snap(), &view(None), &ctx).parts[1], Part::Capsule(_)));
        cfg.widgets.insert("disk".into(), "bars".into());
        assert!(matches!(face("disk", &cfg, &snap(), &view(None), &ctx).parts[1], Part::Capsule(_)));
        assert_eq!(style_of(&cfg, "batt"), "gauge");
        cfg.bar_text_only = true;
        assert_eq!(face("mem", &cfg, &snap(), &view(None), &ctx).parts.len(), 1);
    }

    #[test]
    fn new_modules_and_styles() {
        let mut cfg = Settings::default();
        let ctx = Ctx::default();
        cfg.widgets.insert("ping".into(), "status".into());
        let f = face("ping", &cfg, &snap(), &view(Some(14.0)), &ctx);
        assert!(matches!(f.parts[..], [Part::Status { lat: 0, .. }]), "{:?}", f.parts);
        assert!(matches!(face("ping", &cfg, &snap(), &view(Some(450.0)), &ctx).parts[0], Part::Status { lat: 3, .. }));
        assert!(matches!(face("ping", &cfg, &snap(), &view(None), &ctx).parts[0], Part::Status { lat: 5, .. }));
        cfg.widgets.insert("cpu".into(), "pie".into());
        assert!(matches!(face("cpu", &cfg, &snap(), &view(None), &ctx).parts[0], Part::Pie(_)));
        assert!(face("privacy", &cfg, &snap(), &view(None), &ctx).parts.is_empty(), "hidden while nothing records");
        let busy = Ctx { privacy: (true, true), ..Ctx::default() };
        assert!(matches!(&face("privacy", &cfg, &snap(), &view(None), &busy).parts[0], Part::Value { text, .. } if text == "● CAM · MIC"));
        assert!(matches!(face("sep:1", &cfg, &snap(), &view(None), &ctx).parts[0], Part::Rule(30)));
        // vpn: a tunnel on the route shows the exit country once known, OFF otherwise
        assert!(matches!(&face("vpn", &cfg, &snap(), &view(None), &ctx).parts[0], Part::Mini { value, .. } if value == "OFF"));
        let mut up = snap();
        up.vpn = Some(("utun4".into(), "100.64.0.2".into()));
        let geo = Ctx { vpn_geo: Some("Zurich, CH".into()), ..Ctx::default() };
        assert!(matches!(&face("vpn", &cfg, &up, &view(None), &geo).parts[0], Part::Mini { value, .. } if value == "CH"));
        assert!(face("vpn", &cfg, &up, &view(None), &ctx).tip.contains("utun4"));
        assert!(face("vpn", &cfg, &up, &view(None), &geo).tip.contains("Zurich, CH"));
        assert_eq!(country_code("Zurich, CH").as_deref(), Some("CH"));
        assert_eq!(country_code("ch").as_deref(), Some("CH"));
        assert_eq!(country_code("Tokyo, JP1"), None);
        for m in ["date", "today", "load"] {
            assert!(!face(m, &cfg, &snap(), &view(None), &ctx).parts.is_empty(), "{m}");
        }
    }

    /// Weather and Time Machine faces: honest when there is nothing to show, and never blank once a
    /// reading exists.
    #[test]
    fn an_icon_or_a_template_does_not_show_an_item_that_hides_itself() {
        let mut cfg = Settings::default();
        cfg.bar_icons.insert("privacy".into(), "video.fill".into());
        cfg.bar_templates.insert("hotspot".into(), "Phone {value}".into());
        let (s, v) = (snap(), view(None));
        assert!(face("privacy", &cfg, &s, &v, &Ctx::default()).parts.is_empty(), "no app uses the camera");
        assert!(face("hotspot", &cfg, &s, &v, &Ctx::default()).parts.is_empty(), "not on a hotspot");
        let ctx = Ctx { privacy: (true, false), ..Ctx::default() };
        assert_eq!(face("privacy", &cfg, &s, &v, &ctx).parts, vec![Part::Icon { text: "video.fill".into(), symbol: true }]);
    }

    #[test]
    fn weather_and_timemachine_faces() {
        let mut cfg = Settings::default();
        // No reading yet: a dash, never a made-up value, and the tip says what to do.
        let f = face("weather", &cfg, &snap(), &view(None), &Ctx::default());
        assert_eq!(f.parts, vec![mini("WX", "—", "100°F Overcast")]);
        assert!(f.tip.contains("location"), "{}", f.tip);
        cfg.weather.location = "Oslo".into();
        let f = face("weather", &cfg, &snap(), &view(None), &Ctx::default());
        assert!(!f.tip.contains("location"), "a location is set, the reading is just not there yet: {}", f.tip);

        let reading = weather::Reading {
            place: "Berlin, DE".into(),
            time: "2026-12-17T20:15".into(),
            temp_c: 7.9,
            apparent_c: 5.6,
            code: 3,
            condition: "Overcast".into(),
            precip_mm: 0.0,
            high_c: 8.4,
            low_c: 5.9,
            hourly: Vec::new(),
            fetched: 1_765_000_000,
        };
        cfg.weather.unit = "F".into();
        let ctx = Ctx { weather: Some(reading.clone()), ..Ctx::default() };
        let f = face("weather", &cfg, &snap(), &view(None), &ctx);
        assert_eq!(f.parts, vec![mini("WX", "46°F Overcast", "100°F Overcast")]);
        assert!(f.tip.contains("Berlin, DE") && f.tip.contains("Overcast"));
        // Just below zero is 0°, not -0°.
        cfg.weather.unit = "C".into();
        let cold = Ctx { weather: Some(weather::Reading { temp_c: -0.4, ..reading.clone() }), ..Ctx::default() };
        assert_eq!(face("weather", &cfg, &snap(), &view(None), &cold).parts, vec![mini("WX", "0°C Overcast", "100°F Overcast")]);
        cfg.weather.unit = "F".into();

        // Air quality on adds its AQI as a second part; the temperature face is unchanged.
        cfg.weather.air_quality = true;
        let ctx = Ctx {
            weather: Some(reading),
            air: Some(weather::AirQuality {
                aqi: 56,
                pm2_5: 16.6,
                pm10: 21.1,
                band: "Moderate",
                time: "2026-12-17T20:00".into(),
                fetched: 1_765_000_000,
            }),
            ..Ctx::default()
        };
        let f = face("weather", &cfg, &snap(), &view(None), &ctx);
        assert_eq!(f.parts, vec![mini("WX", "46°F Overcast", "100°F Overcast"), mini("AQI", "56", "300")]);
        assert!(f.tip.contains("Moderate"));

        // Time Machine running shows the live percent; with no destinations it says Off; a stale
        // backup warns but still names the age.
        let running = timemachine::Reading { running: true, percent: Some(42.0), ..Default::default() };
        let f = face("timemachine", &cfg, &snap(), &view(None), &Ctx { tm: Some(running), ..Ctx::default() });
        assert_eq!(f.parts, vec![mini("TM", "42%", "100%")]);
        let off = timemachine::Reading { off: true, ..Default::default() };
        let f = face("timemachine", &cfg, &snap(), &view(None), &Ctx { tm: Some(off), ..Ctx::default() });
        assert_eq!(f.parts, vec![mini("TM", "Off", "")]);
        let now = crate::history::unix_now();
        let stale = timemachine::Reading { last: Some(now - 100 * 3600), ..Default::default() };
        let f = face("timemachine", &cfg, &snap(), &view(None), &Ctx { tm: Some(stale), ..Ctx::default() });
        assert_eq!(f.parts, vec![mini("TM", "⚠ 4d", "999d")]);
    }

    #[test]
    fn timer_clock_and_chevron_faces() {
        let cfg = Settings::default();
        let ctx = Ctx { timer: Some((125, 300)), clock: ("BERLIN".into(), "09:41".into()), ..Ctx::default() };
        assert_eq!(face("timer", &cfg, &snap(), &view(None), &ctx).parts[1], mini("TIMER", "2:05", "23:59:59"));
        assert_eq!(face("clock", &cfg, &snap(), &view(None), &ctx).parts[0], mini("BERLIN", "09:41", "12:00 PM"));
        assert_eq!(face("timer", &cfg, &snap(), &view(None), &Ctx::default()).parts[1], mini("TIMER", "—", "23:59:59"));
        let c = Settings { clocks: vec!["Europe/Berlin".into()], ..Settings::default() };
        let (label, time) = clock(&c);
        assert_eq!((label.as_str(), time.len()), ("BERLIN", 5));
        assert_eq!(face(CHEVRON, &cfg, &snap(), &view(None), &ctx).parts, vec![Part::Glyph { style: "chevron".into(), open: false }]);
    }

    #[test]
    fn every_item_keeps_one_width() {
        use chrono::TimeZone;
        let (cfg, s) = (Settings::default(), snap());
        let w = |f: Face| widget::compose(&f.parts).w;
        // 12-hour clock: the period tells 09:41 from 21:41, and the reserve fits 12:00 PM
        let utc = |h| chrono::Utc.with_ymd_and_hms(2026, 1, 1, h, 41, 0).unwrap();
        assert_eq!((clock_text(utc(9), true).as_str(), clock_text(utc(21), true).as_str()), ("9:41 AM", "9:41 PM"));
        assert_eq!(clock_text(utc(21), false), "21:41");
        let clock_at = |t: &str| Ctx { clock: ("BERLIN".into(), t.into()), ..Ctx::default() };
        assert_eq!(
            w(face("clock", &cfg, &s, &view(None), &clock_at("9:41 AM"))),
            w(face("clock", &cfg, &s, &view(None), &clock_at("12:00 PM")))
        );
        // timer: 25 minutes and two hours share one width
        let timer_at = |secs| Ctx { timer: Some((secs, secs)), ..Ctx::default() };
        assert_eq!(w(face("timer", &cfg, &s, &view(None), &timer_at(1500))), w(face("timer", &cfg, &s, &view(None), &timer_at(7200))));
        // keep-awake: 10 h and 24 h share one width
        let awake_at = |secs| Ctx { awake: Some(Some(secs)), ..Ctx::default() };
        assert_eq!(w(face("awake", &cfg, &s, &view(None), &awake_at(36_000))), w(face("awake", &cfg, &s, &view(None), &awake_at(86_400))));
        // VPN: OFF and a two-letter exit code share one width
        let on = Snapshot { vpn: Some(("utun4".into(), "10.8.0.2".into())), ..snap() };
        let ctx_ch = Ctx { vpn_geo: Some("Zurich, CH".into()), ..Ctx::default() };
        assert_eq!(w(face("vpn", &cfg, &on, &view(None), &ctx_ch)), w(face("vpn", &cfg, &snap(), &view(None), &Ctx::default())));
    }

    #[test]
    fn single_item_skips_an_idle_privacy_face() {
        let cfg = Settings { bar: vec!["cpu".into(), "privacy".into(), "mem".into()], ..Settings::default() };
        let (s, v, ctx) = (snap(), view(None), Ctx::default());
        let f = combined(&cfg, &s, &v, &ctx);
        assert_eq!(f.parts.iter().filter(|p| **p == Part::Separator).count(), 1);
        assert_eq!(f.tip, [face("cpu", &cfg, &s, &v, &ctx).tip, face("mem", &cfg, &s, &v, &ctx).tip].join(" · "));
    }

    #[test]
    fn single_item_joins_modules() {
        let (cfg, ctx) = (Settings::default(), Ctx::default());
        let f = combined(&cfg, &snap(), &view(Some(14.2)), &ctx);
        assert_eq!(f.parts.iter().filter(|p| **p == Part::Separator).count(), 2);
        assert!(f.tip.contains("CPU 12%") && f.tip.contains("Ping 14ms"));
        let empty = Settings { bar: vec![], ..Settings::default() };
        assert!(!combined(&empty, &snap(), &view(None), &ctx).parts.is_empty());
    }

    #[test]
    fn item_layout_by_mode() {
        let mut cfg = Settings::default();
        cfg.hide.enabled = false;
        assert_eq!(item_modules(&cfg), vec!["cpu", "mem", "ping", "hotspot"]);
        cfg.bar_mode = "single".into();
        assert_eq!(item_modules(&cfg), vec![MAIN]);
        cfg.bar_mode = "items".into();
        cfg.bar.clear();
        assert_eq!(item_modules(&cfg), vec![MAIN]);
    }

    #[test]
    fn single_item_keeps_the_listed_order_of_extras() {
        let mut cfg = Settings { bar_mode: "single".into(), ..Settings::default() };
        cfg.hide.enabled = false;
        cfg.bar = ["sep:1", "cpu", "app:com.apple.Safari", "mem", "sep:2"].map(String::from).to_vec();
        assert_eq!(item_modules(&cfg), ["sep:1", MAIN, "app:com.apple.Safari", "sep:2"]);
        cfg.bar = ["cpu", "sep:1", "mem"].map(String::from).to_vec();
        assert_eq!(item_modules(&cfg), [MAIN, "sep:1"], "the combined item takes the first stat module's place");
        cfg.bar = ["sep:1"].map(String::from).to_vec();
        assert_eq!(item_modules(&cfg), [MAIN, "sep:1"], "no stat module listed: the combined item leads");
        cfg.bar_mode = "items".into();
        cfg.bar = ["cpu", "sep:1", "mem"].map(String::from).to_vec();
        assert_eq!(item_modules(&cfg), ["cpu", "sep:1", "mem"], "items mode follows the list exactly");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn paused_marks_measurements_only() {
        assert!(paused_item("cpu") && paused_item(MAIN) && paused_item("ping"));
        assert!(!paused_item(CHEVRON) && !paused_item("sep:1") && !paused_item("app:x") && !paused_item("clock"));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn date_follows_the_locale_order() {
        use chrono::TimeZone;
        let sep30 = chrono::Local.with_ymd_and_hms(2026, 9, 30, 12, 0, 0).single().unwrap();
        assert_eq!(ns_month_day(sep30.timestamp() as f64, Some("en_US_POSIX")).as_deref(), Some("Sep 30"));
        // German puts the day first: the layout follows the locale, not the English one.
        assert_eq!(ns_month_day(sep30.timestamp() as f64, Some("de_DE")).as_deref(), Some("30. Sept."));
        assert!(date_reserve().chars().count() >= "Sep 30".len());
    }

    #[test]
    fn the_label_of_a_linux_tray_reads_like_the_bar() {
        let value = |text: &str| Part::Value { text: text.into(), reserve: "".into() };
        let parts = [
            Part::Mini { label: "CPU".into(), value: "12%".into(), reserve: "100%".into() },
            Part::Capsule(0.12),
            Part::Separator,
            Part::Rows { up: "3K".into(), down: "1.2M".into() },
            Part::Separator,
            value("14 ms"),
        ];
        assert_eq!(label_text(&parts), "CPU 12%  ↓1.2M ↑3K  14 ms");
        assert_eq!(label_text(&[Part::Glyph { style: "dots".into(), open: false }]), "");
    }

    #[test]
    fn tooltips_follow_state_at_once_and_numbers_stay_throttled() {
        let young = Duration::from_secs(1);
        assert!(!tip_due("Ping 14ms · loss 0%", "Ping 15ms · loss 0%", young), "a number change waits");
        assert!(tip_due("Ping 14ms · loss 0%", "Ping 15ms · loss 0%", TIP_EVERY), "and goes out after the limit");
        assert!(tip_due("Ping 14ms", "Ping offline", young), "offline is a state change");
        assert!(tip_due("Battery 80%", "Battery 80%, charging", young), "so is charging");
        assert!(!tip_due("CPU 12%", "CPU 12%", TIP_EVERY), "nothing to write");
    }

    #[test]
    fn ping_loss_joins_the_value_when_asked() {
        let (cfg, ctx) = (Settings { ping_loss_in_bar: true, ..Settings::default() }, Ctx::default());
        let probes = |last: Option<f32>, loss: f32| ping::View {
            targets: vec![ping::Summary { host: "1.1.1.1".into(), last, loss, samples: 50, hist: vec![last], ..Default::default() }],
            ..Default::default()
        };
        assert_eq!(face("ping", &cfg, &snap(), &probes(Some(14.2), 0.0), &ctx).parts[0], mini("PING", "14ms", "99ms 100%"));
        assert_eq!(face("ping", &cfg, &snap(), &probes(Some(14.2), 3.0), &ctx).parts[0], mini("PING", "14ms 3%", "99ms 100%"));
        assert_eq!(face("ping", &cfg, &snap(), &probes(None, 100.0), &ctx).parts[0], mini("OFFLINE", "— 100%", "99ms 100%"));
        assert_eq!(face("ping", &Settings::default(), &snap(), &probes(Some(14.2), 3.0), &ctx).parts[0], mini("PING", "14ms", "99ms"));
        // A slow reply in the history keeps a third digit reserved, so 95 ms and 223 ms share a width.
        let wavering = |last: f32| ping::View {
            targets: vec![ping::Summary {
                host: "1.1.1.1".into(),
                last: Some(last),
                samples: 50,
                hist: vec![Some(223.0), None, Some(last)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let def = Settings::default();
        assert_eq!(face("ping", &def, &snap(), &wavering(95.0), &ctx).parts[0], mini("PING", "95ms", "999ms"));
        assert_eq!(face("ping", &cfg, &snap(), &wavering(95.0), &ctx).parts[0], mini("PING", "95ms", "999ms 100%"));
        if cfg!(target_os = "macos") {
            assert_eq!(
                widget::compose(&face("ping", &def, &snap(), &wavering(95.0), &ctx).parts).w,
                widget::compose(&face("ping", &def, &snap(), &wavering(223.0), &ctx).parts).w
            );
        }
    }

    #[test]
    fn percentages_keep_their_sign_at_100() {
        let (cfg, ctx) = (Settings::default(), Ctx::default());
        let at = |cpu: f32| face("cpu", &cfg, &Snapshot { cpu, ..snap() }, &view(None), &ctx);
        assert_eq!(at(99.4).parts[0], mini("CPU", "99%", "99%"));
        assert_eq!(at(99.6).parts[0], mini("CPU", "100%", "100%"), "a 100 % reading reserves its third digit");
        assert_eq!(at(100.0).parts[0], mini("CPU", "100%", "100%"));
        let recent = |cpu: f32| face("cpu", &cfg, &Snapshot { cpu, cpu_hist: Arc::from([100.0, cpu]), ..snap() }, &view(None), &ctx);
        assert_eq!(recent(97.0).parts[0], mini("CPU", "97%", "100%"), "and keeps it while 100 % is in the history");
        // Text is only measured on macOS; elsewhere every width is 0.
        if cfg!(target_os = "macos") {
            assert_eq!(widget::compose(&at(4.0).parts).w, widget::compose(&at(99.4).parts).w, "one and two digits share a width");
            assert!(widget::compose(&at(42.0).parts).w < widget::compose(&at(100.0).parts).w, "no blank digit after a usual reading");
        }
    }

    #[test]
    fn gauges_read_their_full_scale() {
        assert_eq!(gauge(150.0, 150), 1.0);
        assert_eq!(gauge(300.0, 600), 0.5);
        assert!(gauge(20.0, 0).is_finite(), "a zero scale is never a division by zero");
        let watts = Snapshot { sensors: Some(crate::stats::Sensors { system_w: Some(300.0), ..Default::default() }), ..snap() };
        let ctx = Ctx::default();
        let cfg = |full: u32| Settings {
            widgets: [("power".into(), "gauge".into())].into_iter().collect(),
            power_full_w: full,
            ..Settings::default()
        };
        assert_eq!(face("power", &cfg(600), &watts, &view(None), &ctx).parts[1], Part::Capsule(0.5));
        let full = face("power", &cfg(150), &watts, &view(None), &ctx);
        assert_eq!(full.parts[1], Part::Capsule(1.0), "above the scale clamps at a full gauge");
        assert!(matches!(&full.parts[0], Part::Mini { value, .. } if value == "300W"), "the number keeps its true value");
        assert!(full.tip.contains("150 W"), "the tooltip states the scale");
    }

    #[test]
    fn template_reserve_fixes_the_width() {
        let mut cfg = Settings::default();
        cfg.bar_templates.insert("cpu".into(), "{pct}% | 100%".into());
        let at = |cfg: &Settings, cpu: f32| face("cpu", cfg, &Snapshot { cpu, ..snap() }, &view(None), &Ctx::default());
        assert_eq!(at(&cfg, 9.0).parts, vec![Part::Value { text: "9%".into(), reserve: "100%".into() }], "the reserve is never drawn");
        assert_eq!(widget::compose(&at(&cfg, 9.0).parts).w, widget::compose(&at(&cfg, 100.0).parts).w);
        cfg.bar_templates.insert("cpu".into(), "{pct}%".into());
        assert_eq!(
            at(&cfg, 9.0).parts,
            vec![Part::Value { text: "9%".into(), reserve: "".into() }],
            "without one, the text sets the width"
        );
    }

    #[test]
    fn bar_history_sets_the_columns() {
        let mut cfg = Settings::default();
        assert!(matches!(face("cpu", &cfg, &snap(), &view(None), &Ctx::default()).parts[1], Part::Bars { cols: 12, .. }));
        cfg.bar_history.insert("cpu".into(), 24);
        assert!(matches!(face("cpu", &cfg, &snap(), &view(None), &Ctx::default()).parts[1], Part::Bars { cols: 24, .. }));
    }

    #[test]
    fn an_idle_item_leaves_the_bar_only_when_you_want_it_to() {
        let (snap, view, ctx) = (Snapshot::default(), ping::View::default(), Ctx::default());
        let mut cfg = Settings::default();
        for m in crate::settings::ONLY_ACTIVE {
            assert!(!face(m, &cfg, &snap, &view, &ctx).parts.is_empty(), "{m} shows by default");
        }
        cfg.bar_only_active = crate::settings::ONLY_ACTIVE.map(String::from).to_vec();
        for m in crate::settings::ONLY_ACTIVE {
            assert!(face(m, &cfg, &snap, &view, &ctx).parts.is_empty(), "{m} has nothing to say");
        }
        let busy = Ctx { timer: Some((60, 120)), awake: Some(None), ..Ctx::default() };
        assert!(!face("timer", &cfg, &snap, &view, &busy).parts.is_empty());
        assert!(!face("awake", &cfg, &snap, &view, &busy).parts.is_empty());
        assert!(!face("cpu", &cfg, &snap, &view, &ctx).parts.is_empty(), "the others stay");
    }

    #[test]
    fn the_media_item_has_three_buttons() {
        assert_eq!([0.1, 0.5, 0.9].map(media_button), ["previous", "playpause", "next"]);
        for m in SIMPLE_EXTRAS {
            assert!(is_extra(m) && crate::settings::valid_module(m));
            let f = face(m, &Settings::default(), &Snapshot::default(), &ping::View::default(), &Ctx::default());
            assert!(!f.parts.is_empty() && !f.tip.is_empty(), "{m}");
        }
    }

    #[test]
    fn chevron_double_click() {
        let (t, within) = (Instant::now(), Duration::from_millis(400));
        assert!(!double_click(None, t, within), "first click");
        assert!(double_click(Some(t), t + Duration::from_millis(300), within));
        assert!(!double_click(Some(t), t + Duration::from_millis(500), within), "two single clicks");
        assert!(double_click_time() >= Duration::from_millis(150));
    }

    #[test]
    fn each_display_shows_its_own_items() {
        let mut cfg = Settings { bar: ["cpu", "mem", "ping"].map(String::from).to_vec(), ..Settings::default() };
        cfg.hide.enabled = false;
        cfg.bar_displays.insert("Built-in Retina Display".into(), ["cpu", "mem"].map(String::from).to_vec());
        cfg.bar_displays.insert("DELL U2720Q".into(), vec![]);
        assert_eq!(display_bar(&cfg, "Built-in Retina Display").to_vec(), ["cpu", "mem"]);
        assert!(display_bar(&cfg, "DELL U2720Q").is_empty(), "an empty list means no stat items");
        // A display that is not named (a new screen) follows the global `bar`.
        assert_eq!(display_bar(&cfg, "Some New Monitor").to_vec(), ["cpu", "mem", "ping"]);
        assert_eq!(display_bar(&Settings::default(), "Anything").to_vec(), ["cpu", "mem", "ping", "hotspot"]);
        // The item layout is built from the display's list, so `item_modules` agrees.
        let per = Settings { bar: display_bar(&cfg, "Built-in Retina Display").to_vec(), ..cfg.clone() };
        assert_eq!(item_modules(&per), ["cpu", "mem"]);
    }

    #[test]
    fn overflow_priority_reorders_without_losing_modules() {
        let mods = ["cpu", "net", "batt"].map(String::from).to_vec();
        // The ranked modules move to the end (rightmost, where macOS drops last), highest last of
        // all; the unnamed ones stay at the front, keeping their listed order, and are dropped first.
        assert_eq!(by_priority(&mods, &["batt".into(), "cpu".into()]), ["net", "cpu", "batt"]);
        // No priority at all leaves the order untouched.
        assert_eq!(by_priority(&mods, &[]), mods);
        // A rank that is not in the bar is ignored, and every module survives.
        assert_eq!(by_priority(&mods, &["ghost".into(), "net".into()]), ["cpu", "batt", "net"]);
    }

    #[test]
    fn fit_keeps_the_right_end_and_drops_the_leftmost() {
        let widths = [40.0; 10];
        assert_eq!(count_that_fits(&widths, 400.0), 10, "everything fits");
        assert_eq!(count_that_fits(&widths, 120.0), 3, "120 / 40 = 3; the leftmost are dropped");
        assert_eq!(count_that_fits(&widths, 39.0), 0, "a single item wider than the bar fits none");
        assert_eq!(count_that_fits(&[], 100.0), 0, "no items, nothing to fit");
        // The rightmost item is counted first, so a too-wide one blocks the rest instead of skipping.
        assert_eq!(count_that_fits(&[10.0, 10.0, 1000.0], 50.0), 0);
    }

    #[test]
    fn a_narrow_notched_bar_truncates_the_extra_modules() {
        // A 14" laptop bar is ~1512 points; 27 modules at a conservative 40 pt each cannot fit the
        // ~65% share left after the app menu and system items.
        let widths = [40.0; 27];
        let usable = 1512.0 * (1.0 - SYSTEM_BAR_SHARE);
        let fits = count_that_fits(&widths, usable);
        assert_eq!(fits, 24, "{usable} / 40 fits 24");
        assert!(widths.len() - fits > 0, "the rest are what macOS leaves off the bar");
    }

    #[test]
    fn fit_json_names_every_item_and_echoes_the_unplaced_ones() {
        let cfg = Settings { bar: vec!["cpu".into(), "mem".into()], ..Settings::default() };
        let v = fit_json(&cfg, 1000.0, &["mem".to_string()]);
        let items = v["items"].as_array().unwrap();
        assert_eq!(items.len(), item_modules(&cfg).len(), "one entry per item");
        assert_eq!(v["screen_width"], 1000.0);
        assert_eq!(v["unplaced"], serde_json::json!(["mem"]));
        assert!(items.iter().any(|i| i["module"] == "mem" && i["unplaced"] == true), "{v}");
        assert!(items.iter().all(|i| i["width_px"].as_f64().is_some_and(|w| w > 0.0 || !cfg!(target_os = "macos"))), "{v}");
    }

    #[test]
    fn only_items_that_open_the_dashboard_start_it_early() {
        for m in ["cpu", "mem", "batt", MAIN] {
            assert!(opens_dashboard(m), "{m}");
        }
        for m in [CHEVRON, "awake", "media", "notifications", "lock", "app:com.example.a", "sc:Focus", "sep:1"] {
            assert!(!opens_dashboard(m), "{m} acts on its own");
        }
    }
}
