// Demo backend for previewing the UI in a plain browser: open index.html#mock (popover; also
// #mock-net, #mock-proc, #mock-tools) or #mock-settings / #mock-welcome. Never active inside the
// app (window.__TAURI__ exists there).
(() => {
  if (window.__TAURI__ || !location.hash.startsWith("#mock")) return;
  const h = location.hash.slice(6);
  window.__VIEW = h === "settings" || h === "welcome" ? "settings" : "popover";
  if (h === "welcome") window.__WELCOME = true;
  if (h.startsWith("focus-")) window.__FOCUS = h.slice(6);
  if (["net", "proc", "tools", "dvr", "plugins"].includes(h)) window.__TAB = h;
  let t = 0, cpu = 22, down = 4e5, up = 6e4;
  const H = { cpu: [], mem: [], gpu: [], down: [], up: [], p1: [], p2: [] };
  const push = (a, v) => { a.push(v); if (a.length > 90) a.shift(); };
  const walk = (v, lo, hi, s) => Math.min(hi, Math.max(lo, v + (Math.random() - 0.5) * s));
  for (let i = 0; i < 90; i++) tick();
  function tick() {
    t++; cpu = walk(cpu, 3, 95, 18); down = walk(down, 0, 9e6, 1.6e6); up = walk(up, 0, 1.4e6, 3e5);
    push(H.cpu, cpu); push(H.mem, walk(H.mem.at(-1) ?? 58, 50, 70, 2)); push(H.gpu, walk(H.gpu.at(-1) ?? 12, 0, 60, 14));
    push(H.down, down); push(H.up, up);
    push(H.p1, t % 29 === 0 ? null : walk(H.p1.at(-1) ?? 14, 9, 40, 6)); push(H.p2, walk(H.p2.at(-1) ?? 18, 12, 60, 8));
  }
  setInterval(tick, 1000);
  const sum = (host, hist) => { const ok = hist.filter(v => v != null);
    return { host, last: hist.at(-1), min: Math.min(...ok), avg: ok.reduce((a, b) => a + b, 0) / ok.length, max: Math.max(...ok),
      jitter: 2.4, loss: 100 * (hist.length - ok.length) / hist.length, samples: hist.length, hist: [...hist] }; };
  const GB = 1073741824;
  // Two demo plugins so the Settings cards and the optional dashboard surfaces have something to show.
  // Kiosk can Open and Guide; Humanizer only Guides (no `open`, no linked dropdown row).
  const pluginList = [
    { id: "kiosk", name: "Kiosk", enabled: true, refreshSeconds: 60, timeoutSeconds: 5, render: "menu-bar", description: "Shows the kiosk's state without opening it.", guide: "https://example.com/kiosk/readme", open: "https://example.com/kiosk", openTarget: "https://example.com/kiosk", permissions: { network: false }, envKeys: [] },
    { id: "humanizer", name: "Humanizer", enabled: true, refreshSeconds: 30, timeoutSeconds: 5, render: "dashboard", description: "Rewrites a draft so it sounds like you.", guide: "https://example.com/humanizer", permissions: { network: false }, envKeys: [] },
  ];
  let settings = { bar: ["cpu", "mem", "ping"], bar_mode: "items", bar_labels: true, bar_interval_s: 2, widgets: { cpu: "line" }, ping_hosts: ["https://1.1.1.1/", "https://8.8.8.8/"], ping_interval_s: 2,
    ping_warn_ms: 200, loss_window: 50, loss_mode: "passive", active_interval_s: 30, active_burst: 5, dns_probe: true, captive_check: true, dns_auto_revert: false, public_ip: false,
    battery_interval_s: 0, bar_text_only: false, hotkeys: {}, menu_hide: [], update_beta: false, loss_warn_pct: 3, loss_bad_pct: 10, sep_opacity: 30, clock_12h: false, timer_sound: true, ui_keep_s: 5, update_check: true, lid: { action: "poweroff", delay_s: 1, when: "any", ignore_external: false, notify: false, dry_run: false, arm_at_launch: false, armed: false, hook_enabled: false, hook: "", hook_timeout_s: 5, cancel_on_open: true, sound: false, page_enabled: false, page_url: "", page_secs: 25 }, paused: false, dock_icon: false, material: "solid", awake: { display: true, notify: true, start_at_launch: false, low_battery: 15, on_power: false, apps: ["Xcode"], wifi: [], battery_above: 0, cpu_above: 0, lid: false, default_minutes: 0, end_action: "none", timer: false, max_temp_c: 0, calls: false, audio: false, schedule: false, schedule_days: [0, 1, 2, 3, 4], schedule_from: 540, schedule_to: 1020 }, clocks: ["America/New_York", "Europe/Berlin", "Asia/Tokyo"],
    alerts: { enabled: false, cpu_pct: 90, cpu_secs: 30, mem_critical: true, disk_free_pct: 10, battery_low: 20, battery_full: false, temp_c: 95, ping_ms: 0, loss_pct: 20, outage: true, captive: true, cooldown_min: 10, restart_days: 0, quiet_from: 0, quiet_to: 0, data_gb: 0, swap_gb: 0, battery_charged: 0, wifi_change: false, vpn: false, thermal: true, break_min: 0, drain_days: 0, calibrate_months: 0, calibrated_on: "", bluetooth_low: false, bluetooth_low_pct: 15, rule_cooldown: {}, webhook_url: "", weekly_summary: false, weekly_day: 0, weekly_hour: 9, weekly_sent: "" },
    powerbank: { min_battery: 15, max_temp_c: 85, screen_off: true, slow_updates: true, low_power: true, notify: true },
    schedule: { enabled: false, at: 1380, action: "poweroff", repeat: "daily", warn_s: 60, notify: true, dry_run: false },
    hide: { enabled: false, auto_rehide_s: 10, visible: ["com.apple.Safari"], hidden: ["com.getdropbox.dropbox"], show_new: true, always_hidden: ["com.spotify.client"], system_items: [0, 1, 2, 3, 4, 5, 6, 7, 8], hover: false, hover_delay_ms: 300, middle_click: true, empty_click: false, click_away: true, chevron: true, chevron_style: "chevron", middle_click_all: false },
    dvr_enabled: false, agent_history: false, leak_hours: 6, dvr_days: 2, hot_pack_hold: false, full_by: "", mode_auto: { meeting: false, battery: false, thermal: false }, layouts: { folders: [], snapshots: {}, internal: "", external: "" }, theme_install: null };
  const defaultSettings = structuredClone(settings);
  let awakeEnd = null, awake = false, powerbank = false, timer = null, hideMode = "all", pomodoro = null, search = "slack", modeName = "";
  const toggles = { dark_mode: false, desktop_icons: true, hidden_files: false };
  const charge = { supported: true, limit: 80, limits: [80, 85, 90, 95, 100] };
  const lid = { supported: true, helper: false, armed: false, armed_left: null, pending_left: null, skip_next: false, action: "power off", log: ["14:02:11  armed: closing the lid will power off", "14:05:40  lid closed: ignored, an external display is connected"] };
  const api = {
    dash: () => ({ version: "2.9.0", ping_warn_ms: settings.ping_warn_ms, loss_warn_pct: settings.loss_warn_pct, loss_bad_pct: settings.loss_bad_pct, battery_low_pct: settings.alerts.battery_low, pomodoro, paused: false, net_up: [99.88, 99.97], vpn_geo: "New York City, US", vpn_ip: "203.0.113.42", vpn_up_s: 11520, vpn_mtu: 1420, lid, awake, awake_left: awake ? (awakeEnd ? Math.max(0, Math.round(awakeEnd - Date.now() / 1000)) : null) : null, awake_trigger: awake, awake_why: "Claude Code is working", agents: [{ name: "Claude Code", pid: 4211, working: true }, { name: "OpenCode", pid: 5120, working: false }], awake_stats: [2, 5400], timer: timer ? [Math.max(1, timer - Math.floor(Date.now() / 1000)), 300] : null, hide: hideMode, powerbank,
      outages: [{ start: Math.floor(Date.now() / 1000) - 7200, end: Math.floor(Date.now() / 1000) - 7100 }, { start: Math.floor(Date.now() / 1000) - 86400, end: Math.floor(Date.now() / 1000) - 86400 + 45 }],
      snap: {
      host: "MacBook-Pro", os: "macOS 27.2.1", uptime: 191000, cpu: H.cpu.at(-1), cpu_user: H.cpu.at(-1) * 0.7, cpu_system: H.cpu.at(-1) * 0.3, cpu_idle: 100 - H.cpu.at(-1),
      cores: Array.from({ length: 14 }, () => walk(H.cpu.at(-1), 1, 99, 50)), pcores: 10, ecores: 4,
      load: [2.31, 2.02, 1.88], thermal: 1, low_power: false, vpn: ["utun4", "100.88.12.4"], cpu_hist: [...H.cpu], mem_used: 41 * GB, mem_total: 96 * GB, mem_app: 24 * GB, mem_wired: 6 * GB, mem_compressed: 11 * GB, mem_cached: 19 * GB, mem_free: 36 * GB,
      swap_used: 1.2 * GB, swap_total: 3 * GB, mem_pressure: 1, mem_hist: [...H.mem],
      gpu: H.gpu.at(-1), gpu_name: "Apple M3 Max", gpu_hist: [...H.gpu], gpu_temp: null, cpu_temp: 67.5, disk_used: 288 * GB, disk_total: 994 * GB, disk_read: 1.2e6, disk_write: 340e3, disk_read_all: 3.1e6, disk_write_all: 340e3,
      disks: [{ name: "Macintosh HD", mount: "/", used: 288 * GB, total: 994 * GB, removable: false }, { name: "Backup SSD", mount: "/Volumes/Backup", used: 410 * GB, total: 931 * GB, removable: true }],
      net_down: down, net_up: up, down_hist: [...H.down], up_hist: [...H.up], session_down: 3.2 * GB, session_up: 0.4 * GB, today_down: 8.9 * GB, today_up: 1.1 * GB, apps_today: [["Google Chrome", 4.1 * GB, 0.3 * GB], ["Claude", 1.2 * GB, 0.2 * GB], ["Steam", 2.0 * GB, 0.01 * GB], ["Safari", 0.4 * GB, 0.05 * GB]], apps_total: [7.7 * GB, 0.56 * GB],
      ifaces: [{ name: "en0", ips: ["192.168.1.24", "2a02:8109::24"] }],
      wifi: { on: true, ssid: null, rssi: -63, noise: -93, tx_rate: 288, channel: 44, band: 5, name_access: "ask" },
      battery: { percent: 83, charging: true, plugged: true, on_ac: true, full: false, cycles: 497, health: 89.3, temp_c: 31.5, adapter_watts: 96, watts: 38.6, minutes: 47, design_mah: 5700, design_mv: 11500, design_cycles: 1000 },
      cycles: { actual_cycles: 497, design_cycles: 1000, used_pct: 49.7, saved_cycles: 3.3, saved_low: -3.5, saved_high: 10.1, avoided_cycles: 11.55, avoided_low: 7.9, avoided_high: 15.2, calendar_cycles: 8.25, calendar_low: 5.1, calendar_high: 11.4, design_voltage_v: 11.5, voltage_source: "pack", ac_hours_per_day: 6.6, energy_wh: 6548.5, ac_hours: 266.2, avg_ac_w: 24.6, per_30d: 24.1, today_saved: 0.16, tracked_days: 41.2, since: "2026-10-25", samples: 11842, reset_gaps: 3, parked_hours: 84.5 },
      temps: [{ label: "PMU tdie1", c: 65.8 }, { label: "PMU tdie2", c: 68.3 }, { label: "PMU tdev1", c: 56.2 }, { label: "NAND CH0 temp", c: 43 }, { label: "gas gauge battery", c: 34 }],
      bluetooth: [{ name: "Magic Keyboard", percent: 72 }, { name: "Magic Trackpad", percent: 15 }, { name: "AirPods Pro", percent: 64 }],
      sensors: { fans: [{ rpm: 2410, min: 2317, max: 6898 }, { rpm: 0, min: 2502, max: 7450 }], power: [["System total", 58.4], ["Power adapter", 58.4], ["GPU", 0.18]], voltage: [["Power adapter", 19.5]], current: [["Power adapter", 3.0]], system_w: 58.4, cpu_mhz: [["Efficiency cores", 1648], ["Performance cores", 3204]], gpu_mhz: 444 } },
      ping: { targets: [sum("1.1.1.1", H.p1), sum("8.8.8.8", H.p2)],
        dns: [{ server: "192.168.1.1", ms: 6.2, system: true }, { server: "1.1.1.1", ms: 11.4, system: false }, { server: "8.8.8.8", ms: 14.9, system: false }, { server: "9.9.9.9", ms: null, system: false }],
        captive: { state: "ok", url: null }, public_ip: null } }),
    settings_get: () => settings, settings_defaults: () => structuredClone(defaultSettings), settings_set: ({ settings: s }) => (settings = s),
    mode: ({ name } = {}) => { if (name === "undo") name = ""; if (name === "off") name = ""; if (name != null) modeName = name; return { requested: modeName, effective: modeName || "normal", cost: modeName ? "reduced" : "normal", pending: false, available: ["gaming", "work", "meeting", "battery-saver", "cooldown"] }; },
    dvr: ({ minutes }) => Array.from({ length: Math.min(144, Math.max(12, Math.floor(minutes / 10))) }, (_, i) => ({ ts: Math.floor(Date.now() / 1000) - (143 - i) * 600, cpu: H.cpu[i % H.cpu.length], gpu: H.gpu[i % H.gpu.length], mem: 45 * GB, read: 5e5 + i * 900, write: 4e5 + i * 500, down: H.down[i % H.down.length], up: H.up[i % H.up.length], battery: 83, temp: 65 + (i % 7), system_watts: 18 + i % 11, charger_watts: 52, top: { cpu: "Xcode", mem: "Chrome", disk: "mds_stores" }, marks: i % 29 === 0 ? ["CPU spike"] : [] })),
    battery_history: () => Array.from({ length: 8 }, (_, i) => ({ date: `2026-${String(i + 1).padStart(2, "0")}-01`, health: 96 - i, cycles: 420 + i * 11, avoided_cycles: i * .7, charge_limit: 80 })), disk_history: () => Array.from({ length: 30 }, (_, i) => ({ date: `2026-11-${String(i + 1).padStart(2, "0")}`, device: "APPLE SSD", status: "Verified", written: i * 4e9, written_delta: 4e9, wear_used_pct: 3 + i * .08 })),
    agent_sessions: () => ({ active: [{ name: "Codex", pid: 2012, started_at: Date.now() - 320000, duration_secs: 320, peak_cpu_pct: 34.2, peak_system_gpu_pct: 12, thermal_throttling_observed: false, working: true }], recent: [{ name: "Claude Code", pid: 4211, started_at: Date.now() - 7200000, duration_secs: 2100, peak_cpu_pct: 78.4, peak_system_gpu_pct: 22, thermal_throttling_observed: true, working: false }] }), mcp_audit: () => [{ ts: Math.floor(Date.now() / 1000) - 30, tool: "system_snapshot", success: true }],
    copy_spec: () => "MacBook-Pro · macOS 27.2.1 · Apple M3 Max · 96 GB memory", screenshot: () => "Screenshot saved to Downloads", quicklook_reset: () => "Quick Look cache cleared",
    dvr_export: () => "/Downloads/topframe-incident.md", outages_export: () => "/Downloads/topframe-outages.csv", calibration_log: () => [{ ts: 1_797_000_000, start_pct: 100, cycles: 498, minutes: 312 }], calibration_export: () => "/Downloads/topframe-calibration.csv",
    folders_scan: ({ path }) => ({ folders: [{ path: `${path}/Projects`, bytes: 8.4e9 }, { path: `${path}/Library/Caches`, bytes: 3.1e9 }], unreadable: 2, cancelled: false }),
    folders_cancel: () => true, reveal_path: () => null,
    running_apps_light: () => Object.entries({ "com.apple.finder": "Finder", "com.apple.dt.Xcode": "Xcode", "com.apple.Safari": "Safari" }).map(([id, name]) => ({ id, name })),
    launch_app: () => "Opening app", bluetooth_set: ({ on }) => on ? "Bluetooth is on" : "Bluetooth is off",
    bluetooth_names: () => ({ names: ["AirPods Pro", "Magic Keyboard", "Magic Trackpad"] }),
    alert_history: () => [
      { at: Math.floor(Date.now() / 1000) - 120, key: "batt_low", title: "Battery low", outcome: "shown", reason: "" },
      { at: Math.floor(Date.now() / 1000) - 900, key: "ping", title: "Slow network", outcome: "held", reason: "quiet hours" },
      { at: Math.floor(Date.now() / 1000) - 3600, key: "cpu", title: "High CPU load", outcome: "blocked_by_mode", reason: "Gaming mode hides other notices" },
    ], alert_history_clear: () => null, alert_webhook_test: () => null,
    plugin_list: () => [...pluginList], plugin_gallery: () => ({ plugins: [], themes: [{ id: "nord-light", name: "Nord Light" }, { id: "matcha", name: "Matcha" }] }), theme_install: ({ source }) => { const r = { id: source, installed_at: Date.now() }; settings.theme_install = r; return r; },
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
    charge_get: () => charge, charge_set: ({ limit }) => Object.assign(charge, { limit }), charge_full: () => charge, wifi_power: () => null, wifi_scan: () => ({ at: Math.floor(Date.now() / 1000), name_access: "ask", networks: [
      { ssid: "Home-5G", rssi: -48, channel: 44, band: 5, security: "WPA3", joined: true }, { ssid: null, rssi: -63, channel: 6, band: 2, security: "WPA2", joined: false },
      { ssid: "Neighbour", rssi: -71, channel: 149, band: 5, security: "WPA2/WPA3", joined: false }, { ssid: "CoffeeGuest", rssi: -80, channel: 1, band: 2, security: "Open", joined: false } ],
      channels: [{ band: 2, channel: 1, count: 1 }, { band: 2, channel: 6, count: 1 }, { band: 5, channel: 44, count: 1 }, { band: 5, channel: 149, count: 1 }],
      least: [{ band: 2, channel: 11, count: 0 }, { band: 2, channel: 1, count: 1 }, { band: 2, channel: 6, count: 1 }, { band: 5, channel: 36, count: 0 }, { band: 5, channel: 40, count: 0 }, { band: 5, channel: 44, count: 1 }] }), wifi_name_access: () => "asked", energy_top: () => ({ top: [{ pid: 412, name: "Google Chrome", share: 31.2 }, { pid: 88, name: "WindowServer", share: 12.4 }, { pid: 901, name: "Xcode", share: 8.1 }], since_unplugged: [{ pid: 412, name: "Google Chrome", share: 38.9 }, { pid: 901, name: "Xcode", share: 14.5 }], unplugged_at: Math.floor(Date.now() / 1000) - 1500 }),update_check: () => ({ latest: "v0.7.0", url: "https://github.com/top-frame/top-frame", newer: false }),
    dns_info: () => ({ servers: ["192.168.1.1"], service: "Wi-Fi", interface: "en0", presets: ["default", "cloudflare", "google", "quad9", "114dns", "dnscrypt-proxy"] }),
    dns_benchmark: () => [{ key: "cloudflare", resolver: "Cloudflare · 1.1.1.1", median_ms: 12.4, samples: 5 }, { key: "google", resolver: "Google · 8.8.8.8", median_ms: 18.8, samples: 5 }, { key: "quad9", resolver: "Quad9 · 9.9.9.9", median_ms: 23.5, samples: 5 }], tls_expiry: () => ({ host: "1.1.1.1", port: 443, expires_unix: 1835769600, days_remaining: 331 }), net_connections: () => [{ pid: 9921, process: "Xcode", protocol: "TCP", local: "192.168.1.24:54002", remote: "104.18.12.123:443", state: "ESTABLISHED" }], proc_signal: () => "Process updated", proc_renice: () => "Process updated",
    dns_set: ({ preset } = {}) => (preset ? `DNS for Wi-Fi: ${preset}` : { __error: "missing argument `preset`" }), speed_test_cancel: () => null, speed_log: () => [], dns_flush_null: () => null, dns_set_custom: ({ servers }) => `DNS for Wi-Fi: ${servers}`, dns_flush: () => null,
    request_input_monitoring: () => ({ supported: true, input_monitoring: true }), hide_status: () => ({ supported: true, input_monitoring: false, active: false, mode: hideMode, backend: "assessment", note: "Experimental: hides the menu bar items of apps you do not keep visible. Uses a private macOS 27 API (same approach as Dimble)." }),
    hide_mode: ({ mode }) => { hideMode = mode; return { supported: true, active: mode !== "all", mode, backend: "assessment", note: "" }; },
    running_apps: () => [{ id: "com.apple.systemuiserver", name: "System extras (Siri, Time Machine, VPN…)" }, { id: "com.apple.Safari", name: "Safari" }, { id: "com.tailscale.ipn.macos", name: "Tailscale" }, { id: "com.spotify.client", name: "Spotify" }],
    lid_status: () => lid, lid_preview: () => Object.assign(lid, { pending_left: 5 }), lid_test: () => lid, lid_report: () => "Top Frame lid report (mock)", lid_arm: ({ minutes }) => Object.assign(lid, { armed: true, armed_left: minutes ? minutes * 60 : null }), lid_disarm: () => Object.assign(lid, { armed: false, armed_left: null, pending_left: null }),
    lid_skip: ({ on }) => Object.assign(lid, { skip_next: on }), lid_cancel: () => Object.assign(lid, { pending_left: null }), lid_hook_test: () => "The script finished in 0.2 s.", lid_helper_install: () => Object.assign(lid, { helper: true }), lid_helper_remove: () => Object.assign(lid, { helper: false, armed: false }), menubar_restart: () => "Restarted", update_install: () => "up to date", usage_history: () => ({ days: [["2026-11-24", 3.1e9, 4e8], ["2026-11-25", 5.2e9, 6e8], ["2026-11-26", 1.4e9, 2e8], ["2026-11-27", 8.8e9, 1.2e9], ["2026-11-28", 2.2e9, 3e8], ["2026-11-29", 6.1e9, 9e8]],
      app_days: [["2026-11-28", [["Google Chrome", 1.5e9, 1e8], ["Steam", 4e8, 1e7]]], ["2026-11-29", [["Claude", 2e9, 3e8], ["Google Chrome", 3e9, 2e8]]]] }),
    awake_set: ({ on }) => (awake = on), awake_start: ({ minutes } = {}) => { awake = true; awakeEnd = minutes ? Date.now() / 1000 + minutes * 60 : null; return true; }, awake_lid_set: ({ on, agents }) => { settings.awake[agents ? "agent_lid" : "lid"] = on; return on; }, timer_start: ({ secs }) => { timer = Math.floor(Date.now() / 1000) + secs; return null; }, timer_stop: () => { timer = null; pomodoro = null; return null; },
    icon_spacing_set: () => "Saved. Log out and back in to apply.", icon_spacing_get: () => 8, diagnostics: () => "Top Frame 0.7.0\nmacOS 27.2.1",
    search_take: () => { const q = search; search = ""; return q; },
    sys_toggles: () => toggles, sys_action: ({ id }) => { if (id in toggles) toggles[id] = !toggles[id]; return id === "eject" ? "Ejected 1 disk" : "Done"; },
    net_extra: () => ({ gateway: "192.168.1.1", vpn: ["utun4", "100.88.12.4"], thermal: "Fair", low_power: false }),
    port_check: ({ port }) => (port === 22 ? { __error: "Connection refused" } : 18.4), dns_lookup: () => ({ ips: ["93.184.215.14", "2606:2800:21f:cb07:6820:80da:af6b:8b2c"], ms: 12.7 }),
    wake_on_lan: () => "Magic packet sent", time_machine: () => ({ running: true, phase: "Copying", percent: 42 }),
    startup_items: () => [{ name: "TopFrame", path: "/Users/you/Library/LaunchAgents/TopFrame.plist", kind: "Launch agent (you)", program: "/Applications/Top Frame.app/Contents/MacOS/barwatch", enabled: true, own: true }, { name: "com.example.updater", path: "/Library/LaunchAgents/com.example.updater.plist", kind: "Launch agent (all users)", program: "/Library/Application Support/Example/updater", enabled: false, own: false }],
    login_items: () => [{ name: "Dropbox", path: "/Applications/Dropbox.app/", kind: "Login item", program: null, enabled: true, own: false }], open_login_settings: () => null,
    now_playing: () => ({ app: "Spotify", state: "playing", track: "Midnight City", artist: "M83" }), media: () => null,
    pomodoro_start: ({ work, rest, rounds }) => { pomodoro = { work: work * 60, rest: rest * 60, round: 1, rounds, on_break: false }; timer = Math.floor(Date.now() / 1000) + work * 60; return null; },
    export_file: ({ name }) => "/Users/you/Downloads/" + name,
    hotkeys_default: () => [{ id: "toggle", default: "Alt+Cmd+Comma", what: "Reveal or hide menu bar icons" }, { id: "reveal_all", default: "Ctrl+Alt+Cmd+Comma", what: "Reveal every icon" }, { id: "dashboard", default: "Alt+Cmd+Period", what: "Open the dashboard" }, { id: "find", default: "Alt+Cmd+KeyK", what: "Find a menu bar app" }, { id: "awake", default: "Alt+Cmd+KeyA", what: "Keep awake on or off" }, { id: "pause", default: "Alt+Cmd+KeyP", what: "Pause or resume monitoring" }, { id: "timer", default: "", what: "Start or stop the timer" }],
    autostart_get: () => false, autostart_set: () => null, open_url: () => null, open_settings: () => null, open_welcome: () => null, quit: () => null, open_menubar_settings: () => null, open_activity_monitor: () => null, power_action: () => null, proc_quit: () => "asked to quit",
  };
  window.__TAURI__ = { core: { invoke: async (name, a) => { const { cmd, args } = a || {}; return api[cmd || name] ? api[cmd || name](args || {}) : null; } } };
})();
