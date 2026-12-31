// Demo backend for previewing the UI in a plain browser: open index.html#mock (popover; also
// #mock-net, #mock-proc, #mock-tools) or #mock-settings / #mock-welcome. Never active inside the
// app (window.__TAURI__ exists there).
(() => {
  if (window.__TAURI__ || !location.hash.startsWith("#mock")) return;
  // Same shims as app.js: macOS 12.0–12.2 has WebKit 15.0–15.3, without `Array.prototype.at` or
  // `structuredClone` (both 15.4). The website's live demo runs this file in the reader's browser.
  const at = (list, i) => (list == null ? undefined : list[i < 0 ? list.length + i : i]);
  const clone = (v) => (typeof structuredClone === "function" ? structuredClone(v) : JSON.parse(JSON.stringify(v)));
  const h = location.hash.slice(6);
  window.__VIEW = h === "settings" || h === "welcome" ? "settings" : "popover";
  if (h === "welcome") window.__WELCOME = true;
  if (h.startsWith("focus-")) window.__FOCUS = h.slice(6);
  // Browser demo framing (html.mock in style.css): the dashboard is a 440-wide menu bar popover and
  // Settings a 900-wide window, so a plain browser tab shows them at those sizes, centred, instead of
  // stretching the layout across the whole page. Automated browser checks keep the unframed layout.
  const framed = !navigator.webdriver;
  // Embedded in a page (the website's demos), the iframe is the window: fill it instead of
  // floating a 440-wide popover in the middle of it.
  const embedded = window.top !== window;
  if (framed && !embedded) {
    document.documentElement.classList.add("mock");
    if (window.__VIEW === "settings") document.documentElement.classList.add("mock-settings");
  }
  // The real app opens Settings as its own window: in a browser demo, switch the view instead.
  const go = (hash, section) => {
    if (!framed) return;
    try { if (section) sessionStorage.setItem("bw-section", section); sessionStorage.setItem("bw-from-dash", "1"); } catch (_) { /* private mode */ }
    location.hash = hash; location.reload();
  };
  if (["net", "proc", "tools", "dvr", "plugins"].includes(h)) window.__TAB = h;
  const T0 = Math.floor(Date.now() / 1000);
  // Nineteen days into a month of the plan: 42.1 GB gone, twelve days to go.
  const mockPlan = () => {
    const p = settings.data_plan, day = (n) => new Date(Date.now() + n * 864e5).toLocaleDateString("sv"), used = 42.1 * GB, limit = p.gb * GB;
    return p.gb ? { used, limit, from: day(-19), resets: day(12), days_left: 12, since: null, pace: 68.7 * GB, only_metered: p.only_metered, level: used >= limit ? 100 : used >= limit * 0.8 ? 80 : 0 } : null;
  };
  let t = 0, cpu = 22, down = 4e5, up = 6e4;
  const H = { cpu: [], mem: [], gpu: [], down: [], up: [], p1: [], p2: [] };
  const push = (a, v) => { a.push(v); if (a.length > 90) a.shift(); };
  const walk = (v, lo, hi, s) => Math.min(hi, Math.max(lo, v + (Math.random() - 0.5) * s));
  for (let i = 0; i < 90; i++) tick();
  function tick() {
    t++; cpu = walk(cpu, 3, 95, 18); down = walk(down, 0, 9e6, 1.6e6); up = walk(up, 0, 1.4e6, 3e5);
    push(H.cpu, cpu); push(H.mem, walk(at(H.mem, -1) ?? 58, 50, 70, 2)); push(H.gpu, walk(at(H.gpu, -1) ?? 12, 0, 60, 14));
    push(H.down, down); push(H.up, up);
    push(H.p1, t % 29 === 0 ? null : walk(at(H.p1, -1) ?? 14, 9, 40, 6)); push(H.p2, walk(at(H.p2, -1) ?? 18, 12, 60, 8));
  }
  setInterval(tick, 1000);
  const sum = (host, hist) => { const ok = hist.filter(v => v != null);
    return { host, last: at(hist, -1), min: Math.min(...ok), avg: ok.reduce((a, b) => a + b, 0) / ok.length, max: Math.max(...ok),
      jitter: 2.4, loss: 100 * (hist.length - ok.length) / hist.length, samples: hist.length, hist: [...hist] }; };
  const GB = 1073741824;
  // Two demo plugins so the Settings cards and the optional dashboard surfaces have something to show.
  // Kiosk can Open and Guide; Humanizer only Guides (no `open`, no linked dropdown row).
  const pluginList = [
    { id: "kiosk", name: "Kiosk", enabled: true, refreshSeconds: 60, timeoutSeconds: 5, render: "menu-bar", description: "Shows the kiosk's state without opening it.", guide: "https://example.com/kiosk/readme", open: "https://example.com/kiosk", openTarget: "https://example.com/kiosk", permissions: { network: false }, envKeys: [], cacheBytes: 0 },
    { id: "humanizer", name: "Humanizer", enabled: true, refreshSeconds: 30, timeoutSeconds: 5, render: "dashboard", description: "Rewrites a draft so it sounds like you.", guide: "https://example.com/humanizer", permissions: { network: false }, envKeys: ["HUMANIZER_TONE", "HUMANIZER_KEY"], envSaved: ["HUMANIZER_TONE", "HUMANIZER_KEY"], plainSettings: ["HUMANIZER_TONE"], settingInfo: { HUMANIZER_TONE: { label: "Tone", hint: "plain, friendly or formal" } }, settings: { HUMANIZER_TONE: "plain" }, updateAvailable: true, newPermissions: ["network"], items: [{ key: "draft", title: "Draft · 41 words shorter", options: {} }, { key: "tone", title: "Tone · friendly, plain", options: { color: "red" } }, { key: "done", title: "Refreshed 12 s ago", options: {} }], cacheBytes: 48200 },
  ];
  // Every setting the app sends is here: the settings page may rely on all of them.
  let settings = { bar: ["cpu", "mem", "ping"], bar_mode: "items", tray_number: "", bar_labels: true, bar_interval_s: 2, widgets: { cpu: "line" }, ping_hosts: ["https://1.1.1.1/", "https://8.8.8.8/"], ping_interval_s: 2,
    ping_warn_ms: 200, loss_window: 50, loss_mode: "passive", active_interval_s: 30, active_burst: 5, dns_probe: true, captive_check: true, dns_auto_revert: false, public_ip: false,
    battery_interval_s: 0, bar_text_only: false, hotkeys: {}, menu_hide: [], menu_order: [], bar_only_active: [], update_beta: false, loss_warn_pct: 3, loss_bad_pct: 10, sep_opacity: 30, clock_12h: false, timer_sound: true, ui_keep_s: 5, update_check: true, lid: { action: "poweroff", delay_s: 1, when: "any", ignore_external: false, notify: false, dry_run: false, arm_at_launch: false, arm_at_time: false, arm_time: 1320, disarm_at_time: false, disarm_time: 420, armed: false, hook_enabled: false, hook: "", hook_timeout_s: 5, cancel_on_open: true, sound: false, page_enabled: false, page_url: "", page_secs: 25 }, paused: false, dock_icon: false, material: "solid", awake: { net_kbps: 0, external_display: false, bluetooth_devices: [], fullscreen: false, agents: false, agent_names: ["claude", "codex", "gemini"], agent_idle_min: 2, agent_end_action: "none", agent_lid: false, extend_minutes: 30, backup: false, display: true, notify: true, start_at_launch: false, low_battery: 15, on_power: false, apps: ["Xcode"], wifi: [], battery_above: 0, cpu_above: 0, lid: false, default_minutes: 0, end_action: "none", timer: false, max_temp_c: 0, calls: false, audio: false, schedule: false, schedule_days: [0, 1, 2, 3, 4], schedule_from: 540, schedule_to: 1020 }, clocks: ["America/New_York", "Europe/Berlin", "Asia/Tokyo"],
    alerts: { enabled: false, cpu_pct: 90, cpu_secs: 30, mem_critical: true, disk_free_pct: 10, battery_low: 20, battery_full: false, temp_c: 95, ping_ms: 0, loss_pct: 20, outage: true, captive: true, cooldown_min: 10, restart_days: 0, quiet_from: 0, quiet_to: 0, data_gb: 0, swap_gb: 0, battery_charged: 0, wifi_change: false, vpn: false, thermal: true, break_min: 0, battery_high_days: 0, battery_calibration_days: 0, charger_short: false, fan_stall_c: 90, bluetooth_low: false, bluetooth_low_pct: 15, rule_cooldown: {}, mode_groups: { battery_saver: ["battery"], cooldown: ["battery", "thermal"], gaming: ["battery", "thermal"], meeting: [], work: ["battery", "network", "other", "thermal"] }, webhook_url: "", weekly_summary: false, weekly_day: 0, weekly_hour: 9, weekly_sent: "" },
    powerbank: { min_battery: 15, max_temp_c: 85, screen_off: true, slow_updates: true, low_power: true, notify: true },
    schedule: { enabled: false, at: 1380, action: "poweroff", repeat: "daily", warn_s: 60, notify: true, dry_run: false },
    hide: { enabled: true, auto_rehide_s: 10, visible: ["com.apple.Safari"], hidden: ["com.getdropbox.dropbox"], show_new: true, always_hidden: ["com.spotify.client"], system_items: [0, 1, 3, 4, 5, 6, 7], system_always_hidden: [8], hover: false, hover_delay_ms: 300, middle_click: true, empty_click: false, empty_right_click: false, hover_width: 45, meeting_visible: [], click_away: true, chevron: true, chevron_style: "chevron", reveal_as: "bar", chevron_right: false, middle_click_all: false, empty_double: false, clock_click: false, when_battery: "", when_wifi: "", show_on: [], live_activities: true, icon_names: {}, icon_keys: {}, icon_when: {} },
    tint: { style: "off", color: "#0a84ff", color2: "#bf5af2", opacity: 25, line: false, trouble: false },
    dvr_enabled: false, dvr_keep_days: 2, agent_history: false, leak_hours: 6, net_apps_history: false, mode_auto: { meeting: false, battery: false, thermal: false }, mode_when: [], layouts: { folders: [], snapshots: {}, internal: "", external: "", auto: [] }, theme_install: null, profiles: { auto: false }, rules_allow_commands: false, timeline_enabled: false, bar_displays: {}, hot_pack_hold: false, full_by: "",
    vpn_geo: true, paused_until: 0, net_apps: true, mcp_writes: false, bar_templates: {}, bar_thresholds: false, alert_sounds: {}, metered_wifi: [], data_plan: { gb: 0, reset_day: 1, only_metered: false }, app_quotas_mb: {}, charge_smart: false, charge_full_by: 420, charge_hot_pause: true, charge_limit: 0,
    battery: { power_log: false, eol_pct: 80, graph_minutes: 720 }, screenshot_clipboard: false, speed_every_h: 0, dns_custom: "", plan_down_mbps: 0, plan_up_mbps: 0, ptr_lookups: false, schema: 0, ping_loss_in_bar: false, power_full_w: 150, temp_full_c: 110, bar_history: {}, slow_probes_on_battery: true,
    insights: { enabled: true, disk_forecast: true, smart: true, thermal_history: true, memory_leaks: true, crash_digest: true, ports: true, forecast_days: 30, crash_days: 7, leak_floor_mb: 200 },
    weather: { location: "Berlin", unit: "C", refresh_min: 15, air_quality: true, air_refresh_min: 30 }, timemachine: { stale_hours: 24 },
    countdowns: [{ label: "Trip", date: "2027-03-01" }], bar_icons: {}, bar_overflow: false, bar_priority: [],
    clipboard_enabled: false, clipboard_clear_on_quit: true, clipboard_remember_n: 100, bt_device: "", bt_interval_s: 60, audio_interval_s: 5,
    webhooks: [{ url: "https://example.com/hook", enabled: true, secret: "", events: [] }],
    // The dashboard switches are settings; in the demo, a test can preset them through the old
    // web-storage keys (the mock keeps the two in step, see settings_set).
    plugins_ov: localStorage.getItem("bw-ov-plugins") === "1", plugins_tools: localStorage.getItem("bw-tools-plugins") === "1" };
  const defaultSettings = clone(settings);
  let awake = false, powerbank = false, timer = null, layoutPick = "", hideMode = "all", iconOrder = ["com.tailscale.ipn.macos", "com.apple.Safari", "sys:6", "sys:2"], pomodoro = null, search = "slack", modeName = "";
  let mockClip = [{ text: "https://example.com/some/long/link", at: Math.floor(Date.now() / 1000) - 90, pinned: false }, { text: "ssh deploy@example.com", at: Math.floor(Date.now() / 1000) - 600, pinned: true }];
  let mockNote = "Cellar keys are in the blue tin.";
  const mockAudio = { available: true, name: "MacBook Pro Speakers", volume: 42, muted: false, devices: ["MacBook Pro Speakers", "AirPods Pro"] };
  const toggles = { dark_mode: false, desktop_icons: true, hidden_files: false };
  const charge = { supported: true, limit: 80, limits: [80, 85, 90, 95, 100] };
  const lid = { supported: true, helper: false, armed: false, armed_left: null, pending_left: null, skip_next: false, auto_arm: false, auto_at: null, auto_off_at: null, action: "power off", log: ["14:02:11  armed: closing the lid will power off", "14:05:40  lid closed: ignored, an external display is connected"] };
  // The daily times follow the settings, as the tray process does.
  const lidStatus = () => {
    const hhmm = (m) => String(Math.floor((m || 0) / 60) % 24).padStart(2, "0") + ":" + String((m || 0) % 60).padStart(2, "0"), l = settings.lid;
    return { ...lid, auto_arm: l.arm_at_launch && lid.helper, auto_at: l.arm_at_time && lid.helper ? hhmm(l.arm_time) : null, auto_off_at: l.disarm_at_time ? hhmm(l.disarm_time) : null };
  };
  // Rules engine (#287): a couple of seeded rules so the page renders, with real toggle/delete/add.
  let ruleSeq = 2;
  const mockRules = [
    { id: "r1", name: "CPU maxed", enabled: true, metric: "cpu", cmp: ">", value: 90, hold_s: 60, action: "notify", arg: "", allow_command: false, days: [], from_min: 0, to_min: 0, on_ac: null, ssid: "", external_display: null },
    { id: "r2", name: "Back up at 20%", enabled: false, metric: "battery", cmp: "<", value: 20, hold_s: 0, action: "command", arg: "shortcuts run backup", allow_command: false, days: [], from_min: 0, to_min: 0, on_ac: false, ssid: "Office", external_display: null },
  ];
  const mockTemplates = [
    { name: "At the office: battery below 30%", metric: "battery", cmp: "<", value: 30, hold_s: 120, action: "notify", arg: "", allow_command: false, days: [], from_min: 0, to_min: 0, on_ac: null, ssid: "Office", external_display: null },
    { name: "Work hours: memory above 85%", metric: "mem", cmp: ">", value: 85, hold_s: 300, action: "notify", arg: "", allow_command: false, days: [1, 2, 3, 4, 5], from_min: 540, to_min: 1050, on_ac: null, ssid: "", external_display: null },
  ];
  const ruleList = () => mockRules.map((r) => ({ ...r }));
  // Store demo data: preview images come from the backend as SVG (drawn from the plugin's README);
  // here a tiny stand-in with the same shape, plus two READMEs for the detail page.
  const previewSvg = (name, chip, rows) => `<svg xmlns="http://www.w3.org/2000/svg" width="640" height="380" viewBox="0 0 640 380" font-family="-apple-system,Helvetica,Arial,sans-serif"><path d="M36 0h568c32.76 0 36 3.24 36 36v308c0 32.76 -3.24 36 -36 36h-568c-32.76 0 -36 -3.24 -36 -36v-308c0 -32.76 3.24 -36 36 -36z" fill="#1f232b"/><path d="M37 18h566c15.47 0 17 1.53 17 17c0 15.47 -1.53 17 -17 17h-566c-15.47 0 -17 -1.53 -17 -17c0 -15.47 1.53 -17 17 -17z" fill="#ffffff0d"/><path d="M531 24h68c10.01 0 11 .99 11 11c0 10.01 -.99 11 -11 11h-68c-10.01 0 -11 -.99 -11 -11c0 -10.01 .99 -11 11 -11z" fill="#5aa8ff"/><text x="536" y="39" font-size="12" font-weight="600" fill="#0b1220">${chip}</text><text x="40" y="96" font-size="11" fill="#8b93a1">DASHBOARD ROWS</text>${rows.map((r, i) => `<text x="62" y="${132 + i * 30}" font-size="14" fill="#e7e9ee">${r.replace(/</g, "&lt;")}</text>`).join("")}<text x="24" y="348" font-size="15" font-weight="700" fill="#e7e9ee">${name}</text></svg>`;
  const mockReadmes = {
    kiosk: "# Kiosk\n\nShows the kiosk's state without opening it.\n\n## Sample output\n\n```text\nKiosk: locked\n---\nState: locked\nLast change: 2 h ago\n```\n\n## Why it is useful\n\n- **At a glance**: the menu bar says `locked` or `open`.\n- Read-only: sees `CGSessionCopyCurrentDictionary`.\n\n## What it reads\n\n- `/usr/bin/python3` — the session state.\n",
    humanizer: "# Humanizer\n\nRewrites a draft so it sounds like you.\n\n## Sample output\n\n```text\nHumanizer: on\n---\nLast rewrite: 12 words\nTone: plain\n```\n\n## Notes\n\n- Needs a draft in the scratchpad.\n- See [the guide](https://example.com/guide).\n",
  };
  const api = {
    dash: () => ({ version: "5.1.14", ping_warn_ms: settings.ping_warn_ms, loss_warn_pct: settings.loss_warn_pct, loss_bad_pct: settings.loss_bad_pct, battery_low_pct: settings.alerts.battery_low, pomodoro, paused: false, net_up: [99.88, 99.97], vpn_geo: "New York City, US", vpn_ip: "203.0.113.42", vpn_up_s: 11520, vpn_mtu: 1420, lid, awake, awake_left: awake ? 1500 : null, awake_trigger: awake, awake_why: "Claude Code is working", agents: [{ name: "Claude Code", pid: 4211, working: true }, { name: "OpenCode", pid: 5120, working: false }], awake_stats: [2, 5400], timer: timer ? [Math.max(1, timer - Math.floor(Date.now() / 1000)), 300] : null, hide: hideMode, powerbank,
      personal: { meeting: { enabled: true, access: "granted", message: "", settings_url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars", error: null, now: Math.floor(Date.now() / 1000), next: { title: "Standup", calendar: "Work", start: Math.floor(Date.now() / 1000) + 720, end: Math.floor(Date.now() / 1000) + 1800 }, today: [] },
        reminders: { enabled: true, access: "granted", message: "", settings_url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Reminders", error: null, overdue: 2, due_today: 1, items: [] },
        focus: { enabled: true, state: "active", name: "Work", until: Math.floor(Date.now() / 1000) + 5400, reason: "", message: "" } },
      insights: true,
      power_helper: { backend: "launchdaemon", installed: true, current: true },
      settings_bad: null,
      weather: { place: "Berlin, DE", time: "2026-12-17T20:15", temp_c: 7.9, apparent_c: 5.6, code: 3, condition: "Overcast", precip_mm: 0, high_c: 8.4, low_c: 5.9, hourly: Array.from({ length: 6 }, (_, i) => ({ time: `2026-12-17T${String((20 + i) % 24).padStart(2, "0")}:00`, temp_c: 8 - i * 0.4, code: 3, condition: i < 3 ? "Overcast" : "Partly cloudy" })), fetched: Math.floor(Date.now() / 1000) - 300 },
      air: { aqi: 56, pm2_5: 16.6, pm10: 21.1, band: "Moderate", time: "2026-12-17T20:00", fetched: Math.floor(Date.now() / 1000) - 300 },
      weather_error: null, air_error: null,
      timemachine: { running: true, phase: "Copying", percent: 42, last: Math.floor(Date.now() / 1000) - 5400, destinations: [{ name: "Backups", kind: "Local", id: "8F2A", mount: "/Volumes/Backups" }], off: false, error: null, checked: Math.floor(Date.now() / 1000) },
      timemachine_stale_hours: settings.timemachine.stale_hours,
      vpn_detail: { services: [{ name: "ProtonVPN", kind: "VPN", connected: true, enabled: true }, { name: "Work VPN", kind: "VPN", connected: false, enabled: true }], session: { name: "ProtonVPN", status: "Connected", interface: "utun4", since: Math.floor(Date.now() / 1000) - 5400 }, bytes: [1867677284, 609536370] },
      wifi_roam: [{ ssid: "Cafe", bssid: "aa:bb:cc:dd:ee:ff", ts: Math.floor(Date.now() / 1000) - 600, event: "roamed" }, { ssid: "Cafe", bssid: "aa:bb:cc:dd:ee:01", ts: Math.floor(Date.now() / 1000) - 4000, event: "joined" }],
      outages: [{ start: T0 - 7200, end: T0 - 7100 }, { start: T0 - 86400, end: T0 - 86400 + 45 }],
      snap: {
      host: "MacBook-Pro", os: "macOS 27.2.1", uptime: 191000, cpu: at(H.cpu, -1), cpu_user: at(H.cpu, -1) * 0.7, cpu_system: at(H.cpu, -1) * 0.3, cpu_idle: 100 - at(H.cpu, -1),
      cores: Array.from({ length: 14 }, () => walk(at(H.cpu, -1), 1, 99, 50)), pcores: 10, ecores: 4,
      load: [2.31, 2.02, 1.88], thermal: 1, low_power: false, vpn: ["utun4", "100.88.12.4"], cpu_hist: [...H.cpu], mem_used: 41 * GB, mem_total: 96 * GB, mem_app: 24 * GB, mem_wired: 6 * GB, mem_compressed: 11 * GB, mem_cached: 19 * GB, mem_free: 36 * GB,
      swap_used: 1.2 * GB, swap_total: 3 * GB, mem_pressure: 1, mem_hist: [...H.mem],
      gpu: at(H.gpu, -1), gpu_name: "Apple M3 Max", gpu_hist: [...H.gpu], gpu_temp: null, cpu_temp: 67.5, disk_used: 288 * GB, disk_total: 994 * GB, disk_read: 1.2e6, disk_write: 340e3, disk_read_all: 3.1e6, disk_write_all: 340e3,
      disks: [{ name: "Macintosh HD", mount: "/", used: 288 * GB, total: 994 * GB, removable: false }, { name: "Backup SSD", mount: "/Volumes/Backup", used: 410 * GB, total: 931 * GB, removable: true }],
      net_down: down, net_up: up, down_hist: [...H.down], up_hist: [...H.up], session_down: 3.2 * GB, session_up: 0.4 * GB, today_down: 8.9 * GB, today_up: 1.1 * GB, plan: mockPlan(), apps_today: [["Google Chrome", 4.1 * GB, 0.3 * GB], ["Claude", 1.2 * GB, 0.2 * GB], ["Steam", 2.0 * GB, 0.01 * GB], ["Safari", 0.4 * GB, 0.05 * GB]], apps_total: [7.7 * GB, 0.56 * GB],
      ifaces: [{ name: "en0", ips: ["192.168.1.24", "2a02:8109::24"] }],
      wifi: { on: true, ssid: null, rssi: -63, noise: -93, tx_rate: 288, channel: 44, band: 5, name_access: "ask", bssid: "aa:bb:cc:dd:ee:ff", phy: "802.11ax" },
      hotspot: { iface: "en0", ip: "172.20.10.2", since: Math.floor(Date.now() / 1000) - 3725, down: 1094713344, up: 251658240, rate_down: 2.2 * 1024 * 1024, rate_up: 80 * 1024, drain_w: 6.4 },
      btbatt: { on: true, devices: [{ name: "Magic Keyboard", percent: 72, connected: true }, { name: "Magic Trackpad", percent: null, connected: true }, { name: "AirPods Pro", percent: 41, connected: false }] },
      audio: { name: "MacBook Pro Speakers", volume: 42, muted: false, devices: ["MacBook Pro Speakers", "AirPods Pro"] },
      battery: { percent: 83, charging: true, plugged: true, on_ac: true, full: false, cycles: 497, health: 89.3, temp_c: 31.5, adapter_watts: 96, watts: 38.6, minutes: 47, design_mah: 5700, design_mv: 11500, design_cycles: 1000 },
      cycles: { actual_cycles: 497, design_cycles: 1000, used_pct: 49.7, saved_cycles: 3.3, saved_low: -3.5, saved_high: 10.1, avoided_cycles: 11.55, avoided_low: 7.9, avoided_high: 15.2, calendar_cycles: 8.25, calendar_low: 5.1, calendar_high: 11.4, design_voltage_v: 11.5, voltage_source: "pack", ac_hours_per_day: 6.6, energy_wh: 6548.5, ac_hours: 266.2, avg_ac_w: 24.6, per_30d: 24.1, today_saved: 0.16, tracked_days: 41.2, since: "2026-10-25", samples: 11842, reset_gaps: 3, high_ac_s: 84.5 * 3600 },
      temps: [{ label: "PMU tdie1", c: 65.8 }, { label: "PMU tdie2", c: 68.3 }, { label: "PMU tdev1", c: 56.2 }, { label: "NAND CH0 temp", c: 43 }, { label: "gas gauge battery", c: 34 }],
      bluetooth: [{ name: "Magic Keyboard", percent: 72 }, { name: "Magic Trackpad", percent: 15 }, { name: "AirPods Pro", percent: 64 }],
      sensors: { fans: [{ rpm: 2410, min: 2317, max: 6898 }, { rpm: 0, min: 2502, max: 7450 }], power: [["System total", 58.4], ["Power adapter", 58.4], ["GPU", 0.18]], voltage: [["Power adapter", 19.5]], current: [["Power adapter", 3.0]], system_w: 58.4, cpu_mhz: [["Efficiency cores", 1648], ["Performance cores", 3204]], gpu_mhz: 444 } },
      ping: { targets: [sum("1.1.1.1", H.p1), sum("8.8.8.8", H.p2)],
        dns: [{ server: "192.168.1.1", ms: 6.2, system: true }, { server: "1.1.1.1", ms: 11.4, system: false }, { server: "8.8.8.8", ms: 14.9, system: false }, { server: "9.9.9.9", ms: null, system: false }],
        captive: { state: "ok", url: null }, public_ip: null } }),
    // Timeline replay (#288): one recorded sample, so the Overview scrubber shows a readout.
    timeline: () => ({ enabled: !!settings.timeline_enabled, from: 0, to: 1, samples: [{ ts: 1793520000, cpu: 14, gpu: null, mem: 8589934592, read: 0, write: 0, down: 262144, up: 65536, battery: 72, temp: 41.5, marks: [] }], battery: [] }),
    // Focus / energy profiles (#293).
    profiles: () => ({ manual: "performance", active: "performance", applied: [{ knob: "spotlight", was: true }, { knob: "time_machine", was: true }], auto: !!settings.profiles.auto, available: ["performance", "silent", "battery"] }),
    profile_set: ({ name }) => { const off = name === "restore" || name === "off" || name === "none"; return { outcome: { profile: off ? null : name, failed: [] }, status: { manual: off ? null : name, active: off ? null : name, applied: [], auto: !!settings.profiles.auto, available: ["performance", "silent", "battery"] } }; },
    profile_restore: () => ({ outcome: { profile: null, failed: [] }, status: { manual: null, active: null, applied: [], auto: !!settings.profiles.auto, available: ["performance", "silent", "battery"] } }),
    // Rules engine (#287).
    rules: () => ({ rules: ruleList(), allow_commands: !!settings.rules_allow_commands, metrics: ["cpu", "gpu", "mem", "swap", "temp", "disk", "battery", "ping", "loss", "down", "up", "plan"], actions: ["notify", "command", "charge_limit", "dns", "mode"],
      choices: { mode: [["gaming", "Gaming"], ["work", "Work"], ["meeting", "Meeting"], ["battery_saver", "Battery Saver"], ["cooldown", "Cooldown"], ["off", "Off (your own settings)"]], charge_limit: ["80", "85", "90", "95", "100"].map((l) => [l, l + "%"]), dns: [["default", "Automatic (from the router)"], ["cloudflare", "Cloudflare"], ["google", "Google"], ["quad9", "Quad9"]] },
      templates: mockTemplates.map((t) => ({ ...t })) }),
    rules_add: ({ rule }) => { const r = { id: "r" + (++ruleSeq), enabled: true, allow_command: false, ...rule }; mockRules.push(r); return { rule: { ...r }, rules: ruleList() }; },
    rules_delete: ({ id }) => { const i = mockRules.findIndex((r) => r.id === id); const removed = i >= 0; if (removed) mockRules.splice(i, 1); return { removed, rules: ruleList() }; },
    rules_toggle: ({ id, enabled }) => { const r = mockRules.find((x) => x.id === id); if (r) r.enabled = !!enabled; return { found: !!r, rules: ruleList() }; },
    webhook_list: () => (settings.webhooks || []).map((h) => ({ ...h, secret: undefined, has_secret: !!h.secret, last: null })),
    webhook_test: ({ url, secret }) => ({ ok: true, status: 200, error: null, at: Math.floor(Date.now() / 1000), attempts: 1, url, signed: !!secret }),
    rules_dry_run: () => ({ would_fire: mockRules.filter((r) => r.enabled && r.metric === "cpu").map((r) => ({ id: r.id, name: r.name, action: r.action, arg: r.arg, body: "", allowed: r.action !== "command" || (r.allow_command && !!settings.rules_allow_commands) })), allow_commands: !!settings.rules_allow_commands }),
    // Per-app network monitor (#290) and energy attribution (#289).
    net_mon: () => ({ span_s: 4, apps: [{ name: "Google Chrome", pid: 812, rx: 302000, tx: 18000, rx_bps: 75500, tx_bps: 4500, bps: 80000 }, { name: "Dropbox", pid: 915, rx: 40000, tx: 60000, rx_bps: 10000, tx_bps: 15000, bps: 25000 }], top: { name: "Google Chrome", pid: 812, rx: 302000, tx: 18000, rx_bps: 75500, tx_bps: 4500, bps: 80000 } }),
    net_apps_history: () => { const now = Math.floor(Date.now() / 1000), h = Math.floor(now / 3600) * 3600;
      const buckets = Array.from({ length: 24 }, (_, i) => ({ ts: h - (23 - i) * 3600, sent: 400000 + i * 10000, received: 3000000 + (i % 5) * 800000, apps: [] }));
      const apps = [{ name: "Google Chrome", sent: 3000000, received: 50000000 }, { name: "Dropbox", sent: 20000000, received: 10000000 }, { name: "other", sent: 1000000, received: 2000000 }];
      return { enabled: true, hours: 24, from: buckets[0].ts, to: now, apps, sent: apps.reduce((a, x) => a + x.sent, 0), received: apps.reduce((a, x) => a + x.received, 0), buckets }; },
    energy: () => ({ on_battery: true, session_start: 1793520000, session_end: 1793530000, elapsed_secs: 3600, drain_pct: 12.4, apps: 3, top: [
      { name: "Safari", share_pct: 41.2, pct: 5.1, cpu_secs: 148.0 }, { name: "WindowServer", share_pct: 22.5, pct: 2.8, cpu_secs: 81.0 }, { name: "kernel_task", share_pct: 12.0, pct: 1.5, cpu_secs: 43.2 },
    ] }),
    // Per-display bar (#265).
    displays: () => [{ name: "Built-in Retina Display", active: true, custom: !!settings.bar_displays["Built-in Retina Display"], items: settings.bar_displays["Built-in Retina Display"] || settings.bar }, { name: "DELL U2723QE", active: false, custom: !!settings.bar_displays["DELL U2723QE"], items: settings.bar_displays["DELL U2723QE"] || settings.bar }],
    settings_get: () => clone(settings), settings_defaults: () => clone(defaultSettings),
    settings_set: ({ settings: s }) => {
      try { localStorage.setItem("bw-ov-plugins", s.plugins_ov ? "1" : ""); localStorage.setItem("bw-tools-plugins", s.plugins_tools ? "1" : ""); } catch (_) { /* private mode */ }
      settings = clone(s); // the real RPC gives the tray its own copy
      return clone(settings);
    },
    dvr_usage: () => 3145728, settings_clear_bad: () => null, plugin_clear_cache: ({ id }) => ({ id, cleared_bytes: 12000 }),
    bar_fit: () => {
      const items = (settings.bar || []).map((module) => ({ module, width_px: 42.0, unplaced: false }));
      const screen = 1512.0, usable = Math.round(screen * 0.65 * 10) / 10, total = items.reduce((s, x) => s + x.width_px, 0);
      const fit = Math.min(items.length, Math.floor(usable / 42.0));
      return { items, unplaced: [], screen_width: screen, usable_width: usable, total_width: total, estimated_fit: fit, estimated_dropped: Math.max(0, items.length - fit) };
    },
    mode: ({ name } = {}) => { if (name === "undo") name = ""; if (name === "off") name = ""; if (name != null) modeName = name; return { requested: modeName, effective: modeName || "normal", cost: modeName ? "reduced" : "normal", pending: false, available: ["gaming", "work", "meeting", "battery-saver", "cooldown"] }; },
    dvr: ({ minutes }) => Array.from({ length: Math.min(144, Math.max(12, Math.floor(minutes / 10))) }, (_, i) => ({ ts: Math.floor(Date.now() / 1000) - (143 - i) * 600, cpu: H.cpu[i % H.cpu.length], gpu: H.gpu[i % H.gpu.length], mem: 45 * GB, read: 5e5 + i * 900, write: 4e5 + i * 500, down: H.down[i % H.down.length], up: H.up[i % H.up.length], battery: 83, temp: 65 + (i % 7), system_watts: 18 + i % 11, charger_watts: 52, top: { cpu: "Xcode", mem: "Chrome", disk: "mds_stores" }, marks: i % 29 === 0 ? ["CPU spike"] : [] })),
    battery_history: () => Array.from({ length: 8 }, (_, i) => ({ date: `2026-${String(i + 1).padStart(2, "0")}-01`, health: 96 - i, cycles: 420 + i * 11, avoided_cycles: i * .7, charge_limit: 80 })),
    calibration: () => ({ entries: [{ date: "2026-11-01", ts: 1793520000, start_pct: 7, end_pct: 100, cycles: 420, secs: 5400, manual: false, interrupted: false }], days: 90, last: { date: "2026-11-01", ts: 1793520000, start_pct: 7, end_pct: 100, cycles: 420, secs: 5400, manual: false, interrupted: false }, due: false }),
    calibration_stamp: () => ({ stamped: true }), battery_cycles_reset: () => null,
    calibration_full: () => ({ charge: { supported: true, limit: 100, limits: [80, 85, 90, 95, 100] } }), disk_history: () => Array.from({ length: 30 }, (_, i) => ({ date: `2026-11-${String(i + 1).padStart(2, "0")}`, device: "APPLE SSD", status: "Verified", written: i * 4e9, written_delta: 4e9, wear_used_pct: 3 + i * .08 })),
    agent_sessions: () => ({ active: [{ name: "Codex", pid: 2012, started_at: Date.now() - 320000, duration_secs: 320, peak_cpu_pct: 34.2, peak_system_gpu_pct: 12, thermal_throttling_observed: false, working: true }], recent: [{ name: "Claude Code", pid: 4211, started_at: Date.now() - 7200000, duration_secs: 2100, peak_cpu_pct: 78.4, peak_system_gpu_pct: 22, thermal_throttling_observed: true, working: false }] }), mcp_audit: () => [{ ts: Math.floor(Date.now() / 1000) - 30, tool: "system_snapshot", success: true }],
    copy_spec: () => "MacBook-Pro · macOS 27.2.1 · Apple M3 Max · 96 GB memory", screenshot: () => "Screenshot saved to Downloads", quicklook_reset: () => "Quick Look cache cleared",
    dvr_export: () => "/Downloads/topframe-incident.md", outages_export: () => "/Downloads/topframe-outages.csv", calibration_log: () => [{ ts: 1_797_000_000, start_pct: 100, cycles: 498, minutes: 312 }],
    // The backend answers {format, data} and the page writes `data` through export_file.
    calibration_export: ({ format }) => (format === "csv"
      ? { format: "csv", data: "date,ts,start_pct,end_pct,cycles,secs,manual,interrupted\n2026-11-01,1793520000,7,100,420,5400,false,false\n" }
      : { format: "json", data: JSON.stringify([{ date: "2026-11-01", ts: 1793520000, start_pct: 7, end_pct: 100, cycles: 420, secs: 5400, manual: false, interrupted: false }], null, 2) }),
    folders_scan: ({ path }) => ({ folders: [{ path: `${path}/Projects`, bytes: 8.4e9 }, { path: `${path}/Library/Caches`, bytes: 3.1e9 }], unreadable: 2, cancelled: false }),
    folders_cancel: () => true, reveal_path: () => null,
    launch_app: () => "Opening app",
    icon_open: () => "Opened", accessibility: () => ({ allowed: true }),
    // The bar of hidden icons (panel.html#mock-panel).
    hidden_list: () => ({ items: [["com.apple.Safari", "Safari"], ["com.tailscale.ipn.macos", "Tailscale"], ["com.dropbox.client", "Dropbox"], ["sys:6", "Wi-Fi"], ["sys:2", "Clock"]]
      .map(([id, name]) => ({ id, name, icon: null, always: false })).concat([{ id: "com.example.updater", name: "Updater", icon: null, always: true }]) }),
    hidden_open: () => "Opening", panel_wait: () => true,
    icon_list: () => ({ icons: iconOrder.map((id) => ({ id, name: { "com.apple.Safari": "Safari", "com.tailscale.ipn.macos": "Tailscale", "sys:6": "Wi-Fi", "sys:2": "Clock" }[id], own: false })) }),
    icon_move: ({ id, next_to, after }) => { iconOrder = iconOrder.filter((x) => x !== id); iconOrder.splice(iconOrder.indexOf(next_to) + (after ? 1 : 0), 0, id); return "Moved"; },
    bluetooth_set: ({ on }) => on ? "Bluetooth is on" : "Bluetooth is off",
    bluetooth_names: () => ({ names: ["AirPods Pro", "Magic Keyboard", "Magic Trackpad"] }),
    alert_history: () => [
      { at: Math.floor(Date.now() / 1000) - 120, key: "batt_low", title: "Battery low", outcome: "shown", reason: "" },
      { at: Math.floor(Date.now() / 1000) - 900, key: "ping", title: "Slow network", outcome: "held", reason: "quiet hours" },
      { at: Math.floor(Date.now() / 1000) - 3600, key: "cpu", title: "High CPU load", outcome: "blocked_by_mode", reason: "Gaming mode hides other notices" },
    ], alert_history_clear: () => null, alert_webhook_test: () => null,
    plugin_store: () => [
      { id: "hackernews", name: "Hacker News", description: "Top Hacker News story: its score in the menu bar, the top five with points and comments in the dropdown.", icon: "news", category: "data", license: "GPL-3.0-or-later", bundled: true, verified: true, addsRamMb: 0, quality: 5, ramMb: 6, refreshSeconds: 600, permissions: { network: true, data: false }, preview: previewSvg("Hacker News", "412", ["412 points: Show HN: a tiny menu bar app", "Comments: 168", "Top five in the dropdown"]) },
      { id: "kiosk", name: "Kiosk", description: "Shows the kiosk's state without opening it.", icon: "lock", category: "security", license: "GPL-3.0-or-later", bundled: true, verified: true, addsRamMb: 0, quality: 4, ramMb: 3, refreshSeconds: 60, permissions: { network: false, data: false }, preview: previewSvg("Kiosk", "locked", ["State: locked", "Last change: 2 h ago"]) },
      { id: "humanizer", name: "Humanizer", description: "Rewrites a draft so it sounds like you.", icon: "chat", category: "ai", license: "GPL-3.0-or-later", bundled: true, verified: true, addsRamMb: 0, quality: 5, ramMb: 4, refreshSeconds: 30, permissions: { network: false, data: false }, preview: previewSvg("Humanizer", "on", ["Last rewrite: 12 words", "Tone: plain"]) },
    ],
    plugin_readme: ({ id }) => ({ id, text: mockReadmes[id] || "" }),
    plugin_list: () => [...pluginList], plugin_gallery: () => ({ plugins: [
      { id: "kiosk", name: "Kiosk", description: "Shows the kiosk's state without opening it.", license: "MIT", manifest: { permissions: { network: true, data: true } } },
      { id: "humanizer", name: "Humanizer", description: "Rewrites a draft so it sounds like you.", license: "MIT", manifest: { permissions: { network: true, data: false } } },
    ], themes: [{ id: "nord-light", name: "Nord Light" }, { id: "matcha", name: "Matcha" }] }), theme_install: ({ source }) => { const r = { id: source, installed_at: Date.now() }; settings.theme_install = r; return r; },
    plugin_install: ({ source }) => {
      const s = String(source).trim(), title = (w) => w ? w[0].toUpperCase() + w.slice(1) : "";
      let plugin;
      if (s.startsWith("{")) { try { const j = JSON.parse(s); plugin = { id: j.id || "demo", name: j.name || "Plugin", enabled: false, refreshSeconds: j.refreshSeconds || 60, timeoutSeconds: j.timeoutSeconds || 5, render: j.render || "menu-bar", urlScheme: j.urlScheme, description: j.description, guide: j.guide, open: j.open, permissions: { network: false }, envKeys: j.environment || [] }; } catch (_) {} }
      if (!plugin) { const raw = s.startsWith("gallery:") ? s.slice(8) : s; const id = raw.split("/").pop() || "demo"; plugin = { id, name: id.split(/[-_]/).filter(Boolean).map(title).join(" ") || "Plugin", enabled: false, refreshSeconds: 60, timeoutSeconds: 5, render: "menu-bar", permissions: { network: false }, envKeys: [] }; }
      const old = pluginList.findIndex((item) => item.id === plugin.id); if (old >= 0) pluginList.splice(old, 1);
      pluginList.push(plugin); return plugin;
    },
    plugin_code_preview: ({ code }) => ({ id: code, name: code[0].toUpperCase() + code.slice(1), entry: `${code}.sh`, script: "#!/bin/sh\n# bridge\n" }),
    plugin_open: () => null,
    plugin_remove: ({ id }) => { const i = pluginList.findIndex((item) => item.id === id); if (i < 0) return { __error: "unknown plugin" }; pluginList.splice(i, 1); return { removed: id }; },
    plugin_set_enabled: ({ id, enabled }) => { const p = pluginList.find((x) => x.id === id); if (p) p.enabled = !!enabled; return null; },
    // Same record shape as the real backend (`run` in plugins.rs), so Run now renders real output.
    plugin_run: ({ id }) => ({ id, exitCode: 0, durationMs: 12, stderr: "", output: `Ran ${id}: ok`, items: [] }), plugin_set_env: () => null,
    powerbank_get: () => powerbank, powerbank_set: ({ on }) => (powerbank = on),
    settings_export: () => JSON.stringify(settings, null, 2), settings_import: () => settings, settings_reset: () => settings,
    procs: () => ({ cpu: [{ pid: 412, name: "WindowServer", cpu: 18.2, mem: 6.1e8, io: 0 }, { pid: 9921, name: "Xcode", cpu: 12.7, mem: 3.4e9, io: 1e6 }, { pid: 301, name: "kernel_task", cpu: 6.4, mem: 1.1e9, io: 0 }],
      mem: [{ pid: 9921, name: "Xcode", cpu: 12.7, mem: 3.4e9, io: 0 }, { pid: 5521, name: "Google Chrome", cpu: 3.1, mem: 2.2e9, io: 0 }, { pid: 412, name: "WindowServer", cpu: 18.2, mem: 6.1e8, io: 0 }],
      disk: [{ pid: 9921, name: "Xcode", cpu: 12.7, mem: 3.4e9, io: 4.2e6 }, { pid: 77, name: "mds_stores", cpu: 1, mem: 1e8, io: 1.1e6 }] }),
    procs_stop: () => null,
    top_net: () => [{ name: "Google Chrome", pid: 5521, bps: 2.4e6 }, { name: "Dropbox", pid: 88, bps: 3.1e5 }], top_energy: () => [{ name: "Xcode", pid: 9921, power: 41.2 }, { name: "WindowServer", pid: 412, power: 12.8 }],
    smart: () => "Verified", traceroute: ({ host }) => [{ n: 1, ip: "192.168.1.1", ms: 2.4 }, { n: 2, ip: null, ms: null }, { n: 3, ip: host, ms: 14.1 }],
    speed_test: () => new Promise((r) => setTimeout(() => r({ down_mbps: 582, up_mbps: 45, rtt_ms: 39, down_lat_ms: 141, up_lat_ms: 656, rpm: 91, grade: "F", iface: "en0", kind: "wifi", data_mb: 1245, wifi_link: 1441, wifi_rssi: -50, wifi_band: 5,
      verdict: "Wi-Fi is not the limit (link 1441 Mbit/s): this is what your internet line delivers. Latency jumps from 39 to 656 ms while uploading (bufferbloat, grade F): calls and games lag when the line is busy. Turn on SQM or Smart Queue in the router." }), 1500)),
    charge_status: () => ({ smart: settings.charge_smart, state: settings.charge_smart ? "holding" : "off", temp: 32, next: settings.charge_smart ? "tomorrow at 06:15" : null, presets: [["hold", "Just hold at the limit"], ["morning", "Full by 07:00"], ["early", "Full by 05:30"], ["chill", "Full by 07:00, never while hot"]] }),
    charge_get: () => charge, charge_set: ({ limit }) => Object.assign(charge, { limit }), charge_full: () => charge, wifi_power: () => null, wifi_scan: () => ({ at: Math.floor(Date.now() / 1000), name_access: "ask", networks: [
      { ssid: "Home-5G", rssi: -48, channel: 44, band: 5, security: "WPA3", joined: true }, { ssid: null, rssi: -63, channel: 6, band: 2, security: "WPA2", joined: false },
      { ssid: "Neighbour", rssi: -71, channel: 149, band: 5, security: "WPA2/WPA3", joined: false }, { ssid: "CoffeeGuest", rssi: -80, channel: 1, band: 2, security: "Open", joined: false } ],
      channels: [{ band: 2, channel: 1, count: 1 }, { band: 2, channel: 6, count: 1 }, { band: 5, channel: 44, count: 1 }, { band: 5, channel: 149, count: 1 }],
      least: [{ band: 2, channel: 11, count: 0 }, { band: 2, channel: 1, count: 1 }, { band: 2, channel: 6, count: 1 }, { band: 5, channel: 36, count: 0 }, { band: 5, channel: 40, count: 0 }, { band: 5, channel: 44, count: 1 }] }), wifi_name_access: () => "asked", energy_top: () => ({ top: [{ pid: 412, name: "Google Chrome", share: 31.2 }, { pid: 88, name: "WindowServer", share: 12.4 }, { pid: 901, name: "Xcode", share: 8.1 }], since_unplugged: [{ pid: 412, name: "Google Chrome", share: 38.9 }, { pid: 901, name: "Xcode", share: 14.5 }], unplugged_at: Math.floor(Date.now() / 1000) - 1500 }),update_check: () => ({ latest: "v0.7.0", url: "https://github.com/top-frame/top-frame", newer: false }),
    dns_info: () => ({ servers: ["192.168.1.1"], service: "Wi-Fi", interface: "en0", presets: ["default", "cloudflare", "google", "quad9", "114dns", "dnscrypt-proxy"] }),
    dns_benchmark: () => [{ key: "cloudflare", resolver: "Cloudflare · 1.1.1.1", median_ms: 12.4, samples: 5 }, { key: "google", resolver: "Google · 8.8.8.8", median_ms: 18.8, samples: 5 }, { key: "quad9", resolver: "Quad9 · 9.9.9.9", median_ms: 23.5, samples: 5 }], tls_expiry: () => ({ host: "1.1.1.1", port: 443, expires_unix: 1835769600, days_remaining: 331 }), net_connections: () => [{ pid: 9921, process: "Xcode", protocol: "TCP", local: "192.168.1.24:54002", remote: "104.18.12.123:443", state: "ESTABLISHED" }], proc_signal: () => "Process updated", proc_renice: () => "Process updated",
    dns_set: ({ preset } = {}) => (preset ? `DNS for Wi-Fi: ${preset}` : { __error: "missing argument `preset`" }), speed_test_cancel: () => null, speed_log: () => [], speed_log_clear: () => null, dns_flush_null: () => null, dns_set_custom: ({ servers }) => `DNS for Wi-Fi: ${servers}`, dns_flush: () => null,
    request_input_monitoring: () => ({ supported: true, input_monitoring: true }), hide_status: () => { const h = settings.hide, listed = h.show_new === false || h.system_items.length < 9; return { supported: true, input_monitoring: false, switch_access: true, asks: false, disk_access: true, active: false, mode: hideMode, backend: listed ? "assessment" : "switch", problem: null, gone_too: h.enabled && listed ? ["iStat Menus Menubar"] : [], note: "" }; },
    layout_now: () => ({ name: layoutPick || settings.layouts.internal, by: layoutPick ? "hand" : settings.layouts.internal ? "display" : "" }),
    layout_use: ({ name }) => { layoutPick = name || ""; return { name: layoutPick || settings.layouts.internal, by: layoutPick ? "hand" : "" }; },
    hide_mode: ({ mode }) => { hideMode = mode; if (mode === "hidden") settings.hide.enabled = true; return { supported: true, active: mode !== "all", mode, backend: "switch", problem: null, note: "" }; },
    app_icons: () => ({}), settings_backups: () => [],
    running_apps_light: () => [{ id: "com.apple.systemuiserver", name: "System extras (Siri, Time Machine, VPN…)" }, { id: "com.apple.Safari", name: "Safari" }, { id: "com.tailscale.ipn.macos", name: "Tailscale" }, { id: "com.spotify.client", name: "Spotify" }, { id: "com.apple.dt.Xcode", name: "Xcode" }],
    lid_status: () => lidStatus(), lid_preview: () => Object.assign(lid, { pending_left: 5 }), lid_test: () => lid, lid_report: () => "Top Frame lid report (mock)", lid_arm: ({ minutes }) => Object.assign(lid, { armed: true, armed_left: minutes ? minutes * 60 : null }), lid_disarm: () => Object.assign(lid, { armed: false, armed_left: null, pending_left: null }),
    lid_skip: ({ on }) => Object.assign(lid, { skip_next: on }), lid_cancel: () => Object.assign(lid, { pending_left: null }), lid_hook_test: () => "The script finished in 0.2 s.", lid_helper_install: () => Object.assign(lid, { helper: true }), lid_helper_remove: () => Object.assign(lid, { helper: false, armed: false }), menubar_restart: () => "Restarted", update_install: () => "up to date", usage_history: () => ({ days: [["2026-11-24", 3.1e9, 4e8], ["2026-11-25", 5.2e9, 6e8], ["2026-11-26", 1.4e9, 2e8], ["2026-11-27", 8.8e9, 1.2e9], ["2026-11-28", 2.2e9, 3e8], ["2026-11-29", 6.1e9, 9e8]],
      app_days: [["2026-11-28", [["Google Chrome", 1.5e9, 1e8], ["Steam", 4e8, 1e7]]], ["2026-11-29", [["Claude", 2e9, 3e8], ["Google Chrome", 3e9, 2e8]]]] }),
    awake_set: ({ on }) => (awake = on), awake_start: () => (awake = true), awake_lid_set: ({ on, agents }) => { settings.awake[agents ? "agent_lid" : "lid"] = on; return on; }, timer_start: ({ secs }) => { timer = Math.floor(Date.now() / 1000) + secs; return null; }, timer_stop: () => { timer = null; pomodoro = null; return null; },
    icon_spacing_set: () => "Saved. Log out and back in to apply.", icon_spacing_get: () => 8, diagnostics: () => "Top Frame 0.7.0\nmacOS 27.2.1",
    search_take: () => { const q = search; search = ""; return q; },
    sys_toggles: () => toggles, sys_action: ({ id }) => { if (id in toggles) toggles[id] = !toggles[id]; return id === "eject" ? "Ejected 1 disk" : "Done"; },
    net_extra: () => ({ gateway: "192.168.1.1", vpn: ["utun4", "100.88.12.4"], thermal: "Fair", low_power: false }),
    port_check: ({ port }) => (port === 22 ? { __error: "Connection refused" } : 18.4), dns_lookup: () => ({ ips: ["93.184.215.14", "2606:2800:21f:cb07:6820:80da:af6b:8b2c"], ms: 12.7 }),
    wake_on_lan: () => "Magic packet sent", time_machine: () => ({ running: true, phase: "Copying", percent: 42 }),
    vpn_set: ({ name, connect }) => (connect ? (name === "Blocked VPN" ? { __error: "No service" } : null) : null),
    system_insights: () => ({ generated: Math.floor(Date.now() / 1000), disk_forecast: { free: 123456789012, total: GB * 994, used_pct: 87.6, per_day: 3221225472, days_left: 38.2, full_by: "2027-01-24", samples: 12, note: null },
      smart: { verdict: "Good", status: "Verified", temperature_c: 32, spare_available_pct: 100, spare_threshold_pct: 99, life_used_pct: 0, power_on_hours: 127, unsafe_shutdowns: 331, media_errors: 0, reasons: [] },
      thermal: { state: 1, state_name: "Fair", low_power: false, since_s: 1840, throttled_secs_1h: 240, points: [], off: false },
      memory_leaks: [{ name: "neko", pid: 1234, rss_mb: 812.4, slope_mb_min: 4.2, growth_mb: 96, minutes: 22.9 }],
      crash_digest: { total: 5, scanned: 12, folder: "/Users/you/Library/Logs/DiagnosticReports", groups: [{ app: "Google Drive", count: 3, last: "2026-12-11 15:54:44.00 -0500", bug_types: ["309"] }], note: null },
      ports: { listening: [{ proto: "TCP", command: "rapportd", pid: 694, addr: "*:49676", port: 49676, since: Math.floor(Date.now() / 1000) - 3600 }], events: [{ ts: Math.floor(Date.now() / 1000) - 600, proto: "TCP", port: 49676, command: "rapportd", pid: 694, opened: true }], unavailable: null }, notes: [] }),
    countdown_list: () => (settings.countdowns || []).map((c) => ({ ...c, days: (() => { const d = new Date(String(c.date) + "T00:00:00"); return Number.isFinite(d.getTime()) ? Math.ceil((d - new Date()) / 86400000) : 0; })() })),
    clipboard_list: () => [...mockClip], clipboard_search: ({ q }) => mockClip.filter((x) => String(x.text).toLowerCase().includes(String(q || "").toLowerCase())),
    clipboard_copy: ({ index, at }) => { const i = mockClip[index]?.at === at ? index : mockClip.findIndex((x) => x.at === at); if (i < 0) return { __error: "that entry is gone" }; const [x] = mockClip.splice(i, 1); if (x) mockClip.unshift({ ...x, at: Math.floor(Date.now() / 1000) }); return [...mockClip]; },
    clipboard_pin: ({ index, at, pinned }) => { const x = mockClip[index]?.at === at ? mockClip[index] : mockClip.find((y) => y.at === at); if (!x) return { __error: "that entry is gone" }; x.pinned = !!pinned; return [...mockClip]; },
    clipboard_clear: () => { mockClip = []; return []; },
    scratchpad_get: () => mockNote, scratchpad_set: ({ text }) => { mockNote = String(text || "").trimEnd(); return { bytes: new TextEncoder().encode(mockNote).length }; },
    bt_batteries: () => ({ available: true, on: true, devices: [{ name: "Magic Keyboard", percent: 72, connected: true }, { name: "Magic Trackpad", percent: null, connected: true }] }),
    battery_insights: () => ({
      charger: { state: "charging", rated_watts: 96, pack_watts: 38.6, system_in_watts: 12.4, percent: 83, note: null },
      charge_graph: { available: true, reason: null, minutes: 720, points: Array.from({ length: 12 }, (_, i) => ({ ts: Math.floor(Date.now() / 1000) - (11 - i) * 3600, percent: 62 + i * 1.9, watts: 30 + (i % 4) })), rate_pct_per_h: 1.9, watts_avg: 31.5 },
      sleep: { available: true, reason: null, events: [{ ts: Math.floor(Date.now() / 1000) - 3600, kind: "Wake", reason: "PWRB/HID Activity", on_battery: false, charge: 83, secs: null }, { ts: Math.floor(Date.now() / 1000) - 30000, kind: "Sleep", reason: "Clamshell Sleep", on_battery: false, charge: 100, secs: 28800 }], sleeps_24h: 2, darkwakes_24h: 1, asleep_24h_s: 29400, last_sleep: { ts: Math.floor(Date.now() / 1000) - 30000, kind: "Sleep", reason: "Clamshell Sleep", on_battery: false, charge: 100, secs: 28800 }, last_wake: { ts: Math.floor(Date.now() / 1000) - 3600, kind: "Wake", reason: "PWRB/HID Activity", on_battery: false, charge: 83, secs: null }, top_wake_reason: "PWRB/HID Activity" },
      overnight: { available: true, reason: null, kind: "night", from: Math.floor(Date.now() / 1000) - 40000, to: Math.floor(Date.now() / 1000) - 12000, drop_pct: 10.0, hours: 8.0, rate_pct_per_h: 1.25, top_drainer: "backupd (42% CPU)" },
      forecast: { available: true, reason: null, eol_pct: 80, points: [{ date: "2026-09-01", health: 94.0, cycles: 60 }, { date: "2026-10-01", health: 92.7, cycles: 68 }, { date: "2026-11-30", health: 90.0, cycles: 84 }], health_now: 90.0, cycles_now: 84, health_per_30d: -1.33, months_to_eol: 7.4, eol_at: "2027-07-15" },
    }),
    audio_output: () => ({ ...mockAudio }), audio_set_output: ({ name }) => { mockAudio.name = name; return { name }; }, audio_set_mute: ({ muted }) => { mockAudio.muted = !!muted; return { muted: mockAudio.muted }; }, open_sound_settings: () => null,
    now_playing: () => ({ app: "Spotify", state: "playing", track: "Midnight City", artist: "M83" }), media: () => null,
    pomodoro_start: ({ work, rest, rounds }) => { pomodoro = { work: work * 60, rest: rest * 60, round: 1, rounds, on_break: false }; timer = Math.floor(Date.now() / 1000) + work * 60; return null; },
    export_file: ({ name }) => "/Users/you/Downloads/" + name,
    hotkeys_default: () => [{ id: "toggle", default: "Alt+Cmd+Comma", what: "Reveal or hide menu bar icons" }, { id: "reveal_all", default: "Ctrl+Alt+Cmd+Comma", what: "Reveal every icon" }, { id: "dashboard", default: "Alt+Cmd+Period", what: "Open the dashboard" }, { id: "reveal_always", default: "", what: "Reveal only what is Always hidden" }, { id: "bar", default: "", what: "Show the hidden icons in a bar under the chevron" }, { id: "notifications", default: "", what: "Open Notification Center" }, { id: "find", default: "Alt+Cmd+KeyK", what: "Find a menu bar icon" }, { id: "awake", default: "Alt+Cmd+KeyA", what: "Keep awake on or off" }, { id: "pause", default: "Alt+Cmd+KeyP", what: "Pause or resume monitoring" }, { id: "timer", default: "", what: "Start or stop the timer" }, { id: "color", default: "", what: "Pick a colour from the screen" }],
    changelog: () => "# Top Frame 5.0.0\n\n**The biggest update yet** — mock changelog for tests.\n", autostart_get: () => false, autostart_set: () => null, open_url: () => null, open_settings: (a) => { go("#mock-settings", a && a.section); return null; }, open_welcome: () => { go("#mock-welcome"); return null; }, quit: () => null, open_menubar_settings: () => { go("#mock-settings", "menubar"); return null; }, open_activity_monitor: () => null, power_action: () => null, proc_quit: () => "asked to quit",
  };
  window.__TAURI__ = { core: { invoke: async (name, a) => { const { cmd, args } = a || {}; return api[cmd || name] ? api[cmd || name](args || {}) : null; } } };
  // The settings view is its own window in the real app; in the demo, offer the way back.
  // An embed that starts on Settings (the website's desktop demo) has no dashboard to go back to.
  let fromDash = !embedded;
  try { fromDash = fromDash || sessionStorage.getItem("bw-from-dash") === "1"; sessionStorage.removeItem("bw-from-dash"); } catch (_) { /* private mode */ }
  if (framed && fromDash && window.__VIEW === "settings") {
    const addBack = () => {
      const b = document.createElement("button");
      b.type = "button"; b.className = "mock-back"; b.textContent = "\u2039 Back to the dashboard";
      b.addEventListener("click", () => { location.hash = "#mock"; location.reload(); });
      document.body.append(b);
    };
    if (document.readyState === "loading") addEventListener("DOMContentLoaded", addBack); else addBack();
  }
})();
