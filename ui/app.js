"use strict";
(() => {
  const VIEW = window.__VIEW === "settings" ? "settings" : "popover";
  const NS = "http://www.w3.org/2000/svg";
  const HIST = 90;
  const root = document.getElementById("root");

  // ------------------------------------------------------------ helpers
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const initialState = window.__INITIAL_STATE__ || {};
  try { delete window.__INITIAL_STATE__; } catch (_) { window.__INITIAL_STATE__ = null; }
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };
  const wrapEl = (cls, ...kids) => { const d = el("div", cls); d.append(...kids.filter((k) => k != null)); return d; };
  const tplCache = new Map();
  /** Builds an element from a trusted static template (never put data into these). */
  const tpl = (html) => {
    const key = html.trim();
    if (key.length <= 256) {
      let t = tplCache.get(key);
      if (!t) { t = document.createElement("template"); t.innerHTML = key; if (tplCache.size >= 128) tplCache.clear(); tplCache.set(key, t); }
      return t.content.firstElementChild.cloneNode(true);
    }
    const d = document.createElement("div"); d.innerHTML = key; return d.firstElementChild;
  };
  const refs = (node) => { const r = {}; $$("[data-r]", node).forEach((n) => (r[n.dataset.r] = n)); return r; };
  const call = async (cmd, args) => {
    const initialKey = cmd === "settings_get" ? (initialState.settings ? "settings" : "settings_get") : cmd;
    if ((cmd === "dash" || cmd === "settings_get") && initialState[initialKey]) { const value = initialState[initialKey]; initialState[initialKey] = null; return value; }
    try { return await window.__TAURI__.core.invoke("rpc", { cmd, args: args || null }); } catch (e) { return { __error: String(e) }; }
  };
  /** Commands of the window process itself (not the tray process). */
  const native = (name) => { try { return window.__TAURI__.core.invoke(name).catch(() => {}); } catch (_) { return null; } };
  const closeWindow = () => native("close_window");
  const ok = (v) => v != null && !v.__error;
  /** For actions: many commands answer null on success, so only an error object counts as failure. */
  const done = (v) => !(v && v.__error);
  const failToast = (r) => { if (!done(r)) toast(errText(r), true); };
  /** The backend's message when there is one; otherwise names the action, so "Could not start the timer" beats "Failed". */
  const errText = (v, action) => (v && v.__error) || (action ? `Could not ${action}` : "Failed");
  /** Shows the outcome of an action in a .msg line: `text` when it worked, the error otherwise. */
  const say = (n, r, text) => { n.className = done(r) ? "msg" : "msg err"; n.textContent = done(r) ? text : errText(r); };
  // View preferences live in web storage, shared by the dashboard and the settings window.
  const pref = (k, d) => { try { return localStorage.getItem("bw-" + k) || d; } catch (_) { return d; } };
  const setPref = (k, v) => { try { localStorage.setItem("bw-" + k, v); } catch (_) { /* private mode */ } };
  /** "HH:MM" -> minutes after midnight, or null. */
  const hhmmMin = (v) => { const m = /^(\d{1,2}):(\d{2})$/.exec(String(v || "").trim()); return m ? Math.min(1439, Number(m[1]) * 60 + Math.min(59, Number(m[2]))) : null; };
  /** "dark" or "light" for the schedule appearance: dark from schedule-dark until schedule-light. */
  const scheduleMode = (now = new Date()) => {
    const d0 = hhmmMin(pref("schedule-dark", "20:00")), d1 = hhmmMin(pref("schedule-light", "07:00"));
    if (d0 == null || d1 == null || d0 === d1) return "light";
    const m = now.getHours() * 60 + now.getMinutes();
    return (d0 < d1 ? m >= d0 && m < d1 : m >= d0 || m < d1) ? "dark" : "light";
  };
  // Pinned command-palette commands (labels) and named Overview layout presets.
  const cmdPins = () => { try { const v = JSON.parse(localStorage.getItem("bw-cmd-pins") || "[]"); return Array.isArray(v) ? v.filter((x) => typeof x === "string") : []; } catch (_) { return []; } };
  const setCmdPins = (list) => { try { localStorage.setItem("bw-cmd-pins", JSON.stringify([...new Set(list)].slice(0, 12))); } catch (_) { /* private mode */ } };
  const LAYOUT_PREFS = ["modules", "open-mods", "quick"];
  const readLayouts = () => { try { const v = JSON.parse(localStorage.getItem("bw-layout-presets") || "{}"); return v && typeof v === "object" && !Array.isArray(v) ? v : {}; } catch (_) { return {}; } };
  const writeLayouts = (all) => { try { localStorage.setItem("bw-layout-presets", JSON.stringify(all)); } catch (_) { /* private mode */ } };
  const currentLayout = () => ({ modules: modulesShown().join(), "open-mods": pref("open-mods", ""), quick: quickShown() ? "on" : "off" });
  /** Puts a saved Overview arrangement back. One saved before 5.0 names tiles and cards: it is read like the old settings. */
  function applyLayout(L) {
    const was = (k) => String((L && L[k]) || "");
    setPref("modules", was("modules") || modulesBefore(was).join());
    setPref("open-mods", was("open-mods"));
    setPref("quick", was("quick") || (was("cards").split(",").includes("quick") ? "off" : "on"));
    if (lastDash) updateOverview(lastDash);
  }

  // ------------------------------------------------------------ themes (Settings › Appearance)
  // id, name, scheme (auto: follows the Mac or the Appearance choice) and six preview colours. The colours
  // themselves live in themes.css; the preview colours here are the panel, bar, accent and three modules.
  const THEMES = [
    {"id": "system", "name": "System", "scheme": "auto", "c": ["#f2f2f7", "#1c1c1e", "#0a84ff", "#34c759", "#af52de", "#ff9500"]}, 
    {"id": "graphite", "name": "Graphite", "scheme": "auto", "c": ["#e5e5ea", "#2c2c2e", "#8e8e93", "#34c759", "#a1a1a6", "#636366"]}, 
    {"id": "contrast", "name": "High Contrast", "scheme": "auto", "c": ["#ffffff", "#000000", "#0040dd", "#007d1b", "#d70015", "#000000"]}, 
    {"id": "midnight", "name": "Midnight", "scheme": "dark", "c": ["#0f162b", "#18213d", "#5b8cff", "#4ade80", "#a78bfa", "#fb923c"]}, 
    {"id": "nord", "name": "Nord", "scheme": "dark", "c": ["#323946", "#3b4252", "#88c0d0", "#a3be8c", "#b48ead", "#d08770"]}, 
    {"id": "dracula", "name": "Dracula", "scheme": "dark", "c": ["#282a36", "#343746", "#bd93f9", "#50fa7b", "#bd93f9", "#ffb86c"]}, 
    {"id": "solarized-light", "name": "Solarized Light", "scheme": "light", "c": ["#fdf6e3", "#fffbee", "#268bd2", "#859900", "#6c71c4", "#cb4b16"]}, 
    {"id": "solarized-dark", "name": "Solarized Dark", "scheme": "dark", "c": ["#032f3b", "#073642", "#268bd2", "#859900", "#6c71c4", "#cb4b16"]}, 
    {"id": "latte", "name": "Catppuccin Latte", "scheme": "light", "c": ["#eff1f5", "#ffffff", "#8839ef", "#40a02b", "#8839ef", "#fe640b"]}, 
    {"id": "mocha", "name": "Catppuccin Mocha", "scheme": "dark", "c": ["#1e1e2e", "#313244", "#cba6f7", "#a6e3a1", "#cba6f7", "#fab387"]}, 
    {"id": "tokyo-night", "name": "Tokyo Night", "scheme": "dark", "c": ["#1a1b26", "#24283b", "#7aa2f7", "#9ece6a", "#bb9af7", "#ff9e64"]}, 
    {"id": "gruvbox", "name": "Gruvbox", "scheme": "dark", "c": ["#282828", "#3c3836", "#fe8019", "#b8bb26", "#d3869b", "#fe8019"]}, 
    {"id": "rose-pine", "name": "Rosé Pine", "scheme": "dark", "c": ["#1f1d2e", "#26233a", "#ebbcba", "#56949f", "#c4a7e7", "#ea9a97"]}, 
    {"id": "monokai", "name": "Monokai", "scheme": "dark", "c": ["#272822", "#3e3d32", "#a6e22e", "#a6e22e", "#ae81ff", "#fd971f"]}, 
    {"id": "ocean", "name": "Ocean", "scheme": "dark", "c": ["#08222f", "#0d3040", "#22d3ee", "#34d399", "#a78bfa", "#fb923c"]}, 
    {"id": "forest", "name": "Forest", "scheme": "dark", "c": ["#13211a", "#1b2e24", "#4ade80", "#4ade80", "#c4b5fd", "#fb923c"]}, 
    {"id": "sunset", "name": "Sunset", "scheme": "light", "c": ["#fff4ee", "#ffffff", "#f2643d", "#22a55a", "#a855f7", "#f2643d"]}, 
    {"id": "paper", "name": "Paper", "scheme": "light", "c": ["#fbfbf8", "#ffffff", "#0969da", "#1a7f37", "#8250df", "#bc4c00"]},
    {"id": "candy-cane", "name": "Candy Cane", "scheme": "light", "c": ["#fff1f2", "#ffe4e6", "#d81e3f", "#15803d", "#db2777", "#ea580c"]},
    {"id": "snowfall", "name": "Snowfall", "scheme": "light", "c": ["#f3f7fd", "#e6effc", "#2f6fed", "#15803d", "#7c3aed", "#0891b2"]},
    {"id": "evergreen", "name": "Evergreen", "scheme": "dark", "c": ["#07130d", "#122c1e", "#d4af37", "#34d399", "#f9a8d4", "#fb923c"]},
    {"id": "midnight-gold", "name": "Midnight Gold", "scheme": "dark", "c": ["#08080f", "#1a1a28", "#e6b450", "#22c55e", "#fb7185", "#f59e0b"]},
    {"id": "string-lights", "name": "String Lights", "scheme": "dark", "c": ["#07180f", "#0e2718", "#e5484d", "#34d399", "#fcd34d", "#67e8f9"]},
    { id: "nord-light", name: "Nord Light", scheme: "light", c: ["#e5e9f0", "#fff", "#5e81ac", "#a3be8c", "#b48ead", "#d08770"] },
    { id: "gruvbox-light", name: "Gruvbox Light", scheme: "light", c: ["#f2e5bc", "#fbf1c7", "#af3a03", "#79740e", "#b16286", "#b57614"] },
    { id: "synthwave-84", name: "Synthwave ’84", scheme: "dark", c: ["#241b2f", "#342744", "#ff7edb", "#72f1b8", "#b893ff", "#fede5d"] },
    { id: "kanagawa", name: "Kanagawa", scheme: "dark", c: ["#1f1f28", "#363646", "#7e9cd8", "#76946a", "#957fb8", "#ffa066"] },
    { id: "everforest", name: "Everforest", scheme: "dark", c: ["#2d353b", "#3d484d", "#a7c080", "#a7c080", "#d699b6", "#e69875"] },
    { id: "ayu-mirage", name: "Ayu Mirage", scheme: "dark", c: ["#1f2430", "#2d3343", "#ffcc66", "#bae67e", "#d4bfff", "#ffad66"] },
    { id: "solar-flare", name: "Solar Flare", scheme: "dark", c: ["#18262f", "#29434e", "#f5a623", "#91c36c", "#b39ddb", "#ef5350"] },
    { id: "oled-pure-black", name: "OLED Pure Black", scheme: "dark", c: ["#000000", "#090909", "#0a84ff", "#30d158", "#bf5af2", "#ff9f0a"] },
    { id: "matcha", name: "Matcha", scheme: "light", c: ["#e8f0df", "#fff", "#4f8a5b", "#4f8a5b", "#85679c", "#c7793c"] },
    { id: "blueprint", name: "Blueprint", scheme: "dark", c: ["#102a43", "#1e4b73", "#53b1fd", "#8bd450", "#c792ea", "#ff9e64"] },
    { id: "bubbly", name: "Bubbly", scheme: "light", c: ["#fdf1fb", "#ffe6f6", "#ff4fb3", "#22c55e", "#a855f7", "#ff8a3d"] },
    { id: "sunrise", name: "Sunrise", scheme: "light", c: ["#fff2e3", "#ffffff", "#ff7a1a", "#2e9e5b", "#9b5de5", "#f97316"] },
    { id: "sakura", name: "Sakura", scheme: "light", c: ["#fff4f8", "#ffe9f1", "#e8618c", "#58a96b", "#8f7ae6", "#e88a4c"] },
    { id: "aurora", name: "Aurora", scheme: "dark", c: ["#0a1526", "#10203a", "#2ee8b5", "#5df08b", "#a78bfa", "#4d9fff"] },
    { id: "cocoa", name: "Cocoa", scheme: "dark", c: ["#241a14", "#30231b", "#f2a65a", "#9bc97a", "#c09ad6", "#e76f51"] },
    { id: "gingerbread", name: "Gingerbread", scheme: "light", c: ["#fffaf3", "#f7e3cc", "#c0562b", "#3f8f4d", "#8b5ca8", "#d2691e"] },
    { id: "frosted", name: "Frosted", scheme: "light", c: ["#ffffff", "#dfeefb", "#2e86c8", "#2f9e7e", "#7a6fd0", "#dd7a3a"] }];
  /** Colour variables a custom theme may set (export writes these, import accepts any --name). */
  const THEME_VARS = ["--bg", "--panel", "--bar", "--fg", "--fg2", "--fg3", "--accent", "--ok", "--warn", "--bad", "--blue", "--cyan", "--teal", "--mint", "--green", "--yellow", "--orange", "--red", "--pink", "--purple", "--indigo", "--gray"];
  const cleanVars = (o) => Object.fromEntries(Object.entries(o && typeof o === "object" ? o : {}).filter(([k, v]) => /^--[a-z0-9-]{1,40}$/.test(k) && typeof v === "string" && v.length < 200 && !/[;{}<>]/.test(v)));
  function applyInstalledTheme(record) {
    if (!record || !record.id) return;
    const marker = `${record.id}:${record.installed_at || ""}`;
    if (pref("theme-install", "") === marker) return;
    const t = THEMES.find((x) => x.id === record.id);
    if (!t && record.vars) {
      const vars = cleanVars(record.vars);
      setPref("customtheme", Object.keys(vars).length ? JSON.stringify(vars) : "");
      if (record.scheme === "light" || record.scheme === "dark") setPref("appearance", record.scheme);
    }
    if (t || record.vars) { setPref("theme", t ? t.id : "system"); setPref("theme-install", marker); applyTheme(); }
  }
  window.__applyInstalledTheme = (r) => applyInstalledTheme(r); // the plugin gallery installs themes too (#82)
  // ------------------------------------------------------------ Christmas lights (Settings › Appearance)
  // The bulbs of the string that hangs across the top of the window. The wire is drawn by CSS
  // (`.lights::before`, one stretched SVG); the bulbs are placed here, on the same curve, so they
  // follow the window's width. Off unless the "Christmas lights" switch is on.
  const BULBS = ["#ff453a", "#34c759", "#0a84ff", "#ff9f0a", "#ffd60a", "#ff375f"];
  let lightsEl = null;
  /** The wire is a quadratic from (0,10) to (1000,10); y(f) is its height at a fraction `f` across. */
  const wireY = (f) => 10 + 80 * f * (1 - f);
  function buildLights() {
    const n = Math.max(10, Math.min(24, Math.round(innerWidth / 74)));
    const box = el("div", "lights");
    for (let i = 0; i < n; i++) {
      const f = (i + 0.5) / n, b = el("i");
      b.style.left = (f * 100).toFixed(2) + "%";
      b.style.top = wireY(f).toFixed(2) + "px";
      b.style.setProperty("--c", BULBS[(i * 5) % BULBS.length]);
      // All bulbs share one 3.4s cycle, just started at a different point, so they twinkle apart.
      b.style.setProperty("--d", (-(i * 0.73) % 3.4).toFixed(2) + "s");
      box.append(b);
    }
    return box;
  }
  /** Shows or hides the lights. Cheap and idempotent, so every tick can call it. */
  function syncLights(on) {
    document.body.classList.toggle("lights-on", !!on);
    if (lightsEl && !lightsEl.isConnected) lightsEl = null;
    if (!on) { if (lightsEl) { lightsEl.remove(); lightsEl = null; } return; }
    if (lightsEl) return;
    lightsEl = buildLights();
    document.body.append(lightsEl); // on body, not in .app: the dashboard and Settings both get them
  }
  // ------------------------------------------------------------ Snow (Settings › Appearance)
  // A few dozen flakes drifting down the window. Only transform and opacity animate, so the
  // compositor does the whole thing. Off unless the "Snow" switch is on; hidden under Reduce Motion.
  let snowEl = null;
  function buildSnow() {
    const n = Math.max(14, Math.min(30, Math.round(innerWidth / 48))), box = el("div", "snow");
    for (let i = 0; i < n; i++) {
      const rnd = (k) => { const v = Math.sin((i + 1) * k) * 43758.5453; return Math.abs(v - Math.floor(v)); };
      const f = el("i");
      f.style.left = ((i * 100) / n + rnd(7.3) * (60 / n)).toFixed(2) + "%";
      f.style.setProperty("--s", (3 + Math.round(rnd(1.7) * 6)) + "px");
      f.style.setProperty("--t", (7 + rnd(2.3) * 9).toFixed(2) + "s");
      f.style.setProperty("--d", (-rnd(3.1) * 16).toFixed(2) + "s");
      f.style.setProperty("--x", Math.round((rnd(4.4) - 0.5) * 70) + "px");
      box.append(f);
    }
    return box;
  }
  /** Shows or hides the snow. Cheap and idempotent, like the lights. */
  function syncSnow(on) {
    if (snowEl && !snowEl.isConnected) snowEl = null;
    if (!on) { if (snowEl) { snowEl.remove(); snowEl = null; } return; }
    if (snowEl) return;
    snowEl = buildSnow();
    document.body.append(snowEl);
  }
  let themeKey = "";
  /** Applies the theme prefs; cheap when nothing changed, so every tick can call it (the settings window may change them). */
  function applyTheme() {
    // A theme can disappear between versions (or a custom id can be mistyped). Fall back to System
    // instead of leaving the gallery with no selection and the palette with no checkmark.
    let id = pref("theme", "system");
    if (!THEMES.some((t) => t.id === id)) { id = "system"; setPref("theme", id); }
    // Focus theme rule: while a Focus is running, use the theme the rule names (if any).
    const foc = lastDash && lastDash.personal && lastDash.personal.focus, ft = pref("focus-theme", "");
    const focusThemed = !!(ft && foc && foc.state === "active" && THEMES.some((t) => t.id === ft));
    if (focusThemed) id = ft;
    syncLights(pref("lights", "") === "on");
    syncSnow(pref("snow", "") === "on");
    // "schedule" follows the two times (dark from … until …), checked again every 20 s below.
    const rawMode = pref("appearance", "auto"), mode = rawMode === "schedule" ? scheduleMode() : rawMode, acc = pref("accent", ""), zoom = pref("textsize", "100"), dense = pref("density", "") === "compact", custom = pref("customtheme", "");
    const key = [id, focusThemed, rawMode, mode, acc, zoom, dense, custom].join("|");
    if (key === themeKey) return;
    themeKey = key;
    const h = document.documentElement, st = h.style, th = THEMES.find((t) => t.id === id) || THEMES[0];
    h.dataset.theme = th.id;
    h.classList.toggle("dense", dense);
    [...st].filter((p) => p.startsWith("--")).forEach((p) => st.removeProperty(p));
    let vars = {}; try { vars = cleanVars(JSON.parse(custom || "{}")); } catch (_) { /* a broken custom theme is ignored */ }
    Object.entries(vars).forEach(([k, v]) => st.setProperty(k, v));
    if (/^#[0-9a-f]{6}$/i.test(acc)) st.setProperty("--accent", acc);
    const textScale = Math.min(2, Math.max(0.9, Number(zoom) / 100 || 1));
    h.classList.toggle("large-text", textScale >= 1.5);
    if (textScale !== 1) st.setProperty("--zoom", textScale);
    // A light or dark theme sets the window's appearance, so the stylesheet's dark-mode rules follow it.
    const scheme = th.scheme !== "auto" ? th.scheme : mode === "auto" ? "" : mode;
    st.colorScheme = scheme;
    try { window.__TAURI__.core.invoke("set_theme", { mode: scheme || "auto" }).catch(() => {}); } catch (_) { /* mock */ }
  }
  // The scheduled appearance flips at its two times even while a window stays open.
  setInterval(() => { if (pref("appearance", "auto") === "schedule") applyTheme(); }, 20000);
  function applyMotion() { document.documentElement.dataset.motion = pref("animation", "snappy"); }
  // Another window changed a preference: apply it here too, now (#120).
  addEventListener("storage", (e) => {
    if (!e.key || /^bw-(theme|appearance|accent|textsize|density|customtheme|lights|snow|schedule-dark|schedule-light|focus-theme)$/.test(e.key)) applyTheme();
    if (!e.key || e.key === "bw-animation") applyMotion();
    if (!e.key || /^bw-(modules|open-mods|quick|units|temp|sensors)$/.test(e.key)) { syncUnits(); sensorsOpen = pref("sensors", "grouped") === "all"; if (typeof lastDash !== "undefined" && lastDash) scheduleRender(lastDash); }
    if (!e.key || e.key === "bw-speed") onSpeedStorage();
  });
  /** "Alt+Cmd+Comma" → "⌥⌘,". */
  const KEYSYM = { Comma: ",", Period: ".", Slash: "/", Semicolon: ";", Quote: "'", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Minus: "-", Equal: "=", Backquote: "`", Space: "Space" };
  const accelText = (a) => (!a ? "Off" : a.split("+").map((p) => ({ Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Cmd: "⌘" })[p] || KEYSYM[p] || p.replace(/^(Key|Digit)/, "")).join(""));
  /** A KeyboardEvent.code Top Frame can bind (the tray checks the same list). */
  const bindable = (c) => /^(Key[A-Z]|Digit[0-9]|F([1-9]|1[0-9]|20))$/.test(c) || c in KEYSYM;
  // Local date, not UTC: an export made at 19:00 in California is still the 9th, not the 10th.
  const isoDay = (ago = 0) => { const d = new Date(); d.setDate(d.getDate() - ago); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
  async function exportUsage() {
    const h = await call("usage_history"); if (!ok(h)) return h;
    const rows = (Array.isArray(h) ? h : h.days || []).map(([d, a, b]) => `${d},${Math.round(a)},${Math.round(b)}`);
    return call("export_file", { name: `topframe-usage-${isoDay()}.csv`, text: ["date,download_bytes,upload_bytes", ...rows].join("\n") + "\n" });
  }
  async function exportSnapshot() {
    const d = await call("dash"); if (!ok(d)) return d;
    return call("export_file", { name: `topframe-snapshot-${isoDay()}.json`, text: JSON.stringify(d, null, 2) });
  }
  // The Mac toolbox: [id, palette label, palette keywords, button label]. The first three are switches.
  const MAC_ACTIONS = [["dark_mode", "Toggle Dark Mode", "appearance night light", "Dark Mode"], ["desktop_icons", "Show or hide desktop icons", "clean desk presentation", "Desktop icons"], ["hidden_files", "Show or hide hidden files", "finder dotfiles", "Hidden files"],
    ["restart_finder", "Restart Finder", "relaunch", "Restart Finder"], ["restart_dock", "Restart the Dock", "relaunch", "Restart Dock"], ["screen_saver", "Start the screen saver", "lock away", "Screen saver"],
    ["mic_mute", "Mute or unmute the microphone", "mic input silence", "Mute mic"], ["eject", "Eject all external disks", "unmount usb drive", "Eject disks"]];
  const THERMAL = ["Nominal", "Fair", "Serious", "Critical"];
  /** One Mac toolbox action. Eject asks first: it can fail a backup or copy still writing to a disk (#529). Null when cancelled. */
  async function runMac(id, label) {
    if (id === "eject" && !(await window.TopFrameDialogs.confirm("Eject every external disk? A backup or copy still writing to one may fail.", { title: "Eject all external disks?", confirmLabel: "Eject", danger: true }))) return null;
    const r = await call("sys_action", { id }); toast(ok(r) ? r : errText(r, label.toLowerCase()), !ok(r)); return r;
  }
  // Re-read every tick: the Settings window can change these while the dashboard is open, and they
  // used to be read once at load, so switching units did nothing until the window was reopened.
  let bits = pref("units", "bytes") === "bits", fahrenheit = pref("temp", "c") === "f";
  const syncUnits = () => { bits = pref("units", "bytes") === "bits"; fahrenheit = pref("temp", "c") === "f"; };
  const tmp = (c, d = 0) => (fahrenheit ? (c * 9) / 5 + 32 : c).toFixed(d) + " °" + (fahrenheit ? "F" : "C");
  const rate = (b) => {
    let v = Math.max(0, b || 0) * (bits ? 8 : 1), i = 0; const base = bits ? 1000 : 1024;
    while (v >= 999.5 && i < 3) { v /= base; i++; }
    return (i === 0 || v >= 9.95 ? v.toFixed(0) : v.toFixed(1)) + " " + (bits ? ["b", "Kb", "Mb", "Gb"] : ["B", "KB", "MB", "GB"])[i];
  };
  // Successes hide after 1.3 s; errors go to the assertive #toast-alert region and stay six seconds. Hover or focus pauses the timer.
  /** Speaks a quiet confirmation (a card moved) through an off-screen polite region. */
  const announce = (t) => { let r = $("#sr-live"); if (!r) { r = el("div"); r.id = "sr-live"; r.setAttribute("role", "status"); r.setAttribute("aria-live", "polite"); r.style.cssText = "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)"; document.body.append(r); } r.textContent = ""; setTimeout(() => (r.textContent = t), 30); };
  const toastHide = () => { clearTimeout(toast.t); toast.t = setTimeout(() => toast.el.classList.remove("on"), toast.err ? 6000 : 1300); };
  const toast = (t, err) => {
    const e = $(err ? "#toast-alert" : "#toast"), other = $(err ? "#toast" : "#toast-alert");
    if (!e) return;
    if (other) { other.classList.remove("on"); other.textContent = ""; }
    clearTimeout(toast.t); toast.el = e; toast.err = !!err;
    e.textContent = t; e.classList.add("on");
    e.onpointerenter = e.onfocusin = () => clearTimeout(toast.t);
    e.onpointerleave = e.onfocusout = toastHide;
    if (!e.matches(":hover")) toastHide();
  };
  const size = (b) => { let v = Math.max(0, b || 0), i = 0; while (v >= 1023.5 && i < 4) { v /= 1024; i++; } return v.toFixed(i > 2 ? 1 : v >= 100 || i === 0 ? 0 : 1) + " " + ["B", "KB", "MB", "GB", "TB"][i]; };
  const gb = (b) => (b / 1073741824).toFixed(1) + " GB";
  // Values >= 100 GiB drop decimals to keep dashboard cards from overflowing.
  const ONE_HUNDRED_GIB = 100 * 1024 ** 3;
  const gbn = (b) => (b / 1024 ** 3).toFixed(b >= ONE_HUNDRED_GIB ? 0 : 1);
  const ms = (v) => (v == null || !isFinite(v) ? "—" : (v < 9.95 ? v.toFixed(1) : v.toFixed(0)) + " ms");
  // The Wi-Fi band arrives as 2, 5 or 6. "2" is the 2.4 GHz band, never a 2 GHz one.
  const bandText = (b) => (b === 2 ? "2.4 GHz" : b === 5 ? "5 GHz" : b === 6 ? "6 GHz" : "");
  const pct = (v) => Math.round(v || 0) + "%";
  /** Cycle-equivalents with a sign when negative: "-1.20", "0.35". */
  const cyc = (v, d = 2) => (Number.isFinite(v) ? v.toFixed(d) : "—");
  const uptime = (s) => { s = Math.max(0, Math.floor(s || 0)); const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60); return d ? `${d}d${h ? ` ${h}h` : ""}` : h ? `${h}h${m ? ` ${m}m` : ""}` : `${m}m`; };
  const mmss = (s) => { s = Math.max(0, Math.round(s)); const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60, pad = (n) => String(n).padStart(2, "0"); return h ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`; };
  const dur = (s) => { s = Math.max(0, Math.floor(s || 0)); const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60; return h ? [h + "h", m ? m + "m" : "", sec ? sec + "s" : ""].filter(Boolean).join(" ") : m ? [m + "m", sec ? sec + "s" : ""].filter(Boolean).join(" ") : `${sec}s`; };
  const clean = (n) => String(n).replace(/\.app$/i, "");
  /** "45" → 45 minutes; "18:30" or "6:30 pm" → minutes until that time (tomorrow if it has passed). 1-1440, else null. */
  function minutesFrom(text, now = new Date()) {
    const t = String(text).trim().toLowerCase();
    let m = null;
    const d = t.match(/^(?:(\d{1,2})\s*h\s*(?:(\d{1,2})\s*m)?|(\d{1,4})\s*m)$/);
    if (/^\d{1,4}$/.test(t)) m = Number(t);
    else if (d) { if (d[2] != null && Number(d[2]) > 59) return null; m = d[1] != null ? Number(d[1]) * 60 + Number(d[2] || 0) : Number(d[3]); }
    else {
      const c = t.match(/^(\d{1,2})[:.](\d{2})\s*(am|pm)?$/);
      if (c) {
        let h = Number(c[1]); const min = Number(c[2]);
        if (c[3]) { if (h < 1 || h > 12) return null; h = (h % 12) + (c[3] === "pm" ? 12 : 0); }
        if (h > 23 || min > 59) return null;
        const at = new Date(now); at.setHours(h, min, 0, 0);
        if (at <= now) at.setDate(at.getDate() + 1);
        m = Math.max(1, Math.round((at - now) / 60000)); // 18:30 at 18:29:45 is "in 1 minute", not invalid
      }
    }
    return m != null && m >= 1 && m <= 1440 ? m : null;
  }
  window.__minutesFrom = minutesFrom; // for the UI self-test
  // Self-check of the accepted and rejected forms: a mismatch is logged at load, not found by a user later.
  [["90", 90], ["45m", 45], ["1h", 60], ["1h30m", 90], ["1h 30m", 90], ["25h", null], ["1h 75m", null], ["0", null]].forEach(([s, want]) => { if (minutesFrom(s) !== want) console.error("minutesFrom self-check failed for", s); });
  const set = (node, t) => { if (node && node.textContent !== t) node.textContent = t; };
  /** Writes an inline style / attribute / hidden flag only when it changed: no style invalidation on quiet ticks. */
  const css = (n, p, v) => { if (n["_" + p] !== v) { n["_" + p] = v; n.style[p] = v; } };
  const attr = (n, k, v) => { if (n["_a" + k] !== v) { n["_a" + k] = v; n.setAttribute(k, v); } };
  const hide = (n, h) => { if (n.hidden !== h) n.hidden = h; };
  /** "<big><i>unit</i></big>" updated in place: a text node and an <i>, never rebuilt. */
  const bigUnit = (n, v, u) => {
    // A placeholder ("—") is a lone text node: it would serve as both number and unit.
    if (n.lastChild?.tagName !== "I") n.replaceChildren(document.createTextNode(""), el("i"));
    if (n.firstChild.data !== v) n.firstChild.data = v;
    set(n.lastChild, u);
  };
  /** Rebuilds `node`'s children only when `key` changed: no DOM churn on quiet ticks. */
  const swap = (node, key, build) => { if (node.dataset.k !== key) { node.dataset.k = key; node.replaceChildren(...build()); } };

  async function copyText(t) {
    try { await navigator.clipboard.writeText(t); return true; } catch (_) { /* fall through */ }
    const ta = el("textarea"); ta.value = t; ta.style.cssText = "position:fixed;opacity:0"; document.body.append(ta); ta.select();
    let done = false; try { done = document.execCommand("copy"); } catch (_) { /* ignore */ }
    ta.remove(); return done;
  }

  // ------------------------------------------------------------ icons (24px, stroked)
  const ICON = {
    more: '<circle cx="6" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="18" cy="12" r="1.2"/>',
    bolt: '<path d="M13 2.5 4.8 13.4h6.4L10 21.5l8.2-10.9h-6.4z"/>',
    gauge: '<path d="M4.6 17a8.5 8.5 0 1 1 14.8 0"/><path d="M12 13.5l3.6-4.2"/><circle cx="12" cy="14.6" r="1.2"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.9 3 2.9 15 0 18M12 3c-2.9 3-2.9 15 0 18"/>',
    list: '<path d="M9 6h11M9 12h11M9 18h11"/><circle cx="4.6" cy="6" r=".9"/><circle cx="4.6" cy="12" r=".9"/><circle cx="4.6" cy="18" r=".9"/>',
    sliders: '<path d="M4 6h7M17 6h3M4 12h3M13 12h7M4 18h9M19 18h1"/><circle cx="14" cy="6" r="2.2"/><circle cx="10" cy="12" r="2.2"/><circle cx="16" cy="18" r="2.2"/>',
    cpu: '<rect x="6.5" y="6.5" width="11" height="11" rx="2.5"/><path d="M9.5 3v3.5M14.5 3v3.5M9.5 17.5V21M14.5 17.5V21M3 9.5h3.5M3 14.5h3.5M17.5 9.5H21M17.5 14.5H21"/>',
    mem: '<rect x="2.5" y="7" width="19" height="9" rx="2"/><path d="M6.5 16v2.5M10.5 16v2.5M14.5 16v2.5M18.5 16v2.5M6.5 10.5v2M10.5 10.5v2M14.5 10.5v2M18.5 10.5v2"/>',
    gpu: '<rect x="2.5" y="6.5" width="19" height="11" rx="2.5"/><circle cx="9" cy="12" r="2.8"/><path d="M15 10.2h3M15 13.8h3"/>',
    disk: '<rect x="3" y="4.5" width="18" height="15" rx="3.2"/><path d="M3 14h18"/><circle cx="17.2" cy="16.9" r=".8"/>',
    net: '<path d="M8 20V5M8 5L4.8 8.2M8 5l3.2 3.2M16 4v15M16 19l-3.2-3.2M16 19l3.2-3.2"/>',
    wifi: '<path d="M2.6 9.2a14 14 0 0 1 18.8 0M5.7 12.6a9.4 9.4 0 0 1 12.6 0M8.9 16a4.8 4.8 0 0 1 6.2 0"/><circle cx="12" cy="19.2" r="1.1"/>',
    batt: '<rect x="2.5" y="7" width="17" height="10" rx="2.6"/><path d="M22 10.4v3.2M6 10.5v3"/>',
    temp: '<path d="M10 14.4V5.2a2 2 0 0 1 4 0v9.2a4 4 0 1 1-4 0z"/>',
    bt: '<path d="M7 7.5l10 9-5 4.2V3.3L17 7.5l-10 9"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5.2l3.2 1.9"/>',
    gear: '<circle cx="12" cy="12" r="3.2"/><path d="M12 2.8v2.5M12 18.7v2.5M2.8 12h2.5M18.7 12h2.5M5.5 5.5l1.8 1.8M16.7 16.7l1.8 1.8M5.5 18.5l1.8-1.8M16.7 7.3l1.8-1.8"/>',
    pause: '<path d="M9 6v12M15 6v12"/>',
    play: '<path d="M8 5.5v13l10.5-6.5z"/>',
    laptop: '<rect x="4.5" y="5" width="15" height="10.5" rx="1.6"/><path d="M2.5 19h19"/>',
    power: '<path d="M12 3v8.5"/><path d="M6.6 6.9a8 8 0 1 0 10.8 0"/>',
    bell: '<path d="M6 16.5V11a6 6 0 1 1 12 0v5.5l1.6 2H4.4z"/><path d="M10 21a2.2 2.2 0 0 0 4 0"/>',
    eyeoff: '<path d="M3.5 3.5l17 17"/><path d="M10.7 5.1c.4-.1.8-.1 1.3-.1 5 0 8.4 3.9 9.5 7a14.5 14.5 0 0 1-2.6 3.8M6.2 6.9C4.4 8.3 3.2 10.2 2.5 12c1.1 3.1 4.5 7 9.5 7 1.4 0 2.7-.3 3.8-.8"/>',
    archive: '<rect x="3" y="4" width="18" height="5" rx="1.6"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9M10 13h4"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.6v.1"/>',
    menubar: '<rect x="2.5" y="4" width="19" height="16" rx="2.6"/><path d="M2.5 8.6h19M6.5 6.3h.1M9.3 6.3h.1"/>',
    activity: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
    plug: '<path d="M8 3v5M16 3v5M6 8h12v3a6 6 0 0 1-6 6v4M4 8h16"/>',
    pin: '<path d="M9 3.5h6l-1 5.5 3.5 3.5v1.5h-11V12.5L10 9z"/><path d="M12 14v6.5"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
    palette: '<path d="M12 3a9 9 0 1 0 0 18c1.4 0 2-1 2-2 0-1.4-1.2-1.6-1.2-2.8 0-1 .8-1.7 1.8-1.7H17a4 4 0 0 0 4-4C21 6.4 17 3 12 3z"/><circle cx="7.5" cy="11" r="1"/><circle cx="10" cy="7" r="1"/><circle cx="15" cy="7.2" r="1"/>',
    keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="2.4"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7.5 14h9"/>',
    music: '<path d="M9 17.5V5.5l11-2v12"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="17.5" cy="15.5" r="2.5"/>',
    wrench: '<path d="M15 4a5 5 0 0 0-4.6 6.9L3.5 17.8a1.8 1.8 0 0 0 2.6 2.6l6.9-6.9A5 5 0 0 0 20 9l-3 1.2L14.8 8 16 5z"/>',
    eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
    heart: '<path d="M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0 1 12 7.4 4.3 4.3 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z"/>',
    gift: '<rect x="3" y="8.5" width="18" height="12.5" rx="2"/><path d="M2.5 8.5h19v3.6h-19zM12 8.5v12.5M12 8.5S10.7 3.5 8.2 3.5a2.3 2.3 0 0 0 0 5M12 8.5s1.3-5 3.8-5a2.3 2.3 0 0 1 0 5"/>',
    chat: '<path d="M20 12a8 8 0 0 1-11.6 7.1L4 20l1-4.2A8 8 0 1 1 20 12z"/>',
    box: '<path d="M3.5 7.5 12 3l8.5 4.5v9L12 21l-8.5-4.5z"/><path d="M3.5 7.5 12 12l8.5-4.5M12 12v9"/>',
    coin: '<circle cx="12" cy="12" r="8.5"/><path d="M14.6 9.4c-.5-.8-1.5-1.3-2.6-1.3-1.5 0-2.6.8-2.6 1.9s1 1.6 2.6 1.9 2.6.8 2.6 2-1.1 1.9-2.6 1.9c-1.2 0-2.2-.5-2.7-1.3M12 6.5v1.6M12 15.9v1.6"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
    fan: '<circle cx="12" cy="12" r="1.6"/><path d="M12 10.4c-.6-4.4.6-6.9 3-6.9s3.3 3.2-1.6 7.5M13.5 12.9c4.1 1.6 5.6 3.9 4.4 6s-4.6 1.5-5.6-4.9M10.4 12.6c-3.5 2.7-6.3 2.9-7.4.8s1-4.6 7.3-2.8"/>',
    shield: '<path d="M12 3 4.5 6v5.5c0 4.6 3.2 8 7.5 9.5 4.3-1.5 7.5-4.9 7.5-9.5V6z"/>',
    news: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M7 9h10M7 12.5h10M7 16h6"/>',
    moon: '<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5z"/>',
    lock: '<rect x="5" y="10.5" width="14" height="10" rx="2"/><path d="M8 10.5v-3a4 4 0 0 1 8 0v3"/>',
    chart: '<path d="M3.5 20.5h17M5 16l4.5-4.5 3.5 3 6.5-7M15.5 7.5h4v4"/>',
    link: '<path d="M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1 1M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1-1"/>',
    code: '<path d="M8.5 7 3.5 12l5 5M15.5 7l5 5-5 5"/>',
    check: '<circle cx="12" cy="12" r="9"/><path d="M8 12.4l2.8 2.8L16 9.6"/>',
    alert: '<path d="M12 4 2.8 19.5h18.4z"/><path d="M12 10v4.4M12 17v.1"/>',
    cup: '<path d="M4.5 9.5h12V15a4.5 4.5 0 0 1-4.5 4.5H9A4.5 4.5 0 0 1 4.5 15z"/><path d="M16.5 11h1.8a2.4 2.4 0 0 1 0 4.8h-2M8 3.5v2.5M12.5 3.5v2.5"/>',
    snow: '<path d="M12 3v18M4.2 7.5l15.6 9M19.8 7.5l-15.6 9M9.5 4.5 12 7l2.5-2.5M9.5 19.5 12 17l2.5 2.5"/>'
  };
  const sprite = document.createElementNS(NS, "svg"); sprite.setAttribute("class", "icon-sprite"); sprite.setAttribute("aria-hidden", "true");
  sprite.innerHTML = `<defs>${Object.entries(ICON).map(([name, paths]) => `<symbol id="tf-icon-${name}" viewBox="0 0 24 24">${paths}</symbol>`).join("")}</defs>`; document.body.prepend(sprite);
  const icon = (name) => `<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><use href="#tf-icon-${name}"></use></svg>`;
  const badge = (name) => `<div class="ib">${icon(name)}</div>`;

  // ------------------------------------------------------------ small components
  let gid = 0;
  // What the theme grid in Settings shows: fifteen. The other twenty-five built-in themes sit
  // behind "More themes" so the page stays a page; all forty keep their palette command.
  const FEATURED_THEMES = ["system", "graphite", "contrast", "midnight", "nord", "dracula", "solarized-light", "solarized-dark", "latte", "mocha", "tokyo-night", "gruvbox", "rose-pine", "monokai", "ocean"];
  // ------------------------------------------------------------ status, quick switches, report
  const mean = (a) => a.reduce((n, v) => n + v, 0) / Math.max(1, a.length);
  /** What needs attention, worst first: [{ lv: "bad" | "warn" | "info", t, s, go }]. `go` names an entry
      of GO (a button). Pure: reads only the dash it is given. CPU and ping use the last few samples, so
      a one-second spike never makes a row flicker in and out. */
  function healthCheck(d) {
    const s = d.snap || {}, out = [], add = (lv, t, sub, go) => out.push({ lv, t, s: sub || "", go: go || "" });
    if (d.paused) add("warn", "Monitoring is paused", "The numbers below are not updating", "resume");
    const p = d.ping || {}, best = bestTarget(p.targets), state = (p.captive || {}).state;
    if (state === "offline" || (best && best.last == null && best.samples > 0)) add("bad", "No internet connection", best ? `${best.host} does not answer` : "No host answers", "net");
    else if (state === "portal") add("warn", "This network wants you to sign in", "Open a web page to see its sign-in screen", "net");
    else if (best && best.last != null) {
      const warn = d.loss_warn_pct ?? 3, bad = d.loss_bad_pct ?? 10, recent = (best.hist || []).slice(-5).filter((v) => v != null), lag = recent.length ? mean(recent) : best.last;
      if (best.loss >= bad) add("bad", `Losing ${best.loss.toFixed(0)}% of packets`, "Calls and games will stutter", "net");
      else if (best.loss >= warn) add("warn", `Losing ${best.loss.toFixed(1)}% of packets`, `To ${best.host}`, "net");
      if (lag > (d.ping_warn_ms || 200)) add("warn", `Slow connection: ${ms(lag)}`, `Reply time from ${best.host}`, "net");
    }
    const cpu = s.cpu_hist && s.cpu_hist.length ? mean(s.cpu_hist.slice(-10)) : s.cpu;
    if (cpu >= 90) add("bad", `CPU at ${pct(cpu)}`, "Something is working hard", "proc");
    else if (cpu >= 75) add("warn", `CPU busy at ${pct(cpu)}`, "See what is using it", "proc");
    const ml = memLevel(s.mem_pressure);
    if (ml) add(ml, ml === "bad" ? "Out of memory" : "Memory is tight", `${gbn(s.mem_used || 0)} of ${gbn(s.mem_total || 0)} GB in use`, "proc");
    if (s.swap_total && s.swap_used > 0.75 * s.swap_total) add("warn", `Swap at ${size(s.swap_used)}`, "macOS is moving memory to the disk", "proc");
    if (s.disk_total) {
      const free = s.disk_total - s.disk_used, fp = (100 * free) / s.disk_total;
      if (fp < 5) add("bad", "Startup disk almost full", `${gbn(free)} GB free: updates can fail`, "disk");
      else if (fp < 10) add("warn", "Startup disk filling up", `${gbn(free)} GB free (${fp.toFixed(0)}%)`, "disk");
    }
    if (s.thermal >= 2) add(s.thermal >= 3 ? "bad" : "warn", "The Mac is hot", "macOS is slowing it down to cool it", "temp");
    else if (s.cpu_temp >= 95) add("bad", `CPU at ${tmp(s.cpu_temp)}`, "Running very hot", "temp");
    else if (s.cpu_temp >= 85) add("warn", `CPU at ${tmp(s.cpu_temp)}`, "Running warm", "temp");
    const b = s.battery;
    if (b) {
      const low = d.battery_low_pct ?? 20;
      if (!b.on_ac && !b.charging && b.percent <= low) add(b.percent <= Math.max(5, low / 2) ? "bad" : "warn", `Battery at ${b.percent}%`, b.minutes != null ? `About ${hm(b.minutes)} left` : "Plug in soon", "batt");
      if (b.health != null && b.health < 80) add("warn", `Battery health ${b.health.toFixed(0)}%`, "Below 80%: Apple recommends service", "battery");
    }
    (s.bluetooth || []).filter((x) => x.percent != null && x.percent <= 15).forEach((x) => add("warn", `${x.name} at ${x.percent}%`, "Charge it soon", "bt"));
    if (s.uptime > 14 * 86400) add("info", `Running for ${Math.floor(s.uptime / 86400)} days`, "A restart frees memory and finishes updates");
    const day = Math.floor(Date.now() / 1000) - 86400, drops = (d.outages || []).filter((o) => o.start >= day).length;
    if (drops) add("info", `${drops} connection drop${drops === 1 ? "" : "s"} in the last day`, "Times and lengths are on the Network tab", "net");
    const rank = { bad: 0, warn: 1, info: 2 };
    return out.sort((a, z) => rank[a.lv] - rank[z.lv]);
  }
  /** Highest value per metric since the dashboard opened (cleared when the window is reopened); used by the report. */
  const peaks = { since: Date.now(), cpu: 0, mem: 0, down: 0, up: 0, temp: 0 };
  function trackPeaks(s) {
    peaks.cpu = Math.max(peaks.cpu, s.cpu || 0);
    peaks.mem = Math.max(peaks.mem, (100 * (s.mem_used || 0)) / Math.max(1, s.mem_total || 1));
    peaks.down = Math.max(peaks.down, s.net_down || 0); peaks.up = Math.max(peaks.up, s.net_up || 0);
    if (s.cpu_temp != null) peaks.temp = Math.max(peaks.temp, s.cpu_temp);
  }
  /** The whole state as Markdown, for a chat, an issue or a note. */
  function reportText(d) {
    const s = d.snap || {}, items = healthCheck(d), now = new Date(), word = { bad: "Problem", warn: "Warning", info: "Note" };
    const rows = MODULES.map((m) => { try { const v = m.face(s, d); return v ? [m.name, v[0], v[1]] : null; } catch (_) { return null; } }).filter(Boolean);
    if (s.load) rows.push(["Load", s.load.map((v) => v.toFixed(2)).join(" / "), "1, 5 and 15 minutes"]);
    if (s.swap_total) rows.push(["Swap", size(s.swap_used), `of ${size(s.swap_total)}`]);
    return [
      `# ${s.host || "Mac"} — Top Frame report`, "",
      `${[s.os, s.uptime ? "up " + uptime(s.uptime) : "", now.toLocaleString()].filter(Boolean).join(" · ")}`, "",
      "## Status", "",
      ...(items.length ? items.map((f) => `- ${word[f.lv]}: **${f.t}**${f.s ? " — " + f.s : ""}`) : ["- Nothing needs attention"]), "",
      "## Now", "", "| Metric | Value | Detail |", "| --- | --- | --- |", ...rows.map((r) => `| ${r.map((x) => x || "").join(" | ")} |`), "",
      `## Peaks since ${new Date(peaks.since).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`, "",
      `CPU ${pct(peaks.cpu)} · Memory ${pct(peaks.mem)} · ↓ ${rate(peaks.down)}/s · ↑ ${rate(peaks.up)}/s${peaks.temp ? " · " + tmp(peaks.temp) : ""}`, "",
    ].join("\n");
  }
  const copyReport = async () => toast(lastDash && (await copyText(reportText(lastDash))) ? "Report copied" : "Could not copy");
  /** Where a status row's button leads. */
  const GO = {
    proc: ["Processes", () => selectTab("proc")], net: ["Network", () => selectTab("net")], resume: ["Resume", () => $("#b-pause").click()],
    disk: ["Disk", () => focusModule("disk")], temp: ["Temperature", () => focusModule("temp")], batt: ["Battery", () => focusModule("batt")],
    battery: ["Battery settings", () => call("open_settings", { section: "battery" })], bt: ["Bluetooth", () => focusModule("bt")],
  };
  /** The first line of the Overview: "Everything looks fine", or what does not and where to go. */
  function statusCard() {
    const c = el("section", "card now"); c.setAttribute("aria-label", "Status");
    c.update = (d) => {
      const items = healthCheck(d), quiet = items.every((f) => f.lv === "info");
      const rows = [...(quiet ? [{ lv: "ok", t: "Everything looks fine", s: "CPU, memory, disk, network and power are normal" }] : []), ...items].slice(0, quiet ? 3 : 4);
      // Rows are rebuilt only when a problem comes or goes; a changing number updates in place, so a button keeps its focus.
      swap(c, rows.map((f) => f.lv + f.t.replace(/[\d.]+/g, "")).join("|"), () => rows.map((f) => {
        const row = tpl(`<div class="nrow">${icon(f.lv === "ok" ? "check" : f.lv === "info" ? "info" : "alert")}<div class="grow"><b></b><small></small></div></div>`); row.classList.add(f.lv);
        if (GO[f.go]) row.append(btn(...GO[f.go], "mini"));
        return row;
      }));
      rows.forEach((f, i) => { const r = c.children[i]; set($("b", r), f.t); set($("small", r), f.s); });
    };
    return c;
  }
  const num = (v) => typeof v === "number" && Number.isFinite(v);
  /** Past speed tests, newest first. Old or hand-edited history must never break a tab (#70, #92): only well-formed rows count. */
  const speedHistory = () => { try { const rows = JSON.parse(localStorage.getItem("bw-speed") || "[]"); return Array.isArray(rows) ? rows.filter((x) => x && num(x.t) && num(x.d) && (x.u == null || num(x.u))) : []; } catch (_) { return []; } };
  /** Runs the speed test on the Network tab. */
  const runSpeed = () => { selectTab("net"); tools.speedRun?.(); };
  /** Four switches with their state: what people reach for most. */
  function quickBar() {
    const did = (t) => (x) => toast(x && x.__error ? x.__error : t, !!(x && x.__error)), setup = (d) => d.hide_on === false;
    // id, icon, name, state(d), on(d), action(d), needs macOS
    const Q = [
      ["awake", "cup", "Keep awake", (d) => (d.awake ? (d.awake_left != null ? hm(Math.max(1, Math.round(d.awake_left / 60))) + " left" : "On") : "Off"), (d) => !!d.awake, async (d) => did(d.awake ? "The Mac can sleep again" : "Keeping the Mac awake")(await call("awake_set", { on: !d.awake }))],
      ["hide", "eyeoff", "Hide icons", (d) => (setup(d) ? "Set up" : d.hide === "hidden" ? "Hidden" : "Shown"), (d) => !setup(d) && d.hide === "hidden",
        async (d) => (setup(d) ? call("open_settings", { section: "hide" }) : did(d.hide === "hidden" ? "Icons shown" : "Icons hidden")(await call("hide_mode", { mode: d.hide === "hidden" ? "all" : "hidden" }))), true],
      ["timer", "clock", "Timer", (d) => (d.timer ? mmss(d.timer[0]) : "25 min"), (d) => !!d.timer, async (d) => did(d.timer ? "Timer stopped" : "25 minute timer started")(await (d.timer ? call("timer_stop") : call("timer_start", { secs: 1500 })))],
      ["speed", "gauge", "Speed test", () => { const h = speedHistory()[0]; return h ? `↓ ${Math.round(h.d)} Mbps` : "Run"; }, () => false, runSpeed],
    ];
    const c = el("section", "quick"); c.setAttribute("aria-label", "Quick switches");
    Q.forEach(([id, ico, name, , , act, mac]) => {
      const b = tpl(`<button class="qbtn">${icon(ico)}<span></span><small></small></button>`);
      b.dataset.q = id; if (mac) b.dataset.mac = "1"; $("span", b).textContent = name;
      b.addEventListener("click", async () => { if (!lastDash || b.disabled) return; b.disabled = true; try { await act(lastDash); } finally { b.disabled = false; b.focus(); } });
      c.append(b);
    });
    c.update = (d) => Q.forEach(([id, , , state, on], i) => {
      const b = c.children[i], v = on(d); set(b.lastChild, state(d)); b.classList.toggle("on", v);
      if (id !== "speed") attr(b, "aria-pressed", String(v));
      if (id === "awake") attr(b, "title", d.awake && d.awake_why ? d.awake_why : "Stops the Mac from going to sleep");
    });
    return c;
  }
  // WebKit gives a card flowed into columns an empty extra fragment at the box's top-left, so the
  // bounding rect spans from there; the union of the non-empty fragments is the real box.
  const boxOf = (x) => {
    const rs = [...x.getClientRects()].filter((r) => r.width && r.height);
    if (rs.length < 2) return rs[0] || x.getBoundingClientRect();
    const l = Math.min(...rs.map((r) => r.left)), t = Math.min(...rs.map((r) => r.top));
    const rt = Math.max(...rs.map((r) => r.right)), bt = Math.max(...rs.map((r) => r.bottom));
    return { left: l, top: t, right: rt, bottom: bt, width: rt - l, height: bt - t };
  };
  const xCache = new Map();
  /** The x coordinates of an n-sample sparkline as strings, formatted once per length. */
  const xStrings = (n, W) => { if (!xCache.has(n)) xCache.set(n, Array.from({ length: n }, (_, i) => (W - (n - 1 - i) * (W / (HIST - 1))).toFixed(1))); return xCache.get(n); };
  /** A sparkline that can be scrubbed with the pointer or the arrow keys. `face`: the small one on a closed
   *  module, which only decorates the number next to it, so it takes no focus and no pointer. */
  function sparkEl(color, face) {
    const id = "sg" + ++gid;
    const w = el("div", "sparkwrap" + (face ? " face" : "")); if (color) w.style.setProperty("--c", color);
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("class", "spark"); svg.setAttribute("viewBox", "0 0 180 40"); svg.setAttribute("preserveAspectRatio", "none");
    svg.innerHTML = `<path class="area"/><path class="line"/><path class="marks"/>`;
    const dot = el("i", "dot"), tip = el("span", "spark-tip");
    // The keyboard hint lives on a hidden node that aria-describedby points at: a generic div would drop a name.
    const hint = el("span", "", "Use Left and Right to inspect samples, Home and End for the ends, Page Up and Page Down to jump ten."); hint.id = id + "-hint"; hint.hidden = true;
    w.append(svg); if (face) w.setAttribute("aria-hidden", "true"); else w.append(dot, tip, hint);
    const area = $(".area", svg), line = $(".line", svg), marks = $(".marks", svg);
    const ys = new Map(); let ytop = 0; // y strings by value: the window slides one sample a tick, so most values repeat
    let current = [], currentStamps = [], currentUnit = "", cursor = 0, currentMax, currentSmall;
    const showSample = (i) => {
      if (!current.length) return;
      cursor = Math.max(0, Math.min(i, current.length - 1));
      const pos = 1 - (current.length - 1 - cursor) / (HIST - 1), v = current[cursor];
      const stamp = currentStamps[cursor] != null ? new Date(currentStamps[cursor]).toLocaleTimeString() : `Sample ${cursor + 1}/${current.length}`;
      const value = v == null ? "No reply" : currentUnit === "pct" ? pct(v) : currentUnit === "rate" ? rate(v) + "/s" : currentUnit === "ms" ? ms(v) : Number(v).toFixed(1);
      w.style.setProperty("--hx", (pos * 100) + "%");
      set(tip, `${stamp} · ${value}`);
      tip.style.transform = `translateX(${pos > .8 ? "-100%" : "0"})`;
      w.classList.add("scrubbing");
    };
    if (!face) {
    w.tabIndex = 0;
    w.setAttribute("role", "group"); w.setAttribute("aria-label", "History chart"); w.setAttribute("aria-describedby", id + "-hint");
    tip.setAttribute("aria-live", "polite");
    w.addEventListener("pointermove", (e) => {
      const r = boxOf(w), x = (e.clientX - r.left) / Math.max(1, r.width);
      showSample(Math.round((x - 1) * (HIST - 1) + current.length - 1));
    });
    w.addEventListener("pointerleave", () => { if (document.activeElement !== w) w.classList.remove("scrubbing"); });
    w.addEventListener("focus", () => showSample(current.length - 1));
    w.addEventListener("blur", () => w.classList.remove("scrubbing"));
    w.addEventListener("keydown", (e) => {
      const jump = { ArrowLeft: -1, ArrowRight: 1, PageUp: -10, PageDown: 10, Home: -Infinity, End: Infinity }[e.key];
      if (jump !== undefined) {
        e.preventDefault(); e.stopPropagation();
        showSample(jump === -Infinity ? 0 : jump === Infinity ? current.length - 1 : cursor + jump);
      }
    });
    }
    w.set = (vals, max, small, stamps, unit) => {
      const same = currentMax === max && currentSmall === small && current.length === vals.length && vals.every((v, i) => v === current[i]);
      current = vals; currentMax = max; currentSmall = small;
      currentStamps = Array.isArray(stamps) ? stamps : []; currentUnit = unit || "";
      if (same) return;
      attr(svg, "class", "spark" + (small ? " sm" : ""));
      const W = 180, H = 40, n = vals.length, X = xStrings(n, W);
      let top = max; if (!top) { top = 1; for (const v of vals) if (v > top) top = v; } // null > 1 is false
      if (top !== ytop || ys.size > 300) { ys.clear(); ytop = top; }
      const yn = (v) => H - 3 - (Math.min(v, top) / top) * (H - 8);
      const Y = (v) => { let t = ys.get(v); if (t === undefined) ys.set(v, (t = yn(v).toFixed(1))); return t; };
      let l = "", a = "", m = "", seg = [], from = 0, last = -1;
      const flush = (to) => { if (seg.length) { const p = seg.join("L"); l += "M" + p; a += `M${X[from]} ${H}L${p}L${X[to - 1]} ${H}Z`; } seg = []; };
      vals.forEach((v, i) => { if (v == null) { flush(i); m += `M${X[i]} ${H - 11}V${H}`; } else { if (!seg.length) from = i; seg.push(X[i] + " " + Y(v)); last = i; } });
      flush(n);
      attr(line, "d", l); attr(area, "d", a);
      attr(marks, "d", m);
      if (face) return;
      if (last >= 0) { css(dot, "left", (100 * (W - (n - 1 - last) * (W / (HIST - 1)))) / W + "%"); css(dot, "top", (100 * yn(vals[last])) / H + "%"); }
      hide(dot, last < 0);
    };
    return w;
  }
  const checkbox = (cls, on) => { const i = el("input", cls); i.type = "checkbox"; i.checked = !!on; return i; };
  const checkLabel = (label, on, change) => { const l = el("label"), i = checkbox("", on); i.addEventListener("change", () => change(i.checked)); l.append(i, document.createTextNode(label)); return l; };
  const kvEl = (pairs) => { const d = el("div", "kv"); pairs.filter(Boolean).forEach(([k, v]) => d.append(el("span", "", k), el("span", "", v))); return d; };
  const chip = (text, kind) => el("span", "chip" + (kind ? " " + kind : ""), text);
  const btn = (text, fn, cls, ico) => { const b = tpl(`<button class="btn${cls ? " " + cls : ""}">${ico ? icon(ico) : ""}<span></span></button>`); $("span", b).textContent = text; b.addEventListener("click", () => fn(b)); return b; };
  const liRow = (a, b) => { const r = el("div", "li"); r.append(el("span", "", a), el("span", "", b)); return r; };
  const listEl = (rows) => { const d = el("div", "list"); d.append(...rows.map(([a, b]) => liRow(a, b))); return d; };
  /** The two buttons the Tools tab and the About page share; both report into `msg`. */
  const updateBtn = (msg, cls) => btn("Check for updates", async (b) => {
    b.disabled = true; msg.className = "msg"; msg.textContent = "Checking…"; const r = await call("update_check"); b.disabled = false;
    say(msg, r, ok(r) && (r.newer ? `New version ${r.latest} is available.` : `You are up to date (${r.latest}).`));
    if (ok(r) && r.newer) msg.append(" ", btn("Install now", async (b2) => { b2.disabled = true; msg.textContent = "Downloading and installing…"; const u = await call("update_install"); if (!ok(u)) say(msg, u); }, "primary"));
  }, cls);
  const diagBtn = (msg) => btn("Copy diagnostics", async () => { const r = await call("diagnostics"); msg.textContent = !ok(r) ? errText(r) : (await copyText(r)) ? "Copied" : "Could not copy"; });
  /** Names a card from its title, and makes the title a heading so heading navigation reaches each card. */
  const nameCard = (c) => { const t = $(".ct", c); t.id = "ct" + ++gid; t.setAttribute("role", "heading"); t.setAttribute("aria-level", "3"); c.setAttribute("role", "group"); c.setAttribute("aria-labelledby", t.id); return c; };
  const card = (title, ico, right) => {
    const c = nameCard(tpl(`<section class="card"><div class="ch">${badge(ico)}<div class="ct"></div><div class="grow"></div><div class="cv"></div></div></section>`));
    $(".ct", c).textContent = title; c.cv = $(".cv", c); if (right != null) c.cv.textContent = right;
    return c;
  };
  const bar = (frac) => { const x = el("div", "bar"), i = el("i"); i.style.width = Math.min(100, Math.max(0, frac * 100)) + "%"; x.append(i); return x; };

  // ------------------------------------------------------------ Overview modules (dashboard + Customize)
  const lvl = (v, warn = 70, bad = 90) => (v >= bad ? "bad" : v >= warn ? "warn" : "");
  // macOS memory pressure (0 unknown, 1 normal, 2 rising, 3 critical): one mapping for the module and the status.
  const memLevel = (p) => (p >= 3 ? "bad" : p === 2 ? "warn" : "");
  // The interface that carries the default route (net_extra's `iface`), else the first one with an address.
  let defaultIface = "";
  const primaryIface = (snap, def) => { const ifs = (snap && snap.ifaces) || []; return ifs.find((x) => x.name === def && x.ips && x.ips[0]) || ifs.find((x) => x.ips && x.ips[0]) || null; };
  const primaryIp = (snap, def) => { const i = primaryIface(snap, def); return (i && i.ips[0]) || null; };
  const wifiBars = (rssi) => rssi >= -55 ? 4 : rssi >= -65 ? 3 : rssi >= -75 ? 2 : rssi >= -85 ? 1 : 0;
  const WIFI_WORD = [["Poor", "bad"], ["Weak", "bad"], ["Fair", "warn"], ["Good", ""], ["Excellent", ""]];
  // Associated, even when macOS withholds the signal number as 0: the SSID or BSSID says so (Astra F21).
  const wifiJoined = (w) => !!w && w.on && (w.rssi !== 0 || !!(w.ssid || w.bssid));
  // Battery estimates are usually under an hour: "47m", not "0h 47m".
  const hm = (m) => (m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${m % 60}m`);
  /** The healthiest ping target (lowest loss, then latency), like the menu bar and `topframe status`; the first one when none answers. */
  const bestTarget = (ts) => (ts || []).filter((t) => t.last != null).sort((a, b) => a.loss - b.loss || a.last - b.last)[0] || (ts || [])[0] || null;
  const lossText = (t) => `${t.loss.toFixed(t.loss > 0 && t.loss < 1 ? 1 : 0)}% loss`;
  /** What the battery is doing, in the same words everywhere. */
  const battText = (b) => b.full ? "Charged" : b.charging ? (b.minutes != null ? hm(b.minutes) + " to full" : "Charging")
    : b.plugged && !b.on_ac ? "Plugged in, not charging" : b.plugged ? "Plugged in" : b.minutes != null ? hm(b.minutes) + " left" : "On battery";
  const btList = (s) => { const b = btRt.data || s.btbatt; return b ? (b.on && b.available !== false ? b.devices || [] : []) : (s.bluetooth || []).map((x) => ({ ...x, connected: true })); };
  const BAR_ONLY = ["Off", "Add it under Settings › Menu bar", ""];
  /** One list for the Overview, Customize, the palette and the report. A module is a tile (name, reading,
   *  detail, sometimes a small chart) that opens in place.
   *    face(snapshot, dash)  [reading, detail, "" | "warn" | "bad"], or null when this Mac has nothing to show
   *    chart                 [history key, maximum]; 0 scales to the data
   *    body(host)            builds the opened part once and returns its update(snapshot, dash) */
  const MODULES = [
    { id: "cpu", name: "CPU", icon: "cpu", body: cpuBody, chart: ["cpu_hist", 100], face: (s) => [pct(s.cpu), `${pct(s.cpu_user)} apps · ${pct(s.cpu_system)} system`, lvl(s.cpu, 85, 95)] },
    { id: "mem", name: "Memory", icon: "mem", body: memBody, chart: ["mem_hist", 100], face: (s) => [pct((100 * s.mem_used) / Math.max(1, s.mem_total)), `${gbn(s.mem_used)} of ${gbn(s.mem_total)} GB`, memLevel(s.mem_pressure)] },
    { id: "net", name: "Network", icon: "net", body: netBody, chart: ["down_hist", 0], face: (s) => ["↓ " + rate(s.net_down) + "/s", `↑ ${rate(s.net_up)}/s · ${size((s.today_down || 0) + (s.today_up || 0))} today`, ""] },
    { id: "ping", name: "Ping", icon: "activity", body: pingBody, face: (s, d) => { const t = bestTarget(d.ping && d.ping.targets); if (!t) return null; const off = t.last == null && t.samples > 0; return [off ? "Offline" : ms(t.last), `${t.host} · ${lossText(t)}`, off || t.loss >= (d.loss_bad_pct ?? 10) ? "bad" : t.loss >= (d.loss_warn_pct ?? 3) || t.last > (d.ping_warn_ms || 200) ? "warn" : ""]; } },
    { id: "disk", name: "Disk", icon: "disk", body: diskBody, face: (s) => { const p = (100 * s.disk_used) / Math.max(1, s.disk_total); return [`${gbn(Math.max(0, s.disk_total - s.disk_used))} GB free`, `${pct(p)} of ${gbn(s.disk_total)} GB used`, lvl(p, 90, 95)]; } },
    { id: "batt", name: "Battery", icon: "batt", body: battBody, face: (s, d) => { const b = s.battery; if (!b) return null; const low = d.battery_low_pct ?? 20; return [pct(b.percent), battText(b), b.on_ac || b.charging || b.percent > low ? "" : b.percent <= Math.max(5, low / 2) ? "bad" : "warn"]; } },
    { id: "temp", name: "Temperature", icon: "temp", body: tempBody, face: (s) => (s.cpu_temp == null && !(s.temps || []).length ? null : [s.cpu_temp != null ? tmp(s.cpu_temp) : THERMAL[s.thermal || 0], s.thermal >= 2 ? "The Mac is slowed down" : s.cpu_temp != null ? "CPU" : "", s.thermal >= 3 ? "bad" : s.thermal === 2 ? "warn" : lvl(s.cpu_temp || 0, 85, 95)]) },
    { id: "wifi", name: "Wi-Fi", icon: "wifi", body: wifiBody, face: (s) => { const w = s.wifi; if (!w) return null; if (!wifiJoined(w)) return [w.on ? "Not connected" : "Off", "", ""]; const [word, lv] = w.rssi ? WIFI_WORD[wifiBars(w.rssi)] : ["Connected", ""]; return [word, [w.ssid, bandText(w.band), w.rssi ? w.rssi + " dBm" : ""].filter(Boolean).join(" · "), lv]; } },
    { id: "gpu", name: "GPU", icon: "gpu", body: gpuBody, chart: ["gpu_hist", 100], face: (s) => (s.gpu == null ? null : [pct(s.gpu), [s.gpu_name, s.gpu_temp != null ? tmp(s.gpu_temp) : ""].filter(Boolean).join(" · "), ""]) },
    { id: "power", name: "Power and fans", icon: "fan", body: powerBody, face: (s) => { const x = s.sensors; if (!x) return null; const f = x.fans || [], r = Math.max(0, ...f.map((y) => y.rpm)); if (x.system_w == null && !f.length) return null; const fans = f.length ? (r > 0 ? `Fans ${r.toFixed(0)} rpm` : "Fans off") : ""; return x.system_w != null ? [x.system_w.toFixed(0) + " W", fans, ""] : [fans, "", ""]; } },
    { id: "vpn", name: "VPN", icon: "shield", body: vpnBody, face: (s, d) => { const on = s.vpn || d.vpn_detail?.session; return [on ? "On" : "Off", on ? d.vpn_geo || d.vpn_detail?.session?.name || s.vpn?.[1] || "" : "No VPN connected", ""]; } },
    { id: "bt", name: "Bluetooth", icon: "bt", body: btBody, face: (s) => { freshBt(); const l = btList(s).filter((x) => x.connected), low = l.filter((x) => x.percent != null).sort((a, b) => a.percent - b.percent)[0]; return [l.length ? `${l.length} connected` : "None", low ? `${low.name} ${low.percent}%` : "No connected devices", low && low.percent <= 15 ? "warn" : ""]; } },
    { id: "audio", name: "Sound output", icon: "music", body: audioBody, face: (s) => { const a = audioNow(s); if (!a) { freshAudio(); return ["—", audioRt.msg || "No sound output", ""]; } return [a.muted ? "Muted" : a.volume != null ? Math.round(a.volume) + "%" : "—", a.name || "", ""]; } },
    { id: "clock", name: "World clocks", icon: "globe", body: clockBody, face: (s, d) => { const z = (d.clocks || [])[0]; return z ? [clockTime(z) || "?", cityOf(z), ""] : ["—", "Add a city in Settings › Dashboard", ""]; } },
    { id: "weather", name: "Weather", icon: "sun", body: weatherBody, face: (s, d) => (d.weather ? [wxTemp(d.weather.temp_c), [d.weather.condition, d.weather.place].filter(Boolean).join(" · "), ""] : d.weather_error ? ["—", d.weather_error, ""] : BAR_ONLY) },
    { id: "timemachine", name: "Time Machine", icon: "archive", body: tmBody, face: (s, d) => { const t = d.timemachine; if (!t) return BAR_ONLY; if (t.off) return ["Off", "No backup disk set up", ""]; if (t.running) return [t.percent != null ? t.percent + "%" : "Running", "Backing up", ""]; return [t.last ? agoText(t.last) : "—", t.last ? "Last backup" : "No backup yet", tmStale(d) ? "warn" : ""]; } },
    { id: "countdown", name: "Countdowns", icon: "clock", body: countdownBody, face: () => { const l = countdowns(), up = l.find((r) => r.days >= 0) || l[0]; return up ? [cdText(up.days), up.label, ""] : ["—", "Add a date in Settings › Menu bar", ""]; } },
    { id: "personal", name: "Calendar and Focus", icon: "bell", body: personalBody, face: (s, d) => {
      const { meeting: m, reminders: r, focus: f } = d.personal || {}, now = Math.floor(Date.now() / 1000);
      if (m && m.enabled) return m.next ? [m.next.start <= now ? "Now" : "In " + hm(Math.max(1, Math.round((m.next.start - now) / 60))), clean(m.next.title), ""] : ["Free", m.message || "No more events today", ""];
      if (r && r.enabled) return [`${(r.overdue || 0) + (r.due_today || 0)} due`, r.message || "Reminders", ""];
      return f && f.enabled ? [f.state === "active" ? clean(f.name || "On") : "Off", "Focus", ""] : BAR_ONLY;
    } },
  ];
  const MODULE = Object.fromEntries(MODULES.map((m) => [m.id, m]));
  const MODULES_DEFAULT = "cpu,mem,net,ping,disk,batt,temp,wifi";
  /** Menu bar items and the tiles of earlier versions whose readings live in another module. */
  const MODULE_OF = { down: "net", up: "net", load: "cpu", uptime: "cpu", swap: "mem", thermal: "temp", fan: "power", diskio: "disk", btbatt: "bt", battin: "batt", meeting: "personal", reminders: "personal", focus: "personal", date: "clock" };
  const moduleList = (text) => [...new Set(text.split(",").map((id) => MODULE_OF[id] || id))].filter((id) => MODULE[id]);
  /** Up to 5.0 the Overview had two views, each with its own list and order (Simple: tiles, Detailed: cards).
   *  The one the user had changed becomes the module list; an untouched one gets the new default. */
  function modulesBefore(get) {
    const by = (key) => { const o = get(key).split(","); return (a, b) => (o.indexOf(a) + 1 || 99) - (o.indexOf(b) + 1 || 99); };
    if (get("view") === "simple") return moduleList((get("tiles") || "cpu,mem,gpu,disk,batt,ping,down,up,vpn").split(",").sort(by("tile-order")).join());
    if (!get("cards") && !get("card-order")) return moduleList(MODULES_DEFAULT);
    const off = (get("cards") || "gpu,temp,power,bt,audio,clock,vpn,weather,timemachine,countdown,personal,battin,wifi").split(",");
    return moduleList("cpu,mem,net,wifi,disk,batt,gpu,temp,power,bt,audio,clock,vpn,weather,timemachine,countdown,personal,battin".split(",").filter((id) => !off.includes(id)).sort(by("card-order")).join());
  }
  const modulesShown = () => { const own = pref("modules", ""); return own ? moduleList(own) : modulesBefore((k) => pref(k, "")); };
  const quickShown = () => pref("quick", pref("cards", "").split(",").includes("quick") ? "off" : "on") === "on";
  console.assert((() => {
    const was = (o) => modulesBefore((k) => o[k] || "").join();
    return was({}) === MODULES_DEFAULT && was({ view: "simple", tiles: "up,uptime,mem,down", "tile-order": "mem,up,uptime,down" }) === "mem,net,cpu" && was({ cards: "gpu,mem", "card-order": "disk,cpu" }).startsWith("disk,cpu,net,wifi");
  })(), "modulesBefore");

  // ------------------------------------------------------------ popover
  let tab = "ov", procTimer = null, netInit = false, lastDash = null, smart = null, sensorsOpen = pref("sensors", "grouped") === "all", focusWasOn = false;
  const tools = { rows: {} }, ov = {};
  const TABS = ["ov", "net", "proc", "tools"];

  const brandLogo = `<picture class="brand-logo"><source media="(prefers-color-scheme: dark)" srcset="logo-dark.png"><img src="logo.png" alt=""></picture>`;

  function buildPopover() {
    document.body.classList.remove("solid");
    document.documentElement.dataset.m = window.__MATERIAL || ""; // native backdrop: glass | frosted | solid
    const tabBtn = (t, ico, name, i) => `<button id="tab-${t}" role="tab" data-t="${t}" aria-controls="p-${t}" aria-selected="${!i}" tabindex="${i ? -1 : 0}">${icon(ico)}<span>${name}</span><kbd aria-hidden="true">⌘${i + 1}</kbd></button>`;
    root.innerHTML = `<div class="app">
      <header class="hd">${brandLogo}<div class="ttl"><b>Top Frame</b><span id="sub">Starting…</span></div><button class="pinb" id="b-cmd" title="Search commands (⌘K)" aria-label="Search commands">${icon("search")}</button><button class="pinb" id="b-pin" title="Keep this window open (⌘P)" aria-label="Keep this window open" aria-pressed="false">${icon("pin")}</button></header>
      <nav class="seg" id="tabs" role="tablist" aria-label="Dashboard"><i class="thumb" aria-hidden="true"></i>${[["ov", "gauge", "Overview"], ["net", "globe", "Network"], ["proc", "list", "Processes"], ["tools", "sliders", "Tools"]].map((x, i) => tabBtn(...x, i)).join("")}</nav>
      <main><div id="badnote" class="banner" role="status" hidden></div>${TABS.map((t) => `<section id="p-${t}" role="tabpanel" aria-labelledby="tab-${t}" class="pane" tabindex="0"></section>`).join("")}</main>
      <footer class="ft"><button class="btn" id="b-set">${icon("gear")}<span>Settings</span></button><button class="btn" id="b-pause"></button><span class="sp"></span><button class="btn" id="b-quit">${icon("power")}<span>Quit</span></button></footer><div class="toast" id="toast" role="status" aria-live="polite"></div><div class="toast" id="toast-alert" role="alert"></div></div>`;
    $("#tabs").style.setProperty("--tabs", TABS.length);
    $$("#tabs button").forEach((b) => b.addEventListener("click", () => selectTab(b.dataset.t)));
    // Drag across the tab bar: the lens follows the pointer and settles on the tab under it when you
    // let go. A press that does not move is still an ordinary click, and the buttons keep working.
    {
      const bar = $("#tabs"), thumb = $(".thumb", bar), btns = () => $$("button[data-t]", bar);
      let id = null, x0 = 0, moved = false, at = 0;
      const slot = (x) => {
        const bs = btns(), r = bs[0].getBoundingClientRect();
        let i = 0; bs.forEach((b, k) => { if (x >= b.getBoundingClientRect().left) i = k; });
        return { i, pos: Math.max(0, Math.min(bs.length - 1, (x - r.left - r.width / 2) / r.width)) };
      };
      const paint = (x) => {
        const sl = slot(x); at = sl.i;
        thumb.style.transform = `translateX(${(sl.pos * 100).toFixed(1)}%)`;
        btns().forEach((b, k) => b.classList.toggle("drag-on", k === sl.i));
      };
      bar.addEventListener("pointerdown", (e) => {
        if ((e.button != null && e.button !== 0) || (e.pointerType === "mouse" && e.button !== 0)) return;
        if (!thumb.offsetWidth) return; // a wide window shows the tabs as a sidebar
        id = e.pointerId; x0 = e.clientX; moved = false;
      });
      bar.addEventListener("pointermove", (e) => {
        if (id == null || e.pointerId !== id) return;
        if (!moved) { if (Math.abs(e.clientX - x0) < 6) return; moved = true; try { bar.setPointerCapture(id); } catch (_) { /* older webview */ } bar.classList.add("drag"); thumb.style.transition = "none"; }
        e.preventDefault(); paint(e.clientX);
      });
      const done = (e, cancel) => {
        if (id == null || e.pointerId !== id) return;
        id = null;
        if (!moved) return;
        moved = false;
        bar.classList.remove("drag");
        btns().forEach((b) => b.classList.remove("drag-on"));
        thumb.style.transition = "";
        try { bar.releasePointerCapture(e.pointerId); } catch (_) { /* not captured */ }
        if (cancel) { selectTab(tab, true); return; }
        const t = btns()[at]?.dataset.t; if (t) selectTab(t);
      };
      bar.addEventListener("pointerup", (e) => done(e, false));
      bar.addEventListener("pointercancel", (e) => done(e, true));
    }
    $("#b-set").addEventListener("click", () => call("open_settings"));
    // Pinned: stays open when you click elsewhere (it still closes with Esc or ⌘W).
    const pin = (on) => { const b = $("#b-pin"); b.classList.toggle("on", on); b.setAttribute("aria-pressed", on); try { window.__TAURI__.core.invoke("set_pinned", { on }).catch(() => {}); } catch (_) { /* mock */ } };
    $("#b-pin").addEventListener("click", () => pin(!$("#b-pin").classList.contains("on")));
    $("#b-quit").addEventListener("click", () => call("quit"));
    $("#b-cmd").addEventListener("click", (e) => palette(e.currentTarget)); // Safari does not focus a clicked button
    $("#b-pause").addEventListener("click", async () => { const s = await call("settings_get"); if (!ok(s)) return toast(errText(s), true); const r = await call("settings_set", { settings: { ...s, paused: !s.paused } }); if (!ok(r)) toast(errText(r)); });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" || (e.metaKey && e.key.toLowerCase() === "w")) closeWindow();
      // An open dialog or sheet owns the keys; only visible ones count.
      if ([...document.querySelectorAll('[aria-modal="true"]')].some((m) => m.getClientRects().length > 0)) return;
      if ((e.metaKey && e.key >= "1" && e.key <= "4") || (!e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey && /^[1-4]$/.test(e.key) && !/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || ""))) { e.preventDefault(); selectTab(TABS[+e.key - 1]); }
      if (e.metaKey && e.shiftKey && e.key.toLowerCase() === "r") { e.preventDefault(); copyReport(); }
      if (e.metaKey && e.shiftKey && e.key.toLowerCase() === "c") { e.preventDefault(); if (lastDash) copyText(JSON.stringify(lastDash, null, 2)).then((copied) => toast(copied ? "Snapshot copied" : "Could not copy")); }
      const editable = /^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || "");
      if (!editable && tab === "proc" && e.key === "/") { e.preventDefault(); tools.procQ?.focus(); }
      if (!editable && (tab === "proc" || tab === "net") && ["j", "k"].includes(e.key)) {
        // Only rows with a layout box: a row on another tab has none, so focus would not land there.
        const rows = $$(tab === "proc" ? "#proc-live .proc-row" : "#p-net .hostc").filter((r) => r.offsetParent !== null), i = rows.indexOf(document.activeElement), next = Math.max(0, Math.min(rows.length - 1, i + (e.key === "j" ? 1 : -1)));
        rows[next]?.focus();
      }
      if (e.metaKey && e.key === ",") { e.preventDefault(); call("open_settings"); }
      if (e.metaKey && e.key.toLowerCase() === "p") { e.preventDefault(); $("#b-pin").click(); }
      if (e.metaKey && e.key.toLowerCase() === "k") { e.preventDefault(); palette(); }
      if (e.metaKey && e.key.toLowerCase() === "f") { e.preventDefault(); if (tab === "proc") tools.procQ?.focus(); else palette(); }
      if (e.key === "?" && !/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || "")) { e.preventDefault(); cheats(); }
      // Roving tab stop: arrows, Home and End move focus (and selection) between the tabs.
      const onTab = document.activeElement && document.activeElement.closest("#tabs button[data-t]");
      if (onTab && ["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) {
        e.preventDefault();
        const at = TABS.indexOf(onTab.dataset.t);
        const i = e.key === "Home" ? 0 : e.key === "End" ? TABS.length - 1 : (at + (e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : TABS.length - 1)) % TABS.length;
        selectTab(TABS[i]); $(`#tabs button[data-t=${TABS[i]}]`).focus();
      }
    });
    buildOverview(); buildNetwork(); buildProcs(); buildTools();
    selectTab(window.__TAB && TABS.includes(window.__TAB) ? window.__TAB : "ov", true);
  }

  // ------------------------------------------------------------ command palette (⌘K)
  /** [icon, label, hint, action, keywords]: everything the dashboard can do, one search away. */
  const COMMANDS = (keys = {}) => {
    const kb = (id) => (keys[id] ? accelText(keys[id]) : "");
    const d = lastDash || {}, did = (t) => (r) => toast(r && r.__error ? r.__error : t); // unit commands answer null on success
    const sec = (id, label, ico, kw) => [ico, "Settings › " + label, "", () => call("open_settings", { section: id }), kw];
    const onOff = (key, name, kw) => { const on = pref(key, "") === "on"; return ["gift", `${name}: ${on ? "on" : "off"}`, "", () => { setPref(key, on ? "" : "on"); applyTheme(); toast(`${name} ${on ? "off" : "on"}`); }, kw]; };
    const festive = pref("lights", "") === "on" && pref("snow", "") === "on";
    return [
      ["gauge", "Overview", "⌘1", () => selectTab("ov"), "home status"],
      ["globe", "Network", "⌘2", () => selectTab("net"), "ping dns data usage internet"],
      ["list", "Processes", "⌘3", () => selectTab("proc"), "apps quit kill task manager"],
      ["sliders", "Tools", "⌘4", () => selectTab("tools"), "clipboard scratchpad timer"],
      ["gear", "Settings", "⌘,", () => call("open_settings"), "preferences options"],
      ["cup", d.awake ? "Let the Mac sleep again" : "Keep the Mac awake", kb("awake"), async () => did(d.awake ? "The Mac can sleep again" : "Keeping the Mac awake")(await call("awake_set", { on: !d.awake })), "keep awake caffeine sleep"],
      ["eyeoff", "Hide menu bar icons", kb("toggle"), async () => did("Icons hidden")(await call("hide_mode", { mode: "hidden" }))],
      ["eye", "Show the hidden icons", "", async () => did("Hidden icons shown")(await call("hide_mode", { mode: "revealed" })), "reveal"],
      ["eye", "Show every icon", kb("reveal_all"), async () => did("Every icon shown")(await call("hide_mode", { mode: "all" })), "always hidden reveal"],
      ["gauge", "Run a speed test", "", runSpeed, "internet bandwidth"],
      ["clock", "Timer: 5 minutes", "", async () => did("Timer started")(await call("timer_start", { secs: 300 }))],
      ["clock", "Timer: 25 minutes", "", async () => did("Timer started")(await call("timer_start", { secs: 1500 })), "focus"],
      ...(d.timer ? [["clock", "Stop the timer", "", async () => did("Timer stopped")(await call("timer_stop"))]] : []),
      ["clock", d.pomodoro ? "Stop the Pomodoro" : "Pomodoro: 25 min focus, 5 min break", "", async () => did(d.pomodoro ? "Pomodoro stopped" : "Pomodoro started")(await (d.pomodoro ? call("timer_stop") : call("pomodoro_start", { work: 25, rest: 5, rounds: 4 }))), "focus tomato work"],
      [d.paused ? "play" : "pause", d.paused ? "Resume monitoring" : "Pause monitoring", kb("pause"), () => $("#b-pause").click()],
      ...MODULES.map((m) => [m.icon, "Overview › " + m.name, "", () => focusModule(m.id), "module details " + Object.keys(MODULE_OF).filter((k) => MODULE_OF[k] === m.id).join(" ")]),
      ["globe", "Flush the DNS cache", "", async () => did("DNS cache flushed")(await call("dns_flush"))],
      ["globe", "Copy IP address", "", async () => { const nx = await call("net_extra"); const ip = primaryIp(d.snap, ok(nx) ? nx.iface : ""); toast(ip && (await copyText(ip)) ? `Copied ${ip}` : "No network address", !ip); }, "ip address local lan copy"],
      ["heart", "Copy a status report", "⌘⇧R", copyReport, "markdown summary share issue bug health stats"],
      ["list", "Open Activity Monitor", "", () => call("open_activity_monitor")],
      ["pin", "Keep this window open", "⌘P", () => $("#b-pin").click(), "pin dashboard"],
      ...MAC_ACTIONS.map(([id, label, kw]) => ["wrench", label, "", () => runMac(id, label), kw]),
      ["music", "Play or pause music", "", () => mediaCmd("playpause"), "spotify song track"],
      ["music", "Next track", "", () => mediaCmd("next"), "spotify music song skip"],
      ["music", "Previous track", "", () => mediaCmd("previous"), "spotify music song back"],
      ["archive", "Export data usage (CSV)", "", async () => { const r = await exportUsage(); toast(ok(r) ? "Saved to Downloads" : errText(r, "export the file"), !ok(r)); }, "download history spreadsheet"],
      ["archive", "Export a snapshot (JSON)", "", async () => { const r = await exportSnapshot(); toast(ok(r) ? "Saved to Downloads" : errText(r, "export the file"), !ok(r)); }, "download"],
      ["keyboard", "Keyboard shortcuts", "?", () => cheats(), "help keys hotkeys cheat sheet"],
      ["info", "Show the welcome guide", "", () => call("open_welcome"), "intro setup first run help"],
      ...SECTIONS.map(([id, label, ico, , kw]) => sec(id, label, ico, kw)),
      ...THEMES.map((t) => ["palette", "Theme: " + t.name, pref("theme", "system") === t.id ? "✓" : "", () => { setPref("theme", t.id); if (t.id === "string-lights") setPref("lights", "on"); applyTheme(); toast("Theme: " + t.name); }, "appearance colour color look"]),
      onOff("lights", "Christmas lights", "twinkle festive holiday xmas string lights"), onOff("snow", "Snow", "snowfall flakes winter festive holiday xmas"),
      ["gift", `Festive mode: ${festive ? "on" : "off"}`, "", () => { setPref("lights", festive ? "" : "on"); setPref("snow", festive ? "" : "on"); applyTheme(); toast(festive ? "Festive mode off" : "Festive mode on: snow and Christmas lights"); }, "christmas xmas festive holiday snow lights winter"],
      ["power", "Quit Top Frame", "", () => call("quit")],
    ];
  };
  /** Letters of `q` in order inside `t`; earlier, tighter matches score higher. -1: no match. */
  const fuzzy = (q, t) => { t = t.toLowerCase(); let i = 0, score = 0, last = -1; for (const ch of q) { const j = t.indexOf(ch, last + 1); if (j < 0) return -1; score += j - last - 1 + (i++ ? 0 : j); last = j; } return score; };
  /** Short words people type for a command's real name. */
  const ALIAS = { bt: "bluetooth", wifi: "network", wlan: "network", vpn: "network", dns: "dns", ip: "network", caff: "keep awake", caffeinate: "keep awake", amphetamine: "keep awake", sleep: "keep awake", ss: "speed test", speed: "speed test", pomo: "pomodoro", tomato: "pomodoro", dark: "dark mode", eject: "eject", usb: "eject", mute: "microphone", mic: "microphone", csv: "export", json: "export", keys: "shortcuts", hotkey: "shortcuts", colour: "theme", color: "theme", top: "processes", ps: "processes", kill: "processes" };
  const cmdFreq = () => { try { return JSON.parse(localStorage.getItem("bw-cmdfreq") || "{}"); } catch (_) { return {}; } };
  const cmdUsed = (label) => { try { const f = cmdFreq(); f[label] = (f[label] || 0) + 1; localStorage.setItem("bw-cmdfreq", JSON.stringify(f)); } catch (_) { /* private mode */ } };
  const mediaCmd = async (action) => {
    const p = await call("now_playing");
    if (!ok(p) || !p) { toast("Music and Spotify are not playing"); return; }
    const r = await call("media", { app: p.app, action }); toast(done(r) ? p.app : errText(r, "control playback"), !done(r));
  };
  async function palette(opener) {
    const app = $(".app"), isOpen = () => $(".cmdk:not(.out)", app); if (!app || isOpen()) return;
    const previous = opener || document.activeElement;
    // The hints show the saved shortcuts, so they are read before the list is built.
    const [s, defs] = await Promise.all([call("settings_get"), call("hotkeys_default")]);
    if (isOpen()) return;
    $(".cmdk", app)?.remove(); // one that is still fading out would swallow the first keys
    const keys = {}; if (ok(defs)) defs.forEach((h) => (keys[h.id] = ok(s) && s.hotkeys && h.id in s.hotkeys ? s.hotkeys[h.id] : h.default));
    const box = tpl(`<div class="cmdk" role="dialog" aria-modal="true" aria-label="Commands"><div class="cmdk-p"><div class="cmdk-q">${icon("search")}<input type="text" role="combobox" aria-expanded="true" aria-controls="cmdk-list" aria-autocomplete="list" placeholder="Search commands" aria-label="Search commands" spellcheck="false"><kbd>esc</kbd></div><div class="cmdk-l" id="cmdk-list" role="listbox" aria-label="Matching commands"></div><div id="cmdk-count" role="status" aria-live="polite" class="sr"></div></div></div>`);
    // Most used first; a search also matches keywords and aliases, and use breaks ties.
    const freq = cmdFreq(); const portable = document.documentElement.classList.contains("portable");
    let all = COMMANDS(keys).filter((c) => !portable || !MAC_ACTIONS.some(([, label]) => label === c[1]) && !/^(Hide menu bar|Show the hidden|Show every icon|Settings › (Hide icons|Shut down))/.test(c[1])).map((c, i) => [c, i]).sort((a, b) => (freq[b[0][1]] || 0) - (freq[a[0][1]] || 0) || a[1] - b[1]).map(([c]) => c);
    const q = $("input", box), list = $(".cmdk-l", box);
    let shown = all, sel = 0;
    const score = (t, c) => {
      const hay = c[1] + " " + (c[4] || ""), alt = ALIAS[t];
      // A known alias first, then the label, then keywords; null: no match.
      const s = [[fuzzy(t, c[1]), 0], [fuzzy(t, hay), 30], [alt ? fuzzy(alt, hay) : -1, -100]].filter(([v]) => v >= 0).map(([v, n]) => v + n);
      return s.length ? Math.min(...s) - Math.min(6, freq[c[1]] || 0) : null;
    };
    // A typed number or clock time (12, 18:30) offers a timer of that length first; values the parser rejects add nothing.
    const count = $("#cmdk-count", box); let countT;
    const draw = (keep) => {
      const t = q.value.trim().toLowerCase(), pins = cmdPins(), m = t ? minutesFrom(t) : null;
      // Pinned commands come first with an empty query, and get a small boost in a search.
      shown = t
        ? all.map((c) => [score(t, c), c]).filter(([s]) => s !== null).map(([s, c]) => [s - (pins.includes(c[1]) ? 8 : 0), c]).sort((a, b) => a[0] - b[0]).map(([, c]) => c)
        : [...all.filter((c) => pins.includes(c[1])), ...all.filter((c) => !pins.includes(c[1]))];
      if (m != null) shown = [["clock", `Timer: ${m} minutes`, "", async () => { const r = await call("timer_start", { secs: m * 60 }); toast(ok(r) ? `Timer: ${dur(m * 60)}` : errText(r, "start the timer"), !ok(r)); }], ...shown];
      // Spoken after typing pauses, so each keystroke does not announce.
      clearTimeout(countT); countT = setTimeout(() => { count.textContent = shown.length ? `${shown.length} command${shown.length === 1 ? "" : "s"}` : "No matching commands"; }, 300);
      sel = Math.min(sel, Math.max(0, shown.length - 1));
      // Toggling a pin reorders the list (or changes a search score): keep the highlight on the command.
      if (keep) { const k = shown.findIndex((c) => c[1] === keep); if (k >= 0) sel = k; }
      list.replaceChildren(...(shown.length ? shown.map(([ico, label, hint], i) => {
        const b = tpl(`<button class="cmdk-i${i === sel ? " on" : ""}" role="option" id="cmdk-o${i}" aria-selected="${i === sel}"><span class="ib">${icon(ico)}</span><span class="grow"></span>${hint ? `<kbd>${hint}</kbd>` : ""}</button>`);
        $(".grow", b).textContent = label; b.addEventListener("click", () => run(i)); b.addEventListener("pointermove", () => { if (sel !== i) { sel = i; mark(); } });
        const pinned = pins.includes(label), pin = el("button", "cmdk-pin", pinned ? "★" : "☆");
        pin.type = "button"; pin.tabIndex = -1; pin.setAttribute("aria-label", (pinned ? "Unpin " : "Pin ") + label); pin.title = pinned ? "Unpin this command" : "Pin this command to the top";
        pin.addEventListener("click", (ev) => { ev.stopPropagation(); const cur = cmdPins(); setCmdPins(pinned ? cur.filter((x) => x !== label) : [...cur.filter((x) => x !== label), label]); draw(label); mark(); q.focus(); });
        b.append(pin);
        return b;
      }) : [el("div", "empty", "No matching command")]));
      aim();
    };
    // The focused input names the highlighted option, so arrow keys are announced.
    const aim = () => { const on = list.children[sel]; if (on?.id) q.setAttribute("aria-activedescendant", on.id); else q.removeAttribute("aria-activedescendant"); };
    const mark = () => { $$(".cmdk-i", list).forEach((b, i) => { b.classList.toggle("on", i === sel); b.setAttribute("aria-selected", String(i === sel)); if (i === sel) b.scrollIntoView({ block: "nearest" }); }); aim(); };
    const focusLauncher = () => { if (previous instanceof HTMLElement && previous !== document.body && previous.isConnected) previous.focus(); };
    const close = (shouldRestoreFocus = true) => {
      box.classList.add("out"); box.removeAttribute("aria-modal"); q.blur(); q.disabled = true; // while it fades it must not take or block the next keys
      setTimeout(() => {
        box.remove();
        if (shouldRestoreFocus) focusLauncher();
      }, 160);
    };
    const run = (i) => { const c = shown[i]; if (!c) return; close(false); focusLauncher(); cmdUsed(c[1]); c[3](); };
    q.addEventListener("input", () => { sel = 0; draw(); });
    q.addEventListener("keydown", (e) => {
      if (e.key === "Tab") { e.preventDefault(); q.focus(); }
      else if (["ArrowDown", "ArrowUp"].includes(e.key)) { e.preventDefault(); sel = (sel + (e.key === "ArrowDown" ? 1 : shown.length - 1)) % Math.max(1, shown.length); mark(); }
      else if (e.key === "Enter") { e.preventDefault(); run(sel); }
      else if (e.key === "Escape" || (e.metaKey && e.key.toLowerCase() === "k")) { e.preventDefault(); e.stopPropagation(); close(); }
    });
    box.addEventListener("pointerdown", (e) => { if (e.target === box) close(); });
    draw(); app.append(box); q.focus();
    Promise.all([call("running_apps_light"), call("settings_get")]).then(([installed, cfg]) => {
      if (!box.isConnected || !ok(cfg)) return;
      const known = new Map((Array.isArray(installed) ? installed : []).map((item) => [item.id, item.name]));
      const folders = cfg.layouts?.folders || [];
      const names = new Map(folders.flatMap((f) => f.apps.map((id) => [id, f.name])));
      const ids = new Set([...known.keys(), ...names.keys(), ...cfg.hide.visible, ...(cfg.hide.hidden || []), ...cfg.hide.always_hidden]);
      const apps = [...ids].filter((id) => id !== "com.apple.systemuiserver").map((id) => {
        const folder = names.get(id), sec = SECTION_OF(cfg.hide, id);
        const title = known.get(id) || id.split(".").pop();
        return ["menubar", title, folder ? "Folder" : SECTION_NAME[sec],
          async () => { const r = await call("launch_app", { id }); if (!ok(r)) toast(errText(r, "open the app"), true); },
          id + " menu bar app " + (folder || SECTION_NAME[sec])];
      });
      const groups = folders.map((folder) => ["menubar", folder.name, "Folder",
        async () => { const r = await call("folder", { action: "open " + folder.name }); if (!ok(r)) toast(errText(r, "open the folder"), true); },
        "menu bar folder " + folder.apps.map((id) => known.get(id) || id).join(" ")]);
      all = [...all, ...groups, ...apps];
      if (q.value) draw();
    });
  }

  /** Shortcuts for the ? cheat sheet and Settings › Shortcuts: one table, so the two lists cannot drift. [keys, label, scope?]. */
  const SHORTCUTS = [["⌘1 – ⌘4", "Dashboard tabs"], ["⌘K", "Search commands"], ["⌘P", "Keep the dashboard open"], ["⌘⇧R", "Copy a status report"], ["⌘⇧C", "Copy the readings as JSON"], ["⌘,", "Settings"], ["?", "This list"],
    ["esc  ⌘W", "Close"], ["/", "Filter processes", "Processes tab"], ["j  k", "Move through lists", "Processes and Network tabs"], ["⌘F", "Search settings", "Settings window"]];
  console.assert(new Set(SHORTCUTS.map(([k]) => k)).size === SHORTCUTS.length, "duplicate shortcut keys");
  /** The keyboard shortcut cheat sheet (? in the dashboard). */
  async function cheats() {
    const app = $(".app"); if (!app || $(".cmdk:not(.out)", app)) return;
    const previous = document.activeElement;
    const box = tpl(`<div class="cmdk" role="dialog" aria-modal="true" aria-label="Keyboard shortcuts" tabindex="-1"><div class="cmdk-p"><div class="cmdk-q"><b class="grow">Keyboard shortcuts</b><kbd>esc</kbd></div><div class="cmdk-l"></div></div></div>`);
    const grid = el("div", "keys"), add = (k, what) => grid.append(el("kbd", "", k), el("span", "", what));
    SHORTCUTS.forEach(([k, w, scope]) => add(k, scope ? `${w} (${scope})` : w));
    $(".cmdk-l", box).append(grid);
    const close = () => {
      box.classList.add("out");
      setTimeout(() => {
        box.remove();
        if (previous instanceof HTMLElement && previous !== document.body && previous.isConnected) previous.focus();
      }, 160);
      document.removeEventListener("keydown", onKey, true);
    };
    const onKey = (e) => {
      if (e.key === "Escape" || e.key === "?") { e.preventDefault(); e.stopPropagation(); close(); }
      else if (e.key === "Tab") { e.preventDefault(); box.focus(); }
    };
    document.addEventListener("keydown", onKey, true);
    box.addEventListener("pointerdown", (e) => { if (e.target === box) close(); });
    app.append(box);
    box.focus();
    const [s, defs] = await Promise.all([call("settings_get"), call("hotkeys_default")]);
    if (!ok(defs)) return;
    const head = el("div", "sub", "Anywhere on the Mac (change them in Settings › Shortcuts)"); head.style.cssText = "grid-column:1/-1;margin-top:8px";
    grid.append(head);
    defs.forEach((h) => add(accelText(ok(s) && s.hotkeys && h.id in s.hotkeys ? s.hotkeys[h.id] : h.default), h.what));
  }

  function selectTab(t, instant) {
    if (t === "dvr" || t === "plugins") { call("open_settings", { section: t }); return; } // moved into Settings
    const from = TABS.indexOf(tab);
    tab = t;
    if (t === "tools") openToolsTab();
    const i = TABS.indexOf(t);
    $$("#tabs button").forEach((b) => { const on = b.dataset.t === t; b.classList.toggle("on", on); b.setAttribute("aria-selected", String(on)); b.tabIndex = on ? 0 : -1; });
    const thumb = $("#tabs .thumb");
    if (instant) thumb.style.transition = "none";
    thumb.style.transform = `translateX(${i * 100}%)`;
    if (!instant) { thumb.classList.remove("go"); void thumb.offsetWidth; thumb.classList.add("go"); } // the lens stretches as it slides
    if (instant) requestAnimationFrame(() => (thumb.style.transition = ""));
    $$(".pane").forEach((p) => { p.classList.remove("enter"); p.classList.toggle("on", p.id === "p-" + t); });
    // Fade in on tab switches only: the very first show must never wait for an animation.
    if (!instant) { const p = $("#p-" + t); p.style.setProperty("--dx", Math.sign(i - from) * 18 + "px"); void p.offsetWidth; p.classList.add("enter"); }
    clearInterval(procTimer);
    if (t === "proc") { pollProcs(); procTimer = setInterval(pollProcs, 2000); } else call("procs_stop");
    if (t === "net" && !netInit) { netInit = true; loadDns(); }
    if (lastDash) render(lastDash);
  }

  // ---- Overview: the status, four switches, and one grid of modules
  let peek = ""; // a module opened from the menu bar or the palette: shown and open until closed, never saved
  const openMods = () => new Set(pref("open-mods", "").split(",").filter(Boolean));
  const setModules = (list) => { setPref("modules", list.join() || ","); if (lastDash) updateOverview(lastDash); };
  function buildOverview() {
    const p = $("#p-ov"), head = tpl(`<div class="ovhead"><h2>Right now</h2><button class="link" type="button" aria-expanded="false" aria-controls="ov-custom">Customize</button></div>`);
    ov.status = statusCard(); ov.quick = quickBar(); ov.grid = el("section", "grid"); ov.grid.setAttribute("aria-label", "Modules"); ov.mods = {};
    ov.custom = customizePanel($("button", head)); ov.plugins = overviewPluginsCard();
    p.append(ov.status, ov.quick, head, ov.custom, ov.grid, ov.plugins);
    dragToReorder(ov.grid);
  }
  function moduleEl(m) {
    const c = tpl(`<section class="card mod"><button class="mod-h" type="button" aria-expanded="false">${icon(m.icon)}<span class="ct"></span><i class="chev" aria-hidden="true"></i><span class="mv">—</span><small></small></button></section>`), h = c.firstChild;
    c.dataset.m = m.id; $(".ct", h).textContent = m.name; h.title = "Click for details. Drag to move";
    c.mv = $(".mv", h); c.sub = $("small", h);
    if (m.chart) { c.spark = sparkEl("", true); h.append(c.spark); }
    h.addEventListener("click", () => {
      if (c.moved) return; // the click that ends a drag
      const open = openMods(), on = !c.classList.contains("open");
      if (on) open.add(m.id); else { open.delete(m.id); if (peek === m.id) peek = ""; }
      setPref("open-mods", [...open].join()); updateOverview(lastDash);
    });
    return c;
  }
  function updateOverview(d) {
    if (!d || !d.snap) return;
    syncPluginSurfaces();
    ov.status.update(d);
    hide(ov.quick, !quickShown()); if (!ov.quick.hidden) ov.quick.update(d);
    const s = d.snap, chosen = pref("modules", ""), want = modulesShown(), open = openMods(), rows = [];
    if (peek && !want.includes(peek)) want.unshift(peek);
    for (const id of want) {
      const face = MODULE[id].face(s, d);
      // Nothing to show on this Mac (no battery, no Wi-Fi): left out, unless the user picked it.
      if (face || (chosen && id !== "batt")) rows.push([id, face || ["—", "Not available on this Mac", ""]]);
    }
    // While a module is being dragged its place belongs to the pointer, not to the saved order.
    if (!ov.grid.classList.contains("reordering")) swap(ov.grid, rows.map(([id]) => id).join() || "none", () => (rows.length ? rows.map(([id]) => ov.mods[id] || (ov.mods[id] = moduleEl(MODULE[id]))) : [el("div", "empty", "Nothing picked. Customize chooses what shows here.")]));
    for (const [id, [big, small, lv]] of rows) {
      const c = ov.mods[id], m = MODULE[id], on = open.has(id) || peek === id;
      const unit = /^(.*\d) (.+)$/.exec(big); // "706 GB free": the number large, its unit smaller
      if (unit) bigUnit(c.mv, unit[1] + " ", unit[2]); else set(c.mv, big);
      set(c.sub, small || ""); attr(c, "class", `card mod${lv ? " " + lv : ""}${on ? " open" : ""}`);
      attr(c.firstChild, "aria-expanded", String(on));
      if (c.spark && !on) c.spark.set(s[m.chart[0]] || [], m.chart[1], true);
      if (c.spark) hide(c.spark, on);
      if (on && !c.body) { c.body = el("div", "mod-b"); c.update = m.body(c.body); c.append(c.body); }
      if (c.body) hide(c.body, !on);
      if (on) c.update(s, d);
    }
  }
  function customizePanel(opener) {
    const box = el("section", "card ov-custom"), chips = el("div", "mods"); box.id = "ov-custom"; box.hidden = true; box.setAttribute("aria-label", "Customize the Overview");
    const draw = () => {
      const shown = modulesShown();
      chips.replaceChildren(...MODULES.map((m) => checkLabel(m.name, shown.includes(m.id), (on) => setModules(on ? [...modulesShown(), m.id] : modulesShown().filter((x) => x !== m.id)))),
        checkLabel("Quick switches", quickShown(), (on) => { setPref("quick", on ? "on" : "off"); updateOverview(lastDash); }));
      const all = readLayouts(), names = Object.keys(all);
      saved.replaceChildren(...names.map((nm) => {
        const del = btn("×", () => { const cur = readLayouts(); delete cur[nm]; writeLayouts(cur); draw(); toast(`Layout “${nm}” removed`); }, "mini danger"); del.setAttribute("aria-label", "Remove layout " + nm);
        return wrapEl("ov-preset", btn(nm, () => { applyLayout(all[nm]); draw(); toast(`Layout “${nm}” applied`); }, "mini"), del);
      }));
    };
    const name = el("input"), saved = el("div", "pill"); name.type = "text"; name.maxLength = 24; name.placeholder = "Name, for example Travel"; name.setAttribute("aria-label", "Layout name");
    const save = () => {
      const nm = name.value.trim(); if (!nm) { toast("Name the layout first"); name.focus(); return; }
      const all = readLayouts(); all[nm] = currentLayout(); writeLayouts(all); name.value = ""; draw(); toast(`Layout “${nm}” saved`);
    };
    name.addEventListener("keydown", (e) => { if (e.key === "Enter") save(); });
    const more = el("details", "ov-presets"); more.append(tpl(`<summary class="link">Saved layouts</summary>`), wrapEl("pill", name, btn("Save layout", save, "mini")), saved);
    box.append(chips, el("div", "hint", "Drag modules to arrange them, or focus one and press ⌥ with an arrow key."),
      wrapEl("pill", btn("Reset", () => { ["modules", "open-mods", "quick", "view", "tiles", "cards", "tile-order", "card-order"].forEach((k) => setPref(k, "")); peek = ""; draw(); updateOverview(lastDash); toast("Overview reset"); }, "mini")), more);
    const show = (on) => { box.hidden = !on; opener.textContent = on ? "Done" : "Customize"; opener.setAttribute("aria-expanded", String(on)); if (on) draw(); };
    opener.addEventListener("click", () => show(box.hidden));
    return box;
  }

  /** Reordering the module grid with the pointer (6 px of travel, so a click still opens a module) or
   *  with ⌥ and the arrow keys. Pointer events, not HTML5 drag: they behave the same inside WKWebView. */
  function dragToReorder(box) {
    const items = () => $$(".mod", box), nameOf = (n) => MODULE[n.dataset.m].name;
    // Modules that are chosen but have nothing to show on this Mac keep their place at the end.
    const saveOrder = () => { const ids = items().map((n) => n.dataset.m); box.dataset.k = ids.join(); setModules([...ids, ...modulesShown().filter((id) => !ids.includes(id))].filter((id) => id !== peek || modulesShown().includes(id))); };
    let drag = null;
    box.addEventListener("pointerdown", (e) => { const n = e.button === 0 && e.target.closest(".mod-h")?.parentElement; if (n) drag = { n, id: e.pointerId, x: e.clientX, y: e.clientY, base: null }; });
    addEventListener("pointermove", (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      if (!drag.base) {
        if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 6) return;
        // Matched against where things were when the drag began: live positions would move under the pointer.
        drag.base = items().map((n) => ({ n, r: n.getBoundingClientRect() }));
        drag.n.classList.add("dragging"); box.classList.add("reordering");
        try { drag.n.setPointerCapture(e.pointerId); } catch (_) { /* the window listeners still see it */ }
      }
      e.preventDefault();
      const far = (g) => ((g.r.left + g.r.width / 2 - e.clientX) ** 2 + (g.r.top + g.r.height / 2 - e.clientY) ** 2), over = (g) => e.clientX >= g.r.left && e.clientX <= g.r.right && e.clientY >= g.r.top && e.clientY <= g.r.bottom;
      const g = drag.base.find(over) || drag.base.reduce((a, b) => (far(b) < far(a) ? b : a));
      if (g.n === drag.n) return;
      // A tile that shares its row is passed sideways, a full-width one up or down.
      const side = drag.base.some((x) => x !== g && x.r.top < g.r.bottom - 8 && g.r.top < x.r.bottom - 8), after = side ? e.clientX > g.r.left + g.r.width / 2 : e.clientY > g.r.top + g.r.height / 2;
      const next = after ? g.n.nextSibling : g.n; if (next !== drag.n) box.insertBefore(drag.n, next);
    }, { passive: false });
    const end = (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      const { n, base } = drag; drag = null; if (!base) return;
      n.classList.remove("dragging"); box.classList.remove("reordering"); n.moved = true; setTimeout(() => (n.moved = false)); saveOrder();
    };
    addEventListener("pointerup", end); addEventListener("pointercancel", end);
    box.addEventListener("keydown", (e) => {
      const n = e.altKey && e.target.closest(".mod-h")?.parentElement, step = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[e.key]; if (!n || !step) return;
      e.preventDefault();
      const a = items(), i = a.indexOf(n) + step;
      if (i < 0 || i >= a.length) { announce(`${nameOf(n)} is already ${step < 0 ? "first" : "last"}`); return; }
      box.insertBefore(n, step > 0 ? a[i].nextSibling : a[i]); saveOrder(); n.firstChild.focus(); announce(`${nameOf(n)} moved to position ${i + 1} of ${a.length}`);
    });
  }

  /** Opened from a menu bar item, a status row or the palette: show that module open, with a short highlight. */
  function focusModule(m) {
    if (!/^[a-z]+$/.test(m)) return;
    if (m === "search") {
      selectTab("tools", true);
      call("search_take").then((q) => { if (ok(q) && q && tools.hideFind) { tools.hideFind.value = q; tools.hideFind.dispatchEvent(new Event("input")); } });
      setTimeout(() => { if (tools.hideFind) { tools.hideFind.closest("details")?.setAttribute("open", ""); tools.hideFind.scrollIntoView({ block: "center" }); tools.hideFind.focus(); tools.hideFind.select(); } }, 60);
      return;
    }
    if (["timer", "awake", "privacy"].includes(m)) { selectTab(m === "privacy" ? "ov" : "tools", true); if (m !== "privacy") openTool(m); return; }
    const id = MODULE_OF[m] || m; if (!MODULE[id]) return;
    peek = id; selectTab("ov", true); // renders, so the module exists and is open
    const c = ov.mods[id]; if (!c || !c.isConnected) return;
    c.scrollIntoView({ block: "nearest" }); c.firstChild.focus({ preventScroll: true });
    c.classList.add("flash"); setTimeout(() => c.classList.remove("flash"), 1300);
  }

  // ---- what each module shows when it is open
  const goBtn = (label, t) => wrapEl("pill", btn(label, () => selectTab(t), "mini"));
  const setBtn = (label, section) => wrapEl("pill", btn(label, () => call("open_settings", { section }), "mini"));
  function cpuBody(host) {
    const spark = sparkEl(), cores = el("div", "coreswrap"), stats = tpl(`<div class="stats3"><div><small>Load</small><b></b></div><div><small>Temperature</small><b></b></div><div><small>Running for</small><b></b></div></div>`), [load, temp, up] = $$("b", stats);
    host.append(spark, stats, cores, goBtn("See what is using it", "proc"));
    let bars = [], shape = "";
    return (s) => {
      spark.set(s.cpu_hist, 100, false, s.cpu_hist_times, "pct");
      set(load, s.load[0].toFixed(2)); attr(load.parentElement, "title", "Average number of busy tasks over 1, 5 and 15 minutes: " + s.load.map((v) => v.toFixed(2)).join(" / "));
      set(temp, s.cpu_temp != null ? tmp(s.cpu_temp) : "—"); attr(temp.parentElement, "title", s.cpu_temp == null ? "macOS reports no CPU temperature on this Mac" : "");
      set(up, s.uptime ? uptime(s.uptime) : "—");
      if (!s.cores.length) return;
      const split2 = s.ecores && s.pcores && s.ecores + s.pcores === s.cores.length, groups = split2 ? [["Efficiency", s.cores.slice(0, s.ecores)], ["Performance", s.cores.slice(s.ecores)]] : [["Cores", s.cores]], key = groups.map((g) => g[1].length).join();
      if (shape !== key) {
        shape = key;
        cores.replaceChildren(...groups.map(([, cs]) => { const g = el("div", "coregroup"); g.style.flex = cs.length + " 1 0"; g.append(el("small"), wrapEl("cores", ...cs.map(() => el("i")))); return g; }));
        bars = $$(".cores i", cores);
      }
      bars.forEach((i, k) => { const h = Math.max(2, (s.cores[k] / 100) * 28).toFixed(0) + "px"; if (i._h !== h) { i._h = h; i.style.setProperty("--h", h); } });
      groups.forEach(([name, cs], k) => set(cores.children[k].firstChild, `${cs.length} ${name.toLowerCase()} · ${pct(mean(cs))}`));
    };
  }
  const ramParts = [["Apps", "mem_app", "--s1"], ["System", "mem_wired", "--s2"], ["Compressed", "mem_compressed", "--s3"], ["Cached files", "mem_cached", "--s4"]];
  function memBody(host) {
    const spark = sparkEl(), line = el("div", "sub"), stack = el("div", "stack"), legend = el("div", "legend"), swapLine = el("div", "sub");
    const vals = ramParts.map(([name, , col]) => { const seg = el("i"), sp = el("span"), dot = el("i"), v = el("b"); seg.style.background = dot.style.background = `var(${col})`; sp.append(dot, name + " ", v); stack.append(seg); legend.append(sp); return [seg, v]; });
    host.append(spark, line, wrapEl("", stack, legend), swapLine, goBtn("See what is using it", "proc"));
    return (s) => {
      spark.set(s.mem_hist, 100, false, s.mem_hist_times, "pct");
      set(line, [["", "Pressure is normal", "Pressure is rising", "Pressure is critical"][s.mem_pressure], `${gb(s.mem_free + s.mem_cached)} available`].filter(Boolean).join(" · "));
      vals.forEach(([seg, v], k) => { const b = s[ramParts[k][1]] || 0; css(seg, "width", ((100 * b) / Math.max(1, s.mem_total)).toFixed(1) + "%"); set(v, gb(b)); });
      const pg = s.paging || {}, moving = [["compressed", pg.compress], ["decompressed", pg.decompress], ["read from swap", pg.swap_in], ["written to swap", pg.swap_out]].filter(([, v]) => v >= 1).map(([n, v]) => `${Math.round(v)} ${n}/s`);
      set(swapLine, [s.swap_total ? `Swap ${gb(s.swap_used)} of ${gb(s.swap_total)}` : "No swap in use", ...moving].join(" · "));
    };
  }
  /** When each interface last carried traffic, so the module can list those seen in the last minute. */
  const ifaceSeen = new Map();
  function netBody(host) {
    const two = tpl(`<div class="pair"><div><div class="lbl">↓ Download</div><div class="big">—</div></div><div><div class="lbl">↑ Upload</div><div class="big">—</div></div></div>`), [down, up] = $$(".big", two), sd = sparkEl(), su = sparkEl("var(--up-a)"), rows = el("div");
    down.after(sd); up.after(su); host.append(two, rows, goBtn("Open Network", "net"));
    return (s) => {
      for (const [n, b] of [[down, s.net_down], [up, s.net_up]]) { const [v, u] = rate(b).split(" "); bigUnit(n, v + " ", u + "/s"); }
      sd.set(s.down_hist, 0, true, s.down_hist_times, "rate"); su.set(s.up_hist, 0, true, s.up_hist_times, "rate");
      const now = Date.now(), lanes = (s.iface_rates || []).filter(([name, d, u]) => { if (d + u > 0) ifaceSeen.set(name, now); return now - (ifaceSeen.get(name) || 0) < 60000; }).map(([name, d, u]) => [name, `↓ ${rate(d)}/s   ↑ ${rate(u)}/s`]);
      const i = primaryIface(s, defaultIface), list = [["This Mac", i ? `${primaryIp(s, defaultIface)} (${i.name})` : "No address"], ["Today", `↓ ${size(s.today_down)}   ↑ ${size(s.today_up)}`], ["Since Top Frame started", `↓ ${size(s.session_down)}   ↑ ${size(s.session_up)}`], ...lanes];
      swap(rows, list.join(), () => [kvEl(list)]);
    };
  }
  function pingBody(host) {
    const list = el("div"); host.append(list, goBtn("Open Network", "net"));
    return (s, d) => { const rows = ((d.ping || {}).targets || []).map((t) => [t.host, `${t.last == null ? "No reply" : ms(t.last)} · ${lossText(t)}`]); swap(list, rows.join(), () => [listEl(rows)]); };
  }
  /** Largest folders on a volume: one walk, started by its button, stopped by the same button. Never on the sampling tick. */
  async function findFolders(vol, box, scanBtn) {
    if (scanBtn.dataset.busy) { call("folders_cancel"); return; }
    const label = (t) => (scanBtn.querySelector("span").textContent = t);
    scanBtn.dataset.busy = "1"; label("Stop looking"); box.replaceChildren(el("div", "sub", "Looking…"));
    const r = await call("folders_scan", { path: vol.mount });
    delete scanBtn.dataset.busy; label("Find large folders");
    if (!ok(r)) { box.replaceChildren(note(errText(r), true)); return; }
    const notes = [r.cancelled && "Stopped early.", r.unreadable && `${r.unreadable} folders could not be read.`].filter(Boolean);
    box.replaceChildren(...(r.folders.length ? r.folders.map((f) => { const row = el("div", "li"), name = el("span", "", f.path); name.title = f.path; row.append(name, wrapEl("pill", el("span", "sub", size(f.bytes)), btn("Show", () => call("reveal_path", { path: f.path }), "mini"))); return row; }) : [el("div", "sub", "No folders found.")]), ...notes.map((n) => el("div", "sub", n)));
  }
  function diskBody(host) {
    const vols = el("div"), extra = el("div"), els = new Map(); host.append(vols, extra);
    return (s) => {
      const list = s.disks.length ? s.disks : [{ name: "Startup disk", used: s.disk_used, total: s.disk_total }];
      swap(vols, list.map((v) => v.mount).join("|") || "-", () => {
        els.clear();
        return list.map((v) => {
          const w = tpl(`<div class="vol"><div class="top"><span></span><span class="mut"></span></div><div class="bar"><i></i></div></div>`); $("span", w).textContent = v.name;
          if (v.mount) { const found = el("div", "list"); w.append(btn("Find large folders", (b) => findFolders(v, found, b), "mini"), found); }
          els.set(v.mount, [$(".mut", w), $(".bar i", w)]); return w;
        });
      });
      list.forEach((v) => { const [t, fill] = els.get(v.mount); set(t, `${size(Math.max(0, v.total - v.used))} free of ${size(v.total)}`); css(fill, "width", ((100 * v.used) / Math.max(1, v.total)).toFixed(1) + "%"); });
      const io = [["Reading", rate(s.disk_read) + "/s"], ["Writing", rate(s.disk_write) + "/s"], smart ? ["Drive health (SMART)", smart] : null];
      // All physical disks, shown only when they read differently from the startup volume above.
      if (s.disk_read_all != null && (rate(s.disk_read_all) !== rate(s.disk_read) || rate(s.disk_write_all) !== rate(s.disk_write))) io.splice(2, 0, ["All disks", `Reading ${rate(s.disk_read_all)}/s · Writing ${rate(s.disk_write_all)}/s`]);
      swap(extra, io.join(), () => [kvEl(io)]);
    };
  }
  /** The charge, what the Mac is doing with it and the last day. Health, cycles and the charge limit are in Settings › Battery. */
  function battBody(host) {
    const fill = el("i"), track = wrapEl("bar", fill), rows = el("div"), more = el("div"); host.append(track, rows, more, setBtn("Battery settings and health", "battery"));
    let at = 0, seen = "";
    const load = () => { if (Date.now() - at < 15000) return; at = Date.now(); call("battery_insights").then((r) => { if (ok(r) && seen !== (seen = JSON.stringify(r))) more.replaceChildren(...battDay(r)); }); };
    return (s) => {
      const b = s.battery; if (!b) return;
      load(); css(fill, "width", b.percent + "%");
      const t = s.temps.find((x) => x.label.toLowerCase().includes("battery")), c = t ? t.c : b.temp_c, x = s.sensors || {};
      const list = [["Status", battText(b)], b.watts != null && (b.charging || b.watts > 0.05) ? [b.charging ? "Charging with" : "Using", b.watts.toFixed(1) + " W"] : null, b.adapter_watts ? ["Power adapter", b.adapter_watts + " W"] : null, x.system_w != null ? ["Whole Mac", x.system_w.toFixed(1) + " W"] : null, c != null ? ["Temperature", tmp(c)] : null];
      swap(rows, list.join(), () => [kvEl(list)]);
    };
  }
  /** Charging speed, sleep and overnight loss, from the one battery_insights call. A part without data is left out. */
  function battDay(r) {
    const cg = r.charge_graph || {}, sl = r.sleep || {}, night = r.overnight || {}, fc = r.forecast || {}, num = (v, n = 1) => Number(v || 0).toFixed(n), rows = [];
    if (cg.available && cg.rate_pct_per_h != null) rows.push(["Charging speed", `${num(cg.rate_pct_per_h)}% per hour`]);
    if (sl.available) rows.push(["Slept in the last day", `${dur(sl.asleep_24h_s || 0)} · woke ${sl.sleeps_24h} time${sl.sleeps_24h === 1 ? "" : "s"}`], sl.top_wake_reason ? ["Woken most by", sl.top_wake_reason] : null);
    if (night.available) rows.push(["Lost overnight", `${num(night.drop_pct)}% in ${num(night.hours)} h`], night.top_drainer ? ["Busiest app overnight", night.top_drainer] : null);
    if (fc.available && fc.months_to_eol != null) rows.push([`Health reaches ${fc.eol_pct}%`, `in about ${Math.round(fc.months_to_eol)} months`]);
    return [...(r.charger && r.charger.note ? [note(r.charger.note, true)] : []), ...(rows.length ? [kvEl(rows)] : [])];
  }
  function gpuBody(host) {
    const spark = sparkEl(), rows = el("div"); host.append(spark, rows);
    return (s) => {
      spark.set(s.gpu_hist || [], 100, false, s.gpu_hist_times, "pct");
      const x = s.sensors || {}, list = [s.gpu_temp != null ? ["Temperature", tmp(s.gpu_temp)] : null, x.gpu_mhz != null ? ["Clock", mhz(x.gpu_mhz)] : null, ...((s.gpus || []).length > 1 ? s.gpus.map((g, i) => [g.name || `GPU ${i + 1}`, g.usage == null ? "—" : pct(g.usage)]) : [])];
      swap(rows, list.join(), () => [kvEl(list)]);
    };
  }
  const SENSOR_GROUPS = [["CPU", (l) => l.includes("tdie") || l.includes("cpu"), "avg"], ["Power management", (l) => l.includes("tdev") || l.includes("tcal"), "max"], ["SSD", (l) => l.includes("nand"), "max"], ["Battery", (l) => l.includes("battery"), "max"], ["GPU", (l) => l.includes("gpu"), "avg"]];
  function sensorRows(temps) {
    const used = new Set(), rows = [];
    SENSOR_GROUPS.forEach(([name, test, how]) => {
      const m = temps.filter((t) => test(t.label.toLowerCase())); m.forEach((t) => used.add(t));
      if (m.length) rows.push([name, tmp(how === "avg" ? mean(m.map((t) => t.c)) : Math.max(...m.map((t) => t.c)))]);
    });
    return [...rows, ...temps.filter((t) => !used.has(t)).map((t) => [t.label, tmp(t.c)])];
  }
  function tempBody(host) {
    const line = el("div", "sub"), list = el("div"), t = el("button", "link"); t.type = "button"; host.append(line, list, t);
    t.addEventListener("click", () => { sensorsOpen = !sensorsOpen; setPref("sensors", sensorsOpen ? "all" : "grouped"); updateOverview(lastDash); });
    return (s) => {
      set(line, (["macOS runs at full speed", "macOS runs at full speed", "macOS is slowing the Mac down to cool it", "macOS is slowing the Mac down a lot to cool it"][s.thermal || 0]) + (s.low_power ? " · Low Power Mode is on" : ""));
      const rows = sensorsOpen ? s.temps.map((x) => [x.label, tmp(x.c)]) : sensorRows(s.temps);
      swap(list, rows.join(), () => [listEl(rows)]);
      hide(t, s.temps.length < 2); set(t, sensorsOpen ? "Group the sensors" : `Show all ${s.temps.length} sensors`);
    };
  }
  const mhz = (v) => (v >= 1000 ? (v / 1000).toFixed(2) + " GHz" : v.toFixed(0) + " MHz");
  function powerBody(host) {
    return (s) => {
      const x = s.sensors || {}, w = (v) => (Math.abs(v) < 10 ? v.toFixed(2) : v.toFixed(1)) + " W", fans = x.fans || []; // a payload may omit any list
      const rows = [
        x.system_w != null ? ["Whole Mac", w(x.system_w)] : null,
        ...fans.map((f, i) => [`Fan ${fans.length > 1 ? i + 1 : ""}`.trim(), f.rpm > 0 ? `${f.rpm.toFixed(0)} rpm` : `Off (runs at ${f.min.toFixed(0)}–${f.max.toFixed(0)} rpm)`]),
        ...(x.power || []).filter(([n]) => n !== "System total" || x.system_w == null).map(([n, v]) => [n, w(v)]), ...(x.cpu_mhz || []).map(([n, v]) => [n, mhz(v)]), x.gpu_mhz != null ? ["GPU clock", mhz(x.gpu_mhz)] : null,
        ...(x.voltage || []).map(([n, v]) => [n + " voltage", v.toFixed(2) + " V"]), ...(x.current || []).map(([n, v]) => [n + " current", v.toFixed(2) + " A"]),
      ].filter(Boolean);
      swap(host, rows.join(), () => [kvEl(rows)]);
    };
  }
  const tzFmt = new Map(); // one Intl formatter per zone: building one per clock per tick was the slowest part of the Overview
  const clockTime = (z) => {
    if (!tzFmt.has(z)) { try { tzFmt.set(z, new Intl.DateTimeFormat([], { timeZone: z, hour: "2-digit", minute: "2-digit" })); } catch { tzFmt.set(z, null); } }
    const f = tzFmt.get(z); return f && f.format(new Date());
  };
  const cityOf = (z) => z.split("/").pop().replace(/_/g, " ");
  function clockBody(host) {
    return (s, d) => { const rows = (d.clocks || []).map((z) => [cityOf(z), clockTime(z) || "Unknown time zone"]); swap(host, rows.join() || "none", () => [rows.length ? listEl(rows) : el("div", "sub", "No cities yet."), setBtn(rows.length ? "Change cities" : "Add cities", "general")]); };
  }

  // Weather, Time Machine, countdowns and Calendar/Focus are read only while their menu bar item is on.
  const barOnly = (what) => [el("div", "sub", `${what} is read only while its menu bar item is on.`), setBtn("Menu bar settings", "menubar")];
  let weatherUnit = "C", weatherRefreshMin = 15; // from the settings, re-read with the clocks (tickOnce)
  const wxTemp = (c, d = 0) => ((weatherUnit === "F" ? (c * 9) / 5 + 32 : c).toFixed(d) + " °" + weatherUnit);
  function weatherBody(host) {
    return (s, d) => {
      const w = d.weather, air = d.air, err = d.weather_error, now = Math.floor(Date.now() / 1000);
      // Old: past three refresh intervals, never flagged under 30 minutes.
      const old = !!w && !!w.fetched && now - w.fetched > Math.max(3 * (weatherRefreshMin || 15) * 60, 1800);
      swap(host, JSON.stringify([w, air, err, d.air_error, weatherUnit]) + Math.floor(now / 60), () => {
        if (!w) return err ? [el("div", "sub", err === "set a location" ? "Choose a place in Settings › Menu bar." : err), setBtn("Menu bar settings", "menubar")] : barOnly("The weather");
        const rows = [["Feels like", w.apparent_c != null ? wxTemp(w.apparent_c) : "—"], w.high_c != null && w.low_c != null ? ["High and low", `${wxTemp(w.high_c)} / ${wxTemp(w.low_c)}`] : null, w.precip_mm ? ["Rain", `${Number(w.precip_mm).toFixed(1)} mm`] : null,
          air ? ["Air quality (US index)", `${air.aqi}${air.band ? " · " + air.band : ""}`] : d.air_error ? ["Air quality", d.air_error] : null, air && air.pm2_5 != null ? ["Fine particles (PM2.5)", Number(air.pm2_5).toFixed(1) + " µg/m³"] : null];
        return [el("div", "sub", `${w.place || "Weather"}${w.fetched ? " · updated " + agoText(w.fetched) : ""}${old ? " · out of date" : ""}`), kvEl(rows), ...((w.hourly || []).length ? [listEl(w.hourly.slice(0, 12).map((h) => [(h.time || "").slice(11, 16), `${wxTemp(h.temp_c)} · ${h.condition || ""}`]))] : []), ...(err ? [note("The last update failed: " + err, true)] : [])];
      });
    };
  }
  const tmStale = (d) => { const t = d.timemachine, h = d.timemachine_stale_hours ?? 24; return !!t && !t.off && !t.running && !!t.last && h > 0 && Date.now() / 1000 - t.last > h * 3600; };
  function tmBody(host) {
    return (s, d) => {
      const tm = d.timemachine;
      swap(host, JSON.stringify(tm || null) + Math.floor(Date.now() / 60000), () => {
        if (!tm) return barOnly("Time Machine");
        if (tm.off) return [el("div", "sub", "No backup disk is set up in System Settings › General › Time Machine.")];
        const rows = [tm.running ? ["Now", (tm.phase || "Backing up") + (tm.percent != null ? ` · ${tm.percent}%` : "")] : null, ["Last backup", tm.last ? new Date(tm.last * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }) : "Unknown"], ...(tm.destinations || []).map((x) => [x.name || "Backup disk", [x.kind, x.mount].filter(Boolean).join(" · ")])];
        return [kvEl(rows), ...(tmStale(d) ? [note(`No backup for more than ${d.timemachine_stale_hours ?? 24} hours.`, true)] : []), ...(tm.error ? [note(tm.error, true)] : [])];
      });
    };
  }
  const cdCache = { at: 0, rows: [] };
  /** The countdown list, read at most every 30 s: it only changes in the settings window. */
  function countdowns() {
    if (Date.now() - cdCache.at > 30000) { cdCache.at = Date.now(); call("countdown_list").then((r) => { if (ok(r) && Array.isArray(r)) cdCache.rows = r; }); }
    return cdCache.rows;
  }
  const cdText = (n) => (n === 0 ? "Today" : `${Math.abs(n)} day${Math.abs(n) === 1 ? "" : "s"}${n < 0 ? " ago" : ""}`);
  function countdownBody(host) {
    return () => { const rows = countdowns(); swap(host, JSON.stringify(rows), () => [rows.length ? listEl(rows.map((r) => [`${r.label} · ${r.date}`, cdText(r.days)])) : el("div", "sub", "No dates yet."), setBtn("Change dates", "menubar")]); };
  }
  /** The next meeting, reminders and Focus. When macOS has not granted access the module offers the prompt instead of guessing. */
  function personalBody(host) {
    return (s, d) => {
      const { meeting: m, reminders: r, focus: f } = d.personal || {}, rows = [], asks = [], now = (m && m.now) || Math.floor(Date.now() / 1000), at = (t) => new Date(t * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      if (m && m.enabled) rows.push(["Next meeting", m.next ? `${clean(m.next.title)} · ${m.next.start <= now ? "now" : at(m.next.start)}` : m.message || "No more events today"]);
      if (r && r.enabled) rows.push(["Reminders", r.access === "granted" ? `${r.overdue || 0} overdue · ${r.due_today || 0} due today` : r.message || "Not available"]);
      if (f && f.enabled) rows.push(["Focus", f.state === "active" ? clean(f.name || "On") + (f.until ? " until " + at(f.until) : "") : f.message || "Off"]);
      const no = (x) => x && x.enabled && (x.access === "not_granted" || x.access === "denied");
      if (no(m)) asks.push(["events", "Allow access to Calendars"]); if (no(r)) asks.push(["reminders", "Allow access to Reminders"]);
      swap(host, JSON.stringify(rows) + asks, () => (rows.length ? [listEl(rows), ...(asks.length ? [wrapEl("pill", ...asks.map(([kind, label]) => btn(label, async () => { const t = await call("personal_request", { kind }); toast(t === "asked" ? "Answer the macOS prompt" : errText(t)); }, "mini")))] : [])] : barOnly("The calendar")));
    };
  }

  // Bluetooth batteries and the sound output: read on a short throttle while their module shows, with the
  // sampler's copy as the fallback. A missing reading is said in words, never shown as 0%.
  let btRt = { at: 0, data: null }, audioRt = { at: 0, data: null, msg: "" };
  const freshBt = async () => { if (Date.now() - btRt.at < 15000) return; btRt.at = Date.now(); const r = await call("bt_batteries"); if (ok(r)) btRt.data = r; };
  const freshAudio = async (now) => {
    if (!now && Date.now() - audioRt.at < 5000) return;
    audioRt.at = Date.now(); const r = await call("audio_output");
    if (ok(r)) { audioRt.data = r; audioRt.msg = ""; } else audioRt.msg = errText(r);
    if (now && lastDash) updateOverview(lastDash);
  };
  // After a change made here the fresh copy is the newer one; otherwise the snapshot is.
  const audioNow = (s) => { const snap = s.audio && s.audio.available !== false ? s.audio : null, own = audioRt.data && audioRt.data.available !== false ? audioRt.data : null; return Date.now() - audioRt.at < 3000 ? own || snap : snap || own; };
  function btBody(host) {
    return (s) => {
      freshBt();
      const b = btRt.data || s.btbatt, list = btList(s).slice().sort((x, y) => (y.connected ? 1 : 0) - (x.connected ? 1 : 0)), empty = b && b.available === false ? "Bluetooth could not be read." : b && !b.on ? "Bluetooth is off." : "No Bluetooth devices are paired.";
      const rows = list.map((x) => [x.name, (x.percent == null ? "No battery reading" : x.percent + "%") + (x.connected ? "" : " · not connected")]);
      swap(host, rows.join() || empty, () => [rows.length ? listEl(rows) : el("div", "sub", empty)]);
    };
  }
  function audioBody(host) {
    const act = async (b, cmd, args) => { b.disabled = true; const r = await call(cmd, args); b.disabled = false; if (done(r)) freshAudio(true); else { audioRt.msg = errText(r); updateOverview(lastDash); } };
    return (s) => {
      freshAudio(); const a = audioNow(s);
      swap(host, JSON.stringify([a, audioRt.msg]), () => {
        const fix = audioRt.msg ? [note(audioRt.msg, true), wrapEl("pill", btn("Open Sound settings", () => call("open_sound_settings"), "mini"))] : [];
        if (!a) return [el("div", "sub", "No sound output."), ...fix];
        const list = el("div", "list");
        (a.devices || []).forEach((name) => { const li = el("div", "li"); li.append(el("span", "", name), name === a.name ? el("span", "", "In use") : btn("Use", (b) => act(b, "audio_set_output", { name }), "mini")); list.append(li); });
        return [list, wrapEl("pill", btn(a.muted ? "Unmute" : "Mute", (b) => act(b, "audio_set_mute", { muted: !a.muted }), "mini")), ...fix];
      });
    };
  }
  /** Days for a long connection, hours and minutes under it. */
  const durLong = (s) => (s >= 86_400 ? `${Math.floor(s / 86_400)}d ${Math.floor((s % 86_400) / 3600)}h` : dur(s));
  /** On or off, the tunnel behind the default route, where it comes out, and a switch per VPN set up in macOS. */
  function vpnBody(host) {
    const main = el("div", "mod-v"), msg = el("div", "msg"); host.append(main, msg);
    return (s, d) => {
      const v = s.vpn, { services = [], session = null, bytes = null } = d.vpn_detail || {}, up = d.vpn_up_s;
      swap(main, JSON.stringify([v, d.vpn_geo, d.vpn_ip, d.vpn_mtu, up == null ? null : Math.floor(up / 60), services, session, bytes]), () => {
        const rows = [
          ["Status", session || v ? "Connected" + (session && session.name ? ` to ${session.name}` : "") : "Not connected"], d.vpn_geo ? ["Location", d.vpn_geo] : null, d.vpn_ip ? ["Public address", d.vpn_ip] : null,
          up != null ? ["Connected for", durLong(up)] : session && session.since ? ["Connected since", new Date(session.since * 1000).toLocaleString([], { hour: "2-digit", minute: "2-digit", month: "short", day: "numeric" })] : null,
          v ? ["Tunnel", `${v[1]} (${v[0]})`] : null, v && d.vpn_mtu ? ["Largest packet (MTU)", `${d.vpn_mtu} bytes`] : null, bytes ? ["Traffic", `↓ ${size(bytes[0])}   ↑ ${size(bytes[1])}`] : null,
        ];
        const list = el("div", "list");
        services.forEach((sv) => {
          const li = el("div", "li"), on = sv.connected && (!session || session.name === sv.name);
          li.append(el("span", "", sv.name + (sv.enabled === false ? " (off)" : "")), btn(on ? "Disconnect" : "Connect", async (b) => { b.disabled = true; const r = await call("vpn_set", { name: sv.name, connect: !on }); b.disabled = false; say(msg, r, ""); if (done(r)) toast(on ? `Disconnecting ${sv.name}` : `Connecting ${sv.name}`); }, "mini"));
          list.append(li);
        });
        return [kvEl(rows), list, ...(v || session || services.length ? [] : [el("div", "sub", "A VPN shows here while it is connected.")])];
      });
    };
  }

  /** macOS shares the Wi-Fi name only with apps allowed to use Location Services. */
  const nameBtn = (access) => {
    const b = el("button", "link", access === "ask" ? "Show name" : "Allow in Settings");
    b.title = "macOS only shares the Wi-Fi name with apps allowed to use Location Services. Top Frame never reads your location.";
    b.addEventListener("click", async () => {
      const r = await call("wifi_name_access");
      toast(r === "asked" ? "Answer the macOS prompt" : r === "settings" ? "Switch on Top Frame under Location Services" : ok(r) ? "Allowed" : errText(r), !ok(r));
    });
    return b;
  };
  /** Nearby networks: a scan runs only when the button is pressed (the backend never scans on the sampling tick). */
  function scanPanel() {
    const box = el("div"), row = el("div", "pill"), msg = el("div", "sub"), list = el("div", "list"), crowd = el("div", "sub");
    const drawScan = (r) => {
      if (!ok(r)) { msg.className = "msg err"; msg.textContent = errText(r); list.replaceChildren(); crowd.textContent = ""; return; }
      msg.className = "sub";
      const hidden = r.networks.filter((n) => !n.ssid).length, when = new Date(r.at * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
      msg.textContent = `${r.networks.length} network${r.networks.length === 1 ? "" : "s"} found at ${when}`;
      if (hidden && r.name_access !== "allowed") {
        const why = el("div", "sub", r.name_access === "restricted" ? "A profile on this Mac hides Wi-Fi network names." : "macOS shows Wi-Fi names only to apps allowed under Location Services. Top Frame never reads your location.");
        if (r.name_access !== "restricted") why.append(" ", nameBtn(r.name_access));
        msg.append(why);
      } else if (hidden) msg.append(el("div", "sub", "Hidden networks do not broadcast their name."));
      list.replaceChildren(...(r.networks.length ? r.networks.map((n) => liRow(`${n.ssid || "Hidden or needs Location access"}${n.joined ? " (joined)" : ""}`, `${bandText(n.band)} · ch ${n.channel} · ${n.rssi} dBm · ${n.security}`)) : [el("div", "sub", "No networks found.")]));
      // Congestion: how many networks share each channel, and the emptiest usual channels per band.
      const least = r.least.map((c) => `${bandText(c.band)} ch ${c.channel} (${c.count})`).join(" · ");
      const perChannel = r.channels.map((c) => `${bandText(c.band)} ch ${c.channel}: ${c.count}`).join(" · ");
      crowd.replaceChildren(el("div", "", `Least crowded: ${least}`), el("div", "", `Networks per channel: ${perChannel || "none"}`));
    };
    const scanBtn = btn("Scan nearby networks", async (b) => {
      b.disabled = true; msg.className = "sub"; msg.textContent = "Scanning…"; list.replaceChildren(); crowd.textContent = "";
      const r = await call("wifi_scan"); b.disabled = false; drawScan(r);
    }, "", "wifi");
    row.append(scanBtn);
    box.append(row, msg, list, crowd);
    return box;
  }
  /** "Not reported" when macOS withholds a Wi-Fi value: signal 0, channel 0, band 0, no standard. */
  const orNot = (v, raw) => (raw == null || raw === "" || raw === 0 ? "Not reported" : v);
  const agoText = (ts) => {
    const s = Math.max(0, Math.floor(Date.now() / 1000) - (ts || 0));
    return s < 90 ? "just now" : s < 5400 ? Math.floor(s / 60) + " min ago" : s < 172800 ? Math.floor(s / 3600) + " h ago" : Math.floor(s / 86400) + " days ago";
  };
  function wifiBody(host) {
    const top = tpl(`<div class="wf"><span class="signal" aria-hidden="true"><i></i><i></i><i></i><i></i></span><div class="wfn"><b></b><small></small></div></div>`), sig = $(".signal", top), name = $("b", top), meta = $("small", top), sw = checkbox("sw"), rows = el("div"), left = el("span", "sub");
    sw.title = "Turn Wi-Fi on or off"; sw.setAttribute("aria-label", "Wi-Fi"); top.append(sw);
    let timer = null;
    const setOn = async (on, minutes) => {
      sw.disabled = true; const r = await call("wifi_power", minutes ? { on, minutes } : { on }); sw.disabled = false;
      if (!done(r)) { sw.checked = !on; toast(errText(r), true); return; }
      sw.checked = on; clearInterval(timer); left.textContent = ""; toast(minutes ? `Wi-Fi off for ${minutes} min` : on ? "Wi-Fi on" : "Wi-Fi off");
      if (!minutes) return;
      const until = Date.now() + minutes * 60000, show = () => { const m = Math.ceil((until - Date.now()) / 60000); left.textContent = m > 0 ? `Back on in ${m} min` : ""; if (m <= 0) clearInterval(timer); };
      timer = setInterval(show, 20000); show(); // the menu bar app keeps the real timer
    };
    sw.addEventListener("change", () => setOn(sw.checked));
    host.append(top, rows, wrapEl("pill", el("span", "sub", "Turn off for"), btn("30 min", () => setOn(false, 30), "mini"), btn("1 hour", () => setOn(false, 60), "mini"), left), scanPanel());
    return (s, d) => {
      const w = s.wifi; if (!w) return;
      const on = wifiJoined(w), bars = on ? wifiBars(w.rssi) : 0, log = d.wifi_roam || [];
      if (!sw.disabled) sw.checked = w.on;
      [...sig.children].forEach((b, i) => b.classList.toggle("on", i < bars)); sig.classList.toggle("off", !on);
      swap(name, !w.on ? "off" : !on ? "idle" : w.ssid ? "n:" + w.ssid : "a:" + w.name_access, () => (
        !w.on ? ["Wi-Fi is off"] : !on ? ["Not connected"] : w.ssid ? [w.ssid] : w.name_access === "allowed" ? ["Connected"] : w.name_access === "restricted" ? ["Name hidden by a profile on this Mac"] : ["Name hidden ", nameBtn(w.name_access)]));
      set(meta, !w.on ? "Switch it on to connect" : !on ? "Pick a network in Control Center" : w.rssi ? `${WIFI_WORD[bars][0]} signal, ${w.rssi} dBm` : "Signal not reported");
      const list = on ? [["Channel", w.channel ? `${w.channel} (${bandText(w.band)})` : "Not reported"], ["Link speed", orNot(w.tx_rate ? w.tx_rate.toFixed(0) + " Mbit/s" : "", w.tx_rate)], ["Signal over noise", w.noise && w.rssi ? `${w.rssi - w.noise} dB` : "Not reported"], ["Standard", orNot(w.phy, w.phy)], ["Access point", orNot(w.bssid, w.bssid)]] : [];
      swap(rows, JSON.stringify([list, log]) + Math.floor(Date.now() / 60000), () => [...(list.length ? [kvEl(list)] : []),
        ...(log.length ? [el("div", "tool-subhead", "Recent changes"), listEl(log.map((e) => [`${e.ssid || e.bssid || "Network"} · ${e.event === "joined" ? "joined" : e.event === "roamed" ? "moved to another access point" : "network changed"}`, agoText(e.ts)]))] : [])]);
    };
  }

  // ---- a tool: its name and current state in one row, its controls behind a click (Network and Tools tabs)
  const openTools = () => new Set(pref("open-tools", "").split(",").filter(Boolean));
  /** `what` is the line under the name until `c.state(text)` replaces it; `load` runs each time the tool opens. */
  function tool(id, name, ico, what, load) {
    const c = tpl(`<details class="card tool"><summary>${badge(ico)}<div class="grow"><span class="ct"></span><small></small></div><i class="chev" aria-hidden="true"></i></summary><div class="tool-b"></div></details>`);
    c.dataset.tool = id; c.body = $(".tool-b", c); c.setAttribute("aria-label", name);
    $(".ct", c).textContent = name; c.state = (t) => set($("small", c), t || what); c.state();
    c.open = openTools().has(id);
    c.addEventListener("toggle", () => { const o = openTools(); if (c.open) o.add(id); else o.delete(id); setPref("open-tools", [...o].join()); if (c.open) load?.(); });
    tools.rows[id] = c;
    return c;
  }
  /** Opens a tool on the tab that is showing and scrolls to it. */
  function openTool(id) {
    const c = tools.rows[id]; if (!c) return;
    c.open = true; c.scrollIntoView({ block: "nearest" }); $("summary", c).focus({ preventScroll: true });
    c.classList.add("flash"); setTimeout(() => c.classList.remove("flash"), 1300);
  }
  const field = (type, label, ph, value = "") => { const i = el("input"); i.type = type; i.setAttribute("aria-label", label); i.placeholder = ph || ""; i.value = value; return i; };
  const onEnter = (input, f) => input.addEventListener("keydown", (e) => { if (e.key === "Enter") f(); });
  /** One choice out of a few, as a segmented control. */
  function segmented(label, opts, value, pick) {
    const w = el("div", "vseg"); w.setAttribute("role", "group"); w.setAttribute("aria-label", label);
    const mark = (v) => $$("button", w).forEach((b) => { const on = b.value === v; b.classList.toggle("on", on); b.setAttribute("aria-pressed", String(on)); });
    opts.forEach(([v, text]) => { const b = el("button", "", text); b.type = "button"; b.value = v; b.addEventListener("click", () => { mark(v); pick(v); }); w.append(b); });
    mark(value); w.mark = mark; return w;
  }

  // ---- Network tab
  function quality(t) {
    if (!t || !t.samples) return null;
    if (t.last == null && t.loss >= 100) return ["Offline", "bad"];
    // The loss levels from Settings › Network cap the badge, so it never says Good while the menu bar warns.
    const warn = lastDash?.loss_warn_pct ?? 3, bad = lastDash?.loss_bad_pct ?? 10;
    if (t.loss >= bad) return ["Poor", "bad"];
    const score = 100 - Math.min(60, t.avg / 5) - Math.min(25, t.jitter * 2) - Math.min(40, t.loss * 4);
    const q = score >= 85 ? ["Excellent", ""] : score >= 70 ? ["Good", ""] : score >= 50 ? ["Fair", "warn"] : ["Poor", "bad"];
    return t.loss >= warn && !q[1] ? ["Fair", "warn"] : q;
  }
  const net = {};
  function buildNetwork() {
    const p = $("#p-net"), more = el("section", "tsec"); more.setAttribute("aria-label", "More network tools");
    net.note = el("div", "wide"); net.ping = card("Ping", "activity"); net.hosts = el("div"); net.ping.append(net.hosts); net.ping.cv.append(btn("Change hosts", () => call("open_settings", { section: "ping" }), "link"));
    more.append(dnsTool(), dropsTool(), addressTool(), socketsTool(), serverTool(), wakeTool());
    p.append(net.note, net.ping, speedCard(), usageCard(), more);
  }
  // The rows live across ticks: only what changed is touched, so nothing flickers.
  function hostRow(t) {
    const c = tpl(`<div class="hostc" tabindex="-1"><div class="top"><b></b><span class="q"></span><span class="hv"></span></div></div>`);
    $("b", c).textContent = hostLabel(t.host); c.sp = sparkEl(); c.line = el("div", "sub"); c.append(c.sp, c.line);
    c.update = (t) => {
      const q = quality(t), any = t.loss < 100, v = $(".hv", c);
      set(v, t.last == null ? (t.samples ? "No reply" : "…") : ms(t.last)); attr(v, "title", t.last == null && t.fail ? t.fail : "");
      swap($(".q", c), q ? q.join() : "", () => (q ? [chip(q[0], q[1])] : []));
      c.sp.set(t.hist, 0, false, t.hist_times, "ms");
      set(c.line, [any ? `Average ${ms(t.avg)}, from ${ms(t.min)} to ${ms(t.max)}` : "", any ? `varies by ${ms(t.jitter)}` : "", lossText(t), t.via_tcp ? "measured over TCP 443, because ping is blocked" : ""].filter(Boolean).join(" · "));
    };
    return c;
  }
  // Public resolvers Top Frame can switch to in one click (same names as `topframe dns <preset>`).
  const RESOLVER_NAME = { "1.1.1.1": "Cloudflare", "1.0.0.1": "Cloudflare", "8.8.8.8": "Google", "8.8.4.4": "Google", "9.9.9.9": "Quad9", "149.112.112.112": "Quad9" };
  const hostLabel = (h) => (RESOLVER_NAME[h] ? `${RESOLVER_NAME[h]} (${h})` : h);
  const DNS_PRESET_OF = { "1.1.1.1": "cloudflare", "1.0.0.1": "cloudflare", "8.8.8.8": "google", "8.8.4.4": "google", "9.9.9.9": "quad9", "149.112.112.112": "quad9", "94.140.14.14": "adguard", "94.140.15.15": "adguard" };
  const PRESET_NAME = { default: "Automatic (from the router)", cloudflare: "Cloudflare", google: "Google", quad9: "Quad9", adguard: "AdGuard" };
  let netExtra = null, netExtraAt = 0;
  function renderNet(d) {
    const p = d.ping || { targets: [], dns: [], captive: {} }, st = (p.captive || {}).state;
    swap(net.note, st + (p.captive.url || ""), () => {
      if (st !== "portal" && st !== "offline") return [];
      const b = el("div", "banner" + (st === "offline" ? " bad" : "")); b.append(el("b", "", st === "offline" ? "No internet connection" : "This network wants you to sign in"));
      if (st === "portal" && p.captive.url) b.append(btn("Open the sign-in page", () => call("open_url", { url: p.captive.url }), "primary"));
      return [b];
    }); hide(net.note, !net.note.firstChild);
    swap(net.hosts, p.targets.map((t) => t.host).join() || "none", () => (p.targets.length ? p.targets.map(hostRow) : [tpl('<div class="empty"><b>No hosts to measure</b>Add up to four in Settings › Network.</div>')]));
    p.targets.forEach((t, i) => net.hosts.children[i].update(t));
    drawUsage(d.snap);
    if (Date.now() - netExtraAt > 15000) { netExtraAt = Date.now(); call("net_extra").then((x) => { if (ok(x)) { netExtra = x; defaultIface = x.iface || ""; if (tab === "net" && lastDash) renderNet(lastDash); } }); }
    drawDrops(d); drawAddresses(d.snap, p);
    if (tools.rows.dns.open) swap(net.dnsList, JSON.stringify(p.dns || []), () => ((p.dns || []).length ? [el("div", "tool-subhead", "Answer time"), dnsLatencyList(p.dns)] : []));
  }

  // Speed test: the last result, a run button, and past results behind a click.
  let onSpeedStorage = () => {};
  function speedCard() {
    const c = card("Speed test", "gauge"), two = tpl(`<div class="pair"><div><div class="lbl">↓ Download</div><div class="big">—</div></div><div><div class="lbl">↑ Upload</div><div class="big">—</div></div></div>`), [down, up] = $$(".big", two);
    const out = el("div", "msg"), more = el("div"), past = el("details", "more"), bars = el("div", "ubars"), list = el("div"), row = el("div", "pill"), clock = (t) => new Date(t).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
    const big = (n, v) => bigUnit(n, num(v) ? v.toFixed(0) + " " : "— ", num(v) ? "Mbit/s" : "");
    const drawPast = async () => {
      const h = speedHistory(), last = h[0]; past.hidden = !h.length;
      if (last) { big(down, last.d); big(up, last.u); set(c.cv, agoText(last.t / 1000)); } else set(c.cv, "");
      list.replaceChildren(listEl(h.map((x) => [clock(x.t), `↓ ${x.d.toFixed(0)} · ↑ ${num(x.u) ? x.u.toFixed(0) : "—"} Mbit/s`])), btn("Clear past results", async () => {
        if (!(await window.TopFrameDialogs.confirm("Delete every saved speed test result? This cannot be undone.", { title: "Clear past results?", confirmLabel: "Clear", danger: true }))) return;
        try { localStorage.removeItem("bw-speed"); } catch (_) { /* private mode */ } drawPast();
      }, "link"));
      // The backend keeps a week of manual and scheduled results: one bar each, tallest = fastest.
      const r = await call("speed_log"), rows = ok(r) && Array.isArray(r) ? r.filter((x) => x && num(x.t) && num(x.down)) : [], top = Math.max(1, ...rows.map((x) => x.down));
      bars.hidden = rows.length < 2;
      bars.replaceChildren(...rows.map((x) => { const b = wrapEl("ub", el("i")); b.firstChild.style.height = Math.max(3, (100 * x.down) / top) + "%"; b.title = `${clock(x.t * 1000)}: ↓ ${x.down.toFixed(0)} Mbit/s`; return b; }));
    };
    const saveSpeed = (r) => { if (!num(r.down_mbps)) return; try { localStorage.setItem("bw-speed", JSON.stringify([{ t: Date.now(), d: r.down_mbps, u: num(r.up_mbps) ? r.up_mbps : null, g: r.grade || null }, ...speedHistory()].slice(0, 8))); } catch (_) { /* private mode */ } };
    const lat = (v) => (v == null ? "—" : ms(v));
    // networkQuality reports no phases while it runs, so the line shows elapsed time only (#64).
    const test = async (force) => {
      if (run.disabled) return;
      run.disabled = true; cancel.hidden = false; out.className = "msg"; more.replaceChildren(); const t0 = Date.now(), show = () => (out.textContent = `Measuring download, then upload… ${Math.round((Date.now() - t0) / 1000)} s`); show();
      const tk = setInterval(show, 500), r = await call("speed_test", force ? { force: true } : null); clearInterval(tk); run.disabled = false; cancel.hidden = true;
      say(out, r, ok(r) && (r.verdict || "Done"));
      if (!ok(r)) { if (/metered/i.test(errText(r))) out.append(" ", btn("Run anyway", () => test(true), "mini")); return; }
      saveSpeed(r); drawPast();
      more.replaceChildren(kvEl([["Delay when idle", lat(r.rtt_ms)], ["Delay while downloading", lat(r.down_lat_ms)], ["Delay while uploading", lat(r.up_lat_ms)], r.grade ? ["Bufferbloat grade", r.grade] : null,
        r.wifi_link ? ["Wi-Fi link", `${r.wifi_link.toFixed(0)} Mbit/s · ${r.wifi_rssi} dBm · ${bandText(r.wifi_band)}`] : null, num(r.data_mb) ? ["Data used", r.data_mb.toFixed(0) + " MB"] : null]));
    };
    const run = btn("Run speed test", () => test(false), "primary"), cancel = btn("Cancel", async () => failToast(await call("speed_test_cancel"))); cancel.hidden = true;
    out.textContent = "Takes 30 to 60 seconds. A fast line can use more than 1 GB of data.";
    row.append(run, cancel); past.append(tpl(`<summary><i class="chev" aria-hidden="true"></i>Past results</summary>`), bars, list);
    c.append(two, row, out, more, past); tools.speedRun = () => test(false);
    onSpeedStorage = drawPast; drawPast();
    return c;
  }

  // Data usage: the same apps and totals over a range you pick, "Now" being the live rates.
  const usage = { days: [], appDays: [], hours: null, at: 0, live: null, liveAt: 0 };
  const usageRange = () => (["now", "1", "7", "30"].includes(pref("usage-range", "1")) ? pref("usage-range", "1") : "1");
  function usageCard() {
    const c = card("Data usage", "net"); usage.cv = c.cv; usage.bars = el("div", "ubars"); usage.kv = el("div"); usage.apps = el("div"); usage.msg = el("div", "msg");
    c.append(segmented("Data usage range", [["now", "Now"], ["1", "Today"], ["7", "7 days"], ["30", "30 days"]], usageRange(), (v) => { setPref("usage-range", v); usage.liveAt = 0; if (lastDash) drawUsage(lastDash.snap); }), usage.bars, usage.kv, usage.apps, usage.msg);
    return c;
  }
  async function readUsage() {
    usage.at = Date.now();
    const [h, a] = await Promise.all([call("usage_history"), call("net_apps_history", { hours: 24 })]);
    if (ok(h)) { usage.days = Array.isArray(h) ? h : h.days || []; usage.appDays = h.app_days || []; }
    if (ok(a)) usage.hours = a;
    if (tab === "net" && lastDash) drawUsage(lastDash.snap);
  }
  /** The live monitor: every 2 s while "Now" is chosen. The saved history only grows while it reports, so with that switched on it is also asked once in 30 s. */
  async function readLive(every) {
    if (Date.now() - usage.liveAt < every) return;
    usage.liveAt = Date.now(); const r = await call("net_mon"); usage.live = r;
    if (tab === "net" && lastDash && usageRange() === "now") drawUsage(lastDash.snap);
  }
  function drawUsage(s) {
    const range = usageRange(), days = Number(range) || 0, bar = (v, max, label, title) => { const b = wrapEl("ub", el("i"), label != null ? el("span", "", label) : null); b.firstChild.style.height = Math.max(2, (100 * v) / Math.max(1, max)) + "%"; b.title = title; return b; };
    if (Date.now() - usage.at > 60000) readUsage();
    if (!days) readLive(1900); else if (usage.hours && usage.hours.enabled) readLive(30000);
    let bars = [], kv = [], apps = [], msg = "";
    if (!days) {
      const r = usage.live; kv = [["Download", rate(s.net_down) + "/s"], ["Upload", rate(s.net_up) + "/s"]];
      if (!r || (ok(r) && !r.span_s)) msg = "Measuring…"; else if (!ok(r)) msg = errText(r);
      else { apps = (r.apps || []).filter((x) => x.bps > 0).slice(0, 8).map((x) => [clean(x.name), `↓ ${rate(x.rx_bps)}/s   ↑ ${rate(x.tx_bps)}/s`]); if (!apps.length) msg = "No app is using the network."; }
    } else {
      const saved = new Map(usage.days.map((x) => [x[0], x])), list = Array.from({ length: days }, (_, i) => (i === days - 1 ? ["today", s.today_down, s.today_up] : saved.get(isoDay(days - 1 - i)) || [isoDay(days - 1 - i), 0, 0]));
      const sum = list.reduce(([a, b], [, dn, up]) => [a + dn, b + up], [0, 0]), tot = new Map(), add = (l) => (l || []).forEach(([a, dn, up]) => { const t = tot.get(a) || [0, 0]; tot.set(a, [t[0] + dn, t[1] + up]); });
      kv = [["Download", size(sum[0])], ["Upload", size(sum[1])]];
      if (days > 1) { const max = Math.max(...list.map((x) => x[1] + x[2])); bars = list.map(([day, dn, up]) => { const at = day === "today" ? new Date() : new Date(day + "T12:00"); return bar(dn + up, max, days > 7 ? null : day === "today" ? "Today" : at.toLocaleDateString(undefined, { weekday: "short" }), `${at.toLocaleDateString()}: ↓ ${size(dn)} ↑ ${size(up)}`); }); }
      else if (usage.hours && usage.hours.enabled && (usage.hours.buckets || []).length) { const b = usage.hours.buckets, max = Math.max(...b.map((x) => x.sent + x.received)); bars = b.map((x) => bar(x.sent + x.received, max, null, `${new Date(x.ts * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}: ↓ ${size(x.received)} ↑ ${size(x.sent)}`)); }
      if (days > 1) usage.appDays.slice(-(days - 1)).forEach(([, l]) => add(l)); add(s.apps_today);
      const rows = [...tot].sort((a, b) => b[1][0] + b[1][1] - a[1][0] - a[1][1]); apps = rows.slice(0, 8).map(([a, [dn, up]]) => [clean(a), `↓ ${size(dn)}   ↑ ${size(up)}`]);
      // Connections too short for the per-app count still belong to the total.
      const other = sum[0] + sum[1] - rows.reduce((n, [, [dn, up]]) => n + dn + up, 0); if (rows.length && days === 1 && other > (sum[0] + sum[1]) * 0.02) apps.push(["Other, short connections", size(other)]);
      if (!rows.length) msg = "No app has used the network yet, or counting by app is off in Settings › Network.";
    }
    set(usage.cv, size(s.today_down + s.today_up) + " today");
    swap(usage.bars, range + bars.map((b) => b.title).join(), () => bars); hide(usage.bars, !bars.length); usage.bars.style.gap = bars.length > 12 ? "2px" : "";
    swap(usage.kv, kv.join(), () => [kvEl(kv)]); swap(usage.apps, apps.join(), () => (apps.length ? [listEl(apps)] : [])); set(usage.msg, msg);
  }

  function dnsLatencyList(rows) {
    const l = el("div", "list"), best = rows.filter((r) => r.ms != null).reduce((a, r) => (!a || r.ms < a.ms ? r : a), null);
    rows.forEach((r) => {
      const li = liRow(hostLabel(r.server) + (r.system ? " · in use" : "") + (r === best && rows.length > 1 ? " · fastest" : ""), r.ms == null ? "No reply" : ms(r.ms)), preset = !r.system && DNS_PRESET_OF[r.server];
      if (preset && r.ms != null) {
        const b = btn("Use", async () => { b.disabled = true; const x = await call("dns_set", { preset }); b.disabled = false; toast(done(x) ? `DNS: ${PRESET_NAME[preset]}` : errText(x), !done(x)); if (done(x)) loadDns(); }, "mini");
        b.title = `Use ${PRESET_NAME[preset]} for this network (asks for your password)`; b.setAttribute("aria-label", `Use ${PRESET_NAME[preset]} as DNS`);
        li.append(b);
      }
      l.append(li);
    });
    return l;
  }
  /** Which DNS server the Mac asks, how fast each answers, and switching to another one. */
  function dnsTool() {
    const c = tool("dns", "DNS", "globe", "Which server looks up addresses", () => loadDns()), sel = el("select"), own = field("text", "Custom DNS servers", "1.1.1.1, 9.9.9.9"), msg = el("div", "msg"), out = el("div"), use = btn("Use this DNS", () => (sel.value === "custom" ? apply("dns_set_custom", { servers: own.value }) : apply("dns_set", { preset: sel.value })), "primary");
    sel.setAttribute("aria-label", "DNS server"); own.hidden = true; sel.addEventListener("change", () => { own.hidden = sel.value !== "custom"; if (!own.hidden) own.focus(); });
    net.dnsList = el("div");
    const all = () => $$(".btn", c.body), busy = async (text, f) => { all().forEach((b) => (b.disabled = true)); msg.className = "msg"; msg.textContent = text; const r = await f(); all().forEach((b) => (b.disabled = false)); return r; };
    const apply = async (cmd, args) => { const r = await busy("Waiting for your password…", () => call(cmd, args)); say(msg, done(r) ? r : { __error: errText(r) }, typeof r === "string" ? r : "DNS changed"); if (done(r)) loadDns(true); };
    net.loadDns = async (quiet) => {
      const info = await call("dns_info");
      if (!ok(info)) { say(msg, info); msg.append(" ", btn("Retry", () => loadDns(), "mini")); use.disabled = true; return; }
      use.disabled = !info.presets.length; if (!quiet) { msg.className = "msg"; msg.textContent = "Changing DNS asks for your administrator password."; }
      c.state([info.active ? PRESET_NAME[info.active] || info.active : "", info.servers.join(", ") || "Automatic", info.service].filter(Boolean).join(" · "));
      const was = sel.value; sel.replaceChildren(...[...info.presets, "custom"].map((x) => { const o = el("option", "", x === "custom" ? "Custom…" : PRESET_NAME[x] || x); o.value = x; return o; })); sel.value = was || info.active || info.presets[0];
    };
    const flush = btn("Flush DNS cache", async () => say(msg, await busy("Waiting for your password…", () => call("dns_flush")), "DNS cache flushed")); flush.title = "Fixes sites that still load from an old address";
    const rank = btn("Find the fastest", async () => {
      const rows = await busy("Asking each server a few times…", () => call("dns_benchmark", { host: "example.com" })); if (!ok(rows)) { say(msg, rows); return; }
      const sorted = [...(Array.isArray(rows) ? rows : [])].sort((a, b) => (a.median_ms ?? Infinity) - (b.median_ms ?? Infinity));
      out.replaceChildren(listEl(sorted.map((x, i) => [`${x.resolver || x.key || x.server}${i === 0 ? " · fastest" : ""}`, x.samples ? `${ms(x.median_ms)} typical` : "No answer"])));
      const best = sorted[0]; if (best && best.key && !["default", "custom"].includes(best.key) && best.median_ms != null) out.append(btn("Use the fastest", () => apply("dns_set", { preset: best.key }), "mini"));
      say(msg, rows, sorted.length ? `Compared ${sorted.length} servers` : "No server answered");
    });
    c.body.append(wrapEl("pill", sel, own, use), msg, net.dnsList, wrapEl("pill", rank, flush), out);
    return c;
  }
  const loadDns = (quiet) => net.loadDns(quiet);
  /** Connection drops: how much of the time the line was up, and when it was not. */
  function dropsTool() {
    const c = tool("drops", "Connection drops", "bell", "When the connection was lost"); net.dropsKv = el("div");
    c.body.append(net.dropsKv, wrapEl("pill", btn("Export (CSV)", async () => { const r = await call("outages_export"); toast(ok(r) ? "Saved to Downloads" : errText(r), !ok(r)); }, "mini")));
    return c;
  }
  function drawDrops(d) {
    const upTxt = (v) => (v >= 99.995 ? "100" : v.toFixed(v >= 99 ? 2 : 1)) + "%", up = (d.net_up || []).map(upTxt), o = d.outages || [], day = Math.floor(Date.now() / 1000) - 86400, n = o.filter((x) => x.start >= day).length;
    tools.rows.drops.state(up.length ? `Up ${up[0]} of the last day${n ? ` · ${n} drop${n === 1 ? "" : "s"}` : ""}` : "");
    swap(net.dropsKv, JSON.stringify([o, up]), () => [
      ...(up.length ? [kvEl([["Up in the last 24 hours", up[0]], ["Up in the last 7 days", up[1]]])] : []),
      o.length ? listEl(o.map((x) => [new Date(x.start * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), x.end ? (x.end === x.start ? "Length unknown" : dur(x.end - x.start)) : "Still down"])) : el("div", "sub", "No drops recorded. One is noted when every host stops answering."),
    ]);
  }
  function addressTool() { const c = tool("addresses", "Addresses", "link", "This Mac, the router and the VPN"); net.addr = el("div"); c.body.append(net.addr); return c; }
  function drawAddresses(s, p) {
    const nx = netExtra || {}, rows = [["Public address", p.public_ip], ...(s.ifaces || []).flatMap((i) => i.ips.map((ip) => [`This Mac (${i.name})`, ip])), ["Router", nx.gateway], ["VPN tunnel", nx.vpn && nx.vpn[1]]].filter((r) => r[1]);
    tools.rows.addresses.state(primaryIp(s, defaultIface));
    swap(net.addr, rows.join(), () => [el("div", "sub", "Click one to copy it."), wrapEl("list", ...rows.map(([k, v]) => {
      const b = el("button", "li copy"); b.type = "button"; b.append(el("span", "", k), el("span", "", v)); b.title = "Copy " + v; b.addEventListener("click", async () => toast((await copyText(v)) ? "Copied " + v : "Could not copy")); return b;
    }))]);
  }
  function socketsTool() {
    const out = el("div"), msg = el("div", "msg");
    const load = async () => {
      msg.className = "msg"; msg.textContent = "Reading…"; const r = await call("net_connections"), rows = ok(r) && Array.isArray(r) ? r.slice(0, 100) : []; say(msg, r, rows.length ? "" : "No active connections");
      const list = listEl(rows.map((x) => [`${x.process} (${x.pid})`, x.remote])); [...list.children].forEach((li, i) => { const x = rows[i]; li.title = `${x.protocol} ${x.local} to ${x.remote}${x.state ? ", " + x.state.toLowerCase() : ""}`; li.dataset.ip = x.remote.replace(/:\d+$/, "").replace(/^\[(.*)\]$/, "$1"); });
      out.replaceChildren(list);
      // Names come after the raw addresses (empty unless the lookup setting is on).
      const ips = [...new Set([...list.children].map((li) => li.dataset.ip).filter(Boolean))], names = ips.length ? await call("net_names", { ips }) : null;
      if (ok(names)) [...list.children].forEach((li) => { if (names[li.dataset.ip]) set(li.lastChild, names[li.dataset.ip]); });
    };
    const c = tool("sockets", "Active connections", "list", "Which app talks to which server", load); c.body.append(out, msg, wrapEl("pill", btn("Refresh", load, "mini")));
    return c;
  }
  /** One host, four questions: is a port open, what is its address, how does traffic get there, is its certificate valid. */
  function serverTool() {
    const c = tool("server", "Check a server", "search", "Port, address, route and certificate"), host = field("text", "Host", "example.com", pref("nt-host", "example.com")), port = field("number", "Port", "443"), msg = el("div", "msg"), out = el("div"), validPort = (v) => { const n = Number(v); return Number.isInteger(n) && n >= 1 && n <= 65535 ? n : null; };
    host.addEventListener("change", () => setPref("nt-host", host.value.trim()));
    // The port is remembered like the host; anything that is not a port number falls back to 443.
    port.min = 1; port.max = 65535; port.value = validPort(pref("nt-port", "")) ?? 443; port.style.width = "76px"; port.addEventListener("change", () => { const p = validPort(port.value); if (p != null) setPref("nt-port", String(p)); });
    const busy = (label, text, f) => btn(label, async (b) => { b.disabled = true; msg.className = "msg"; msg.textContent = text; out.replaceChildren(); try { await f(host.value.trim()); } finally { b.disabled = false; } }), hops = (h) => out.replaceChildren(listEl(h.map((x) => [`${x.n}  ${x.ip || "No reply"}`, x.ms == null ? "" : ms(x.ms)])));
    const stop = btn("Stop", () => call("traceroute_cancel").then(failToast)); stop.hidden = true;
    const certs = el("select"), cert = btn("Check certificate", async (b) => { b.disabled = true; msg.className = "msg"; msg.textContent = "Checking…"; const r = await call("tls_expiry", { target: certs.value }); b.disabled = false; say(msg, r, ok(r) ? `${r.host} is valid until ${new Date(r.expires_unix * 1000).toLocaleDateString()}, ${r.days_remaining} days from now${r.issuer ? ". Issued by " + r.issuer : ""}${r.name_match === false ? ". Warning: it does not cover this host name" : ""}` : ""); }), certRow = wrapEl("pill", certs, cert);
    certs.setAttribute("aria-label", "HTTPS host"); certRow.hidden = true;
    call("settings_get").then((s) => { const l = ok(s) && Array.isArray(s.ping_hosts) ? s.ping_hosts.filter((x) => /^https:\/\//i.test(x)) : []; certRow.hidden = !l.length; certs.replaceChildren(...l.map((x) => { const o = el("option", "", x.replace(/^https:\/\/|\/$/gi, "")); o.value = x; return o; })); });
    const row = wrapEl("pill",
      busy("Check port", "Connecting…", async (h) => { const n = Number(port.value), r = await call("port_check", { host: h, port: n }); say(msg, r, ok(r) ? `Port ${n} is open. It answered in ${ms(r)}.` : ""); }),
      busy("Look up address", "Looking up…", async (h) => { const r = await call("dns_lookup", { host: h }); say(msg, r, ok(r) ? `${r.ips.length} address${r.ips.length === 1 ? "" : "es"} in ${ms(r.ms)}` : ""); if (ok(r)) out.replaceChildren(listEl(r.ips.map((ip) => [ip, ""]))); }),
      busy("Trace route", "Tracing, up to 45 seconds…", async (h) => {
        // Hops are read while the run goes on (the backend keeps them as each line arrives).
        stop.hidden = false; const poll = setInterval(async () => { const x = await call("traceroute_hops"); if (ok(x) && Array.isArray(x)) hops(x); }, 400);
        const r = await call("traceroute", { host: h }); clearInterval(poll); stop.hidden = true; say(msg, r, ok(r) ? `${r.length} hops` : ""); if (ok(r)) hops(r);
      }), stop);
    c.body.append(wrapEl("pill", host, port), row, certRow, msg, out);
    return c;
  }
  function wakeTool() {
    const c = tool("wake", "Wake a computer", "power", "Wakes a sleeping computer on this network"), mac = field("text", "MAC address to wake", "aa:bb:cc:dd:ee:ff", pref("wol", "")), msg = el("div", "msg", "Needs Wake-on-LAN switched on at the other computer.");
    const go = async () => { const r = await call("wake_on_lan", { mac: mac.value.trim() }); if (ok(r)) setPref("wol", mac.value.trim()); say(msg, r, ok(r) ? r : ""); };
    onEnter(mac, go); c.body.append(wrapEl("pill", mac, btn("Wake", go)), msg);
    return c;
  }

  // ---- Processes tab: one list, sorted by what you want to know
  // Quit asks twice, so a stray click never ends an app.
  let armed = null;
  const quitBtn = (r) => {
    const live = () => armed && armed.pid === r.pid && armed.until > Date.now();
    const b = btn("Quit", async () => {
      if (live()) { armed = null; const x = await call("proc_quit", { pid: r.pid }); toast(ok(x) ? `Asked ${clean(r.name)} to quit` : errText(x), !ok(x)); return; }
      armed = { pid: r.pid, until: Date.now() + 3500 }; b.sync(); toast(`Press again to quit ${clean(r.name)}`);
    }, "mini danger qb");
    // The name stays on the button: a screen reader hears which process the armed Quit will end.
    b.sync = () => { const on = !!live(); set($("span", b), on ? "Sure?" : "Quit"); attr(b, "aria-label", on ? `Confirm quit of ${clean(r.name)}` : `Quit ${clean(r.name)}`); b.classList.toggle("armed", on); }; // a stale "Sure?" falls back after 3.5 s
    b.sync(); return b;
  };
  const signalBtn = (r, signal, label, said, danger) => btn(label, async () => {
    if (signal === "kill" && !(await window.TopFrameDialogs.confirm(`Force ${clean(r.name)} to quit? Unsaved work in it is lost.`, { title: "Force quit?", confirmLabel: "Force quit", danger: true }))) return;
    // A pause from here ends by itself after 5 minutes (or when Top Frame quits).
    const x = await call("proc_signal", { pid: r.pid, signal, ...(signal === "stop" ? { resume_after: 300 } : {}) });
    toast(ok(x) ? `${clean(r.name)}: ${said}` : errText(x), !ok(x)); pollProcs();
  }, `mini${danger ? " danger" : ""}`);
  const PROC_SORT = [["cpu", "CPU"], ["mem", "Memory"], ["disk", "Disk"], ["net", "Network"], ["energy", "Energy"]];
  const PROC_VALUE = { cpu: (r) => r.cpu.toFixed(1) + "%", mem: (r) => size(r.mem), disk: (r) => rate(r.io) + "/s", net: (r) => rate(r.bps) + "/s", energy: (r) => r.power.toFixed(1) };
  const PROC_NOTE = { net: "Measured over a second or two, then again every 10 seconds.", energy: "Activity Monitor's Energy Impact: the higher, the faster it drains the battery." };
  const PROC_EMPTY = { disk: "No app is using the disk right now.", net: "No app is using the network right now.", energy: "No app used measurable power." };
  const procs = { sort: "cpu", data: {}, at: 0, busy: null, rows: new Map() };
  function buildProcs() {
    const c = card("What is using this Mac", "list"), find = field("search", "Filter by name", "Filter by name"); find.className = "find proc-find";
    find.addEventListener("input", () => { clearTimeout(find.t); find.t = setTimeout(drawProcs, 150); });
    procs.paused = el("div", "list"); procs.paused.id = "proc-paused"; procs.list = el("div", "list"); procs.list.id = "proc-live"; procs.msg = el("div", "msg"); tools.procQ = find;
    const s = pref("proc-sort", "cpu"); procs.sort = PROC_VALUE[s] ? s : "cpu";
    c.append(segmented("Sort by", PROC_SORT, procs.sort, (v) => { procs.sort = v; setPref("proc-sort", v); procs.at = 0; drawProcs(); pollProcs(); }), procs.list, procs.msg);
    $("#p-proc").append(find, procs.paused, c, wrapEl("pill", btn("Open Activity Monitor", () => call("open_activity_monitor"), "mini")));
  }
  async function pollProcs() {
    const slow = { net: "top_net", energy: "top_energy" }[procs.sort]; // these take about two seconds to measure
    if (window.__hidden || procs.busy || (slow && Date.now() - procs.at < 10000)) return; // expensive samples never overlap
    const sort = procs.sort; procs.at = Date.now(); procs.busy = call(slow || "procs");
    try {
      const r = await procs.busy;
      if (slow) procs.data[sort] = r; else if (ok(r)) Object.assign(procs.data, r, { disk: (r.disk || []).filter((x) => x.io > 0), error: r.error });
      if (!window.__hidden && tab === "proc") { drawProcs(); drawPaused(await call("proc_resumes")); }
    } finally { procs.busy = null; }
    if (procs.sort !== sort) { procs.at = 0; pollProcs(); } // another list was picked meanwhile
  }
  // Apps paused from here, with the time left before each one goes on.
  function drawPaused(list) {
    if (!Array.isArray(list)) return;
    procs.paused.replaceChildren(...list.map((p) => {
      const li = liRow(`Paused: ${clean(p.name || "process " + p.pid)}`, `resumes in ${mmss(p.secs)}`);
      li.append(btn("Resume", async () => { const x = await call("proc_signal", { pid: p.pid, signal: "cont" }); toast(ok(x) ? "Resumed" : errText(x), !ok(x)); pollProcs(); }, "mini")); return li;
    }));
  }
  function procRow(r) {
    const li = liRow(clean(r.name), ""), name = clean(r.name); li.title = "Process " + r.pid; li.tabIndex = 0; li.classList.add("proc-row"); li.valueEl = li.lastChild;
    const q = quitBtn(r), more = btn("", () => { const open = li.classList.toggle("open"); more.setAttribute("aria-expanded", String(open)); if (open && !li.acts) li.append((li.acts = wrapEl("proc-actions", signalBtn(r, "stop", "Pause for 5 min", "paused for 5 minutes"), signalBtn(r, "cont", "Resume", "resumed"), signalBtn(r, "kill", "Force quit", "forced to quit", true), niceControl(r)))); }, "mini qb more", "more");
    more.setAttribute("aria-label", `More actions for ${name}`); more.setAttribute("aria-expanded", "false"); more.title = "Pause, resume, force quit or lower the priority";
    li.insertBefore(wrapEl("qbs", q, more), li.lastChild); li.sync = q.sync;
    return li;
  }
  /** Background priority on or off. Raising it above normal needs an administrator, so it is not offered. */
  const niceControl = (r) => btn("Lower priority", async () => { const x = await call("proc_renice", { pid: r.pid, nice: 10 }); toast(done(x) ? `${clean(r.name)} now gives way to other apps` : errText(x), !done(x)); }, "mini");
  function drawProcs() {
    const sort = procs.sort, data = procs.data[sort], q = tools.procQ.value.trim().toLowerCase(), failed = data && data.__error, rows = Array.isArray(data) ? data.filter((r) => !q || clean(r.name).toLowerCase().includes(q)) : [];
    // Rows are kept per process and only moved, so a click on Quit is never lost to a rebuild and an open row stays open.
    const nodes = rows.map((r) => { const k = r.pid + clean(r.name); let li = procs.rows.get(k); if (!li) procs.rows.set(k, (li = procRow(r))); set(li.valueEl, PROC_VALUE[sort](r)); li.sync(); return li; });
    if (nodes.length !== procs.list.children.length || nodes.some((n, i) => procs.list.children[i] !== n)) { const f = document.activeElement; procs.list.replaceChildren(...nodes); if (f && f !== document.activeElement && f.isConnected) f.focus({ preventScroll: true }); }
    if (procs.rows.size > 60) for (const [k, li] of procs.rows) if (!li.isConnected) procs.rows.delete(k);
    const text = failed || (sort !== "net" && sort !== "energy" && procs.data.error) || (!data ? "Measuring…" : !rows.length ? (q ? "No process with that name in this list." : PROC_EMPTY[sort] || "Nothing to show") : PROC_NOTE[sort] || "");
    procs.msg.className = failed || procs.data.error ? "msg err" : "msg"; set(procs.msg, text);
  }

  // ---- Tools tab: one row per tool with its state, controls when opened (built once)
  function buildTools() {
    const p = $("#p-tools"), sec = (title, ...rows) => { const s = el("section", "tsec"); s.append(el("h2", "", title), ...rows); p.append(s); return s; };
    tools.clipboard = clipboardTool(); tools.scratchpad = scratchpadTool(); tools.insights = insightsTool();
    sec("Every day", playingCard(), awakeTool(), timerTool(), menuBarTool(), tools.clipboard, tools.scratchpad);
    sec("This Mac", modeTool(), chargeTool(), lidTool(), powerTool(), systemTool(), loginTool());
    tools.moreSec = sec("Looking closer", tools.insights, sessionsTool(), pluginsTool());
  }
  const TYPE_TIME = "Type minutes (45), 1h 30m or a time (6:30 pm or 18:30)";
  /** A field that takes minutes or a clock time, with its Start button. */
  const timeField = (label, start) => {
    const i = field("text", label, "45, 1h 30m or 6:30 pm"), go = () => { const m = minutesFrom(i.value); if (m == null) toast(TYPE_TIME, true); else start(m); };
    onEnter(i, go); return wrapEl("pill", i, btn("Start", go));
  };
  function awakeTool() {
    const c = tool("awake", "Keep awake", "cup", "Stops the Mac from going to sleep"), start = async (m) => { const r = await call("awake_start", { minutes: m }); toast(ok(r) && r ? (m ? `Awake for ${dur(m * 60)}` : "Keeping the Mac awake") : errText(r, "keep the Mac awake"), !(ok(r) && r)); };
    tools.awakeInfo = el("div", "sub"); tools.awakeAgents = el("div"); tools.awakeLog = el("div");
    // "Add time" adds the minutes chosen in Settings without a gap (the backend starts the new process first).
    tools.awakeMore = btn("Add time", async () => { const r = await call("awake_extend"); toast(ok(r) ? "Time added" : errText(r), !ok(r)); });
    tools.awakeStop = btn("Stop", () => call("awake_set", { on: false }).then(failToast), "danger");
    // With the lid closed: the first switch-on installs a small helper (one password dialog).
    const lid = checkbox("sw"); tools.awakeLid = lid;
    lid.addEventListener("change", async () => {
      const on = lid.checked; if (on && !(await askLidHelper())) { lid.checked = false; return; }
      lid.disabled = true; if (on) toast("Asking for your password once…");
      const r = await call("awake_lid_set", { on }); lid.disabled = false; lid.checked = ok(r) ? r : !on;
      if (!ok(r)) toast(errText(r), true); else toast(r ? "Stays awake with the lid closed" : "Sleeps when the lid closes");
    });
    tools.powerbankSw = checkbox("sw"); tools.powerbankSw.addEventListener("change", async () => { const on = tools.powerbankSw.checked, r = await call("powerbank_set", { on }); if (!ok(r)) tools.powerbankSw.checked = !on; toast(ok(r) ? `Power bank mode ${on ? "on" : "off"}` : errText(r), !ok(r)); });
    const past = el("details", "more"); past.append(tpl(`<summary><i class="chev" aria-hidden="true"></i>Recent sessions</summary>`), tools.awakeLog);
    c.body.append(tools.awakeInfo, wrapEl("pill", tools.awakeMore, tools.awakeStop), wrapEl("pill", ...[[30, "30 min"], [60, "1 hour"], [120, "2 hours"], [240, "4 hours"], [0, "Until I stop it"]].map(([m, l]) => btn(l, () => start(m)))), timeField("Keep awake for or until", start), tools.awakeAgents,
      row("Also with the lid closed", "Stays awake in a bag or closed on the desk", lid), row("Power bank mode", "Charge a phone from the closed Mac: screen off, and it stops before the battery runs out", tools.powerbankSw), past);
    return c;
  }
  function timerTool() {
    const c = tool("timer", "Timer", "clock", "Counts down and tells you when it is over"), start = async (m) => { const r = await call("timer_start", { secs: m * 60 }); toast(done(r) ? `Timer: ${dur(m * 60)}` : errText(r, "start the timer"), !done(r)); };
    const pomo = (work, rest, rounds) => btn(`${work} / ${rest}`, async () => { const r = await call("pomodoro_start", { work, rest, rounds }); toast(done(r) ? `Pomodoro: ${work} minutes of focus` : errText(r, "start the Pomodoro"), !done(r)); });
    tools.timerMore = btn("Add 5 min", () => call("timer_start", { secs: ((lastDash && lastDash.timer && lastDash.timer[0]) || 0) + 300 }).then(failToast));
    tools.timerStop = btn("Stop", () => call("timer_stop").then(failToast), "danger"); tools.pomoInfo = el("div", "sub");
    c.body.append(wrapEl("pill", tools.timerMore, tools.timerStop), wrapEl("pill", ...[5, 10, 25, 45].map((m) => btn(m + " min", () => start(m)))), timeField("Timer length or end time", start), wrapEl("pill", el("span", "sub", "Pomodoro, focus / break:"), pomo(25, 5, 4), pomo(50, 10, 3)), tools.pomoInfo);
    return c;
  }
  // Music or Spotify, whichever plays; neither is ever launched.
  function playingCard() {
    const c = el("section", "card np"), info = el("div", "grow"); let app = ""; c.dataset.mac = "1"; c.setAttribute("aria-label", "Now playing"); c.hidden = true;
    const media = (action, name, glyph) => { const b = btn(glyph, async () => { if (!app) return; const r = await call("media", { app, action }); if (!done(r)) toast(errText(r, "control playback"), true); setTimeout(tools.npRefresh, 350); }, "mini"); b.setAttribute("aria-label", name); b.title = name; return b; };
    c.append(tpl(badge("music")), info, media("previous", "Previous track", "⏮"), media("playpause", "Play or pause", "⏯"), media("next", "Next track", "⏭"));
    tools.npRefresh = async () => {
      tools.npAt = Date.now(); const r = await call("now_playing"); app = ok(r) ? r.app : ""; hide(c, !app);
      if (app) swap(info, [r.track, r.artist, r.state].join("|"), () => [el("b", "", r.track || "Nothing playing"), el("small", "", [r.artist, r.app, r.state === "paused" ? "paused" : ""].filter(Boolean).join(" · "))]);
    };
    return c;
  }
  /** Hide or show the menu bar icons, and find one of their apps (⌥⌘K): a visible app opens, a hidden one is shown first. */
  function menuBarTool() {
    const c = tool("hide", "Menu bar icons", "eyeoff", "Hide them, or find an app", () => { appsAt = 0; tools.loadApps(); }), find = field("search", "Find a menu bar app", "Find a menu bar app  ⌥⌘K"), list = el("div", "list applist"); c.dataset.mac = "1"; find.className = "find";
    const mode = async (m) => failToast(await call("hide_mode", { mode: m }));
    let apps = null, appsAt = 0, cfg = null, folders = [], sel = -1; // the result the arrow keys point at; -1 = none, so Return takes the first
    const rows = () => $$(".approw", list), aim = (i) => { const r = rows(); sel = r.length ? Math.min(r.length - 1, Math.max(-1, i)) : -1; r.forEach((n, k) => n.classList.toggle("hi", k === sel)); r[sel]?.scrollIntoView?.({ block: "nearest" }); };
    const draw = () => {
      if (!apps) return;
      const q = find.value.trim().toLowerCase(), folder = q.startsWith("folder:") ? folders.find((f) => f.name.toLowerCase() === q.slice(7)) : null, inFolder = new Map(folders.flatMap((f) => f.apps.map((id) => [id, f.name]))), byId = new Map(apps.map((a) => [a.id, a]));
      const found = folder ? folder.apps.map((id) => byId.get(id) || { id, name: id.split(".").pop() }) : apps.filter((a) => !q || [a.id, a.name, inFolder.get(a.id)].some((k) => k?.toLowerCase().includes(q))).slice(0, q ? 40 : 8);
      list.replaceChildren(...found.map((a) => {
        const s = cfg ? SECTION_OF(cfg, a.id) : "hidden", r = el("button", "li approw"), f = inFolder.get(a.id); r.type = "button";
        r.append(appIcon(a), el("span", "grow", a.name), el("span", "tag", f || SECTION_NAME[s]));
        r.addEventListener("click", async () => { const x = f || s === "visible" ? await call("launch_app", { id: a.id }) : await call("hide_mode", { mode: s === "always" ? "all" : "revealed" }); if (ok(x)) closeWindow(); else toast(errText(x), true); });
        return r;
      }), ...(found.length ? [] : [el("div", "sub", "No running app matches.")]));
      aim(sel);
    };
    find.addEventListener("input", () => { sel = -1; draw(); });
    find.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); const n = rows().length; if (n) aim(sel < 0 ? (e.key === "ArrowDown" ? 0 : n - 1) : Math.max(0, sel + (e.key === "ArrowDown" ? 1 : -1))); }
      else if (e.key === "Enter") (rows()[sel] || rows()[0])?.click();
      else if (e.key === "Escape" && find.value) { e.preventDefault(); e.stopPropagation(); find.value = ""; sel = -1; draw(); }
    });
    tools.hideFind = find;
    tools.loadApps = async () => {
      if (!c.open || (apps && Date.now() - appsAt < 5000)) return; // re-read often enough to show apps launched or quit since
      appsAt = Date.now(); const [a, s] = await Promise.all([call("running_apps"), call("settings_get")]);
      if (ok(a)) apps = a.filter((x) => x.id !== "com.apple.systemuiserver"); if (ok(s)) { cfg = s.hide; folders = s.layouts?.folders || []; }
      draw();
    };
    c.body.append(wrapEl("pill", btn("Hide", () => mode("hidden")), btn("Show hidden", () => mode("revealed")), btn("Show all", () => mode("all")), btn("Choose icons…", () => call("open_settings", { section: "hide" }), "link")), find, list);
    return c;
  }
  const MODES = [["", "Normal"], ["gaming", "Gaming"], ["work", "Work"], ["meeting", "Meeting"], ["battery-saver", "Battery Saver"], ["cooldown", "Cooldown"]];
  const MODE_NOTE = { gaming: "Fewer updates and no notices while you play.", work: "Normal updates; only the alerts picked for work.", meeting: "Quiet: only important alerts.", "battery-saver": "Slower updates to save power.", cooldown: "Slowest updates while the Mac cools down." };
  function modeTool() {
    const c = tool("mode", "Mode", "sliders", "Normal"), sel = el("select"), msg = el("div", "sub"); sel.setAttribute("aria-label", "Mode");
    MODES.forEach(([v, label]) => { const o = el("option", "", label); o.value = v; sel.append(o); });
    const act = async (name) => { sel.disabled = true; const r = await call("mode", { name }); sel.disabled = false; if (ok(r)) draw(r); else toast(errText(r), true); };
    const undo = btn("Undo automatic switch", () => act("undo")); undo.hidden = true;
    const draw = (r) => {
      if (!ok(r)) return;
      const id = String(r.requested || "").replaceAll("_", "-"), name = (MODES.find(([v]) => v === id) || [])[1] || id; undo.hidden = !r.automatic; sel.value = id;
      c.state(name + (r.automatic ? " · switched on automatically" : "")); set(msg, (MODE_NOTE[id] || "How often Top Frame measures and which alerts come through.") + (r.pending ? " About to change." : ""));
    };
    sel.addEventListener("change", () => act(sel.value || "off"));
    c.body.append(wrapEl("pill", sel, undo), msg); tools.loadMode = async () => draw(await call("mode"));
    return c;
  }
  /** macOS's own charge limit, so it holds while the Mac sleeps or Top Frame is closed. */
  function chargeTool() {
    const c = tool("charge", "Charge limit", "batt", "Stops charging at a level you pick"), pick = el("div", "pill"), msg = el("div", "msg"); c.dataset.mac = "1";
    const draw = (r) => {
      if (!ok(r)) { say(msg, r); return; }
      if (!r.supported) { c.hidden = true; return; }
      c.state(r.limit >= 100 ? "Off" : `Stops at ${r.limit}%`); msg.className = "msg"; msg.textContent = "macOS holds the limit even while the Mac sleeps or Top Frame is closed. 80% suits a Mac that stays plugged in.";
      pick.replaceChildren(...r.limits.map((l) => btn(l >= 100 ? "Off" : l + "%", async (b) => { b.disabled = true; const q = await call("charge_set", { limit: l }); draw(ok(q) ? q : r); if (!ok(q)) say(msg, q); }, l === r.limit ? "primary" : "")),
        ...(r.limit < 100 ? [btn("Charge to 100% once", async (b) => { b.disabled = true; const q = await call("charge_full"); b.disabled = false; if (ok(q)) toast("Charging to 100% this time"); else say(msg, q); })] : []));
    };
    c.body.append(pick, msg); tools.loadCharge = async () => draw(await call("charge_get"));
    return c;
  }
  function lidTool() {
    const c = tool("lid", "Shut down when the lid closes", "laptop", "Off"); c.dataset.mac = "1"; c.hidden = true; tools.lidInfo = el("div", "sub"); tools.lidRow = el("div", "pill"); tools.lidMsg = el("div", "msg err");
    c.body.append(tools.lidInfo, tools.lidRow, tools.lidMsg); return c;
  }
  function powerTool() {
    const c = tool("power", "Sleep, lock and Low Power Mode", "moon", "Right away, or for a while"), act = (action) => call("power_action", { action }).then(failToast); c.dataset.mac = "1";
    const low = (m, label) => btn(label, async () => { const r = await call("low_power_timer", m ? { minutes: m } : {}); toast(done(r) ? (m ? `Low Power Mode for ${label}` : "Low Power Mode timer stopped") : errText(r), !done(r)); }, "mini");
    c.body.append(wrapEl("pill", btn("Turn the display off", () => act("display")), btn("Lock the screen", () => act("lock")), btn("Sleep", async () => { if (await window.TopFrameDialogs.confirm("Put the Mac to sleep now? Downloads, calls and running jobs stop until you wake it.", { title: "Sleep now?", confirmLabel: "Sleep", danger: true })) act("sleep"); })),
      wrapEl("pill", el("span", "sub", "Low Power Mode for"), low(30, "30 min"), low(60, "1 hour"), low(120, "2 hours"), low(0, "Stop")));
    return c;
  }
  /** Finder and system switches that otherwise need Terminal. */
  function systemTool() {
    const togs = el("div", "togs"), msg = el("div", "msg"), once = (label, cmd, text) => btn(label, async (b) => { b.disabled = true; const r = await call(cmd); b.disabled = false; say(msg, r, text || r); });
    const draw = async () => {
      const t = await call("sys_toggles");
      togs.replaceChildren(...MAC_ACTIONS.map(([id, , , label], i) => {
        const b = btn(label, async (x) => { x.disabled = true; const r = await runMac(id, label); x.disabled = false; if (r) say(msg, r, r); if (i < 3) draw(); });
        if (i < 3) { const on = !!(ok(t) && t[id]); b.classList.toggle("on", on); b.setAttribute("aria-pressed", String(on)); } return b;
      }), once("Copy system details", "copy_spec", "System details copied"), once("Take a screenshot", "screenshot"), once("Reset Quick Look", "quicklook_reset", "Quick Look cache cleared"));
    };
    const c = tool("system", "Finder and system", "wrench", "Dark Mode, hidden files, restart Finder, eject disks", draw); c.dataset.mac = "1"; c.body.append(togs, msg); return c;
  }
  /** What starts at login (#508): read-only; changes stay in System Settings. */
  function loginTool() {
    const list = el("div"), msg = el("div", "msg"), c = tool("login", "What starts at login", "list", "Apps and helpers that start with the Mac"); c.dataset.mac = "1";
    const read = (label, cmd, what) => btn(label, async (b) => {
      b.disabled = true; const r = await call(cmd); b.disabled = false; const rows = ok(r) && Array.isArray(r) ? r : []; say(msg, r, `${rows.length} ${what}`);
      list.replaceChildren(wrapEl("list", ...rows.map((x) => { const li = liRow(`${x.name}${x.own ? " (Top Frame)" : ""}${x.enabled ? "" : " (off)"}`, [x.kind, x.program || x.path].filter(Boolean).join(" · ")); li.title = x.program || x.path || ""; if (x.path && x.path.startsWith("/")) li.append(btn("Show", async () => failToast(await call("reveal_path", { path: x.path })), "mini")); return li; })));
    });
    c.body.append(wrapEl("pill", read("Login items", "login_items", "login items"), read("Background helpers", "startup_items", "background helpers"), btn("Change in System Settings", async () => failToast(await call("open_login_settings")), "link")), el("div", "sub", "Nothing is changed here. macOS asks once for permission to read the login items."), msg, list);
    return c;
  }
  /** Coding assistants (Claude Code, Codex and others) seen on this Mac, and what they asked Top Frame. Shown only when there were any. */
  function sessionsTool() {
    const c = tool("sessions", "AI coding sessions", "code", "How long they ran and what they used"), list = el("div"), log = el("div"); c.hidden = true; c.body.append(list, log);
    tools.loadSessions = async () => {
      const [s, l] = await Promise.all([call("agent_sessions"), call("mcp_audit")]), rows = ok(s) ? [...(s.active || []), ...(s.recent || [])].slice(0, 12) : [], calls = ok(l) && Array.isArray(l) ? l.slice(-12).reverse() : [], busy = rows.filter((x) => x.working).length;
      c.hidden = !rows.length && !calls.length; c.state(busy ? `${busy} working now` : "");
      list.replaceChildren(listEl(rows.map((x) => [`${x.name}${x.working ? " · working" : ""}${x.thermal_throttling_observed ? " · Mac ran hot" : ""}`, `${x.duration_secs == null ? "running" : dur(x.duration_secs)} · peak CPU ${pct(x.peak_cpu_pct)}`])));
      log.replaceChildren(...(calls.length ? [el("div", "tool-subhead", "What they asked Top Frame"), listEl(calls.map((x) => [x.tool.replaceAll("_", " "), `${new Date(x.ts * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}${x.success ? "" : " · failed"}`]))] : []));
    };
    return c;
  }
  /** What the Tools tab reads when it is opened. */
  function openToolsTab() { tools.loadApps(); tools.npRefresh(); tools.loadMode(); tools.loadCharge(); tools.loadSessions(); tools.clipboard.refresh(); tools.scratchpad.refresh(); call("settings_get").then((s) => { if (ok(s)) tools.awakeLid.checked = !!s.awake.lid; }); }

  // Clipboard history (opt-in). Off: the switch and one honest line.
  function clipboardTool() {
    const c = tool("clipboard", "Clipboard history", "archive", "Off"), sw = checkbox("sw"), forget = checkbox("sw"), keep = field("number", "Items to keep"), find = field("search", "Search the clipboard history", "Search what you copied"), on = el("div"), list = el("div"), msg = el("div", "msg"); find.className = "find"; keep.min = 1; keep.max = 1000;
    // Pin and Copy take an index into the full history, so the search filters here, over the complete list.
    let full = [], enabled = false;
    const save = async (fields) => { const s = await call("settings_get"), r = ok(s) ? await call("settings_set", { settings: { ...s, ...fields } }) : s; if (!ok(r)) say(msg, r); await c.refresh(); };
    const act = async (cmd, args, said) => { const r = await call(cmd, args); if (ok(r) && Array.isArray(r)) { full = r; draw(); if (said) toast(said); } else say(msg, r); };
    const draw = () => {
      c.state(enabled ? `${full.length} item${full.length === 1 ? "" : "s"}` : "Off"); on.hidden = !enabled; if (!enabled) return;
      const q = find.value.trim().toLowerCase(), shown = full.map((x, i) => [x, i]).filter(([x]) => !q || String(x.text || "").toLowerCase().includes(q));
      list.replaceChildren(...(shown.length ? [wrapEl("list", ...shown.map(([x, i]) => { const t = String(x.text || "").replace(/\s+/g, " ") || "(empty)", li = liRow(t.slice(0, 200), (x.pinned ? "pinned · " : "") + agoText(x.at)); li.title = String(x.text || "").slice(0, 1000); li.append(btn(x.pinned ? "Unpin" : "Pin", () => act("clipboard_pin", { index: i, pinned: !x.pinned }), "mini"), btn("Copy", () => act("clipboard_copy", { index: i }, "Copied"), "mini")); return li; }))] : [el("div", "sub", q ? "Nothing matches." : "Nothing copied yet.")]));
    };
    sw.addEventListener("change", () => save({ clipboard_enabled: sw.checked })); forget.addEventListener("change", () => save({ clipboard_clear_on_quit: forget.checked }));
    keep.addEventListener("change", () => save({ clipboard_remember_n: Math.round(Math.min(1000, Math.max(1, Number(keep.value) || 100))) })); find.addEventListener("input", draw);
    on.append(find, list, row("Forget when Top Frame quits", null, forget), row("Items to keep", null, keep), wrapEl("pill", btn("Clear all", () => act("clipboard_clear", null, "Clipboard history cleared"), "danger mini")));
    c.body.append(row("Keep clipboard history", "What you copy stays on this Mac. Passwords and other hidden items are never kept.", sw), on, msg);
    c.refresh = async () => {
      const s = await call("settings_get"); if (!ok(s)) return;
      enabled = sw.checked = !!s.clipboard_enabled; forget.checked = s.clipboard_clear_on_quit !== false; if (document.activeElement !== keep) keep.value = s.clipboard_remember_n || 100;
      if (enabled) { const r = await call("clipboard_list"); if (ok(r)) full = Array.isArray(r) ? r : []; else say(msg, r); }
      draw();
    };
    return c;
  }
  // The scratchpad: one note, saved on this Mac 400 ms after typing stops; a failed save keeps the text.
  function scratchpadTool() {
    const c = tool("scratchpad", "Scratchpad", "keyboard", "A quick note, saved on this Mac"), ta = el("textarea"), msg = el("div", "msg"); ta.rows = 5; ta.placeholder = "A quick note"; ta.setAttribute("aria-label", "Scratchpad");
    let loaded = false, t = null, edits = 0; const first = () => c.state(ta.value.trim().split("\n")[0].slice(0, 80));
    const store = async () => { t = null; msg.className = "msg"; msg.textContent = "Saving…"; const r = await call("scratchpad_set", { text: ta.value }); say(msg, r, "Saved"); first(); };
    ta.addEventListener("input", () => { edits += 1; clearTimeout(t); t = setTimeout(store, 400); });
    ta.addEventListener("change", () => { if (t) { clearTimeout(t); store(); } });
    addEventListener("pagehide", () => { if (t) { clearTimeout(t); call("scratchpad_set", { text: ta.value }); } });
    c.refresh = async () => {
      if (loaded) return; const r = await call("scratchpad_get");
      if (ok(r) && typeof r === "string") { loaded = true; if (!edits && !ta.value) ta.value = r; first(); } else if (!ok(r)) say(msg, r); // not marked loaded: a later refresh can retry
    };
    c.body.append(ta, msg); return c;
  }
  /** Disk forecast, SSD health, heat, memory growth, crashes and open ports, from one RPC read every 30 s while the row is open. */
  function insightsTool() {
    const c = tool("insights", "System insights", "chart", "Disk forecast, SSD health, crashes and open ports", () => load(true)), body = el("div"), msg = el("div", "msg"); c.hidden = true; c.body.append(body, msg);
    let at = 0; const part = (title, ...kids) => [el("div", "tool-subhead", title), ...kids], none = (t) => el("div", "sub", t);
    const draw = (r) => {
      const df = r.disk_forecast, sm = r.smart, th = r.thermal, leaks = r.memory_leaks || [], cd = r.crash_digest, pt = r.ports, out = [];
      if (df) out.push(...part("When the disk is full", kvEl([["Free", `${size(df.free)} of ${size(df.total)}`], ["At this pace", df.days_left != null ? `Full in ${Math.round(df.days_left)} days, ${size(df.per_day)} a day` : df.note || "Not filling up"]])));
      if (sm) out.push(...part("SSD health", kvEl([["State", sm.verdict], sm.temperature_c != null ? ["Temperature", tmp(sm.temperature_c)] : null, sm.life_used_pct != null ? ["Rated life used", sm.life_used_pct + "%"] : null, sm.power_on_hours != null ? ["Hours in use", String(sm.power_on_hours)] : null, sm.media_errors ? ["Read or write errors", String(sm.media_errors)] : null]), ...(sm.reasons || []).map((t) => note(t, true))));
      if (th && !th.off) out.push(...part("Heat", kvEl([["Now", THERMAL[th.state] || th.state_name], ["Slowed down in the last hour", th.throttled_secs_1h > 0 ? dur(th.throttled_secs_1h) : "Not at all"]])));
      out.push(...part("Apps whose memory keeps growing", leaks.length ? listEl(leaks.map((x) => [x.name, `+${Number(x.slope_mb_min).toFixed(1)} MB a minute · ${Math.round(x.rss_mb)} MB now`])) : none("None right now.")));
      if (cd) out.push(...part("Recent crashes", (cd.groups || []).length ? listEl(cd.groups.map((g) => [g.app, `${g.count} crash${g.count === 1 ? "" : "es"} · last ${String(g.last || "").slice(0, 10)}`])) : none(cd.note || "None.")));
      if (pt) out.push(...part("Ports open to other computers", pt.unavailable ? note(pt.unavailable, true) : (pt.listening || []).length ? listEl(pt.listening.slice(0, 20).map((p) => [`${p.command || "Unknown app"} (${p.pid})`, `${p.proto} ${p.port}`])) : none("None.")));
      body.replaceChildren(...out); c.state([sm ? `SSD ${sm.verdict.toLowerCase()}` : "", df && df.days_left != null ? `disk full in ${Math.round(df.days_left)} days` : "", leaks.length ? `${leaks.length} app${leaks.length === 1 ? "" : "s"} growing` : ""].filter(Boolean).join(" · "));
    };
    const load = async (now) => { if (!now && Date.now() - at < 30000) return; at = Date.now(); const r = await call("system_insights"); if (ok(r)) { draw(r); say(msg, r, (r.notes || []).join(" · ")); } else say(msg, r); };
    c.refresh = (on) => { hide(c, !on); if (on && c.open) load(false); };
    return c;
  }

  let dvrRows = [], dvrIndex = 0, historyLoaded = false;
  function buildDvr(host) {
    const p = host || $("#p-dvr"); if (!p) return;
    p.replaceChildren();
    const c = card("Last 24 hours", "activity");
    const summary = el("div", "sub", "Loading…"), track = el("div", "dvr-track"), range = el("input"), details = el("div"), actions = el("div", "pill"), msg = el("div", "msg");
    range.type = "range"; range.min = 0; range.max = 0; range.value = 0; range.setAttribute("aria-label", "History time");
    range.addEventListener("input", () => { dvrIndex = Number(range.value); drawDvrPoint(); });
    const procName = (entry) => { const v = Array.isArray(entry) ? entry[0] : entry; return v?.name ? `${v.name}${v.pid ? ` · ${v.pid}` : ""}` : typeof v === "string" ? v : "—"; };
    const point = (r) => { if (!r) return; const stamp = new Date(r.ts * 1000).toLocaleString(), top = r.top || {}; details.replaceChildren(kvEl([["Time", stamp], ["CPU", pct(r.cpu)], ["GPU", r.gpu == null ? "—" : pct(r.gpu)], ["Memory", r.mem == null ? "—" : gbn(r.mem) + " GB"], ["Disk read / write", `${rate(r.read)}/s · ${rate(r.write)}/s`], ["Network down / up", `${rate(r.down)}/s · ${rate(r.up)}/s`], ["Battery", r.battery == null ? "—" : pct(r.battery)], ["Temperature", r.temp == null ? "—" : tmp(r.temp)], ["Power used / from the adapter", `${r.system_watts == null ? "—" : r.system_watts.toFixed(1) + " W"} · ${r.charger_watts == null ? "—" : r.charger_watts.toFixed(1) + " W"}`], ["Most CPU / memory / disk", `${procName(top.cpu)} · ${procName(top.mem)} · ${procName(top.disk)}`], ["Marks", (r.marks || []).join(", ") || "None"]])); set(summary, stamp); };
    const drawDvrPoint = () => point(dvrRows[dvrIndex]);
    const exportSpan = el("select"), exportFormat = el("select");
    exportSpan.setAttribute("aria-label", "Time around this moment");
    exportFormat.setAttribute("aria-label", "File format");
    [[300, "±5 minutes"], [0, "This moment only"], [900, "±15 minutes"], [3600, "±1 hour"]].forEach(([v, label]) => { const o = el("option", "", label); o.value = v; exportSpan.append(o); });
    [["md", "Markdown"], ["json", "JSON"]].forEach(([v, label]) => { const o = el("option", "", label); o.value = v; exportFormat.append(o); });
    const exportBtn = btn("Save this moment", async () => {
      const r = dvrRows[dvrIndex];
      if (!r) { msg.className = "msg"; msg.textContent = "Nothing recorded yet."; return; }
      const out = await call("dvr_export", { ts: r.ts, span: Number(exportSpan.value), format: exportFormat.value });
      say(msg, out, "Saved to Downloads");
    }, "primary");
    exportBtn.disabled = true; // enabled once a history record is loaded
    actions.append(btn("Refresh", () => loadDvr(true)), exportSpan, exportFormat, exportBtn);
    c.append(summary, track, range, details, actions, msg); p.append(c);
    const batteryCard = card("Battery health", "batt"), diskCard = card("SSD wear", "disk"), powerCard = card("Power used, last 24 hours", "bolt");
    batteryCard.append(el("div", "history-chart")); diskCard.append(el("div", "history-chart")); powerCard.append(el("div", "history-chart")); p.append(batteryCard, diskCard, powerCard);
    tools.dvr = { c, track, range, summary, drawDvrPoint, batteryCard, diskCard, powerCard, exportBtn };
  }
  function historyChart(c, rows, field, unit) {
    const chart = $(".history-chart", c); if (!chart) return;
    const values = (rows || []).filter((x) => Number.isFinite(x[field]));
    if (!values.length) { chart.replaceChildren(el("div", "sub", "Nothing recorded yet.")); return; }
    const max = Math.max(1, ...values.map((x) => x[field]));
    chart.replaceChildren(...values.slice(-120).map((x) => { const b = el("i", "history-mark"); b.style.setProperty("--v", Math.max(4, 100 * x[field] / max) + "%"); b.title = `${x.date || ""} · ${x[field]}${unit}`; return b; }));
    c.querySelectorAll(".history-detail").forEach((n) => n.remove());
    const last = values.at(-1), detail = el("div", "sub history-detail"); detail.textContent = `${last.date || "Latest"} · ${last[field]}${unit}${last.cycles != null ? ` · ${last.cycles} cycles` : ""}${last.written_delta != null ? ` · ${size(last.written_delta)} written` : ""}`;
    chart.after(detail);
  }
  /** NVMe health the disk history stores (spare, critical warning, media errors), from the latest row that has them. */
  function nvmeDetail(c, rows) {
    const last = (rows || []).filter((r) => r.spare_pct != null || r.critical_warning != null || r.media_errors != null).at(-1), detail = $(".history-detail", c);
    if (!last || !detail) return;
    const fields = [last.spare_pct != null && `spare ${last.spare_pct}%`, last.critical_warning != null && `critical warning ${last.critical_warning}`, last.media_errors != null && `media errors ${last.media_errors}`].filter(Boolean);
    if (fields.length) detail.textContent += ` · ${fields.join(" · ")}`;
  }
  async function loadDvr(force = false) {
    if (!tools.dvr || (dvrRows.length && !force && historyLoaded)) return;
    const [r, battery, disk] = await Promise.all([call("dvr", { minutes: 1440 }), call("battery_history"), call("disk_history")]); if (!ok(r)) { set(tools.dvr.summary, errText(r)); return; }
    dvrRows = Array.isArray(r) ? r : r.records || []; dvrIndex = Math.max(0, dvrRows.length - 1);
    tools.dvr.range.max = Math.max(0, dvrRows.length - 1); tools.dvr.range.value = dvrIndex;
    const n = Math.min(96, dvrRows.length), marks = Array.from({ length: n }, (_, j) => { const i = n < 2 ? 0 : Math.round(j * (dvrRows.length - 1) / (n - 1)), x = dvrRows[i], b = el("button", "dvr-mark"); b.type = "button"; b.title = `${new Date(x.ts * 1000).toLocaleTimeString()} · CPU ${Math.round(x.cpu)}%${x.marks?.length ? " · " + x.marks.join(", ") : ""}`; b.setAttribute("aria-label", b.title); b.style.setProperty("--v", Math.max(5, Math.min(100, x.cpu || 0)) + "%"); b.classList.toggle("marked", !!x.marks?.length); b.addEventListener("click", () => { dvrIndex = i; tools.dvr.range.value = i; tools.dvr.drawDvrPoint(); }); return b; });
    tools.dvr.track.replaceChildren(...marks);
    tools.dvr.exportBtn.disabled = !dvrRows.length;
    if (dvrRows.length) tools.dvr.drawDvrPoint(); else set(tools.dvr.summary, "Nothing recorded yet. Turn on History recording above.");
    historyChart(tools.dvr.batteryCard, ok(battery) ? battery : [], "health", "%"); historyChart(tools.dvr.diskCard, ok(disk) ? disk : [], "wear_used_pct", "%"); nvmeDetail(tools.dvr.diskCard, ok(disk) ? disk : []); historyChart(tools.dvr.powerCard, dvrRows, "system_watts", " W"); historyLoaded = true;
  }

  async function loadPlugins() { if (!tools.plugin || tools.plugin.loaded) return; tools.plugin.loaded = true; if (window.TopFramePlugins?.render) await window.TopFramePlugins.render(tools.plugin, call); else tools.plugin.textContent = "Plugin interface unavailable."; }
  function buildPlugins(host) { const p = host || $("#p-plugins"); if (!p) return; p.replaceChildren(); tools.plugin = el("div", "plugin-panel"); tools.plugin.loaded = false; p.append(tools.plugin); }

  // ---- plugins on the dashboard (optional, off by default; switched in Settings › Plugins)
  // The list is small and rarely changes: cache it briefly so the 1 s dashboard tick never spams the
  // backend. `bust` forces a re-read after a run or a settings change.
  const plugins = { at: 0, list: null };
  async function pluginList(bust) {
    if (!bust && plugins.list && Date.now() - plugins.at < 8000) return plugins.list;
    const r = await call("plugin_list");
    plugins.at = Date.now(); // a failed read also waits 8 s, so an error never refetches and redraws every tick
    if (ok(r) && Array.isArray(r)) plugins.list = r;
    return plugins.list || [];
  }
  // One row per enabled plugin: its name and one-line description, then the buttons a row click could
  // offer — Open, Guide, and (in the Tools tab) Run now. Skipped entirely when nothing is enabled.
  function pluginRow(p, msg) {
    const r = el("div", "li plugin-srow"), info = el("div", "plugin-srow-info");
    info.append(el("b", "", p.name || p.id));
    if (p.description) info.append(el("small", "", p.description));
    const acts = el("div", "pill");
    if (msg) acts.append(btn("Run now", async (b) => { b.disabled = true; msg.className = "msg"; msg.textContent = `Running ${p.name || p.id}…`; const x = await call("plugin_run", { id: p.id }); b.disabled = false; pluginList(true).then(() => drawPluginSurfaces()); if (!ok(x)) { msg.className = "msg err"; msg.textContent = errText(x); } else { msg.className = "msg"; msg.textContent = (x.output || "Ran with no output").slice(0, 2000); } }));
    if (window.TopFramePlugins?.hasOpen?.(p)) acts.append(btn("Open", async (b) => { b.disabled = true; const x = await call("plugin_open", { id: p.id }); b.disabled = false; if (!done(x)) toast(errText(x), true); }));
    if (window.TopFramePlugins?.hasGuide?.(p)) acts.append(btn("Guide", () => call("open_url", { url: p.guide })));
    r.append(info, acts); return r;
  }
  async function drawPluginSurfaces() {
    const enabled = (await pluginList()).filter((p) => p.enabled), none = () => el("div", "sub", "No plugin is switched on yet."), t = tools.rows.plugins;
    ov.plugins.cv.textContent = enabled.length ? String(enabled.length) : "";
    ov.plugins.listEl.replaceChildren(...(enabled.length ? enabled.map((p) => pluginRow(p)) : [none()]));
    t.state(enabled.length ? enabled.map((p) => p.name || p.id).join(", ") : ""); t.listEl.replaceChildren(...(enabled.length ? enabled.map((p) => pluginRow(p, t.msgEl)) : [none()]));
  }
  const managePluginsPill = () => { const row = el("div", "pill"); row.append(btn("Manage plugins", () => call("open_settings", { section: "plugins" }))); return row; };
  /** The optional Overview card, below the modules; shown only when its switch in Settings › Plugins is on. */
  function overviewPluginsCard() {
    const c = card("Plugins", "plug", ""); c.hidden = true; c.dataset.m = "plugins";
    c.listEl = el("div", "list"); c.append(c.listEl, managePluginsPill());
    return c;
  }
  /** The same rows on the Tools tab, with Run now; shown only when its switch is on. */
  function pluginsTool() {
    const c = tool("plugins", "Plugins", "plug", "The plugins you switched on", () => drawPluginSurfaces()); c.hidden = true;
    c.listEl = el("div", "list"); c.msgEl = el("div", "msg"); c.body.append(c.listEl, managePluginsPill(), c.msgEl); return c;
  }
  // A surface is drawn only while it is visible. The two switches are settings (plugins_ov /
  // plugins_tools), refreshed with the rest of the settings each tick: this window has its own copy
  // of web storage, so a preference written in the settings window would never arrive here.
  function syncPluginSurfaces() {
    if (!ov.plugins || !tools.rows.plugins) return;
    const fresh = [[ov.plugins, pluginsOv], [tools.rows.plugins, pluginsTools]].some(([n, on]) => { const was = !n.hidden; hide(n, !on); return on && !was; });
    if (fresh || ((pluginsOv || pluginsTools) && Date.now() - plugins.at > 8000)) drawPluginSurfaces();
  }

  // ------------------------------------------------------------ menu bar apps (shared by the dashboard and settings)
  // Unsorted apps follow `show_new`: visible unless you chose the Dimble way (hide everything not kept visible).
  const SECTION_OF = (H, id) => (H.visible.includes(id) ? "visible" : H.always_hidden.includes(id) ? "always" : (H.hidden || []).includes(id) ? "hidden" : H.show_new === false ? "hidden" : "visible");
  const SECTION_NAME = { visible: "Visible", hidden: "Hidden", always: "Always hidden" };
  function moveApp(H, id, to) {
    H.visible = H.visible.filter((x) => x !== id); H.always_hidden = H.always_hidden.filter((x) => x !== id); H.hidden = (H.hidden || []).filter((x) => x !== id);
    ({ visible: H.visible, hidden: H.hidden, always: H.always_hidden })[to].push(id);
  }
  const appIcon = (a) => { const i = el("img", "appico"); i.alt = ""; if (a.icon) i.src = a.icon; else i.classList.add("none"); return i; };

  // ------------------------------------------------------------ shut down when the lid closes (shared by the dashboard and settings)
  /** The first lid-closed switch-on installs a root helper: explain it before macOS asks for a password. Shown only until it is installed (#522). */
  async function askLidHelper() {
    const st = await call("lid_status");
    if (!ok(st) || st.helper) return true;
    return window.TopFrameDialogs.confirm("Top Frame installs a small helper that controls sleep with the lid closed, so it never needs your password again. macOS asks for it once now. You can remove the helper any time in Settings › General.", { title: "Install the power helper?", confirmLabel: "Continue" });
  }
  function lidText(v) {
    if (!v.supported) return "This Mac has no lid.";
    if (v.pending_left != null) return `The lid is closed: the Mac will ${v.action} in ${v.pending_left} s. Open it to cancel.`;
    if (!v.armed) return "Off. Closing the lid puts the Mac to sleep as usual." + (v.auto_arm ? " It switches on again when Top Frame starts." : "");
    return `On${v.armed_left != null ? ` for ${dur(v.armed_left)} more` : ""}: closing the lid will ${v.action}.` + (v.skip_next ? " The next close is skipped." : "");
  }
  function lidButtons(v, act) {
    if (!v.supported) return [];
    // The first switch-on without the helper asks for the password, so it is explained once (#522).
    const arm = async (minutes) => { if (!v.helper && !(await askLidHelper())) return; return act("lid_arm", { minutes }); };
    const out = v.armed
      ? [btn("Turn off", () => act("lid_disarm")), btn(v.skip_next ? "Do not skip the next close" : "Skip the next close", () => act("lid_skip", { on: !v.skip_next }))]
      : [btn("Turn on", () => arm(0)), ...[[60, "For 1 hour"], [240, "4 hours"], [480, "8 hours"]].map(([m, l]) => btn(l, () => arm(m)))];
    if (v.pending_left != null) out.unshift(btn("Cancel now", () => act("lid_cancel"), "danger"));
    return out;
  }
  const lidKey = (v) => [v.supported, v.armed, v.skip_next, v.pending_left != null].join();

  function render(d) {
    applyInstalledTheme(d.theme_install);
    lastDash = d;
    // A Focus starting or ending flips the Focus theme rule straight away.
    const fNow = !!(d.personal && d.personal.focus && d.personal.focus.state === "active");
    if (fNow !== focusWasOn) { focusWasOn = fNow; applyTheme(); }
    if (d.snap) trackPeaks(d.snap);
    platformNote(d.platform);
    const s = d.snap || {};
    set($("#sub"), d.paused ? "Monitoring paused" : [s.host || "This Mac", s.uptime ? "on for " + uptime(s.uptime) : ""].filter(Boolean).join(" · "));
    // Settings that were reset on load (#B9): say so once, with a Dismiss that clears the notice.
    const bn = $("#badnote");
    if (bn && bn.dataset.txt !== (d.settings_bad || "")) {
      const bad = d.settings_bad || ""; bn.dataset.txt = bad; bn.hidden = !bad; bn.replaceChildren();
      if (bad) bn.append(el("span", "grow", bad), btn("Dismiss", async () => { await call("settings_clear_bad"); bn.hidden = true; }));
    }
    const pb = $("#b-pause"); const want = d.paused ? "play" : "pause"; if (pb.dataset.s !== want) { pb.dataset.s = want; pb.innerHTML = `${icon(want)}<span>${d.paused ? "Resume" : "Pause"}</span>`; }
    if (tab === "tools") renderTools(d); // the Tools tab refreshes when it is opened (selectTab renders again)
    if (tab === "ov") updateOverview(d);
    if (tab === "net") renderNet(d);
    if (pendingFocus) { const f = pendingFocus; pendingFocus = null; focusModule(f); }
  }
  // A portable build says what it cannot do yet, once, at the top of the dashboard. On macOS this
  // never renders: `platform.native` is true and no card is added.
  function platformNote(plat) {
    document.documentElement.classList.toggle("portable", !!plat && !plat.native);
    const host = $("#p-ov"); if (!host) return;
    const existing = $("#platform-note");
    if (!plat || plat.native) { existing?.remove(); return; }
    const flags = { "system stats": plat.system_stats, sensors: plat.sensors, battery: plat.battery, "Wi-Fi": plat.wifi, "hide icons": plat.icon_hiding, "keep awake": plat.keep_awake, "call and audio triggers": plat.call_audio_triggers, "charge limit": plat.charge_limit, "shut down when the lid closes": plat.lid_action };
    const missing = Object.keys(flags).filter((k) => !flags[k]);
    const card = existing || (() => {
      const c = tpl(`<div class="card" id="platform-note"><div class="ch">${icon("info")}<h3 class="ct">Portable build</h3></div><div class="sub"></div><div class="msg"></div></div>`);
      host.prepend(c);
      return c;
    })();
    const where = plat.os === "windows" ? "on Windows" : plat.os === "linux" ? "on Linux" : "on this platform";
    set($(".sub", card), `Top Frame ${where} has the dashboard, settings, plugins, history and terminal command. The parts that control the system work on macOS only so far.`);
    const tray = plat.tray_hosting === false ? "No tray icon: this desktop has no tray host. On GNOME, install the AppIndicator and KStatusNotifierItem Support extension, then log in again." : "";
    set($(".msg", card), [missing.length ? "Not available yet: " + missing.join(", ") + "." : "", tray].filter(Boolean).join(" "));
  }

  function renderTools(d) {
    syncPluginSurfaces();
    const R = tools.rows, on = !!d.awake, left = d.awake_left, why = d.awake_why || (d.awake_trigger ? "a rule" : ""), [n, total] = d.awake_stats || [0, 0];
    R.awake.state(on ? "On" + (left != null ? ` · ${hm(Math.max(1, Math.round(left / 60)))} left` : why ? " · " + why : "") : "Off");
    set(tools.awakeInfo, on ? (why ? `${why}, so the Mac stays awake.` : left != null ? "The Mac stays awake until the time is up." : "The Mac stays awake until you stop it.") : "The Mac sleeps as usual. Pick how long it should stay awake.");
    hide(tools.awakeStop, !on); hide(tools.awakeMore, !(on && left > 0)); hide(tools.awakeStop.parentElement, !on);
    if (!tools.powerbankSw.disabled) tools.powerbankSw.checked = !!d.powerbank;
    if (R.awake.open) {
      const ag = d.agents || [], log = (d.awake_log || []).filter((x) => x.secs >= 60);
      swap(tools.awakeAgents, JSON.stringify(ag), () => (ag.length ? [listEl(ag.map((x) => [x.name, x.working ? "Working" : "Idle"]))] : []));
      swap(tools.awakeLog, JSON.stringify([log, n]), () => [...(n ? [el("div", "sub", `${n} session${n > 1 ? "s" : ""}, ${dur(total)} awake since Top Frame started.`)] : []), log.length ? listEl(log.map((x) => [`${new Date(x.start * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })} · ${dur(x.secs)}`, x.reason])) : el("div", "sub", "No finished sessions yet.")]);
    }
    const m = d.pomodoro; R.timer.state(d.timer ? `${mmss(d.timer[0])} left${m ? (m.on_break ? " · break" : " · focus") : ""}` : ""); hide(tools.timerStop.parentElement, !d.timer); hide(tools.timerMore, !!m);
    set(tools.pomoInfo, m ? `Round ${m.round} of ${m.rounds}, ${m.on_break ? "break" : "focus"}.` : "");
    R.hide.state(d.hide_on === false ? "Hiding is not set up" : d.hide === "hidden" ? "Hidden" : d.hide === "revealed" ? "Hidden icons are showing" : "All showing");
    if (d.lid) {
      const v = d.lid; hide(R.lid, !v.supported); R.lid.state(v.pending_left != null ? `In ${v.pending_left} s` : v.armed ? (v.armed_left != null ? `On · ${hm(Math.max(1, Math.round(v.armed_left / 60)))} left` : "On") : "Off");
      set(tools.lidInfo, lidText(v)); swap(tools.lidRow, lidKey(v), () => lidButtons(v, async (cmd, args) => { const r = await call(cmd, args); tools.lidMsg.textContent = done(r) ? "" : errText(r); }));
    }
    if (Date.now() - (tools.npAt || 0) > 5000) tools.npRefresh();
    tools.insights.refresh(d.insights === true);
  }

  // ------------------------------------------------------------ settings
  const MODS = [["cpu", "CPU"], ["mem", "Memory"], ["gpu", "GPU"], ["disk", "Disk"], ["net", "Network speed"], ["batt", "Battery"], ["ping", "Ping"], ["temp", "CPU temperature"], ["wifi", "Wi-Fi signal"], ["clock", "Clock"], ["timer", "Timer"], ["awake", "Keep awake"], ["power", "Power draw"], ["fan", "Fan speed"], ["date", "Date"], ["today", "Data used today"], ["load", "Load average"], ["privacy", "Camera and microphone in use"], ["vpn", "VPN"], ["meeting", "Next meeting"], ["reminders", "Reminders due"], ["focus", "Focus"], ["btbatt", "Bluetooth batteries"], ["audio", "Sound output"], ["weather", "Weather"], ["timemachine", "Time Machine"], ["countdown", "Countdown"]];
  const appNames = {};
  const EXTRA_NAMES = { airdrop: "AirDrop", lock: "Lock screen" };
  const isExtra = (id) => id in EXTRA_NAMES || /^(app|sc|sep):/.test(id);
  const modName = (id) => (MODS.find((m) => m[0] === id) || [])[1] || EXTRA_NAMES[id]
    || (id.startsWith("app:") ? "Open " + (appNames[id.slice(4)] || id.slice(4)) : id.startsWith("sc:") ? "Shortcut: " + id.slice(3) : id.startsWith("sep:") ? "Separator" : id);
  const STYLES = [["auto", "Default"], ["text", "Number only"], ["gauge", "Number + bar"], ["ring", "Number + ring"], ["pie", "Number + pie"], ["bars", "History bars"], ["line", "History line"], ["status", "Status dot"]];
  // What each module can draw; modules missing here have one fixed look.
  const ONE = ["auto", "text", "gauge", "ring", "pie"], ALL = [...ONE, "bars", "line"];
  const STYLE_OPTS = { cpu: ALL, mem: ALL, gpu: ALL, ping: [...ALL, "status"], net: ["auto", "text", "bars", "line"], batt: ["auto", "text", "ring", "pie"], disk: ONE, temp: ONE, power: ONE, fan: ONE, timer: ONE, load: ONE, vpn: ["auto", "text"] };
  const MENU_NAMES = [["stats", "Readings"], ["sparkline", "Ping graph and lost packets"], ["copy", "Copy the readings"], ["numbers", "Numbers only"], ["hide", "Hide menu bar icons"], ["awake", "Keep awake"], ["powerbank", "Power bank mode"], ["lid", "Shut down when the lid closes"], ["schedule", "Shut down at a set time"], ["timer", "Timer"], ["pause", "Pause monitoring"]];
  const SYS = [[2, "Clock"], [8, "Control Center"], [6, "Wi-Fi"], [1, "Bluetooth"], [0, "Battery"], [5, "Sound"], [3, "Displays"], [4, "Keyboard"], [7, "Screen Mirroring"]];
  const SYS_ICON = { 2: "clock", 8: "sliders", 6: "wifi", 1: "bt", 0: "batt", 5: "music", 3: "sun", 4: "keyboard", 7: "laptop" };
  const SPEEDS = [[1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"]];
  // [id, title, icon, lead, words people search for]. A gap in the sidebar follows the ids in NAV_GAP.
  const SECTIONS = [
    ["general", "General", "gear", "Startup, updates, permissions and backup.", "login startup boot dock beta version permission privacy location screenshot backup export import restore reset power helper password"],
    ["menubar", "Menu bar", "menubar", "Choose what shows in the menu bar, its order and its look.", "status bar tray items icons percent numbers labels spacing clock weather countdown separator launcher shortcut right-click menu full notch display"],
    ["hide", "Hide icons", "eyeoff", "Tuck other apps' menu bar icons away until you need them.", "hidden bartender ice reveal chevron hover folder clean tidy declutter control center"],
    ["dashboard", "Dashboard", "gauge", "Units, places and what the dashboard reads.", "overview modules celsius fahrenheit mbit world clock time zone weather city air quality time machine insights crash ssd"],
    ["appearance", "Appearance", "palette", "Theme, colours, text size and motion.", "dark mode light theme accent font size zoom compact animation snow christmas"],
    ["keys", "Shortcuts", "keyboard", "Keyboard shortcuts that work in any app.", "hotkey keys keybinding global"],
    ["awake", "Keep awake", "cup", "Stop the Mac from sleeping, for a while or while something runs.", "sleep caffeine amphetamine insomnia lid closed clamshell power bank bag trigger agent claude codex download"],
    ["battery", "Battery", "batt", "Charge limit, health and what used the battery.", "charging 80 percent limit full by hot low power mode cycles health calibration energy"],
    ["lid", "Shut down", "power", "Turn the Mac off when you close the lid, or at a set time.", "restart reboot power off lid schedule timer night automatic"],
    ["ping", "Network", "globe", "What Top Frame checks on your network and the internet.", "ping host latency packet loss dns speed test data usage metered hotspot vpn public ip captive portal internet"],
    ["alerts", "Alerts", "bell", "Get a notification when something needs your attention.", "notification warning notify quiet hours do not disturb weekly summary sound break"],
    ["automation", "Automation", "bolt", "Let Top Frame react by itself, and connect it to other tools.", "mode gaming work meeting battery saver cooldown rule webhook command script cli url raycast assistant mcp"],
    ["dvr", "History", "chart", "Look back at what the Mac was doing.", "recording timeline past replay incident report export"],
    ["plugins", "Plugins", "plug", "Small add-ons that show more in the menu bar and the dashboard.", "store extension add-on install docker homebrew stocks news"],
    ["about", "About", "info", "Version, release notes, your data and thanks.", "version changelog release notes github bug feedback licence credits export csv diagnostics"],
  ];
  const NAV_GAP = new Set(["keys", "lid", "dvr"]);
  /** Ids of earlier versions that other windows, links and saved positions still use: [section, group to scroll to]. */
  const OLD_SECTIONS = { powerbank: ["awake", "Power bank mode"], schedule: ["lid", "At a set time"], thanks: ["about", "Thanks"], backup: ["general", "Backup"], permissions: ["general", "Permissions"] };
  let openSection = () => {}; // set by buildSettings: opens a section, scrolled to a group when one is named
  // While the search builds every section to look through its rows, nothing may start polling or reading (#88).
  let indexing = false;
  /** Reads `cmd` now, and again every `ms` while `node` is on the page and the window is visible. */
  function live(node, cmd, draw, ms) {
    if (indexing) return;
    const read = async () => draw(await call(cmd));
    read();
    if (ms) { const t = setInterval(() => { if (!node.isConnected) clearInterval(t); else if (!document.hidden) read(); }, ms); }
  }
  let S = null, DEFAULTS = null, saveTimer = null, ctxData = {};

  // Switches the menu bar, the CLI and the dashboard also flip. Unless this page changed one,
  // the live value wins: an older copy here must not switch Pause or Hide back on a save.
  const LIVE = [[(o) => o, "paused"], [(o) => o, "bar_text_only"], [(o) => o, "clipboard_enabled"], [(o) => o, "clipboard_remember_n"], [(o) => o, "clipboard_clear_on_quit"], [(o) => o.hide, "enabled"], [(o) => o.awake, "lid"], [(o) => o.awake, "agent_lid"], [(o) => o.schedule, "enabled"], [(o) => o.alerts, "weekly_sent"]];
  let base = null;
  const snapLive = (o) => LIVE.map(([f, k]) => f(o)[k]);
  let saving = null;
  function saveNow() {
    clearTimeout(saveTimer); saveTimer = null;
    // Never let a slower earlier write overwrite a newer one.
    const job = (saving || Promise.resolve()).then(saveOnce);
    saving = job;
    job.finally(() => { if (saving === job) saving = null; });
    return job;
  }
  async function saveOnce() {
    if (!S) return; // dashboard process: only the Settings window owns a settings object
    const fresh = await call("settings_get");
    if (ok(fresh) && base) LIVE.forEach(([f, k], i) => { if (f(S)[k] === base[i]) f(S)[k] = f(fresh)[k]; });
    // Controls retain references into S. Capture what is actually sent so edits made while the
    // request is in flight are not mistaken for already-saved live settings.
    const sent = structuredClone(S);
    const r = await call("settings_set", { settings: sent });
    if (ok(r)) base = snapLive(sent);
    flash(ok(r) ? "Saved" : "Could not save: " + errText(r));
    // The toast fades; a failure stays on screen with a Retry until a save goes through.
    if (ok(r)) saveStatus.replaceChildren();
    else saveStatus.replaceChildren(el("span", "", "Not saved: " + errText(r)), btn("Retry", () => saveNow(), "mini"));
  }
  const saveStatus = el("div", "save-fail"); // role=alert is set on it in buildSettings; empty = hidden
  function save() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(saveNow, 250);
  }
  // Closing within the 250 ms wait, or while a save is in flight, must not lose the change (#95): the
  // native close waits for this, and pagehide is only the fallback.
  async function flushSave() {
    while (saveTimer || saving) {
      if (saveTimer) await saveNow();
      else await saving;
    }
  }
  window.__flushAndClose = () => flushSave().finally(closeWindow);
  addEventListener("pagehide", () => { if (saveTimer) { clearTimeout(saveTimer); saveNow(); } });
  function flash(t) { const f = $("#saved"); if (!f) return; f.textContent = t; f.classList.add("on"); clearTimeout(flash.t); flash.t = setTimeout(() => f.classList.remove("on"), 1600); }
  function settingPath(o, k) {
    const visit = (v, path, seen = new Set()) => {
      if (!v || typeof v !== "object" || seen.has(v)) return null;
      if (v === o) return [...path, k];
      seen.add(v);
      for (const [key, child] of Object.entries(v)) { const found = visit(child, [...path, key], seen); if (found) return found; }
      return null;
    };
    return visit(S, []);
  }
  // A row's control has no <label> of its own: name it from the visible title, so the text stays the
  // single source of truth (VoiceOver reads the title, then the control).
  let rowSeq = 0;
  function labelRow(control, nameId, subId) {
    const forms = control.matches("input, select, textarea") ? [control] : [...control.querySelectorAll("input, select, textarea")];
    for (const f of forms) {
      if (f.type === "button" || f.type === "submit" || f.labels?.length || f.getAttribute("aria-label") || f.getAttribute("aria-labelledby")) continue;
      f.setAttribute("aria-labelledby", nameId);
      if (subId) f.setAttribute("aria-describedby", subId);
    }
  }
  function row(title, sub, control) {
    const r = el("div", "set"), t = el("div", "t");
    const name = el("span", "", title); name.id = "set-t" + (++rowSeq); t.append(name);
    let subEl = null;
    if (sub) { subEl = el("small", "", sub); subEl.id = name.id + "-d"; t.append(subEl); }
    const isChangedSetting = control?._settingPath && (() => { const d = control._settingPath.reduce((v, k) => v?.[k], DEFAULTS); const current = control._settingPath.reduce((v, k) => v?.[k], S); return d !== undefined && JSON.stringify(d) !== JSON.stringify(current); })();
    const isChangedPref = control?._prefKey && pref(control._prefKey, control._prefDefault) !== control._prefDefault;
    r.append(t); if (control) { r.append(control); labelRow(control, name.id, subEl && subEl.id); }
    if (isChangedSetting || isChangedPref) {
      r.classList.add("modified"); const mark = el("span", "modified-mark"); mark.title = "Changed from the default"; mark.append(el("span", "sr", "Changed from the default")); name.after(mark);
      const reset = btn("Reset", () => resetRow(control), "link reset"); reset.setAttribute("aria-label", `Reset ${title} to its default`); r.append(reset);
    }
    return r;
  }
  // Puts one row back to its default and redraws the section. The settings save is the same one a control edit makes.
  function resetRow(control) {
    if (control._settingPath) {
      const path = control._settingPath, fallback = path.reduce((v, k) => v?.[k], DEFAULTS);
      if (fallback === undefined) return;
      path.slice(0, -1).reduce((v, k) => v[k], S)[path.at(-1)] = JSON.parse(JSON.stringify(fallback));
      save();
    } else if (control._prefKey) {
      setPref(control._prefKey, control._prefDefault); applyTheme(); applyMotion();
    }
    redrawSettings();
  }
  let redrawSettings = () => {}; // set by buildSettings: redraws the open section or the search results
  function toggle(get, setv) { const i = checkbox("sw", get()); i.addEventListener("change", () => { setv(i.checked); save(); }); return i; }
  function select(opts, get, setv) {
    const s = el("select"), cur = String(get());
    // A stored value that is not one of the steps (an import, an edited file) is still shown, not left blank.
    if (!opts.some(([v]) => String(v) === cur)) { opts = [...opts, [typeof opts[0][0] === "number" ? Number(cur) : cur, cur]]; if (typeof opts[0][0] === "number") opts.sort((a, b) => a[0] - b[0]); }
    opts.forEach(([v, l]) => { const o = el("option", "", l); o.value = v; s.append(o); });
    s.value = cur; s.addEventListener("change", () => { setv(typeof opts[0][0] === "number" ? Number(s.value) : s.value); save(); }); return s;
  }
  function number(get, setv, min, max, suffix, floor = 0) {
    const w = el("span", "numwrap"), i = el("input"); i.type = "number"; i.min = min; i.max = max; i.value = get();
    // Clamped and whole: the tray stores these as unsigned integers and refuses anything else. A nonzero value under `floor` is raised to it, as the tray does.
    i.addEventListener("change", () => { let v = Math.round(Math.min(max, Math.max(min, Number(i.value) || 0))); if (v && v < floor) v = floor; i.value = v; setv(v); save(); }); w.append(i); if (suffix) w.append(el("span", "mut small", (suffix === "%" ? "" : " ") + suffix)); return w;
  }
  // Bind a control to obj[key]: the setting key names are the ones the tray process stores.
  const onoff = (o, k) => { const c = toggle(() => o[k], (v) => (o[k] = v)); c._settingPath = settingPath(o, k); return c; };
  const choose = (opts, o, k, d) => { const c = select(opts, () => (d === undefined ? o[k] : o[k] || d), (v) => (o[k] = v)); c._settingPath = settingPath(o, k); return c; };
  const prefSelect = (opts, k, d) => { const c = select(opts, () => pref(k, d), (v) => setPref(k, v)); c._prefKey = k; c._prefDefault = d; return c; }; // view preferences live in web storage
  const amount = (o, k, min, max, suffix, floor) => { const c = number(() => o[k], (v) => (o[k] = v), min, max, suffix, floor); c._settingPath = settingPath(o, k); return c; };
  function text(get, setv, ph) { const i = el("input"); i.type = "text"; i.value = get(); i.placeholder = ph || ""; i.addEventListener("change", () => { setv(i.value); save(); }); return i; }
  const hhmm = (m) => `${String(Math.floor(m / 60) % 24).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  const group = (title, ...rows) => { const c = el("section", "group"), box = el("div", "box"); if (title) c.append(el("h2", "", title)); box.append(...rows.filter(Boolean)); c.append(box); return c; };
  /** The options most people never need, folded away inside their group. */
  const more = (label, ...rows) => { const d = el("details", "more"), s = el("summary"); s.append(tpl(`<i class="chev" aria-hidden="true"></i>`), document.createTextNode(label)); d.append(s, ...rows.filter(Boolean)); return d; };
  const note = (t, err) => el("div", "msg" + (err ? " err" : ""), t);
  /** Words a row should be found by although it does not show them. */
  const kw = (r, words) => { r.dataset.kw = words; return r; };
  /** Rows that only matter while a switch is on: hidden while it is off. */
  const under = (sw, ...rows) => { const paint = () => rows.forEach((r) => (r.hidden = !sw.checked)); sw.addEventListener("change", paint); paint(); return rows; };
  /** A limit with its own switch. The settings store 0 for "off"; switching on brings the last value back, or `first`. */
  function limitRow(title, sub, o, k, first, suffix, min, max) {
    const num = amount(o, k, min, max, suffix), input = $("input", num), sw = checkbox("sw", o[k] > 0), c = wrapEl("pill", num, sw);
    let last = o[k] || first;
    const paint = () => { num.hidden = !(o[k] > 0); input.value = o[k] || last; };
    sw.addEventListener("change", () => { if (!sw.checked) last = o[k] || last; o[k] = sw.checked ? last : 0; paint(); save(); });
    input.setAttribute("aria-label", title + ", limit"); paint(); c._settingPath = settingPath(o, k);
    return row(title, sub, c);
  }
  /** A time of day stored as minutes after midnight. */
  function timeOf(o, k, label) {
    const i = field("time", label, "", hhmm(o[k] ?? 0));
    i.addEventListener("change", () => { const [h, m] = i.value.split(":").map(Number); if (i.value && Number.isFinite(h)) { o[k] = h * 60 + (m || 0); save(); } });
    i._settingPath = settingPath(o, k); return i;
  }
  /** A list of names in the settings: one chip each, and a field to add another.
   *  opts: ph, hint, max, split (a pattern that separates pasted names), check(name) → an error or "", suggest → names to offer, saved(names) after a change */
  function listEditor(o, k, label, opts = {}) {
    const w = el("div", "names"), chips = el("div", "pill"), input = field("text", "Add to: " + label, opts.ph), msg = el("div", "msg"), cur = () => (Array.isArray(o[k]) ? o[k] : []);
    const put = async (list) => { o[k] = list; draw(); if (opts.saved) await opts.saved(msg, draw); else save(); };
    const draw = () => chips.replaceChildren(...cur().map((v) => {
      const c = el("span", "chip name", opts.show ? opts.show(v) : v), x = btn("×", () => { put(cur().filter((n) => n !== v)); input.focus(); }, "mini"); x.setAttribute("aria-label", `Remove ${v}`); c.append(x); return c;
    }));
    const add = () => {
      const typed = (opts.split ? input.value.split(opts.split) : [input.value]).map((v) => v.trim()).filter(Boolean); if (!typed.length) return;
      const wrong = typed.map((v) => opts.check?.(v)).find(Boolean), list = [...new Set([...cur(), ...typed])], max = opts.max || 32;
      msg.className = "msg" + (wrong || list.length > max ? " err" : ""); msg.textContent = wrong || (list.length > max ? `At most ${max}. Remove one first.` : "");
      if (msg.textContent) return;
      input.value = ""; put(list);
    };
    onEnter(input, add); draw();
    if (opts.suggest && !indexing) {
      const dl = el("datalist"); dl.id = "names" + ++rowSeq; input.setAttribute("list", dl.id); w.append(dl);
      Promise.resolve(opts.suggest()).then((names) => dl.append(...(names || []).map((n) => { const x = el("option"); x.value = n; return x; })));
    }
    w.append(chips, wrapEl("pill", input, btn("Add", add)), msg); w._settingPath = settingPath(o, k); return w;
  }
  const colRow = (title, sub, ...controls) => { const r = row(title, sub, null); r.classList.add("col"); r.append(...controls); controls.forEach((c) => c.matches?.("input, select, textarea") && labelRow(c, $(".t span", r).id)); return r; };
  const runningNames = async () => { const r = await call("running_apps_light"); return ok(r) ? r.map((a) => a.name).sort() : []; };

  // ---- Settings › General
  /** First run: where things are, and the four things people come for. Any change (or Done) ends it, because the settings file then exists. */
  function welcomeCard() {
    const step = (ico, title, sub, label, go) => { const li = el("li"), t = el("div", "grow"); t.append(el("b", "", title), el("small", "", sub)); li.append(tpl(badge(ico)), t, btn(label, go)); return li; };
    const w = el("section", "hero-card"), steps = el("ol", "steps");
    steps.append(...[
      step("menubar", "Choose what shows in the menu bar", "CPU, memory and ping to start with. Add the battery, the weather or the time.", "Menu bar…", () => openSection("menubar")),
      ok(ctxData.hide) && ctxData.hide.supported ? step("eyeoff", "Hide icons you rarely need", "They come back with a click on the chevron.", "Hide icons…", () => openSection("hide")) : null,
      step("cup", "Keep the Mac awake", "From the dashboard, the right-click menu or with ⌥⌘A.", "Keep awake…", () => openSection("awake")),
      step("alert", "Nothing in the menu bar?", "macOS asks you to allow each app there once.", "Open Menu Bar settings", () => call("open_menubar_settings")),
    ].filter(Boolean));
    w.append(el("h2", "", "Welcome to Top Frame"), el("p", "", "Your Mac's readings are at the top right of the screen. Click one for the dashboard, right-click it for the menu."), steps,
      wrapEl("pill", btn("Done", async () => { const r = await call("settings_set", { settings: S }); if (ok(r)) closeWindow(); else flash(errText(r)); }, "primary")));
    return w;
  }
  function permissionsGroup() {
    const chip = (text, good) => { const c = el("span", "chip" + (good ? "" : " warn"), text); return c; }, pane = (id) => btn("Open System Settings", () => call("open_privacy_pane", { pane: id }), "mini");
    const im = ok(ctxData.hide) ? ctxData.hide.input_monitoring : null, loc = el("span"), hlp = el("div", "pill"), msg = el("div", "msg"), h = ctxData.helper;
    live(loc, "location_status", (s) => loc.replaceChildren(chip(...({ allowed: ["Allowed", true], ask: ["Not asked yet", true], denied: ["Not allowed", false], off: ["Location Services are off", false] }[s] || ["Unknown", true]))));
    // One helper for everything that needs an administrator: sleep with the lid closed, shutting down, Low Power Mode.
    const drawHelper = (on) => hlp.replaceChildren(chip(on ? (h && h.current === false ? "Installed, updates itself when needed" : "Installed") : "Not installed", true), on ? btn("Remove", () => helper("lid_helper_remove"), "mini") : btn("Install", () => helper("lid_helper_install"), "mini"));
    const helper = async (cmd) => { const r = await call(cmd); if (ok(r)) drawHelper(!!r.helper); say(msg, r, ""); };
    drawHelper(!!(h && h.installed));
    return group("Permissions",
      row("Input Monitoring", "To show hidden icons on hover or a middle click", wrapEl("pill", im == null ? null : chip(im ? "Allowed" : "Not allowed", im), pane("input"))),
      row("Location", "Only for the name of the Wi-Fi network. Where you are is never read", wrapEl("pill", loc, btn("Allow", async () => { const r = await call("wifi_name_access"); say(msg, r, r === "asked" ? "Answer the question macOS shows." : r === "settings" ? "Turn on Top Frame under Location Services." : "The Wi-Fi name is available."); }, "mini"), pane("location"))),
      row("Power helper", "Needs your password once. Shut down, Low Power Mode and staying awake with the lid closed use it. Installing it switches none of them on", hlp), msg);
  }
  function backupGroup() {
    const ta = el("textarea"), msg = el("div", "msg"), adjusted = el("div"), backups = el("div"); ta.rows = 5; ta.placeholder = "Paste saved settings here"; ta.setAttribute("aria-label", "Settings to import");
    const saveCopy = btn("Save a copy to Downloads", async () => {
      const r = await call("settings_export"); if (!ok(r)) return say(msg, r);
      const file = await call("export_file", { name: `topframe-settings-${isoDay()}.json`, text: r }); say(msg, file, `Saved ${String(file).split("/").pop()} to Downloads`);
    });
    const importBtn = btn("Import", async () => {
      let incoming; try { incoming = JSON.parse(ta.value); } catch (e) { return say(msg, { __error: "Not a settings file: " + e.message }); }
      if (!incoming || typeof incoming !== "object" || Array.isArray(incoming)) return say(msg, { __error: "Not a settings file" });
      const current = await call("settings_get"); if (!ok(current)) return say(msg, current);
      // A key missing from the file takes its default on import, so it counts when it differs from that.
      const target = (k) => (k in incoming ? incoming[k] : DEFAULTS?.[k]), keys = new Set([...Object.keys(current), ...Object.keys(incoming)]), changed = [...keys].filter((k) => JSON.stringify(current[k]) !== JSON.stringify(target(k))).length;
      if (!(await window.TopFrameDialogs.confirm(`Replace every setting? ${changed} of ${keys.size} differ from what you have now. A backup is made first.`, { title: "Import settings?", confirmLabel: "Import", danger: true }))) return;
      const r = await call("settings_import", { json: ta.value }); if (!ok(r)) return say(msg, r);
      const kept = r.backup ? ` Your previous settings are kept as ${r.backup}.` : "";
      msg.className = "msg"; msg.textContent = r.reset?.length ? `Imported. Not valid and set to the default: ${r.reset.join(", ")}.${kept}` : `Imported.${kept}`;
      setTimeout(() => location.reload(), r.reset?.length ? 4000 : 1500);
    });
    const reset = btn("Reset everything", async () => {
      if (!(await window.TopFrameDialogs.confirm("Set every Top Frame setting back to its default? A backup is made first.", { title: "Reset settings?", confirmLabel: "Reset", danger: true }))) return;
      const r = await call("settings_reset"); if (!ok(r)) return say(msg, r);
      msg.className = "msg"; msg.textContent = r.backup ? `Reset. Your previous settings are kept as ${r.backup}.` : "Reset."; setTimeout(() => location.reload(), 4000);
    }, "danger");
    // Values Top Frame had to correct when it loaded the file.
    live(adjusted, "settings_adjusted", (l) => { if (ok(l) && l.length) { const ul = el("ul"); ul.append(...l.map((f) => el("li", "", `${f.field} is now ${f.value}`))); adjusted.replaceChildren(note("Some saved values were not valid and were corrected:"), ul, btn("Dismiss", () => adjusted.replaceChildren(), "mini")); } });
    live(backups, "settings_backups", (l) => backups.replaceChildren(...(!ok(l) ? [note(errText(l), true)] : l.length ? l.map((b) => row(b.date || b.name, null, btn("Restore", async () => {
      if (!(await window.TopFrameDialogs.confirm(`Go back to the settings from ${b.date || b.name}? A backup of the current ones is made first.`, { title: "Restore backup?", confirmLabel: "Restore" }))) return;
      const r = await call("settings_restore_backup", { name: b.name }); if (ok(r)) location.reload(); else say(msg, r);
    }, "mini"))) : [note("No automatic backups yet. Top Frame keeps the last five.")])));
    return group("Backup", adjusted, row("Your settings", "Everything set in this window, as one file", wrapEl("pill", saveCopy, reset)), more("Import and restore", colRow("Import", "Replaces every setting", ta, wrapEl("pill", importBtn)), el("div", "tool-subhead", "Automatic backups"), backups), msg);
  }
  function generalGroups() {
    // A failed status check is "unknown" with its reason, not a quiet Off.
    const login = checkbox("sw", ctxData.auto === true), out = [], upMsg = el("div", "msg");
    login.addEventListener("change", async () => { const r = await call("autostart_set", { on: login.checked }); if (r && r.__error) { login.checked = !login.checked; flash("Could not change it: " + errText(r)); } else flash("Saved"); });
    if (ctxData.badNote) { const b = wrapEl("banner bad", el("b", "", ctxData.badNote), btn("Dismiss", async () => { await call("settings_clear_bad"); ctxData.badNote = null; b.remove(); })); out.push(b); }
    if (window.__WELCOME && !indexing) out.push(welcomeCard());
    out.push(
      group("Startup", row("Open at login", ok(ctxData.auto) ? null : `Unknown: ${errText(ctxData.auto)}`, login), more("More options", row("Show in the Dock", "Top Frame lives in the menu bar and needs no Dock icon", onoff(S, "dock_icon")))),
      group("Updates", row("Install updates automatically", "Checks every 6 hours and restarts Top Frame while it is idle. Every download is verified first.", onoff(S, "update_check")), row("Check now", null, updateBtn(upMsg)), upMsg, more("More options", row("Include beta versions", "Newer, and less tested", onoff(S, "update_beta")))),
      group("Timer and screenshots", row("Play a sound when a timer ends", null, onoff(S, "timer_sound")), row("Also copy screenshots to the clipboard", "They are always saved to Downloads", onoff(S, "screenshot_clipboard"))),
      permissionsGroup(), backupGroup());
    return out;
  }

  // ---- Settings › Menu bar
  const BAR_ICON = { ping: "activity", timer: "clock", awake: "cup", power: "bolt", date: "clock", today: "net", load: "cpu", privacy: "eye", vpn: "shield", meeting: "bell", reminders: "list", focus: "moon", btbatt: "bt", audio: "music", weather: "sun", timemachine: "archive", countdown: "clock", airdrop: "wifi" };
  const barIcon = (id) => (id.startsWith("app:") ? "box" : id.startsWith("sc:") ? "code" : id.startsWith("sep:") ? "more" : ICON[id] ? id : BAR_ICON[id] || "gauge");
  const BAR_NEEDS = { meeting: "Needs access to Calendars, which macOS asks for once.", reminders: "Needs access to Reminders, which macOS asks for once.", focus: "Needs Full Disk Access in System Settings › Privacy & Security." };
  /** What a menu bar item reads right now, for the preview and the list. */
  function barValue(id) {
    const d = lastDash, s = d && d.snap, now = new Date(); if (!s) return "";
    const own = { clock: () => now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit", hour12: !!S.clock_12h }), date: () => now.toLocaleDateString([], { month: "short", day: "numeric" }), disk: () => pct((100 * s.disk_used) / Math.max(1, s.disk_total)), net: () => "↓ " + rate(s.net_down), today: () => size((s.today_down || 0) + (s.today_up || 0)), load: () => (s.load ? s.load[0].toFixed(2) : ""), timer: () => (d.timer ? mmss(d.timer[0]) : ""), fan: () => { const f = s.sensors?.fans?.[0]; return f ? f.rpm.toFixed(0) + " rpm" : ""; }, awake: () => (d.awake ? "On" : "Off"), privacy: () => "", btbatt: () => { const b = btList(s).find((x) => x.percent != null); return b ? b.percent + "%" : ""; } }[id];
    if (own) return own();
    const m = MODULE[MODULE_OF[id] || id], f = m && !isExtra(id) ? m.face(s, d) : null;
    return Array.isArray(f) && f[0] !== "—" ? f[0] : "";
  }
  /** Adds the countdown dates; rows with a blank name or a bad date are dropped by the backend. */
  function countdownEditor() {
    const list = el("div");
    const draw = () => list.replaceChildren(...S.countdowns.map((c, i) => {
      const label = field("text", "Countdown name", "Name", c.label || ""), date = field("date", "Countdown date", "", c.date || ""); label.maxLength = 24;
      label.addEventListener("change", () => { c.label = label.value.trim(); save(); }); date.addEventListener("change", () => { c.date = date.value; save(); });
      return wrapEl("pill", label, date, btn("Remove", () => { S.countdowns.splice(i, 1); save(); draw(); }, "mini"));
    }), wrapEl("pill", btn("Add a date", () => { S.countdowns = [...S.countdowns, { label: "", date: "" }]; draw(); $$("input[type=text]", list).at(-1).focus(); }, "mini")));
    draw(); return list;
  }
  /** The options of one shown item: how it draws, and what only this item needs. */
  function barItemOptions(id, redraw) {
    if (isExtra(id)) return [];
    const name = modName(id), styles = STYLES.filter(([v]) => STYLE_OPTS[id]?.includes(v)), rows = [];
    if (styles.length) {
      const sel = select(styles, () => (styles.some(([v]) => v === S.widgets[id]) ? S.widgets[id] : "auto"), (v) => { if (v === "auto") delete S.widgets[id]; else S.widgets[id] = v; redraw(); });
      sel.setAttribute("aria-label", name + " style"); sel.disabled = S.bar_text_only; rows.push(row("Style", S.bar_text_only ? "Numbers only is on, under Look" : null, sel));
    }
    if (S.widgets[id] === "bars" || S.widgets[id] === "line") rows.push(row("History shown", "Bars in the graph; a line draws twice as many points", number(() => S.bar_history[id] || 12, (v) => { if (v === 12) delete S.bar_history[id]; else S.bar_history[id] = v; }, 6, 36)));
    if (id === "clock") rows.push(row("12-hour clock", "Shows the first city under Dashboard › World clocks when there is one", onoff(S, "clock_12h")));
    if (id === "ping") rows.push(row("Show lost packets", "After the latency, only when some were lost", onoff(S, "ping_loss_in_bar")));
    if (id === "power") rows.push(row("Full scale", "The wattage that fills the gauge", amount(S, "power_full_w", 50, 1000, "W")));
    if (id === "temp") rows.push(row("Full scale", "The temperature that fills the gauge", amount(S, "temp_full_c", 50, 150, "°C")));
    if (id === "btbatt") rows.push(row("Device", "Empty shows the connected device with the lowest battery", text(() => S.bt_device || "", (v) => (S.bt_device = v.trim()), "Magic Keyboard")));
    if (id === "countdown") rows.push(colRow("Dates", "The nearest one shows as 12d, or today on the day", countdownEditor()));
    if (id === "weather") rows.push(row("Place and unit", null, btn("Weather settings…", () => openSection("dashboard", "Weather"))));
    if (BAR_NEEDS[id]) rows.push(note(BAR_NEEDS[id]));
    // An SF Symbol name or one emoji replaces the drawn face. Mirrors settings::valid_icon: anything else would be dropped on the next load.
    const ic = field("text", name + " icon", "bolt.fill", S.bar_icons[id] || ""); ic.addEventListener("change", () => {
      const v = ic.value.trim(), good = !v || (v.length <= 16 && /^[A-Za-z0-9._-]{2,}$/.test(v)) || [...v].length === 1;
      if (!good) { ic.value = S.bar_icons[id] || ""; flash("Use an SF Symbol like bolt.fill, or one emoji"); return; }
      if (v) S.bar_icons[id] = v; else delete S.bar_icons[id]; save();
    });
    // {value}, {label}, {pct}, {temp}, {down} and {up} are filled in by bar.rs.
    const tplIn = field("text", name + " text", "{value}", S.bar_templates[id] || ""); tplIn.maxLength = 80; tplIn.addEventListener("change", () => { const v = tplIn.value.trim(); if (v) S.bar_templates[id] = v; else delete S.bar_templates[id]; save(); });
    rows.push(more("More options", row("Fixed icon instead of the reading", "An SF Symbol name like bolt.fill, or one emoji. Empty shows the reading", ic), row("Own text", "{value}, {pct}, {temp}, {down} and {up} are filled in. Empty is the normal look", tplIn)));
    return rows;
  }
  // The gap between menu bar icons (NSStatusItemSpacing). Picking one writes the setting and restarts the system's items, so it shows at once.
  const GAPS = [["4", "Tight"], ["8", "Compact"], ["12", "Roomy"], ["null", "macOS default"]];
  function spacingRow() {
    let cur = "null";
    const seg = segmented("Icon spacing", GAPS, null, async (v) => {
      const was = cur, px = v === "null" ? null : Number(v); if (v === was) return;
      cur = v; seg.classList.add("busy"); const r = await call("icon_spacing_set", { px }), r2 = ok(r) ? await call("menubar_restart") : r; seg.classList.remove("busy");
      if (ok(r2)) flash(px == null ? "Back to the macOS spacing" : `Icons ${px} px apart`); else { cur = was; seg.mark(was); flash(errText(r2)); }
    });
    live(seg, "icon_spacing_get", (v) => { if (done(v)) { cur = String(v ?? null); seg.mark(cur); if (!GAPS.some(([x]) => x === cur)) seg.append(el("span", "sub", cur + " px")); } });
    return colRow("Room between icons", "For every app. The system's own icons change at once, other apps' when they restart.", seg);
  }
  function menuBarGroups() {
    const preview = el("div", "mblive"), list = el("div", "baritems"), addBox = el("div", "togs"), rare = el("div", "togs"), pri = el("div"); let opened = null;
    preview.setAttribute("aria-hidden", "true");
    const change = (bar) => { S.bar = bar; save(); redraw(); }, add = (id) => { if (!S.bar.includes(id)) change([...S.bar, id]); };
    const swapAt = (i, j) => { const b = [...S.bar]; [b[i], b[j]] = [b[j], b[i]]; change(b); };
    const step = (label, name, off, fn) => { const b = btn(label, fn, "mini"); b.setAttribute("aria-label", name); b.title = name; b.disabled = off; return b; };
    const item = (id, i) => {
      const name = modName(id), can = !isExtra(id), w = el("div", "baritem"), hd = el("div", "bh"), body = el("div", "bi"), open = el(can ? "button" : "div", "bo"), show = (on) => { body.hidden = !on; open.setAttribute("aria-expanded", String(on)); body.replaceChildren(...(on ? barItemOptions(id, redraw) : [])); };
      open.append(tpl(badge(barIcon(id))), el("span", "grow", name), el("span", "bv", barValue(id))); body.hidden = true;
      if (can) { open.type = "button"; open.append(tpl(`<i class="chev" aria-hidden="true"></i>`)); show(opened === id); open.addEventListener("click", () => { opened = opened === id ? null : id; show(opened === id); }); }
      hd.append(open, step("↑", `Move ${name} left`, !i, () => swapAt(i, i - 1)), step("↓", `Move ${name} right`, i === S.bar.length - 1, () => swapAt(i, i + 1)), step("×", `Remove ${name}`, false, () => { change(S.bar.filter((x) => x !== id)); }));
      w.append(hd, body); return w;
    };
    const addBtn = ([id, label]) => { const b = btn(label, () => add(id), "", barIcon(id)); b.setAttribute("aria-label", "Add " + label); return b; };
    /** Highest first: created first, so furthest right, and the last one macOS drops. */
    const priOrder = () => { const on = S.bar.filter((id) => !isExtra(id)), pr = S.bar_priority.filter((id) => on.includes(id)); return [...pr, ...on.filter((id) => !pr.includes(id))]; };
    const drawPri = () => pri.replaceChildren(...priOrder().map((id, i, l) => { const name = modName(id), to = (j) => { [l[i], l[j]] = [l[j], l[i]]; S.bar_priority = l; save(); drawPri(); }; return wrapEl("modrow", el("span", "grow", `${i + 1}. ${name}`), step("↑", `Keep ${name} longer`, !i, () => to(i - 1)), step("↓", `Drop ${name} sooner`, i === l.length - 1, () => to(i + 1))); }));
    function redraw() {
      const shown = S.bar.filter((id) => !id.startsWith("sep:")).slice(0, 8), free = MODS.filter(([id]) => !S.bar.includes(id));
      preview.replaceChildren(...shown.map((id) => { const v = barValue(id), n = el("span", "mbi"); if (S.bar_labels && !S.bar_text_only && STYLE_OPTS[id] && v) n.append(el("small", "", modName(id).split(" ")[0])); else if (!S.bar_text_only || !v) n.append(tpl(badge(barIcon(id)))); if (v) n.append(el("b", "", v)); return n; }), ...(shown.length ? [] : [el("span", "sub", "Nothing is shown yet")]));
      list.replaceChildren(...(S.bar.length ? S.bar.map(item) : [note("Nothing is shown yet. Add something below.")]));
      addBox.replaceChildren(...free.filter(([id]) => BAR_FIRST.includes(id)).map(addBtn)); rare.replaceChildren(...free.filter(([id]) => !BAR_FIRST.includes(id)).map(addBtn), ...Object.entries(EXTRA_NAMES).filter(([id]) => !S.bar.includes(id)).map(addBtn));
      drawPri();
    }
    const appSel = el("select"), sc = field("text", "Shortcut name", "Shortcut name"), addSc = () => { const n = sc.value.trim(); if (n) { add("sc:" + n); sc.value = ""; } };
    appSel.setAttribute("aria-label", "App to add"); appSel.append(el("option", "", "Pick an app…")); appSel.addEventListener("change", () => { if (appSel.value) add("app:" + appSel.value); appSel.selectedIndex = 0; }); onEnter(sc, addSc);
    for (const x of ctxData.apps || []) { appNames[x.id] = x.name; if (x.id !== "com.apple.systemuiserver") { const o = el("option", "", x.name); o.value = x.id; appSel.append(o); } }
    redraw();
    const menuBox = el("div", "mods"); MENU_NAMES.forEach(([id, label]) => menuBox.append(checkLabel(label, !(S.menu_hide || []).includes(id), (on) => { S.menu_hide = (S.menu_hide || []).filter((x) => x !== id); if (!on) S.menu_hide.push(id); save(); })));
    const keep = onoff(S, "bar_overflow"), displays = el("div");
    // macOS mirrors one menu bar item on every display; Top Frame shows the item list of the display that hosts the menu bar.
    live(displays, "displays", (r) => {
      if (!ok(r)) { displays.replaceChildren(note(errText(r), true)); return; }
      displays.replaceChildren(...r.map((d) => { const sw = checkbox("sw", d.custom); sw.addEventListener("change", () => { S.bar_displays ||= {}; if (sw.checked) S.bar_displays[d.name] = ["cpu", "mem", "clock"]; else delete S.bar_displays[d.name]; save(); }); return row(`Fewer items on ${d.name}`, "Only CPU, memory and the clock while the menu bar is on this display", sw); }));
    });
    const only = toggle(() => S.bar_text_only, (v) => { S.bar_text_only = v; redraw(); }), labels = toggle(() => S.bar_labels, (v) => { S.bar_labels = v; redraw(); }); only._settingPath = ["bar_text_only"]; labels._settingPath = ["bar_labels"];
    return [
      group("Shown now", preview, list, note("The top of the list is the furthest left. Click an item to change its style.")),
      group("Add to the menu bar", addBox, more("More items", rare, row("App", "Its icon; a click opens the app", appSel), row("Shortcut", "Runs a shortcut from the Shortcuts app", wrapEl("pill", sc, btn("Add", addSc))), row("Separator", "A thin line; ⌘-drag it anywhere", btn("Add", () => { let n = 1; while (S.bar.includes("sep:" + n)) n++; add("sep:" + n); })))),
      group("Look",
        row("Show labels", "A small CPU or MEM above the value", labels), row("Numbers only", "No graphs, bars or rings", only),
        row("Colour a reading that needs attention", "Amber or red when it passes the limit under Alerts", onoff(S, "bar_thresholds")), row("Items", null, choose([["items", "One item each"], ["single", "All in one item"]], S, "bar_mode", "items")), spacingRow(),
        more("More options", row("Separator strength", null, amount(S, "sep_opacity", 10, 100, "%")), colRow("Right-click menu", "What the menu lists", menuBox))),
      group("Updates", kw(row("Update every", "Longer intervals use less energy", choose(SPEEDS, S, "bar_interval_s")), "refresh interval speed"), row("On battery, update every", null, choose([[0, "Same as above"], [10, "10 s"], [30, "30 s"], [60, "1 min"]], S, "battery_interval_s", 0)),
        more("More options", row("Read Bluetooth batteries every", null, amount(S, "bt_interval_s", 15, 3600, "s")), row("Read the sound output every", null, amount(S, "audio_interval_s", 1, 3600, "s")))),
      group("When the menu bar is full", row("An item is missing?", "macOS asks you to allow each app under System Settings › Menu Bar. A full menu bar also hides items: show fewer.", btn("Open Menu Bar settings", () => call("open_menubar_settings"))),
        row("Choose what stays visible", "macOS drops the last ones on this list first", keep), ...under(keep, pri), displays),
    ];
  }
  const BAR_FIRST = ["cpu", "mem", "net", "ping", "batt", "disk", "temp", "gpu", "wifi", "clock", "date", "weather", "timer", "awake"];

  // ---- Settings › Hide icons
  function hideGroups() {
    const { hide, apps } = ctxData, H = S.hide; let redrawLanes = () => {};
    // Folders are drawn only in the macOS menu bar; elsewhere the editor would save folders nothing shows.
    const folderEditor = ctxData.platform?.native === false ? null : window.TopFrameLayouts?.editor(S, apps || [], save, () => redrawLanes()), folders = folderEditor ? [group("Folders and saved layouts", folderEditor)] : [];
    if (!ok(hide)) return [group(null, note("Could not read whether icons can be hidden: " + errText(hide), true)), ...folders];
    if (!hide.supported) return [group(null, row("Needs macOS 27 or later", "Older versions of macOS have no way to hide another app's menu bar icon.", null)), ...folders];
    const main = onoff(H, "enabled"), rest = choose([["true", "Shown"], ["false", "Hidden"]], H, "show_new"); rest.value = String(H.show_new !== false);
    rest.addEventListener("change", () => { H.show_new = rest.value !== "false"; redrawLanes(); });
    const mode = (m, label) => btn(label, async () => { const r = await call("hide_mode", { mode: m }); if (!done(r)) flash(errText(r)); });
    const out = [group(null, row("Hide menu bar icons", "Apps you put under Hidden disappear from the menu bar until you show them again.", main), ...under(main, row("Now", null, wrapEl("pill", mode("hidden", "Hide"), mode("revealed", "Show hidden"), mode("all", "Show all")))))];
    if (apps) {
      // Drag an app to another section, use its arrow, or ← → on a focused one.
      const LANES = [["visible", "Shown", "Always in the menu bar"], ["hidden", "Hidden", "Back with a click on the chevron"], ["always", "Always hidden", "Only back with Show all"]], lanes = el("div", "lanes"), find = field("search", "Filter apps", "Filter apps"); find.className = "lane-find";
      // Sorted apps that are not running stay in the list (dimmed), so a quit app can still be moved or removed.
      const laneApps = () => { const on = new Set(apps.map((a) => a.id)); return [...apps, ...[...new Set([...H.visible, ...(H.hidden || []), ...H.always_hidden])].filter((id) => !on.has(id)).map((id) => ({ id, name: id.split(".").pop(), off: true }))]; };
      const forget = (id) => { for (const k of ["visible", "always_hidden", "hidden"]) H[k] = (H[k] || []).filter((x) => x !== id); save(); draw(); };
      const draw = () => lanes.replaceChildren(...LANES.map(([id, title, sub], li) => {
        const lane = el("div", "lane"), box = el("div", "lane-box"), hd = wrapEl("lane-hd", el("b", "", title), el("small", "", sub)), move = (app, to) => { moveApp(H, app, to); save(); draw(); }, q = find.value.trim().toLowerCase(); lane.append(hd, box);
        laneApps().filter((a) => !(S.layouts?.folders || []).some((f) => f.apps.includes(a.id)) && SECTION_OF(H, a.id) === id && (!q || a.name.toLowerCase().includes(q) || a.id.toLowerCase().includes(q))).forEach((a) => {
          const chip = el("div", a.off ? "achip off" : "achip"), [nextId, nextName] = LANES[(li + 1) % 3], next = btn("›", () => move(a.id, nextId), "mini amove"), tile = el("span", "atile"), ic = appIcon(a);
          chip.draggable = true; chip.tabIndex = 0; chip.title = a.off ? `${a.id} (not running)` : a.name; chip.setAttribute("role", "group"); chip.setAttribute("aria-label", `${a.name}, ${title}. Left and right arrow keys move it.`);
          next.title = "Move to " + nextName; next.setAttribute("aria-label", `Move ${a.name} to ${nextName}`); tile.append(ic); if (ic.classList.contains("none")) tile.append(el("em", "", (a.name || "?").trim().charAt(0).toUpperCase()));
          chip.append(tile, el("span", "grow", a.name), next);
          if (a.off) { const x = btn("×", () => forget(a.id), "mini aforget"); x.title = "Remove from the list"; x.setAttribute("aria-label", `Remove ${a.name} from the list`); chip.append(x); }
          chip.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/plain", a.id); e.dataTransfer.effectAllowed = "move"; chip.classList.add("drag"); });
          chip.addEventListener("dragend", () => chip.classList.remove("drag"));
          chip.addEventListener("keydown", (e) => { if (e.target === chip && (e.key === "ArrowRight" || e.key === "ArrowLeft")) { e.preventDefault(); move(a.id, LANES[(li + (e.key === "ArrowRight" ? 1 : 2)) % 3][0]); [...$$(".achip", lanes)].find((n) => n._id === a.id)?.focus(); } });
          chip._id = a.id; box.append(chip);
        });
        if (!box.children.length) box.append(el("span", "lane-empty", q ? "No match" : "Drag apps here"));
        lane.addEventListener("dragover", (e) => { e.preventDefault(); lane.classList.add("over"); });
        lane.addEventListener("dragleave", (e) => { if (!lane.contains(e.relatedTarget)) lane.classList.remove("over"); });
        lane.addEventListener("drop", (e) => { e.preventDefault(); lane.classList.remove("over"); const app = e.dataTransfer.getData("text/plain"); if (app && SECTION_OF(H, app) !== id) move(app, id); });
        return lane;
      }));
      redrawLanes = draw; find.addEventListener("input", draw); draw();
      const r = colRow("Drag an app to where it belongs", null, ...(laneApps().length > 8 ? [find] : []), lanes);
      out.push(group("Apps", r, row("Apps you have not placed", "New apps too", rest)));
    }
    // The clock, Control Center and macOS's other items get the same three sections (#657).
    H.system_always_hidden ||= [];
    const sysAt = (id) => (H.system_items.includes(id) ? "visible" : H.system_always_hidden.includes(id) ? "always" : "hidden");
    out.push(group("macOS items", ...SYS.map(([id, label]) => {
      const r = row(label, null, select([["visible", "Shown"], ["hidden", "Hidden"], ["always", "Always hidden"]], () => sysAt(id), (to) => {
        H.system_items = H.system_items.filter((x) => x !== id); H.system_always_hidden = H.system_always_hidden.filter((x) => x !== id);
        if (to === "visible") H.system_items.push(id); else if (to === "always") H.system_always_hidden.push(id);
      })); r.classList.add("sysrow"); r.prepend(tpl(`<span class="sysico">${icon(SYS_ICON[id])}</span>`)); return r;
    })));
    // macOS only tells apps with Input Monitoring about the mouse in the menu bar; without it these silently do nothing (#114).
    const im = hide.input_monitoring === false ? wrapEl("perm-hint", note("Hover, middle click and clicking elsewhere need Input Monitoring."), btn("Allow", async () => { const r = await call("request_input_monitoring"); flash(!done(r) ? errText(r) : r && r.input_monitoring ? "Input Monitoring allowed" : "Turn on Top Frame under Privacy & Security › Input Monitoring"); }, "primary")) : null;
    const steps = (vals, v, text) => [...new Set([...vals, v])].filter((x) => x != null).sort((a, b) => a - b).map((x) => [x, text(x)]), chevron = onoff(H, "chevron"), hover = onoff(H, "hover");
    out.push(group("Showing hidden icons", im,
      row("Chevron in the menu bar", "Click it to show or hide, double-click it to show all", chevron), ...under(chevron, row("Chevron style", null, choose([["chevron", "Chevrons"], ["arrow", "Arrow"], ["dots", "Dots"], ["eye", "Eye"], ["line", "Line"], ["circle", "Circle"], ["grid", "Grid"], ["panel", "Panel"], ["twodots", "Two dots"]], H, "chevron_style"))),
      row("When the pointer rests in the menu bar", "In its right part", hover), ...under(hover, row("Wait before showing", null, choose(steps([100, 200, 300, 500, 800, 1200, 2000], H.hover_delay_ms, (v) => (v < 1000 ? v + " ms" : v / 1000 + " s")), H, "hover_delay_ms")), row("Width that reacts", "From the right end", choose(steps([25, 45, 65], H.hover_width, (v) => v + "%"), H, "hover_width"))),
      row("Middle click in the menu bar", null, onoff(H, "middle_click")),
      row("Hide again after", "Show all stays until you hide", choose([[0, "Never"], [1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"], [60, "1 min"]], H, "auto_rehide_s")),
      row("Hide again when I click elsewhere", null, onoff(H, "click_away")),
      more("More options", row("Click on empty menu bar space", "Shows or hides", onoff(H, "empty_click")), row("Right-click on empty menu bar space", null, onoff(H, "empty_right_click")), row("Middle click shows always hidden apps too", null, onoff(H, "middle_click_all")),
        apps ? colRow("Stay visible in Meeting mode", "Meeting mode hides everything but the clock and Top Frame", listEditor(H, "meeting_visible", "Stay visible in Meeting mode", { ph: "App id, like us.zoom.xos", show: (id) => (apps.find((a) => a.id === id) || {}).name || id, check: (v) => (/^[A-Za-z0-9._-]+$/.test(v) ? "" : "Pick an app from the list, or type its id."), suggest: () => apps.map((a) => a.id) })) : null)),
      note("Experimental: macOS 27 hides icons for Top Frame. A newly opened app's icon can blink, and always hidden ones can flash. Keyboard shortcuts are under Shortcuts."), ...folders);
    return out;
  }

  // ---- Settings › Dashboard
  function dashboardGroups() {
    const I = S.insights, ins = onoff(I, "enabled"), wx = S.weather, air = onoff(wx, "air_quality"), zones = () => (Intl.supportedValuesOf ? Intl.supportedValuesOf("timeZone") : []);
    // Mirrors weather::valid_location: empty, latitude and longitude, or a name of letters, digits and , . - ' ’ (64 at most). The tray would silently clear anything else.
    const placeOk = (v) => { if (!v) return true; const m = /^\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*$/.exec(v); return m ? Math.abs(m[1]) <= 90 && Math.abs(m[2]) <= 180 : v.length <= 64 && /^[\p{L}\p{N} .,'\-’]+$/u.test(v); };
    const place = field("text", "Weather place", "Berlin", wx.location || ""), placeMsg = el("small", "msg err"); place._settingPath = settingPath(wx, "location");
    place.addEventListener("change", () => { const v = place.value.trim(), good = placeOk(v); placeMsg.textContent = good ? "" : v.length > 64 ? "At most 64 characters." : "Use a city name, or coordinates like 52.52, 13.41."; if (good) { wx.location = v; save(); } else place.value = wx.location || ""; });
    const zoneBad = (z) => { try { new Intl.DateTimeFormat("en", { timeZone: z }); return ""; } catch (_) { return "Pick a city from the list, like Europe/Berlin."; } };
    const part = (k, t, sub) => row(t, sub, onoff(I, k));
    return [
      group("Overview", note("Choose and arrange the modules on the Overview itself: click Customize there, or drag a module.")),
      group("Units", row("Temperature", null, prefSelect([["c", "Celsius"], ["f", "Fahrenheit"]], "temp", "c")), row("Network speed", null, prefSelect([["bytes", "Bytes (MB/s)"], ["bits", "Bits (Mbit/s)"]], "units", "bytes"))),
      group("Weather", row("Place", "Empty turns the weather off. It comes from Open-Meteo, which then sees this place", wrapEl("field-col", place, placeMsg)), row("Temperature in the weather", null, choose([["C", "Celsius"], ["F", "Fahrenheit"]], wx, "unit", "C")), row("Air quality", "The U.S. index, in a second request", air), more("More options", row("Refresh the weather every", null, amount(wx, "refresh_min", 5, 120, "min")), row("Refresh the air quality every", null, amount(wx, "air_refresh_min", 5, 120, "min")))),
      group("World clocks", colRow("Cities", "The first one is also the Clock in the menu bar", listEditor(S, "clocks", "Cities", { ph: "Europe/Berlin", show: cityOf, check: zoneBad, suggest: zones }))),
      group("System insights", row("System insights", "Adds disk forecast, SSD health, heat, memory growth, crashes and open ports to the Tools tab", ins), ...under(ins, more("Choose what it checks",
        part("disk_forecast", "When the disk is full"), part("smart", "SSD health"), part("thermal_history", "Heat"), part("memory_leaks", "Apps whose memory keeps growing"), part("crash_digest", "Recent crashes"), part("ports", "Open ports"),
        row("Disk forecast looks back", null, amount(I, "forecast_days", 7, 365, "days")), row("Crashes look back", null, amount(I, "crash_days", 1, 90, "days")), row("Watch the memory of apps above", null, amount(I, "leak_floor_mb", 50, 64000, "MB"))))),
      group("Other", row("Time Machine is late after", "Marks the module when the last backup is older. 0 never does", amount(S.timemachine, "stale_hours", 0, 8760, "hours")),
        row("Keep the dashboard ready after closing", "It then opens at once. Off uses the least memory", choose([[0, "Off"], [5, "5 s"], [15, "15 s"], [30, "30 s"], [60, "1 min"]], S, "ui_keep_s"))),
    ];
  }

  // ---- Settings › Appearance and Shortcuts
  const ACCENTS = ["#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#ff453a", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff"];
  function appearanceGroups() {
    // Like prefSelect, but applies at once (and skips the settings save: these live in web storage).
    const look = (opts, k, d) => { const s = el("select"); opts.forEach(([v, l]) => { const o = el("option", "", l); o.value = v; s.append(o); }); s.value = pref(k, d); s._prefKey = k; s._prefDefault = d; s.addEventListener("change", () => { setPref(k, s.value); applyTheme(); flash("Saved"); }); return s; };
    const gal = el("div", "themes"), moreBox = el("div", "themes themes-more");
    let themeDlg = null;
    // One theme card. `redraw` repaints the grid and, while it is open, the More themes sheet.
    const themeCard = (t) => {
      const b = tpl(`<button class="theme-card"><div class="sw4"><i></i><i></i><i></i></div><div class="dots"><b></b><b></b><b></b></div><span></span><small></small></button>`);
      const [pa, ba, ac, c1, c2, c3] = t.c, sw = $(".sw4", b), i = $$("i", b), d = $$("b", b);
      sw.style.background = pa; i[0].style.background = ba; i[1].style.background = ac; i[2].style.background = c1;
      [c1, c2, c3].forEach((c, k) => (d[k].style.background = c));
      $("span", b).textContent = t.name; $("small", b).textContent = t.scheme === "auto" ? "Light and dark" : t.scheme === "dark" ? "Dark" : "Light";
      const on = t.id === pref("theme", "system");
      b.classList.toggle("on", on); b.setAttribute("aria-pressed", on);
      b.dataset.theme = t.id;
      b.addEventListener("click", () => { setPref("theme", t.id); applyTheme(); redraw(); flash("Theme: " + t.name); });
      return b;
    };
    /** The grid shows the featured fifteen, plus whatever theme is in use right now. */
    const drawGal = () => {
      const cur = pref("theme", "system");
      gal.replaceChildren(...THEMES.filter((t) => FEATURED_THEMES.includes(t.id) || t.id === cur).map(themeCard));
    };
    const drawMore = () => moreBox.replaceChildren(...THEMES.filter((t) => !FEATURED_THEMES.includes(t.id)).map(themeCard));
    const redraw = () => { drawGal(); if (themeDlg && !themeDlg.hidden) drawMore(); };
    drawGal();
    const restCount = THEMES.filter((t) => !FEATURED_THEMES.includes(t.id)).length;
    const moreBtn = btn(`More themes (${restCount})`, () => openMore(), "mini");
    // The rest of the themes, in a sheet over the window: Escape, the backdrop or Close puts it away.
    function openMore() {
      if (!themeDlg) {
        themeDlg = el("div", "theme-dlg"); themeDlg.hidden = true;
        const box = el("div", "theme-dlg-p");
        box.setAttribute("role", "dialog"); box.setAttribute("aria-modal", "true"); box.setAttribute("aria-labelledby", "theme-more-t");
        const head = el("div", "rowhead"), h = el("b", "", "More themes");
        h.id = "theme-more-t";
        const closeBtn = btn("Close", () => closeMore(), "link"); closeBtn.setAttribute("aria-label", "Close more themes");
        head.append(h, el("span", "grow"), closeBtn);
        box.append(head, el("div", "sub", "Click one to use it."), moreBox);
        themeDlg.append(box);
        themeDlg.addEventListener("pointerdown", (e) => { if (e.target === themeDlg) closeMore(); });
        // Clicking a card redraws the sheet and drops focus to the body, so Escape is heard on the
        // document (capture, so nothing else claims it first) rather than on the sheet.
        document.addEventListener("keydown", (e) => { if (themeDlg.hidden || e.key !== "Escape") return; e.preventDefault(); e.stopPropagation(); closeMore(); }, true);
        document.body.append(themeDlg);
      }
      drawMore(); themeDlg.hidden = false;
      const f = $("button.theme-card", moreBox) || $("button", themeDlg);
      if (f) { try { f.focus({ preventScroll: true }); } catch (_) { /* gone */ } }
    }
    const closeMore = () => { if (!themeDlg || themeDlg.hidden) return; themeDlg.hidden = true; try { moreBtn.focus({ preventScroll: true }); } catch (_) { /* gone */ } };
    const galRow = wrapEl("", gal, wrapEl("pill", moreBtn));
    const pick = el("input"), sw = el("div", "swatches");
    pick.type = "color"; pick.title = "Any colour"; pick.setAttribute("aria-label", "Pick any accent colour");
    const drawSw = () => {
      const a = pref("accent", ""); pick.value = a || "#0a84ff";
      sw.replaceChildren(...["", ...ACCENTS].map((c) => {
        const b = el("button", c ? "" : "auto"); b.style.setProperty("--c", c || "transparent"); b.title = c ? c : "The theme's own accent"; b.setAttribute("aria-label", c ? "Accent " + c : "Theme accent");
        b.classList.toggle("on", a === c); b.setAttribute("aria-pressed", String(a === c)); b.addEventListener("click", () => { setPref("accent", c); applyTheme(); drawSw(); flash("Saved"); }); return b;
      }), pick);
    };
    pick.addEventListener("input", () => { setPref("accent", pick.value); applyTheme(); });
    pick.addEventListener("change", () => { drawSw(); flash("Saved"); });
    drawSw();
    const ta = el("textarea"), msg = el("div", "msg"), bar2 = el("div", "pill"); ta.setAttribute("aria-label", "Own colours");
    ta.rows = 6; ta.placeholder = '{ "--accent": "#ff6b6b", "--panel": "#1b1b1f" }'; ta.value = pref("customtheme", "");
    bar2.append(
      btn("Export colours", async () => { const cs = getComputedStyle(document.documentElement); ta.value = JSON.stringify(Object.fromEntries(THEME_VARS.map((v) => [v, cs.getPropertyValue(v).trim()])), null, 2); msg.className = "msg"; msg.textContent = (await copyText(ta.value)) ? "Copied. Edit the colours, then Apply." : "Edit the colours, then Apply."; }),
      btn("Apply", () => {
        let o; try { o = JSON.parse(ta.value || "{}"); } catch (_) { msg.className = "msg err"; msg.textContent = "Not valid JSON"; return; }
        const v = cleanVars(o); setPref("customtheme", Object.keys(v).length ? JSON.stringify(v) : ""); applyTheme();
        msg.className = "msg"; msg.textContent = `${Object.keys(v).length} colour${Object.keys(v).length === 1 ? "" : "s"} applied on top of the theme`;
      }, "primary"),
      btn("Clear", () => { setPref("customtheme", ""); ta.value = ""; applyTheme(); msg.className = "msg"; msg.textContent = "Back to the theme's colours"; }));
    const gallery = el("div"), browse = btn("Browse themes", async () => {
      gallery.replaceChildren(note("Loading…"));
      const result = await call("plugin_gallery"), themes = ok(result) && Array.isArray(result.themes) ? result.themes : [];
      gallery.replaceChildren(...(!ok(result) ? [note(errText(result), true)] : !themes.length ? [note("No more themes right now.")] : themes.map((theme) => row(theme.name || theme.id, null, btn("Install", async () => {
        const installed = await call("theme_install", { source: theme.id }); if (!ok(installed)) { flash(errText(installed)); return; }
        applyInstalledTheme(installed.theme_install || installed); drawGal(); flash("Theme installed");
      }, "mini")))));
    });
    const flag = (k, title, sub, on) => { const i = checkbox("sw", pref(k, "") === "on"); i._prefKey = k; i._prefDefault = ""; i.addEventListener("change", () => { setPref(k, i.checked ? "on" : ""); applyTheme(); flash(i.checked ? on : "Saved"); }); return row(title, sub, i); };
    const time = (k, d, label) => { const i = field("time", label, "", pref(k, d)); i._prefKey = k; i._prefDefault = d; i.addEventListener("change", () => { if (!i.value) { i.value = pref(k, d); return; } setPref(k, i.value); applyTheme(); flash("Saved"); }); return i; };
    const light = look([["auto", "Follow the Mac"], ["light", "Light"], ["dark", "Dark"], ["schedule", "Dark at night"]], "appearance", "auto"), night = row("Dark", null, wrapEl("pill", time("schedule-dark", "20:00", "Dark from"), el("span", "sub", "to"), time("schedule-light", "07:00", "Light from"))), paintNight = () => { night.hidden = pref("appearance", "auto") !== "schedule"; }; light.addEventListener("change", paintNight); paintNight();
    const motion = segmented("Animation", [["off", "Off"], ["snappy", "Quick"], ["expressive", "Lively"]], pref("animation", "snappy"), (v) => { setPref("animation", v); applyMotion(); flash("Saved"); }); motion._prefKey = "animation"; motion._prefDefault = "snappy";
    return [
      group("Look", kw(row("Light or dark", "Themes that are always light or always dark ignore this", light), "dark mode night"), night, row("Accent colour", null, sw), kw(row("Text size", null, look([["90", "Smaller"], ["100", "Normal"], ["110", "Larger"], ["125", "125%"], ["150", "150%"], ["200", "200%"]], "textsize", "100")), "font size zoom bigger"), row("Spacing", null, look([["", "Comfortable"], ["compact", "Compact"]], "density", "")), row("Animation", null, motion)),
      group("Theme", galRow, note("For the dashboard and this window. The menu bar keeps the look of macOS."),
        more("More options", kw(row("Theme gallery", "Checked colour schemes to download", browse), "install"), gallery, row("Theme during a Focus", "While a Focus such as Do Not Disturb is on", look([["", "No change"], ...THEMES.map((t) => [t.id, t.name])], "focus-theme", "")), flag("lights", "Christmas lights", "A string of bulbs across the top", "Lights on"), flag("snow", "Snow", null, "Snow on"), colRow("Own colours", "The theme's colour variables as JSON, on top of the theme", ta, bar2, msg))),
    ];
  }

  // The key combination an action uses now: the user's choice, else its default ("" = off).
  const hotkeyNow = (h) => (h.id in S.hotkeys ? S.hotkeys[h.id] : h.default);
  /** Which actions share a key combination: id → the ids it clashes with (off ones never clash). */
  function hotkeyClashes(list) {
    const byKeys = new Map();
    for (const { id, keys } of list) if (keys) byKeys.set(keys, [...(byKeys.get(keys) || []), id]);
    const out = {};
    for (const ids of byKeys.values()) if (ids.length > 1) for (const id of ids) out[id] = ids.filter((x) => x !== id);
    return out;
  }
  window.__hotkeyClashes = hotkeyClashes; // for the UI self-test
  function keyGroups() {
    S.hotkeys = S.hotkeys || {};
    const recs = []; // every row's redraw, so one change updates the warnings everywhere
    const redrawKeys = () => { const clashes = hotkeyClashes(ctxData.hotkeys.map((h) => ({ id: h.id, keys: hotkeyNow(h) }))); recs.forEach((r) => r(clashes)); };
    const rows = ctxData.hotkeys.map((h) => {
      const b = el("button", "keyrec"), cur = () => hotkeyNow(h);
      const conflict = el("div", "msg err"), dupes = el("div", "msg err");
      // The button shows only the keys, so its name carries the action too.
      const draw = (clashes) => {
        b.textContent = accelText(cur()); b.setAttribute("aria-label", `${h.what} shortcut: ${b.textContent}`); b.classList.remove("rec");
        const also = ctxData.hotkeys.filter((o) => clashes ? clashes[h.id]?.includes(o.id) : false).map((o) => o.what);
        dupes.textContent = also.length ? `Also used by ${also.join(", ")}. Only one of them works.` : "";
      };
      recs.push(draw);
      const stop = () => { document.removeEventListener("keydown", onKey, true); redrawKeys(); };
      // A combination another action holds is not taken: the user decides whether that action loses it.
      const offer = (keys, owner) => {
        conflict.replaceChildren(el("span", "", `${accelText(keys)} is already used by ${owner.what}.`),
          btn(`Clear ${owner.what}`, () => { S.hotkeys[owner.id] = ""; S.hotkeys[h.id] = keys; conflict.replaceChildren(); save(); redrawKeys(); }, "mini"),
          btn("Cancel", () => { conflict.replaceChildren(); redrawKeys(); }, "mini"));
      };
      const onKey = (e) => {
        if (e.key === "Tab") { stop(); return; } // not bound: leave focus alone so keyboard users can move on; the old shortcut stays
        e.preventDefault(); e.stopPropagation();
        if (e.key === "Escape") { stop(); return; }
        if (e.key === "Backspace" || e.key === "Delete") { S.hotkeys[h.id] = ""; conflict.replaceChildren(); save(); stop(); return; }
        if (!bindable(e.code)) return; // a modifier on its own: keep listening
        const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Cmd"].filter(Boolean);
        if (!mods.length) { b.textContent = "Add ⌘, ⌥ or ⌃"; return; }
        const keys = [...mods, e.code].join("+");
        conflict.replaceChildren();
        const owner = ctxData.hotkeys.find((o) => o.id !== h.id && hotkeyNow(o) === keys);
        stop();
        if (owner) { offer(keys, owner); return; }
        S.hotkeys[h.id] = keys; save(); redrawKeys();
      };
      b.addEventListener("click", () => { if (b.classList.contains("rec")) { stop(); return; } b.classList.add("rec"); b.textContent = "Type the keys, Esc to cancel"; b.setAttribute("aria-label", `Recording shortcut for ${h.what}. Press keys, or Escape to cancel.`); document.addEventListener("keydown", onKey, true); });
      b.addEventListener("blur", () => { if (b.classList.contains("rec")) stop(); });
      draw(null);
      const ctl = el("div", "field-col");
      ctl.append(wrapEl("pill", b, btn("Default", () => { delete S.hotkeys[h.id]; conflict.replaceChildren(); save(); redrawKeys(); }, "mini")), conflict, dupes);
      return row(h.what, null, ctl);
    });
    redrawKeys();
    const keys = el("div", "keys");
    SHORTCUTS.forEach(([k, t, scope]) => keys.append(el("kbd", "", k), el("span", "", scope ? `${t} (${scope})` : t)));
    return [
      group("In any app", note("Click a shortcut, then press the new keys. Delete switches it off, Esc keeps the old one."), ...rows),
      group("In the dashboard", keys),
    ];
  }

  // ---- Settings › Keep awake
  /** Checkboxes for the connected Bluetooth devices, plus any picked device that is away now, so it can be unticked. */
  function btDevicePicker(A) {
    const box = el("div", "mods"), picked = () => A.bluetooth_devices || [];
    const paint = (connected) => { const names = [...new Set([...connected, ...picked()])]; box.replaceChildren(...(names.length ? names.map((n) => checkLabel(n, picked().includes(n), (on) => { A.bluetooth_devices = picked().filter((x) => x !== n); if (on) A.bluetooth_devices.push(n); save(); })) : [el("span", "sub", "No Bluetooth devices connected")])); };
    paint([]); live(box, "bluetooth_names", (r) => paint(ok(r) && Array.isArray(r.names) ? r.names : [])); return box;
  }
  const dayChips = (days, set) => { const box = el("div", "daychips"); ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].forEach((n, i) => { const l = checkLabel(n, days.includes(i), (on) => { l.classList.toggle("on", on); set(i, on); }); l.classList.toggle("on", days.includes(i)); box.append(l); }); return box; };
  function awakeGroups() {
    const A = S.awake, PB = S.powerbank, list = (k, label, opts) => listEditor(A, k, label, opts);
    // Call and audio triggers need readers only macOS has: greyed out elsewhere, not offered as working.
    const avOff = ctxData.platform != null && ctxData.platform.call_audio_triggers === false, avRow = (title, sub, k) => { const c = onoff(A, k); c.disabled = avOff; return row(title, avOff ? "Not available on this platform yet" : sub, c); };
    // Staying awake with the lid closed goes through the power helper: the first time asks for the password once.
    const lidToggle = (agents) => {
      const i = checkbox("sw", agents ? A.agent_lid : A.lid);
      i.addEventListener("change", async () => {
        const on = i.checked; if (on && !(await askLidHelper())) { i.checked = false; return; }
        i.disabled = true; if (on) flash("Asking for your password once…");
        const r = await call("awake_lid_set", { on, agents }); i.disabled = false; i.checked = ok(r) ? r : !on;
        if (ok(r)) { A[agents ? "agent_lid" : "lid"] = r; flash("Saved"); } else flash(errText(r));
      });
      return i;
    };
    A.schedule_days ||= [];
    const sched = onoff(A, "schedule"), agents = onoff(A, "agents"), pb = checkbox("sw", !!(lastDash && lastDash.powerbank));
    pb.addEventListener("change", async () => { const on = pb.checked; pb.disabled = true; const r = await call("powerbank_set", { on }); pb.disabled = false; pb.checked = ok(r) ? r : !on; flash(ok(r) ? `Power bank mode ${r ? "on" : "off"}` : errText(r)); });
    live(pb, "powerbank_get", (r) => { if (ok(r)) pb.checked = !!r; });
    return [
      group("When you start it", note("Start it from the dashboard, the right-click menu or with a shortcut."),
        kw(row("How long", "When you do not pick a time", choose([[0, "Until I stop it"], [30, "30 minutes"], [60, "1 hour"], [120, "2 hours"], [240, "4 hours"], [480, "8 hours"]], A, "default_minutes", 0)), "default session length duration"),
        row("Keep the display on", "Off lets the screen sleep while the Mac stays awake", onoff(A, "display")), row("Also with the lid closed", "Asks for your password once, to install the power helper", lidToggle(false)),
        limitRow("Stop on low battery", "Only while on battery", A, "low_battery", 15, "%", 1, 90), row("When the time is up", null, choose([["none", "Do nothing"], ["display", "Turn the display off"], ["sleep", "Sleep"]], A, "end_action", "none")),
        more("More options", row("Start when Top Frame starts", null, onoff(A, "start_at_launch")), row("Tell me when it starts or stops", null, onoff(A, "notify")), row("Add time adds", null, amount(A, "extend_minutes", 1, 480, "min")), limitRow("Stop when the CPU is hotter than", "Protects a closed Mac in a bag", A, "max_temp_c", 90, "°C", 50, 110))),
      group("Start by itself", note("Stays awake while any of these is true, and stops when none is. Stopping it by hand pauses them until they are over."),
        colRow("While these apps run", null, list("apps", "While these apps run", { ph: "App name", suggest: runningNames })), row("On the power adapter", null, onoff(A, "on_power")), row("With an external display", null, onoff(A, "external_display")),
        avRow("During calls", "While the camera or the microphone is in use", "calls"), avRow("While sound plays", null, "audio"), avRow("While an app fills the screen", "A film or a presentation", "fullscreen"),
        row("On a schedule", null, sched), ...under(sched, colRow("Days and hours", "A time past midnight works", dayChips(A.schedule_days, (i, on) => { A.schedule_days = A.schedule_days.filter((x) => x !== i); if (on) A.schedule_days.push(i); A.schedule_days.sort(); save(); }), wrapEl("pill", timeOf(A, "schedule_from", "From"), el("span", "sub", "to"), timeOf(A, "schedule_to", "To")))),
        more("More options", colRow("On these Wi-Fi networks", "Needs access to the Wi-Fi name (Location); where you are is never read", list("wifi", "On these Wi-Fi networks", { ph: "Network name", suggest: () => [lastDash?.snap?.wifi?.ssid].filter(Boolean) })), colRow("While a Bluetooth device is connected", "Stops a minute after the last one leaves", btDevicePicker(A)),
          row("During a Time Machine backup", null, onoff(A, "backup")), row("While the timer runs", null, onoff(A, "timer")), limitRow("While the network is busy", "Faster than this, up or down", A, "net_kbps", 500, "KB/s", 1, 1000000), limitRow("While the CPU is busy", "Above this load", A, "cpu_above", 50, "%", 1, 100), limitRow("While the battery has enough charge", "At or above this level", A, "battery_above", 50, "%", 1, 100))),
      group("AI coding assistants", kw(row("While one is working", "Claude Code, Codex, Gemini CLI, OpenCode and others in a terminal. The screen may sleep", agents), "agent agents"), ...under(agents,
        row("Working ends after", "Without terminal output or CPU use", choose([[1, "1 minute"], [2, "2 minutes"], [5, "5 minutes"], [10, "10 minutes"], [30, "30 minutes"]], A, "agent_idle_min", 2)), row("Then", "Only when nothing else keeps the Mac awake", choose([["none", "Just tell me"], ["display", "Turn the display off"], ["sleep", "Sleep"]], A, "agent_end_action", "none")),
        row("Also with the lid closed", "Asks for your password once, to install the power helper", lidToggle(true)), more("More options", colRow("Commands", "Exactly as they are written in the terminal", list("agent_names", "Commands", { ph: "claude" }))))),
      group("Power bank mode", row("Power bank mode", "Charge a phone from the closed Mac in a bag: it stays awake, does as little as it can, and stops before it runs empty or gets hot", pb),
        limitRow("Stop at this battery level", null, PB, "min_battery", 15, "%", 1, 90), limitRow("Stop when the CPU is hotter than", "A closed bag has no air to cool the Mac", PB, "max_temp_c", 85, "°C", 50, 110),
        more("More options", row("Let the screen sleep", null, onoff(PB, "screen_off")), row("Pause checks while it is on", "No ping, app or process reads; only the battery and the temperature", onoff(PB, "slow_updates")), row("Low Power Mode while it is on", "Needs the power helper", onoff(PB, "low_power")), row("Tell me when it starts or stops", null, onoff(PB, "notify")))),
    ];
  }

  // ---- Settings › Shut down
  const LID_ACTIONS = [["poweroff", "Shut down"], ["reboot", "Restart"], ["hard", "Shut down at once"], ["hard-restart", "Restart at once"], ["nuke", "Cut the power"]];
  const LID_RISK = { hard: "Apps cannot save: unsaved work is lost.", "hard-restart": "Apps cannot save: unsaved work is lost.", nuke: "The disk is not written first. Files can be lost or damaged." };
  const logRows = (l) => (l || []).map((x) => { const i = x.indexOf("  "); return liRow(x.slice(i + 2), x.slice(0, i)); });
  function lidGroups() {
    const L = S.lid, C = S.schedule, risk = el("div", "msg err"), action = choose(LID_ACTIONS, L, "action");
    /** The live line, its buttons and the log of one of the two features. */
    const status = (cmd, text, buttons, key) => {
      const info = el("div", "msg"), ctl = el("div", "pill"), log = el("div", "list"), draw = (v) => { say(info, v, ok(v) ? text(v) : ""); if (ok(v)) { swap(ctl, key(v), () => buttons(v, async (c, args) => draw(await call(c, args || {})))); swap(log, (v.log || []).join("\n"), () => logRows(v.log)); } };
      live(info, cmd, draw, 1000); return { info, ctl, log };
    };
    const lid = status("lid_status", lidText, lidButtons, lidKey), sch = status("schedule_status", scheduleText, scheduleButtons, (v) => [v.enabled, v.pending_left != null, !!v.skipped, v.next].join());
    const warn = () => { risk.textContent = LID_RISK[L.action] || ""; }; action.addEventListener("change", warn); warn();
    const notify = onoff(L, "notify"), hook = onoff(L, "hook_enabled"), page = onoff(L, "page_enabled"), tryMsg = el("div", "msg"), hookMsg = el("div", "msg");
    const report = (cmd) => btn("Copy report", async () => { const r = await call(cmd), c = ok(r) && (await copyText(r)); say(tryMsg, r, c ? "Copied." : "Could not copy."); });
    const REPEAT = [["daily", "Every day"], ["weekdays", "Monday to Friday"], ["weekends", "Saturday and Sunday"], ["once", "Once"], ["days", "Chosen days"]], DAY_KEYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    const own = () => String(C.repeat || "").split(",").filter((k) => DAY_KEYS.includes(k)), repeat = el("select"), days = el("div"); REPEAT.forEach(([v, t]) => repeat.append(new Option(t, v)));
    const drawDays = () => { days.hidden = !own().length; days.replaceChildren(dayChips(own().map((k) => DAY_KEYS.indexOf(k)), (i, on) => { const set = new Set(own()); if (on) set.add(DAY_KEYS[i]); else set.delete(DAY_KEYS[i]); C.repeat = DAY_KEYS.filter((k) => set.has(k)).join(",") || "daily"; save(); if (!own().length) { repeat.value = "daily"; drawDays(); } })); };
    repeat.value = own().length ? "days" : C.repeat || "daily"; repeat._settingPath = settingPath(C, "repeat"); drawDays();
    repeat.addEventListener("change", () => { C.repeat = repeat.value === "days" ? "mon,tue,wed,thu,fri" : repeat.value; save(); drawDays(); });
    return [
      group("When you close the lid", lid.info, lid.ctl,
        row("Closing the lid will", null, action), risk, row("Wait first", "Opening the lid within this time cancels it", amount(L, "delay_s", 0, 60, "s")), row("Only when", null, choose([["any", "Always"], ["battery", "On battery"], ["ac", "On the power adapter"]], L, "when")),
        row("Not with an external display", "Closing the lid at a desk keeps the Mac running", onoff(L, "ignore_external")), row("Turn on when Top Frame starts", "Off: you turn it on yourself each time. Needs the power helper", onoff(L, "arm_at_launch")),
        more("More options", row("Opening the lid cancels", "Off: only Cancel stops the countdown", onoff(L, "cancel_on_open")), row("Tell me when the countdown starts", null, notify), ...under(notify, row("With a sound", null, onoff(L, "sound"))), row("Only pretend", "Writes down what would happen, and does nothing", onoff(L, "dry_run")),
          row("Run a script first", "As you, never as administrator. It must belong to you, and the Mac shuts down when the time limit is over", hook), ...under(hook, row("Script", "Full path", text(() => L.hook || "", (v) => (L.hook = v.trim()), "/Users/you/bin/before-lid.sh")), row("Time limit", null, amount(L, "hook_timeout_s", 1, 30, "s")),
            row("Try the script", "Nothing shuts down", btn("Run it now", async (b) => { b.disabled = true; hookMsg.textContent = "Running…"; const r = await call("lid_hook_test", { path: L.hook || "", timeout: L.hook_timeout_s }); b.disabled = false; say(hookMsg, r, r); })), hookMsg),
          row("Show a website meanwhile", "In a window with the countdown and a Cancel button", page), ...under(page, row("Website", null, text(() => L.page_url || "", (v) => (L.page_url = v.trim()), "https://example.com")), row("Countdown with the website", null, amount(L, "page_secs", 5, 120, "s"))),
          colRow("Try it", "Nothing shuts down", wrapEl("pill", btn("Preview the countdown", async () => say(tryMsg, await call("lid_preview"), "The menu counts down, then nothing happens.")), btn("Watch the lid for 30 s", async () => say(tryMsg, await call("lid_test", { seconds: 30 }), "Close and open the lid: each change shows up in the log.")), report("lid_report"))), tryMsg), more("What happened", lid.log)),
      group("At a set time", sch.info, sch.ctl, row("Time", null, timeOf(C, "at", "Time to shut down")), row("Do this", null, choose([["poweroff", "Shut down"], ["reboot", "Restart"]], C, "action")), row("Repeat", null, repeat), days,
        row("Warn me before", "The screen counts down, and the menu offers Cancel", amount(C, "warn_s", 0, 300, "s")),
        more("More options", row("Tell me when the countdown starts", null, onoff(C, "notify")), row("Only pretend", "Writes down what would happen, and does nothing", onoff(C, "dry_run")), row("Report", null, report("schedule_report"))), more("What happened", sch.log), note("A time that passes while the Mac sleeps is skipped, never made up for later.")),
    ];
  }
  function scheduleText(v) {
    if (v.pending_left != null) return `${v.action} in ${v.pending_left} s.`;
    if (!v.enabled) return "Off. Nothing is planned.";
    return v.next ? `${v.action} ${v.next_label} at ${v.at}${v.repeat === "once" ? ", once" : ""}.` + (v.skipped ? " The next one is skipped." : "") : "On, but nothing is planned in the next week.";
  }
  const scheduleButtons = (v, act) => [
    ...(v.pending_left != null ? [btn("Cancel now", () => act("schedule_cancel"), "danger"), btn("10 minutes later", () => act("schedule_postpone"))] : []),
    btn(v.enabled ? "Turn off" : "Turn on", () => act("schedule_enable", { enabled: !v.enabled })), ...(v.enabled ? [btn(v.skipped ? "Do not skip the next one" : "Skip the next one", () => act("schedule_skip", { on: !v.skipped }))] : []),
  ];

  // ---- Settings › Network
  function pingGroups() {
    const scan = onoff(S, "net_apps"), mode = choose([["passive", "The regular pings"], ["active", "Short bursts"]], S, "loss_mode"), bursts = [row("A burst every", null, amount(S, "active_interval_s", 5, 600, "s")), row("Pings in a burst", null, amount(S, "active_burst", 2, 20))], paintBursts = () => bursts.forEach((r) => (r.hidden = S.loss_mode !== "active"));
    mode.addEventListener("change", paintBursts); paintBursts();
    // The backend cleans the list (bad entries dropped, four kept). After a save, say what was left out.
    const hosts = listEditor(S, "ping_hosts", "Hosts", { ph: "1.1.1.1", split: /[,\s]+/, max: 4, saved: async (msg, draw) => {
      const same = (h) => h.toLowerCase().replace(/\/+$/, ""), typed = S.ping_hosts.map(same); await saveNow();
      const r = await call("settings_get"); if (!ok(r)) return say(msg, r);
      const lost = typed.filter((t) => !(r.ping_hosts || []).map(same).some((k) => k === t || k.startsWith(t)));
      S.ping_hosts = [...(r.ping_hosts || [])]; draw(); msg.className = "msg" + (lost.length ? " err" : ""); msg.textContent = lost.length ? `Not a host Top Frame can check: ${lost.join(", ")}` : "";
    } });
    return [
      group("Ping", colRow("Hosts", "Up to four. A name or address, tcp:host:443 for one that ignores ping, or an https:// address", hosts), row("Ping every", null, choose(SPEEDS, S, "ping_interval_s")), row("Slow above", "Turns the reading amber", amount(S, "ping_warn_ms", 10, 5000, "ms")),
        more("More options", row("Lost packets: amber above", null, amount(S, "loss_warn_pct", 1, 100, "%")), row("Lost packets: red above", null, amount(S, "loss_bad_pct", 1, 100, "%")), row("Pings that count", "For the loss, the average and how much it varies", amount(S, "loss_window", 10, 500)), row("Measure loss with", null, mode), ...bursts, row("Half as often on battery", "And in Low Power Mode", onoff(S, "slow_probes_on_battery")))),
      group("Speed test", row("Run by itself", "Skipped on metered Wi-Fi and in Power bank mode", choose([[0, "Never"], [1, "Every hour"], [2, "Every 2 hours"], [4, "Every 4 hours"], [6, "Every 6 hours"], [12, "Every 12 hours"], [24, "Once a day"]], S, "speed_every_h")),
        row("The speed you pay for", "In Mbit/s, to compare the result with. 0 is not set", wrapEl("pill", ...[["plan_down_mbps", "↓", "Download"], ["plan_up_mbps", "↑", "Upload"]].map(([k, sign, label]) => { const n = amount(S, k, 0, 100000); $("input", n).setAttribute("aria-label", label + " speed you pay for"); n.prepend(el("span", "sub", sign)); return n; })))),
      group("Data usage", row("Show data usage per app", null, scan), ...under(scan, row("Keep it for 7 days", "Shows what each app used over the week. Stored on this Mac", onoff(S, "net_apps_history"))),
        colRow("Metered Wi-Fi", "On these networks Top Frame checks less often and skips speed tests, for example on a phone hotspot", listEditor(S, "metered_wifi", "Metered Wi-Fi", { ph: "Network name", suggest: () => [lastDash?.snap?.wifi?.ssid].filter(Boolean) }))),
      group("DNS and sign-in pages", row("Time the DNS servers", "Yours and three public ones, while the dashboard is open", onoff(S, "dns_probe")), row("Notice sign-in pages", "Asks captive.apple.com once a minute, like macOS does", onoff(S, "captive_check")),
        more("More options", row("Your own DNS server", "Compared with the others in the DNS tool", text(() => S.dns_custom || "", (v) => (S.dns_custom = v.trim()), "192.168.1.1")), row("Automatic DNS during a sign-in page", "And yours again afterwards. Asks for your password each time", onoff(S, "dns_auto_revert")))),
      group("Looked up on the internet", note("Another service sees each of these requests."), row("Public IP address", "Asks api.ipify.org every 10 minutes", onoff(S, "public_ip")), row("Where the VPN comes out", "City and country, from ipinfo.io every 15 minutes while a VPN is on", onoff(S, "vpn_geo")), row("Names of the servers apps talk to", "Your DNS server sees those addresses", onoff(S, "ptr_lookups"))),
    ];
  }

  // ---- Settings › Alerts
  // "to" may be 24 (midnight at the end of the day); the backend accepts 0-23 for "from" and 0-24 for "to" (#89).
  const hourSel = (o, k, end, label) => { const s = choose(Array.from({ length: end ? 25 : 24 }, (_, h) => [h, h === 24 ? "24:00 (midnight)" : String(h).padStart(2, "0") + ":00"]), o, k); s.setAttribute("aria-label", label); return s; };
  const ALERT_KINDS = [["battery", "Battery"], ["thermal", "Heat"], ["network", "Network"], ["other", "Everything else"]], ALERT_SOUNDS = ["Basso", "Glass", "Ping", "Pop", "Sosumi", "Submarine", "Tink"];
  const ALERT_NAMES = [["cpu", "High CPU load"], ["mem", "Memory is short"], ["disk", "Disk almost full"], ["temp", "CPU is hot"], ["thermal", "Slowed down by heat"], ["swap", "Heavy swapping"], ["batt_low", "Battery low"], ["batt_full", "Battery full"], ["charged", "Battery reached a level"], ["bluetooth_low", "Bluetooth device low"], ["outage", "Internet is down"], ["outage_end", "Internet is back"], ["ping", "Slow ping"], ["loss", "Lost packets"], ["captive", "Sign-in page"], ["data", "Data used today"], ["wifi", "Wi-Fi changed"], ["vpn", "VPN changed"]];
  /** A daily data limit per app, in GB (stored in MB). */
  function quotaEditor() {
    const list = el("div", "pill"), name = field("text", "App name", "App name"), gb = field("number", "Limit in GB", "GB", 5), dl = el("datalist"), Q = () => (S.app_quotas_mb ||= {}); gb.min = 0.1; gb.step = 0.1; dl.id = "names" + ++rowSeq; name.setAttribute("list", dl.id);
    const draw = () => list.replaceChildren(...Object.entries(Q()).map(([n, mb]) => { const c = el("span", "chip name", `${n} · ${+(mb / 1024).toFixed(1)} GB`), x = btn("×", () => { delete Q()[n]; save(); draw(); }, "mini"); x.setAttribute("aria-label", `Remove the limit for ${n}`); c.append(x); return c; }));
    const add = () => { const n = name.value.trim(), mb = Math.round(Number(gb.value) * 1024); if (!n || !(mb > 0)) { flash("Enter an app and a limit"); return; } Q()[n] = mb; name.value = ""; save(); draw(); };
    if (!indexing) runningNames().then((l) => dl.append(...l.map((n) => { const o = el("option"); o.value = n; return o; })));
    onEnter(name, add); draw(); return wrapEl("names", list, wrapEl("pill", name, gb, el("span", "sub", "GB a day"), btn("Add", add)), dl);
  }
  function alertsGroups() {
    const A = S.alerts, quiet = checkbox("sw", A.quiet_from !== A.quiet_to), weekly = onoff(A, "weekly_summary"), limit = (title, sub, k, first, suffix, min, max) => limitRow(title, sub, A, k, first, suffix, min, max);
    // The settings store "off" as two equal hours.
    const quietBox = el("div", "pill"), drawQuiet = () => quietBox.replaceChildren(hourSel(A, "quiet_from", false, "Quiet from"), el("span", "sub", "to"), hourSel(A, "quiet_to", true, "Quiet until"));
    quiet.addEventListener("change", () => { [A.quiet_from, A.quiet_to] = quiet.checked ? [22, 7] : [0, 0]; save(); drawQuiet(); }); drawQuiet();
    const bt = onoff(A, "bluetooth_low"), cpuFor = row("High CPU load: for at least", null, amount(A, "cpu_secs", 5, 3600, "s"));
    A.mode_groups ||= {}; A.rule_cooldown ||= {}; S.alert_sounds ||= {};
    const all = ALERT_KINDS.map(([k]) => k), modeRow = ([key, label]) => { const box = el("div", "mods"), on = () => A.mode_groups[key] || all; ALERT_KINDS.forEach(([k, name]) => box.append(checkLabel(name, on().includes(k), (v) => { A.mode_groups[key] = all.filter((x) => (x === k ? v : on().includes(x))); save(); }))); return colRow(label, null, box); };
    const soundRow = ([k, label]) => row(label, null, select([["", "macOS default"], ["Silent", "Silent"], ...ALERT_SOUNDS.map((x) => [x, x])], () => S.alert_sounds[k] || "", (v) => { if (v) S.alert_sounds[k] = v; else delete S.alert_sounds[k]; }));
    const hist = el("div", "list"), histBox = group("Recent alerts", hist, wrapEl("pill", btn("Clear", async () => { await call("alert_history_clear"); drawHist([]); }, "mini"))), WHY = { shown: "Shown", held: "Held back", blocked_by_mode: "Held back by the mode" };
    const drawHist = (r) => { if (!ok(r)) return; histBox.hidden = !r.length; hist.replaceChildren(...r.map((e) => liRow(e.title, `${new Date(e.at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })} · ${WHY[e.outcome] || e.outcome}${e.reason ? ` (${e.reason})` : ""}`))); };
    histBox.hidden = true; live(hist, "alert_history", drawHist);
    return [
      group(null, row("Send alerts", "As macOS notifications. Nothing below is sent while this is off", onoff(A, "enabled")), row("Quiet hours", null, quiet), ...under(quiet, row("Quiet between", null, quietBox)), more("More options", row("Repeat the same alert after", null, amount(A, "cooldown_min", 1, 1440, "min")))),
      group("This Mac", limit("High CPU load", "Above this for a while, not just a spike", "cpu_pct", 90, "%", 1, 100), row("Memory is short", null, onoff(A, "mem_critical")), limit("Disk almost full", "Free space below", "disk_free_pct", 10, "%", 1, 90), limit("CPU is hot", null, "temp_c", 95, "°C", 1, 120), row("Slowed down by heat", null, onoff(A, "thermal")),
        more("More alerts", cpuFor, limit("Heavy swapping", "Memory moved to the disk", "swap_gb", 8, "GB", 1, 512), limitRow("An app's memory keeps growing", "Without a break for this long. Needs History recording", S, "leak_hours", 6, "hours", 1, 24), limit("Fan stands still while the CPU is hot", null, "fan_stall_c", 80, "°C", 1, 120), limit("Time to restart", "After this long without one", "restart_days", 14, "days", 1, 365), row("Take a break", "After this long at the Mac", choose([[0, "Off"], [20, "20 minutes"], [30, "30 minutes"], [45, "45 minutes"], [60, "1 hour"], [90, "90 minutes"], [120, "2 hours"]], A, "break_min")))),
      group("Battery", limit("Battery low", "While on battery", "battery_low", 20, "%", 1, 90), row("Battery full", null, onoff(A, "battery_full")), limit("Battery reached a level", "While charging", "battery_charged", 80, "%", 1, 100), row("Bluetooth device low", "Headphones, mouse, keyboard", bt), ...under(bt, row("Bluetooth device low: below", null, amount(A, "bluetooth_low_pct", 5, 50, "%"))),
        more("More alerts", row("Charger too weak", "The battery drains although it is plugged in", onoff(A, "charger_short")), limit("Too long at a full charge", "Suggests some time on battery, once", "battery_high_days", 14, "days", 1, 60), limit("Time to calibrate", "Only for an exact percentage; macOS looks after the health", "battery_calibration_days", 90, "days", 1, 365))),
      group("Network", row("Internet is down", "And when it is back", onoff(A, "outage")), limit("Slow ping", "Average above", "ping_ms", 200, "ms", 1, 5000), limit("Lost packets", "Above", "loss_pct", 20, "%", 1, 100), limit("Data used today", "Up and down together", "data_gb", 20, "GB", 1, 10000),
        more("More alerts", colRow("Data used by one app today", null, quotaEditor()), row("Sign-in page", "A network that wants you to log in first", onoff(A, "captive")), row("Wi-Fi changed", null, onoff(A, "wifi_change")), row("VPN changed", null, onoff(A, "vpn")))),
      group("Weekly summary", row("Send a weekly summary", "Time online, outages and battery health", weekly), ...under(weekly, row("On", null, wrapEl("pill", (() => { const d = choose([[0, "Monday"], [1, "Tuesday"], [2, "Wednesday"], [3, "Thursday"], [4, "Friday"], [5, "Saturday"], [6, "Sunday"]], A, "weekly_day"); d.setAttribute("aria-label", "Weekly summary day"); return d; })(), hourSel(A, "weekly_hour", false, "Weekly summary time"))))),
      group("Fine-tuning", more("Sounds", ...[["battery", "Battery"], ["thermal", "Heat"], ["network", "Network"], ["timer", "Timer"], ["pomodoro", "Pomodoro"]].map(soundRow)), more("What still comes through in each mode", ...MODES.filter(([k]) => k).map(([k, label]) => modeRow([k.replace("-", "_"), label]))), more("Repeat times for single alerts", note("0 uses the time set above."), ...ALERT_NAMES.map(([k, label]) => row(label, null, (() => { const c = number(() => A.rule_cooldown[k] || 0, (v) => { if (v) A.rule_cooldown[k] = v; else delete A.rule_cooldown[k]; }, 0, 1440, "min"); return c; })())))),
      histBox,
    ];
  }

  // ---- Settings › Automation
  const METRICS = { cpu: ["CPU load", "%"], mem: ["memory in use", "%"], temp: ["CPU temperature", "°C"], disk: ["free disk space", "%"], battery: ["battery", "%"], ping: ["ping", "ms"] };
  const CMP = { ">": "above", "<": "below", ">=": "at least", "<=": "at most" }, ACTIONS = { notify: "notify me", command: "run a command", charge_limit: "set the charge limit", dns: "switch DNS" };
  // Rules (#287): a reading that stays past a limit runs an action. Both the switch below and the rule's own opt-in must be on before a
  // rule runs a command; a blocked rule still notifies. Every list call returns the fresh rules.
  function rulesGroup() {
    const msg = el("div", "msg"), list = el("div"), DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], option = (o) => Object.entries(o).map(([v, t]) => new Option(Array.isArray(t) ? t[0] : t, v)), pick = (label, opts) => { const s = el("select"); s.setAttribute("aria-label", label); s.append(...opts); return s; };
    const allowAll = onoff(S, "rules_allow_commands"), secs = (s) => (s && s % 60 === 0 ? `${s / 60} min` : `${s} s`);
    const only = (r) => {
      const days = Array.isArray(r.days) ? r.days : [], p = [];
      if (days.length) p.push(days.length === 7 ? "every day" : days.map((d) => DAYS[d]).join(", "));
      if ((r.from_min || 0) !== (r.to_min || 0)) p.push(hhmm(r.from_min || 0) + "–" + hhmm(r.to_min || 0));
      if (r.on_ac != null) p.push(r.on_ac ? "on the charger" : "on battery"); if (r.ssid) p.push(`on Wi-Fi "${r.ssid}"`); if (r.external_display != null) p.push(`with${r.external_display ? "" : "out"} an external display`);
      return p.length ? " · only " + p.join(", ") : "";
    };
    const sentence = (r) => { const [m, u] = METRICS[r.metric] || [r.metric, ""]; return `When ${m} is ${CMP[r.cmp] || r.cmp} ${r.value} ${u}${r.hold_s ? ` for ${secs(r.hold_s)}` : ""}, ${ACTIONS[r.action] || r.action}${r.action !== "notify" && r.arg ? `: ${PRESET_NAME[r.arg] || r.arg}` : ""}${only(r)}${r.action === "command" && !(r.allow_command && S.rules_allow_commands) ? " · not allowed to run, only notifies" : ""}`; };
    const ruleRow = (r) => {
      const on = checkbox("sw", r.enabled), gone = "That rule no longer exists."; on.setAttribute("aria-label", "Use this rule");
      on.addEventListener("change", async () => { const q = await call("rules_toggle", { id: r.id, enabled: on.checked }); if (!ok(q) || q.found === false) { on.checked = !on.checked; say(msg, ok(q) ? { __error: gone } : q); } else draw(); });
      const del = btn("Delete", async () => { const q = await call("rules_delete", { id: r.id }); if (ok(q) && q.removed !== false) draw(); else say(msg, ok(q) ? { __error: gone } : q); }, "mini"); del.setAttribute("aria-label", `Delete the rule ${r.name || sentence(r)}`);
      return row(r.name || "Rule", sentence(r), wrapEl("pill", del, on));
    };
    let templates = [];
    const draw = async () => { const q = await call("rules"); if (!ok(q)) return say(msg, q); templates = q.templates || []; example.replaceChildren(new Option("Start from an example…", ""), ...templates.map((t, i) => new Option(t.name, String(i)))); list.replaceChildren(...((q.rules || []).length ? q.rules.map(ruleRow) : [note("No rules yet.")])); };
    const addRule = async (rule, b) => { b.disabled = true; const q = await call("rules_add", { rule }); b.disabled = false; if (ok(q)) { msg.textContent = ""; flash("Rule added"); draw(); } else say(msg, q); };
    const example = pick("Example rule", [new Option("Start from an example…", "")]); example.addEventListener("change", async () => { const t = templates[Number(example.value)]; if (example.value && t) await addRule({ ...t, id: "", enabled: true, allow_command: false }, example); });
    // The form reads as the sentence it makes.
    const metric = pick("Reading", option(METRICS)), cmp = pick("Comparison", option(CMP)), value = field("number", "Limit", "", 90), unit = el("span", "sub", "%"), hold = field("number", "Seconds it must last", "", 60), action = pick("Action", option(ACTIONS)), name = field("text", "Rule name", "Name (optional)");
    const cmd = field("text", "Command", "osascript -e 'beep'"), allow = checkbox("sw", false), limit = pick("Charge limit", [80, 85, 90, 95, 100].map((l) => new Option(l + "%", l))), dns = pick("DNS server", option(PRESET_NAME)), allowRow = row("Let this rule run its command", "Also needs Allow commands below", allow), args = { command: cmd, charge_limit: limit, dns };
    const paint = () => { unit.textContent = METRICS[metric.value][1]; Object.entries(args).forEach(([k, n]) => (n.hidden = action.value !== k)); allowRow.hidden = action.value !== "command"; }; metric.addEventListener("change", paint); action.addEventListener("change", paint); paint();
    const picked = new Set(), days = el("div", "mods"), from = field("time", "Only from"), to = field("time", "Only until"), power = pick("Only on this power", [new Option("Any power", ""), new Option("On the charger", "ac"), new Option("On battery", "battery")]), ssid = field("text", "Only on this Wi-Fi network", "Any Wi-Fi"), disp = pick("Only with this display", [new Option("Any display", ""), new Option("With an external display", "ext"), new Option("Without an external display", "builtin")]), mins = (v) => { const [h, m] = v.split(":").map(Number); return v ? h * 60 + (m || 0) : 0; };
    DAYS.forEach((d, i) => days.append(checkLabel(d, false, (on) => (on ? picked.add(i) : picked.delete(i)))));
    const addBtn = btn("Add rule", (b) => {
      const v = Number(value.value), h = Number(hold.value); if (value.value.trim() === "" || hold.value.trim() === "" || !Number.isFinite(v) || !(h >= 0)) return say(msg, { __error: "Enter a limit, and how many seconds it must last." });
      if (action.value === "command" && !cmd.value.trim()) return say(msg, { __error: "Enter the command to run." });
      addRule({ name: name.value.trim(), metric: metric.value, cmp: cmp.value, value: v, hold_s: h, action: action.value, arg: args[action.value]?.value.trim() || "", allow_command: allow.checked, days: [...picked].sort(), from_min: mins(from.value), to_min: mins(to.value), on_ac: power.value ? power.value === "ac" : null, ssid: ssid.value.trim(), external_display: disp.value ? disp.value === "ext" : null }, b);
    }, "primary");
    const check = btn("Check now", async (b) => { b.disabled = true; const q = await call("rules_dry_run"); b.disabled = false; const f = (ok(q) && q.would_fire) || []; say(msg, q, f.length ? "Would act now: " + f.map((x) => `${x.name} (${ACTIONS[x.action] || x.action}${x.allowed ? "" : ", not allowed"})`).join(", ") : "No rule would act right now."); });
    if (!indexing) draw();
    return group("Rules", list, colRow("New rule", null, wrapEl("pill sentence", el("span", "", "When"), metric, el("span", "", "is"), cmp, value, unit, el("span", "", "for"), hold, el("span", "", "seconds,"), action, cmd, limit, dns), allowRow, wrapEl("pill", name, addBtn, example)),
      more("Only at certain times or places", note("For the new rule. Leave them alone and it always applies."), colRow("Days", null, days), row("Hours", null, wrapEl("pill", from, el("span", "sub", "to"), to)), row("Power", null, power), row("Wi-Fi", null, ssid), row("Display", null, disp)),
      more("More options", row("Allow commands", "Rules may run shell commands you typed here", allowAll), row("Try the rules", "Shows which would act on the readings right now. Nothing runs", check)), msg);
  }
  // Outgoing webhooks (#F39). The list is saved with the other settings; the tray drops a row without a valid URL, so a new row stays on this page until it has one.
  function webhooksGroup() {
    if (!Array.isArray(S.webhooks)) S.webhooks = [];
    const list = el("div"), EVENTS = [["alert", "Alerts"], ["rule", "Rules"], ["battery_low", "Battery low"], ["mode", "Mode changes"]];
    // Mirrors webhook::valid_url: a URL accepted here and dropped by the tray would vanish on the next load.
    const urlOk = (u) => u.length <= 2048 && /^https?:\/\/[^/]/i.test(u) && /^[\x21-\x7e]+$/.test(u) && !/["\\<>`]/.test(u);
    const card = (h, i) => {
      const n = i + 1, url = field("url", `Webhook ${n} address`, "https://example.com/hook", h.url || ""), on = checkbox("sw", h.enabled !== false), secret = field("password", `Webhook ${n} secret`, "Optional", h.secret || ""), out = el("div", "msg"), events = el("div", "mods"); secret.autocomplete = "off"; on.setAttribute("aria-label", `Use webhook ${n}`); if (!Array.isArray(h.events)) h.events = [];
      url.addEventListener("change", () => { const v = url.value.trim(); if (urlOk(v)) { h.url = v; out.textContent = ""; save(); } else { say(out, { __error: v ? "Use an http:// or https:// address without spaces." : "A webhook needs an address." }); url.value = h.url || ""; } });
      on.addEventListener("change", () => { h.enabled = on.checked; save(); }); secret.addEventListener("change", () => { h.secret = secret.value; save(); });
      EVENTS.forEach(([id, label]) => events.append(checkLabel(label, !h.events.length || h.events.includes(id), (v) => { const now = EVENTS.map(([e]) => e).filter((e) => (e === id ? v : !h.events.length || h.events.includes(e))); if (!now.length) { draw(); say($(".msg", list.children[i]), { __error: "Pick at least one, or switch the webhook off." }); return; } h.events = now.length === EVENTS.length ? [] : now; save(); })));
      const test = btn("Test", async (b) => { if (!urlOk(h.url || "")) return say(out, { __error: "Enter an address first." }); b.disabled = true; const q = await call("webhook_test", { url: h.url, secret: h.secret || "", events: h.events, format: h.format || "json", enabled: true }); b.disabled = false; say(out, ok(q) && !q.ok ? { __error: "Not delivered: " + (q.error || "no answer") } : q, `Delivered (HTTP ${q.status || 200})`); });
      const remove = btn("Remove", () => { S.webhooks.splice(i, 1); save(); draw(); }); remove.setAttribute("aria-label", `Remove webhook ${n}`); test.setAttribute("aria-label", `Test webhook ${n}`);
      return wrapEl("hook", wrapEl("pill", url, on), out, wrapEl("pill", test, remove), more("More options", colRow("Send", null, events), row("Format", "Simple sends only a title and a text", select([["json", "Standard"], ["simple", "Simple"]], () => h.format || "json", (v) => (h.format = v))), row("Secret", "Signs every message, so the receiver knows it is from you (HMAC-SHA256)", secret)));
    };
    const draw = () => { list.replaceChildren(...(S.webhooks.length ? S.webhooks.map(card) : [note("None yet. Nothing leaves this Mac until you add one.")])); add.disabled = S.webhooks.length >= 8; }, add = btn("Add webhook", () => { S.webhooks.push({ url: "", enabled: true, secret: "", events: [], format: "json" }); draw(); $$("input[type=url]", list).at(-1)?.focus(); });
    draw(); return group("Webhooks", note("Sends alerts, rules and mode changes to a web address of yours, such as a chat or a home server."), list, wrapEl("pill", add));
  }
  function automationGroups() {
    const M = S.mode_auto;
    return [
      group("Switch modes by themselves", row("Meeting", "While the camera or the microphone is in use", onoff(M, "meeting")), row("Battery Saver", "While on battery", onoff(M, "battery")), row("Cooldown", "While macOS slows the Mac down because of heat", onoff(M, "thermal")), note("A mode sets how often Top Frame measures and which alerts come through. Pick one by hand on the Tools tab.")),
      rulesGroup(), webhooksGroup(),
      group("From other apps", colRow("Terminal and links", "For Shortcuts, Raycast or scripts", el("pre", "cli", "topframe awake 30\ntopframe timer 25\ntopframe hide | reveal-all | status\nopen topframe://awake?minutes=30")), row("Let AI assistants change things", "Keep awake, modes and the timer, over MCP. Top Frame asks you every time", onoff(S, "mcp_writes"))),
    ];
  }

  // Settings › Plugins: a searchable, checksum-verified gallery you can install from in one click.
  // Each card names the plugin, what it does and the permission it asks for, so the choice is
  // explicit before anything is written to disk (#292). Installing only copies files: the plugin
  // stays switched off until it is enabled in the manager below.
  // Renders a plugin README as DOM: headings, paragraphs, lists, tables, fenced code, **bold**
  // and `inline code`. Everything goes in through textContent, so a README can never inject HTML.
  function mdEl(text) {
    const out = el("div", "md");
    const inline = (node, s) => {
      const re = /(\*\*[^*\n]+\*\*|`[^`\n]+`|\[[^\]\n]+\]\([^)\n]+\))/g;
      let last = 0, m;
      while ((m = re.exec(s))) {
        if (m.index > last) node.append(s.slice(last, m.index));
        const t = m[0];
        if (t.startsWith("**")) node.append(el("strong", "", t.slice(2, -2)));
        else if (t.startsWith("`")) node.append(el("code", "", t.slice(1, -1)));
        else node.append(t.replace(/\[([^\]\n]+)\]\([^)\n]+\)/, "$1"));
        last = m.index + t.length;
      }
      if (last < s.length) node.append(s.slice(last));
    };
    const lines = String(text || "").replace(/\r\n/g, "\n").split("\n");
    let para = null, list = null, listTag = "", table = null;
    const reset = () => { para = null; list = null; listTag = ""; table = null; };
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i].trim();
      if (line.startsWith("```")) {
        reset();
        const code = [];
        for (i++; i < lines.length && !lines[i].trim().startsWith("```"); i++) code.push(lines[i]);
        const pre = el("pre");
        pre.append(el("code", "", code.join("\n")));
        out.append(pre);
        continue;
      }
      if (!line) { reset(); continue; }
      const h = /^(#{1,4})\s+(.*)$/.exec(line);
      if (h) {
        reset();
        const node = el(h[1].length <= 2 ? "h3" : "h4");
        inline(node, h[2]);
        out.append(node);
        continue;
      }
      // A markdown table: consecutive | rows. The |---| separator row is dropped.
      if (line.startsWith("|") && line.endsWith("|")) {
        if (!table) { para = null; list = null; table = el("table", "md-table"); out.append(table); }
        if (/^\|[\s:|-]+\|$/.test(line)) continue;
        const tr = el("tr");
        line.slice(1, -1).split("|").forEach((cell) => { const td = el(table.children.length ? "td" : "th"); inline(td, cell.trim()); tr.append(td); });
        table.append(tr);
        continue;
      }
      const li = /^([-*]|\d+\.)\s+(.*)$/.exec(line);
      if (li) {
        para = null; table = null;
        const tag = /\d/.test(li[1]) ? "ol" : "ul";
        if (!list || listTag !== tag) { list = el(tag); listTag = tag; out.append(list); }
        const item = el("li");
        inline(item, li[2]);
        list.append(item);
        continue;
      }
      if (/^([-*_]\s*){3,}$/.test(line)) { reset(); continue; }
      table = null; list = null;
      if (!para) { para = el("p"); out.append(para); } else para.append(" ");
      inline(para, line);
    }
    return out;
  }

  // Settings › Plugins: the store, laid out like an app store. A grid of cards (icon, name, one
  // line, stars, RAM chip, category) and a detail page on click with a preview image drawn from
  // the plugin's own README sample output, the full README and the facts a choice needs (#292).
  // Installing only copies files: the plugin stays switched off until enabled in the manager below.
  function pluginStoreGroup() {
    const rows = el("div", "set col store"), msg = el("div", "msg");
    const CATS = ["system", "battery", "network", "developer", "security", "data", "ai"];
    const CAT_LABEL = { system: "System", battery: "Battery", network: "Network", developer: "Developer", security: "Security", data: "Data", ai: "AI" };
    // The permission line, as declared in the manifest. `data` is read-only, so say "read your
    // recordings" and never claim a plugin can change anything.
    const perms = (m) => { const p = (m && (m.permissions || (m.manifest && m.manifest.permissions))) || {}, bits = []; if (p.network) bits.push("network access"); if (p.data) bits.push("reading Top Frame's data"); return bits.length ? bits.join(" and ") : "nothing"; };
    const every = (s) => (s >= 3600 ? Math.round(s / 3600) + " h" : s >= 120 ? Math.round(s / 60) + " min" : s + " s");
    // Plugin icons are names from ICON above, drawn as line icons; anything else (an old emoji) gets the plug.
    const iconOf = (e) => (Object.hasOwn(ICON, e.icon) ? e.icon : "plug");
    const nameOf = (e) => e.name || e.id;
    const catOf = (e) => String(e.category || "").toLowerCase();

    const search = el("input");
    search.type = "search"; search.className = "find"; search.placeholder = "Search by name or what it does";
    search.setAttribute("aria-label", "Search the plugin gallery");
    const listView = el("div", "store-list"), detailView = el("div", "store-detail");
    detailView.hidden = true;
    rows.append(listView, detailView);
    let entries = null, installed = new Set(), cat = "all", openEntry = null;
    const readmes = new Map();

    const install = async (entry, b) => {
      b.disabled = true; msg.className = "msg"; msg.textContent = `Installing ${nameOf(entry)}…`;
      const r = await call("plugin_install", { source: "gallery:" + entry.id });
      b.disabled = false;
      if (!ok(r)) { msg.className = "msg err"; msg.textContent = errText(r); return; }
      installed.add(entry.id);
      // The manager below keeps its own copy of the list: rebuild it so a new install shows at once.
      if (window.TopFramePlugins) { tools.plugin.loaded = false; loadPlugins(); }
      msg.className = "msg"; msg.textContent = `${r.name || nameOf(entry)} installed, switched off. Switch it on under Installed.`;
      drawList();
      if (openEntry && openEntry.id === entry.id) drawDetail(entry);
    };
    const installBtn = (entry, cls) => {
      const has = installed.has(entry.id);
      const b = btn(has ? "Reinstall" : "Install", (x) => install(entry, x), cls);
      // The visible words stay in the accessible name; the plugin name tells the buttons apart.
      b.setAttribute("aria-label", `${has ? "Reinstall" : "Install"}: ${nameOf(entry)}`);
      return b;
    };
    // Store plugins ship with the app and pass the plugin checks; only an entry without that flag is labelled.
    const metaOf = (entry) => wrapEl("store-meta", catOf(entry) ? el("span", "tag", CAT_LABEL[catOf(entry)] || catOf(entry)) : null, entry.verified === false ? el("span", "chip warn", "Not checked by Top Frame") : null, installed.has(entry.id) ? el("span", "chip", "Installed") : null);
    const card = (entry) => {
      const c = el("article", "store-card");
      const tile = el("span", "store-icon"); tile.innerHTML = icon(iconOf(entry));
      tile.setAttribute("aria-hidden", "true");
      const open = el("button", "store-open", nameOf(entry));
      open.type = "button";
      open.addEventListener("click", (ev) => { ev.stopPropagation(); openDetail(entry); });
      c.append(tile, open, el("p", "store-desc", entry.description || "No description."), wrapEl("store-foot", metaOf(entry), installBtn(entry, "mini")));
      // Clicking anywhere else on the card opens it too; buttons keep their own click.
      c.addEventListener("click", (ev) => { if (!ev.target.closest("button")) openDetail(entry); });
      return c;
    };
    // The grid is built once per data change; typing or picking a category only toggles `hidden`
    // on the existing cards, so a keystroke never rebuilds 33 cards.
    let grid = null, count = null, emptyMsg = null, chipBtns = [];
    const applyFilter = () => {
      const q = search.value.trim().toLowerCase();
      let n = 0;
      if (grid) for (const c of grid.children) {
        const e = c._entry;
        const hit = (cat === "all" || catOf(e) === cat) && (!q || `${nameOf(e)} ${e.id} ${e.description || ""} ${catOf(e)}`.toLowerCase().includes(q));
        c.hidden = !hit; if (hit) n++;
      }
      if (count) count.textContent = n === 1 ? "1 plugin" : `${n} plugins`;
      if (emptyMsg) emptyMsg.hidden = n > 0 || !(entries && entries.length);
      for (const [value, b] of chipBtns) { const on = value === cat; b.classList.toggle("on", on); b.setAttribute("aria-pressed", String(on)); }
    };
    const drawList = () => {
      grid = null; count = null; emptyMsg = null; chipBtns = [];
      listView.replaceChildren();
      if (!entries) { listView.append(el("div", "sub", "Reading the plugin store…")); return; }
      const chips = el("div", "store-chips");
      chips.setAttribute("role", "group"); chips.setAttribute("aria-label", "Plugin categories");
      const pick = (value, label, n) => {
        const b = el("button", "chip", `${label} ${n}`);
        b.type = "button";
        b.addEventListener("click", () => { cat = value; applyFilter(); });
        chipBtns.push([value, b]);
        chips.append(b);
      };
      pick("all", "All", entries.length);
      // Only categories that have plugins here: an empty chip would be a dead end.
      for (const c of CATS) { const n = entries.filter((e) => catOf(e) === c).length; if (n) pick(c, CAT_LABEL[c], n); }
      count = el("div", "store-count sub");
      emptyMsg = el("div", "sub", "No plugins match your search."); emptyMsg.hidden = true;
      grid = el("div", "store-grid");
      for (const entry of entries) { const c = card(entry); c._entry = entry; grid.append(c); }
      listView.append(chips, count, emptyMsg, grid);
      applyFilter();
    };
    const drawDetail = (entry) => {
      detailView.replaceChildren();
      const back = btn("‹ Store", closeDetail, "link store-back");
      back.setAttribute("aria-label", "Back to the plugin store");
      const head = el("div", "store-dhead");
      const tile = el("span", "store-icon big"); tile.innerHTML = icon(iconOf(entry));
      tile.setAttribute("aria-hidden", "true");
      const copy = el("div", "store-dcopy");
      copy.append(el("h3", "store-dname", nameOf(entry)), el("p", "store-ddesc", entry.description || "No description."));
      const sub = metaOf(entry);
      copy.append(sub);
      const side = el("div", "store-dside");
      side.append(installBtn(entry, ""));
      if (installed.has(entry.id)) {
        side.append(btn("Remove plugin", async (b) => {
          const dlg = window.TopFrameDialogs;
          if (!dlg || !(await dlg.confirm(`Remove ${nameOf(entry)}? Its script, saved settings and history will be permanently deleted.`, { title: "Remove plugin?", confirmLabel: "Remove", danger: true }))) return;
          b.disabled = true;
          const r = await call("plugin_remove", { id: entry.id });
          b.disabled = false;
          if (!ok(r)) { msg.className = "msg err"; msg.textContent = errText(r); return; }
          installed.delete(entry.id);
          if (window.TopFramePlugins) { tools.plugin.loaded = false; loadPlugins(); }
          msg.className = "msg"; msg.textContent = `${nameOf(entry)} removed`;
          drawList();
          if (openEntry && openEntry.id === entry.id) drawDetail(entry);
        }, "danger"));
      }
      side.append(el("small", "sub", installed.has(entry.id) ? "Switch it on under Installed." : "Nothing runs until you switch it on."));
      head.append(tile, copy, side);
      detailView.append(back, head);
      if (typeof entry.preview === "string" && entry.preview) {
        const img = el("img", "store-shot");
        img.alt = `${nameOf(entry)} preview: what it shows in the menu bar and dashboard`;
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(entry.preview);
        detailView.append(img);
      }
      detailView.append(kvEl([
        ["Asks for", perms(entry)], entry.refreshSeconds ? ["Runs", `every ${every(entry.refreshSeconds)}, then ends`] : null, entry.ramMb != null ? ["Memory while it runs", `about ${entry.ramMb} MB`] : null, ["Licence", entry.license || "unknown"],
      ]));
      const body = el("div", "store-readme");
      detailView.append(el("h4", "store-h", "About this plugin"), body);
      const show = (text) => { if (body.isConnected && openEntry && openEntry.id === entry.id) body.replaceChildren(text.trim() ? mdEl(text) : el("div", "sub", "This plugin ships without a README.")); };
      if (readmes.has(entry.id)) { show(readmes.get(entry.id)); return; }
      body.append(el("div", "sub", "Reading the README…"));
      call("plugin_readme", { id: entry.id }).then((r) => {
        if (!ok(r)) { if (body.isConnected && openEntry && openEntry.id === entry.id) body.replaceChildren(el("div", "msg err", errText(r))); return; }
        const text = typeof r === "string" ? r : (r && r.text) || "";
        readmes.set(entry.id, text);
        show(text);
      });
    };
    const openDetail = (entry) => {
      openEntry = entry;
      msg.className = "msg"; msg.textContent = "";
      listView.hidden = true; detailView.hidden = false;
      drawDetail(entry);
      const back = detailView.querySelector(".store-back");
      if (back) back.focus({ preventScroll: true });
      if (rows.scrollIntoView) rows.scrollIntoView({ block: "start" });
    };
    const closeDetail = () => {
      openEntry = null;
      detailView.hidden = true; detailView.replaceChildren();
      listView.hidden = false;
      if (grid) applyFilter(); else drawList();
    };
    search.addEventListener("input", () => { if (openEntry) closeDetail(); else applyFilter(); });
    const load = async () => {
      drawList();
      const [g, list] = await Promise.all([call("plugin_store"), pluginList(true)]);
      if (!ok(g)) { entries = null; listView.replaceChildren(el("div", "msg err", errText(g))); return; }
      entries = Array.isArray(g) ? g : Array.isArray(g.plugins) ? g.plugins : [];
      installed = new Set((Array.isArray(list) ? list : []).map((p) => p.id));
      drawList();
    };
    if (!indexing) load();
    return group("Plugin store", search, rows, msg, note("Store plugins are checked by Top Frame and run in a sandbox. A plugin is a short script that runs and ends, so it uses no memory in between."));
  }

  // ---- Settings › Battery
  function batteryGroups() {
    const pctEl = el("div", "battpct"), fill = el("i"), bar = wrapEl("battbar", fill), state = el("div", "battstate"), flow = el("div"), nudge = el("div", "sub"), weak = el("div", "msg err"), health = el("div"), life = el("div"), sums = el("div"), graph = el("div", "history-chart"), trend = wrapEl("trend", graph);
    const top = group(null, wrapEl("battb", pctEl, bar, state, flow, weak, nudge)); nudge.hidden = true;
    let limitInfo = null, last = null;
    // #277, #279: plain advice, and only when the pack really spends its time near full. The app cannot discharge the pack.
    const advise = () => {
      const { b, c } = last || {}, parked = S.alerts?.battery_high_days > 0 && c && c.high_ac_s >= S.alerts.battery_high_days * 86400, worth = parked || (c && c.calendar_cycles >= 0.5) || (b && b.plugged && b.percent >= 95);
      nudge.hidden = !worth || (limitInfo && limitInfo.limit < 100); nudge.textContent = limitInfo && limitInfo.supported ? "The battery spends a lot of time full. A charge limit of 80% keeps it healthy for longer." : "The battery spends a lot of time full. Unplug the Mac once in a while.";
    };
    const limRow = el("div", "pill"), limMsg = el("div", "msg"), limit = colRow("Charge limit", "macOS holds it, even while the Mac sleeps or Top Frame is closed. 80% suits a Mac that stays plugged in", limRow), shown = (v) => (v >= 100 ? "off" : v + "%");
    const setLimit = async (l, b) => { b.disabled = true; const q = await call("charge_set", { limit: l }); b.disabled = false; if (ok(q)) drawLimit(q); else say(limMsg, q); };
    const full = async (b, cmd = "charge_full") => { b.disabled = true; const q = await call(cmd); b.disabled = false; if (ok(q)) flash("Charging to 100% this time"); else say(limMsg, q); };
    const smart = onoff(S, "charge_smart"), byTime = timeOf(S, "charge_full_by", "Full by"), smartRows = [kw(row("Full by a set time", "Stays at the limit, then charges to 100% in time. Starts 90 minutes before", smart), "smart charging top up"), ...under(smart, row("Full by", null, byTime))], hot = row("Hold at 80% while the battery is hot", "Above 35 °C on the adapter", onoff(S, "hot_pack_hold")), smartMsg = el("div", "msg");
    const drawLimit = (r) => {
      limitInfo = ok(r) ? r : null; advise(); const can = ok(r) && r.supported; smartRows[0].hidden = hot.hidden = !can; if (!can) smartRows[1].hidden = true;
      limMsg.className = "msg"; limMsg.textContent = "";
      if (!ok(r)) return say(limMsg, r);
      if (!can) { limRow.replaceChildren(); limMsg.textContent = "This Mac cannot limit its charge. It takes a Mac laptop with macOS 26.4 or later."; return; }
      limRow.replaceChildren(...r.limits.map((l) => { const b = btn(l >= 100 ? "Off" : l + "%", (x) => setLimit(l, x), l === r.limit ? "primary" : ""); b.setAttribute("aria-pressed", String(l === r.limit)); return b; }), ...(r.limit < 100 ? [btn("Charge to 100% once", (b) => full(b))] : []));
      // macOS changed it outside Top Frame (System Settings, an update or another tool): offer the saved one back.
      if (r.saved && r.saved !== r.limit && !r.holding) { limMsg.textContent = `macOS has the limit ${shown(r.limit)}, not the ${shown(r.saved)} set here. `; limMsg.append(btn("Use " + shown(r.saved), (b) => setLimit(r.saved, b), "mini")); }
    };
    live(limRow, "charge_get", drawLimit);
    live(smartMsg, "charge_status", (st) => { if (!ok(st)) return; const what = { holding: S.charge_smart || S.hot_pack_hold ? "Holding at the limit" : "", topping: "Charging to 100%", paused: "Held at 80%: the battery is hot" }[st.state] || ""; smartMsg.textContent = [what, st.next && S.charge_smart ? "next charge to 100%: " + st.next : ""].filter(Boolean).join(" · "); }, 5000);
    live(trend, "battery_history", (r) => historyChart(trend, ok(r) ? r : [], "health", "%"));

    const batMsg = el("div", "msg"), acts = wrapEl("pill", btn("Save a battery report", async (b) => { b.disabled = true; const r = await call("battery_report"); b.disabled = false; say(batMsg, r, "Saved to Downloads"); }), btn("Start over for a new battery", async (b) => {
      if (!(await window.TopFrameDialogs.confirm("Clear the energy, time and daily totals? Use this after a battery swap. This cannot be undone.", { title: "Start over?", confirmLabel: "Clear", danger: true }))) return;
      b.disabled = true; const r = await call("battery_cycles_reset"); b.disabled = false; say(batMsg, r, "Cleared");
    }, "danger"));
    // An optional full cycle keeps the percentage exact. It does not change the battery's health.
    const cal = el("div"), calMsg = el("div", "msg"), lift = row("Charge to 100% once", "Calibrating needs one full charge; the limit comes back after", btn("Charge", (b) => full(b, "calibration_full"))), loadCal = async () => { const r = await call("calibration"); if (!ok(r)) return say(calMsg, r); cal.replaceChildren(kvEl([["Last calibrated", r.last ? r.last.date + (r.last.manual ? " (by hand)" : "") : "Never"], ["Recorded", String(r.entries.length)]])); lift.hidden = !(limitInfo && limitInfo.supported && limitInfo.limit < 100); };
    if (!indexing) loadCal();
    const exportCal = (fmt) => btn(fmt.toUpperCase(), async () => { const r = await call("calibration_export", { format: fmt }); if (!ok(r)) return say(calMsg, r); say(calMsg, await call("export_file", { name: "topframe-calibration." + fmt, text: r.data }), "Saved to Downloads"); }, "mini");

    live(top, "dash", (d) => {
      if (!ok(d) || !d.snap) return; const b = d.snap.battery, c = d.snap.cycles; last = { b, c }; advise();
      if (!b) { pctEl.textContent = "—"; state.textContent = "This Mac has no battery."; for (const n of [flow, health, life, sums]) n.replaceChildren(); return; }
      const est = c && [c.capacity_source, c.cycles_source, c.voltage_source].includes("fallback") ? " (estimated)" : "", band = (lo, hi) => (lo != null && hi != null ? `${cyc(lo)} to ${cyc(hi)} cycles` : null), sysW = d.snap.sensors?.system_w, rateH = b.minutes ? (b.charging ? 100 - b.percent : b.percent) / (b.minutes / 60) : 0, short = d.snap.charger_deficit;
      set(pctEl, pct(b.percent)); fill.style.width = Math.max(0, Math.min(100, b.percent)) + "%"; bar.classList.toggle("low", !b.on_ac && !b.charging && b.percent <= (d.battery_low_pct ?? 20)); set(state, battText(b));
      set(weak, short ? `The charger gives ${short[0]} W and the Mac draws ${short[1].toFixed(0)} W, so the battery drains while plugged in.` : "");
      const rows = [b.adapter_watts ? ["Charger", b.adapter_watts + " W"] : null, sysW != null ? ["The Mac draws", sysW.toFixed(1) + " W"] : null, b.watts != null && b.watts > 0.05 ? [b.charging ? "Into the battery" : "From the battery", b.watts.toFixed(1) + " W"] : null, rateH > 0 && Number.isFinite(rateH) ? [b.charging ? "Charging at" : "Draining at", rateH.toFixed(0) + "% an hour"] : null, b.temp_c != null ? ["Battery temperature", tmp(b.temp_c)] : null].filter(Boolean);
      swap(flow, JSON.stringify(rows), () => [kvEl(rows)]);
      const h = [b.health != null ? ["Capacity left", `${pct(b.health)} of new`] : null, b.health != null ? ["Condition", b.health >= 80 ? "Normal" : "Service recommended"] : null, c && c.actual_cycles ? ["Charge cycles", `${c.actual_cycles} of ${Number(c.design_cycles).toLocaleString()}${est}`] : b.cycles != null ? ["Charge cycles", b.cycles + (b.design_cycles ? " of " + b.design_cycles : "")] : null];
      swap(health, JSON.stringify(h), () => [b.health == null && b.cycles == null ? note("This battery does not report its health.") : kvEl(h)]);
      const more2 = [b.design_mah ? ["Capacity when new", b.design_mah.toLocaleString() + " mAh"] : null, b.design_mv ? ["Voltage", (b.design_mv / 1000).toFixed(1) + " V"] : null, c && c.used_pct != null ? ["Rated life used", `${c.used_pct.toFixed(1)}%${est}`] : null, c ? ["On the adapter", `${c.ac_hours.toFixed(0)} hours, ${c.ac_hours_per_day.toFixed(1)} a day`] : null, c ? ["Energy from the adapter", `${(c.energy_wh / 1000).toFixed(1)} kWh`] : null];
      swap(life, JSON.stringify(more2), () => [kvEl(more2)]);
      const saved = c && c.energy_measured ? [["Cycles saved on the adapter", band(c.saved_low, c.saved_high)], ["Wear from standing full", band(c.calendar_low, c.calendar_high)], ["At this rate", `${cyc(c.per_30d, 0)} cycles saved a month`], ["Counted since", c.since]] : null;
      swap(sums, JSON.stringify(saved), () => (saved ? [el("div", "tool-subhead", "What the adapter saved"), kvEl(saved), el("div", "sub", "An estimate from this Mac's own counters while Top Frame runs. A negative number is a real result: standing full wears a battery too.")] : []));
    }, 2000);
    // Which apps used the battery since the last unplug (#289), estimated from their CPU share: the exact counters need an administrator.
    const energy = el("div"); live(energy, "energy", (r) => energy.replaceChildren(...(!ok(r) ? [note(errText(r), true)] : !r.session_start ? [note("Unplug the Mac, and this fills in.")] : [note(`${r.drain_pct > 0 ? pct(r.drain_pct) + " used" : "Hardly anything used"} ${r.on_battery ? "so far" : "the last time"}, in ${dur(r.elapsed_secs)}.`), listEl((r.top || []).map((e) => [e.name, `${e.pct.toFixed(1)}%`])), el("div", "sub", "Estimated from each app's CPU use. Work done by the graphics chip or the disk is not counted.")])), 5000);
    return [
      top, group("Charging", limit, limMsg, ...smartRows, hot, smartMsg, row("Low Power Mode on battery", "And off again on the adapter. Needs the power helper", onoff(S, "low_power_on_battery"))),
      group("What used the battery", energy),
      group("Health", health, trend, more("More details", life, sums, acts, batMsg), more("Calibration", note("A full charge from nearly empty keeps the percentage exact. It does not change the battery's health."), cal, row("Calibrated today", null, btn("Write it down", async () => { const r = await call("calibration_stamp"); say(calMsg, r, "Written down"); loadCal(); })), lift, row("Save the list", null, wrapEl("pill", exportCal("csv"), exportCal("json"))), calMsg),
        more("More options", row("Read why the Mac woke up", "From the macOS power log; about 15 seconds of work, every 5 minutes at most", onoff(S.battery, "power_log")), row("Counts as worn out below", "For the forecast", amount(S.battery, "eol_pct", 50, 95, "%")), row("Charge graph shows", null, amount(S.battery, "graph_minutes", 60, 1440, "min")))),
    ];
  }

  // ---- Settings › History
  function dvrGroups() {
    // One choice for the two stored switches.
    const at = () => (S.dvr_enabled ? "full" : S.timeline_enabled ? "gauges" : "off"), use = el("div", "msg"), paint = () => kids.forEach((r) => (r.hidden = at() === "off"));
    const seg = segmented("History recording", [["off", "Off"], ["gauges", "Gauges only"], ["full", "Gauges and apps"]], at(), (v) => { S.dvr_enabled = v === "full"; S.timeline_enabled = v === "gauges"; save(); paint(); });
    const kids = [row("Keep it for", null, amount(S, "dvr_keep_days", 1, 30, "days"))]; paint();
    live(use, "dvr_usage", (n) => { use.textContent = ok(n) && n > 0 ? `Uses ${size(n)} on this Mac.` : ""; });
    const out = [group("Recording", kw(row("History recording", "One reading every 10 seconds, kept on this Mac only", seg), "timeline gauges dvr"), ...kids, use, more("More options", row("Remember AI coding sessions", "How long each ran and what it used", onoff(S, "agent_history"))))];
    if (!indexing) { const host = el("div", "dvr-host"); buildDvr(host); loadDvr(true); out.push(host); }
    return out;
  }

  // ---- Settings › Plugins and About
  function pluginGroups() {
    const host = el("div", "plug-host"); if (!indexing) { buildPlugins(host); loadPlugins(); }
    return [host, pluginStoreGroup(), group("On the dashboard",
      row("Plugins on the Overview", "One module with every plugin that is on", toggle(() => S.plugins_ov, (v) => (S.plugins_ov = v))), row("Plugins in the Tools tab", "With a Run now button", toggle(() => S.plugins_tools, (v) => (S.plugins_tools = v))))];
  }
  const REPO = "https://github.com/top-frame/top-frame", openUrl = (label, url, cls = "mini") => btn(label, () => call("open_url", { url }), cls);
  function aboutGroups() {
    const msg = el("div", "msg"), exMsg = el("div", "msg"), wn = el("div", "md-whatsnew"), who = (names) => names.map(([n, what, url]) => row(n, what, url ? openUrl("Open", url) : null));
    const show = btn("Show release notes", async () => {
      wn.hidden = !wn.hidden; show.setAttribute("aria-expanded", String(!wn.hidden)); $("span", show).textContent = wn.hidden ? "Show release notes" : "Hide release notes"; if (wn.hidden || wn.dataset.loaded) return;
      const r = await call("changelog"); if (!ok(r)) return wn.replaceChildren(note(errText(r), true)); wn.dataset.loaded = "1"; wn.replaceChildren(mdEl(String(r)));
    }); wn.hidden = true; show.setAttribute("aria-expanded", "false");
    return [
      group(null, wrapEl("about-hd", tpl(brandLogo), wrapEl("", el("b", "", "Top Frame " + (ctxData.version || "")), el("small", "", "Free and open source, GPL-3.0-or-later. No account, no telemetry. © 2026 OLLAMA123 and Sollama123"))), wrapEl("pill", openUrl("GitHub", REPO, ""), openUrl("Report a bug", REPO + "/issues/new?template=bug_report.yml", ""), openUrl("Suggest a feature", REPO + "/issues/new?template=feature_request.yml", ""), diagBtn(msg)), msg),
      group("What's new", row("Release notes", "For this version and the earlier ones", show), wn),
      group("Your data", row("Data usage", "Each day's download and upload, as a spreadsheet (CSV)", btn("Save to Downloads", async () => say(exMsg, await exportUsage(), "Saved to Downloads"))), row("Everything the dashboard shows now", "As JSON", btn("Save to Downloads", async () => say(exMsg, await exportSnapshot(), "Saved to Downloads"))), exMsg),
      group("Thanks", row("Made by OLLAMA123 and Sollama123", "With everyone who filed an issue, tested a preview or wrote a plugin or a theme", wrapEl("pill", openUrl("OLLAMA123", "https://github.com/OLLAMA123"), openUrl("Sollama123", "https://github.com/Sollama123"))),
        more("Built with", ...who([["Rust", "The language of the menu bar app", "https://www.rust-lang.org"], ["Tauri", "The dashboard and this window", "https://tauri.app"], ["sysinfo", "Processes, disks and network counters", "https://crates.io/crates/sysinfo"], ["Tokio", "Runs the checks side by side", "https://tokio.rs"], ["surge-ping", "Ping without an administrator", "https://crates.io/crates/surge-ping"], ["objc2", "Talks to macOS", "https://github.com/madsmtm/objc2"], ["Serde", "Settings and history", "https://serde.rs"], ["chrono and chrono-tz", "World clocks and schedules", "https://crates.io/crates/chrono"]]), note("And every crate in Cargo.lock.")),
        more("Inspired by", ...who([["Bartender, Ice and Dimble", "A menu bar can be tidy"], ["iStat Menus and Stats", "How a menu bar monitor should be"], ["PingBar", "The network at a glance"], ["Amphetamine", "Keeping a Mac awake, done well"]]), note("Different apps by other makers. Top Frame is not affiliated with them."))),
    ];
  }

  const BUILDERS = { general: generalGroups, menubar: menuBarGroups, hide: hideGroups, dashboard: dashboardGroups, appearance: appearanceGroups, keys: keyGroups, awake: awakeGroups, battery: batteryGroups, lid: lidGroups, ping: pingGroups, alerts: alertsGroups, automation: automationGroups, dvr: dvrGroups, plugins: pluginGroups, about: aboutGroups };
  /** What "Reset section" puts back: settings keys ("a.b" is one field of a group), then the view preferences with their defaults. */
  const SECTION_FIELDS = {
    general: ["dock_icon", "update_check", "update_beta", "timer_sound", "screenshot_clipboard"],
    menubar: ["bar", "bar_mode", "bar_labels", "bar_interval_s", "battery_interval_s", "widgets", "bar_text_only", "menu_hide", "sep_opacity", "clock_12h", "bar_templates", "bar_thresholds", "bar_icons", "bar_history", "bar_overflow", "bar_priority", "bar_displays", "countdowns", "bt_device", "bt_interval_s", "audio_interval_s", "ping_loss_in_bar", "power_full_w", "temp_full_c"],
    hide: ["hide", "layouts"], dashboard: ["clocks", "weather", "timemachine", "insights", "ui_keep_s"], keys: ["hotkeys"], awake: ["awake", "powerbank"], lid: ["lid", "schedule"],
    battery: ["charge_smart", "charge_full_by", "hot_pack_hold", "low_power_on_battery", "battery"],
    ping: ["ping_hosts", "ping_interval_s", "ping_warn_ms", "loss_warn_pct", "loss_bad_pct", "loss_window", "loss_mode", "active_interval_s", "active_burst", "slow_probes_on_battery", "dns_probe", "captive_check", "public_ip", "vpn_geo", "dns_auto_revert", "net_apps", "net_apps_history", "dns_custom", "plan_down_mbps", "plan_up_mbps", "ptr_lookups", "speed_every_h", "metered_wifi"],
    alerts: ["alerts", "leak_hours", "alert_sounds", "app_quotas_mb"], automation: ["mode_auto", "rules_allow_commands", "webhooks", "mcp_writes"], dvr: ["dvr_enabled", "timeline_enabled", "dvr_keep_days", "agent_history"], plugins: ["plugins_ov", "plugins_tools"],
  };
  const SECTION_PREFS = { dashboard: { units: "bytes", temp: "c" }, appearance: { theme: "system", appearance: "auto", accent: "", textsize: "100", density: "", customtheme: "", animation: "snappy", lights: "", snow: "", "schedule-dark": "20:00", "schedule-light": "07:00", "focus-theme": "", "theme-install": "" } };
  function resetSection(id, refresh) {
    if (!DEFAULTS) return;
    (SECTION_FIELDS[id] || []).forEach((key) => { if (key in DEFAULTS) S[key] = structuredClone(DEFAULTS[key]); });
    for (const [key, value] of Object.entries(SECTION_PREFS[id] || {})) setPref(key, value);
    if (SECTION_PREFS[id]) { applyTheme(); applyMotion(); } // a reset is visible at once, not on the next tick (#79)
    saveNow().then(refresh);
  }

  async function buildSettings() {
    document.body.classList.add("solid", "settings-body");
    S = await call("settings_get");
    if (!ok(S)) { root.textContent = "Could not load settings: " + errText(S); return; }
    applyInstalledTheme(S.theme_install);
    // running_apps is the slow one (~60 ms): ask for it alongside the rest instead of after them.
    const [defs, auto, hide, dash, hotkeys, appsR] = await Promise.all([call("settings_defaults"), call("autostart_get"), call("hide_status"), call("dash"), call("hotkeys_default"), call("running_apps")]);
    DEFAULTS = ok(defs) ? defs : null;
    // An older or hand-edited file can miss a group; the pages below read every one of them.
    for (const [k, v] of Object.entries(DEFAULTS || {})) if (S[k] == null && v != null) S[k] = structuredClone(v);
    for (const k of ["widgets", "bar_icons", "bar_templates", "bar_history", "hotkeys"]) S[k] ||= {};
    for (const k of ["clocks", "countdowns", "bar_priority", "metered_wifi"]) if (!Array.isArray(S[k])) S[k] = [];
    base = snapLive(S);
    const apps = ok(hide) && hide.supported && ok(appsR) ? appsR : null;
    lastDash = ok(dash) ? dash : null;
    ctxData = { auto, hide, apps, hotkeys: ok(hotkeys) ? hotkeys : [], version: lastDash?.version || "", badNote: lastDash?.settings_bad || null, helper: lastDash?.power_helper || null, platform: lastDash?.platform || null };
    applyTheme();
    // The Focus theme follows the same rule as the dashboard.
    setInterval(async () => { if (document.hidden) return; const d = await call("dash"); if (ok(d)) { lastDash = d; applyTheme(); } }, 20000);

    const shell = tpl(`<div class="shell"><nav class="side" aria-label="Settings"><div class="brand">${brandLogo}<div><b>Top Frame</b><span data-r="ver"></span></div></div></nav><main class="content" data-r="content"></main></div>`), r = refs(shell), side = $(".side", shell); set(r.ver, ctxData.version ? "Version " + ctxData.version : "");
    const find = field("search", "Search settings", "Search"); find.className = "find side-find"; side.append(find);
    const title = (id) => SECTIONS.find((s) => s[0] === id)[1];
    let cur = "general", index = null;
    const show = (id, part) => {
      cur = id; const [, name, , lead] = SECTIONS.find((s) => s[0] === id);
      find.value = ""; index = null;
      $$(".nav", shell).forEach((n) => { const on = n.dataset.id === id; n.classList.toggle("on", on); if (on) n.setAttribute("aria-current", "page"); else n.removeAttribute("aria-current"); });
      const groups = BUILDERS[id](), heading = wrapEl("settings-heading", el("h1", "", name)), changed = groups.some((g) => $(".modified", g)), nav = $(`.nav[data-id=${id}]`, shell);
      if (SECTION_FIELDS[id] || SECTION_PREFS[id]) { const b = btn("Reset section", async () => { if (await window.TopFrameDialogs.confirm(`Set everything under ${name} back to its default?`, { title: "Reset this section?", confirmLabel: "Reset", danger: true })) resetSection(id, () => show(id)); }, "link"); b.hidden = !changed; heading.append(b); }
      r.content.replaceChildren(heading, el("p", "lead", lead), ...groups);
      nav.classList.toggle("changed", changed); nav.title = changed ? "Changed from the defaults" : "";
      const at = part && $$(".group > h2", r.content).find((h) => h.textContent === part); if (at) at.scrollIntoView({ block: "start" }); else r.content.scrollTop = 0;
      try { sessionStorage.setItem("bw-section", id); } catch (_) { /* private mode */ }
    };
    openSection = (id, part) => { const [to, sub] = OLD_SECTIONS[id] || [id, part]; show(BUILDERS[to] ? to : "general", sub); };
    SECTIONS.forEach(([id, name, ico]) => {
      const n = tpl(`<button class="nav" data-id="${id}">${badge(ico)}<span></span></button>`); $("span", n).textContent = name; n.addEventListener("click", () => show(id)); side.append(n);
      if (NAV_GAP.has(id)) side.append(el("hr", "nav-sep"));
    });
    // Search looks through the rows of every section. They are built once per search, without reading or polling anything (#88).
    const search = () => {
      const words = find.value.trim().toLowerCase().replace(/-/g, "").split(/\s+/).filter(Boolean), said = find.value; if (!words.length) { show(cur); return; }
      $$(".nav", shell).forEach((n) => { n.classList.remove("on"); n.removeAttribute("aria-current"); });
      if (!index) { indexing = true; try { index = SECTIONS.map((s) => [s, BUILDERS[s[0]]().filter((g) => g.matches(".group"))]); } finally { indexing = false; } }
      const has = (text) => { const t = text.toLowerCase().replace(/-/g, ""); return words.every((w) => t.includes(w)); }, parts = []; let hits = 0;
      for (const [[id, name, , , terms], built] of index) {
        const groups = built.filter((g) => {
          const head = $("h2", g)?.textContent || "", whole = !!head && has(head); let any = false;
          for (const n of $$(".box > *, .more > :not(summary)", g)) { if (n.matches(".more")) continue; const m = n.matches(".set") && (whole || has(`${n.textContent} ${n.dataset.kw || ""} ${head}`)); n.hidden = !m; if (m) { any = true; hits++; } }
          for (const m of $$(".more", g)) { const some = $$(":scope > .set", m).some((x) => !x.hidden); m.hidden = !some; m.open = some; }
          return any;
        });
        if (!groups.length && !has(`${name} ${terms}`)) continue;
        const h = el("button", "search-sec", name + " ›"); h.addEventListener("click", () => show(id)); parts.push(h, ...groups); if (!groups.length) hits++;
      }
      r.content.replaceChildren(wrapEl("settings-heading", el("h1", "", "Search")), el("p", "lead", hits ? `${hits} result${hits === 1 ? "" : "s"} for “${said.trim()}”` : ""), ...parts, ...(hits ? [] : [wrapEl("empty", el("b", "", `Nothing found for “${said.trim()}”`), el("span", "", "Try another word, like ping, battery or shortcut."))])); r.content.scrollTop = 0;
    };
    // A change made just now can be reset too, so the link does not wait for the next visit.
    r.content.addEventListener("change", () => { const b = $(".settings-heading .btn", r.content); if (b) b.hidden = false; });
    find.addEventListener("input", () => { clearTimeout(search.t); search.t = setTimeout(search, 120); });
    find.addEventListener("keydown", (e) => { if (e.key === "Escape" && find.value) { e.preventDefault(); e.stopPropagation(); show(cur); } });
    redrawSettings = () => { if (find.value.trim()) { index = null; search(); } else { const y = r.content.scrollTop; show(cur); r.content.scrollTop = y; } };
    document.addEventListener("keydown", (e) => { if (e.metaKey && e.key.toLowerCase() === "f") { e.preventDefault(); find.focus(); find.select(); } });
    const saved = el("div", "saved"); saved.id = "saved"; saved.setAttribute("role", "status"); saved.setAttribute("aria-live", "polite"); saveStatus.setAttribute("role", "alert");
    root.replaceChildren(shell, saved, saveStatus);
    let start = "general"; try { start = window.__WELCOME ? "general" : window.__FOCUS || sessionStorage.getItem("bw-section") || "general"; } catch (_) { /* private mode */ }
    openSection(start);
  }

  // ------------------------------------------------------------ boot
  // World clocks live in the settings, which another window can change: re-read them every 5 s, and keep
  // the last good list when a read fails instead of blanking the card (#109, #122).
  let clocksCache = null, clocksAt = 0, clocksLast = [], pendingFocus = null;
  let pluginsOv = false, pluginsTools = false; // Settings › Plugins switches, read from settings_get each tick
  // The window stays hidden until the first frame exists (no white flash).
  // WebKit pauses requestAnimationFrame in a window that was never shown, so the timer is what
  // actually fires there (before, the window waited for the 2 s fallback in the tray process).
  const shown = () => {
    if (shown.done) return; shown.done = true;
    let sent = false; const go = () => { if (!sent) { sent = true; native("popover_ready"); } };
    requestAnimationFrame(() => requestAnimationFrame(go)); setTimeout(go, 30);
  };
  let renderFrame = 0, pendingDash = null;
  const scheduleRender = (d) => { pendingDash = d; if (renderFrame) return; renderFrame = requestAnimationFrame(() => { renderFrame = 0; const next = pendingDash; pendingDash = null; if (next) render(next); }); };
  async function tick() {
    if (window.__hidden || tick.busy) return; // kept ready after closing: no work until shown again
    tick.busy = true;
    try { await tickOnce(); } finally { tick.busy = false; }
  }
  async function tickOnce() {
    applyTheme();
    syncUnits();
    if (!clocksCache || Date.now() - clocksAt >= 5000) { clocksAt = Date.now(); clocksCache = call("settings_get"); } // in parallel with dash
    const pending = clocksCache;
    const d = await call("dash");
    if (!ok(d)) { if (!lastDash) { set($("#sub"), "Can't reach the menu bar app"); shown(); } return; }
    const s = await pending;
    if (ok(s)) {
      clocksLast = Array.isArray(s.clocks) ? s.clocks : [];
      weatherUnit = s.weather && s.weather.unit === "F" ? "F" : "C";
      weatherRefreshMin = (s.weather && Number(s.weather.refresh_min)) || 15;
      pluginsOv = !!s.plugins_ov;
      pluginsTools = !!s.plugins_tools;
    } else if (clocksCache === pending) clocksCache = null;
    d.clocks = clocksLast;
    if (smart == null) { smart = ""; call("smart").then((r) => { if (ok(r) && r) smart = r; }); }
    if (window.__FOCUS && !focusModule.done) { focusModule.done = true; pendingFocus = window.__FOCUS; }
    scheduleRender(d);
    shown();
  }
  // A dashboard kept ready after closing comes back: fresh data first, then the window shows.
  window.__reopen = async (f) => {
    Object.assign(peaks, { since: Date.now(), cpu: 0, mem: 0, down: 0, up: 0, temp: 0 });
    window.__hidden = false; shown.done = false; clocksCache = null; // world clocks may have changed meanwhile
    if (f) { focusModule.done = true; pendingFocus = f; } // applied after the fresh render, not under the old one (#121)
    await tickOnce(); // straight away, even if an older tick is still waiting for its answer
    tools.loadApps?.(); // the menu bar app list may have changed while the dashboard was away
    const a = $(".app"); if (a) { a.style.animation = "none"; void a.offsetWidth; a.style.animation = ""; } // materialise again
  };
  console.assert((() => {
    const base = { snap: { cpu: 10, mem_used: 1, mem_total: 8, disk_used: 10, disk_total: 100, mem_pressure: 1, uptime: 60, bluetooth: [] }, ping: { targets: [] } };
    const fine = healthCheck(base), hot = healthCheck({ ...base, snap: { ...base.snap, cpu: 95, disk_used: 97 } }), spike = healthCheck({ ...base, snap: { ...base.snap, cpu: 99, cpu_hist: [5, 5, 5, 99] } });
    return !fine.length && hot.length === 2 && hot[0].lv === "bad" && !spike.length;
  })(), "healthCheck");
  applyTheme(); applyMotion();
  if (VIEW === "settings") {
    buildSettings();
    // The settings window also stays hidden until its first frame exists (no blank white window).
    requestAnimationFrame(() => requestAnimationFrame(() => native("popover_ready"))); setTimeout(() => native("popover_ready"), 30);
  }
  else { buildPopover(); tick(); setInterval(tick, 1000); }
})();
