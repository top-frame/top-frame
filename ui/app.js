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
    { id: "clock", name: "World clocks", icon: "globe", body: clockBody, face: (s, d) => { const z = (d.clocks || [])[0]; return z ? [clockTime(z) || "?", cityOf(z), ""] : ["—", "Add a city in Settings › General", ""]; } },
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
      <main><div id="badnote" class="banner" role="status" hidden></div>${TABS.map((t) => `<section id="p-${t}" role="tabpanel" aria-labelledby="tab-${t}" class="pane"></section>`).join("")}</main>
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
    const app = $(".app"); if (!app || $(".cmdk", app)) return;
    const previous = opener || document.activeElement;
    // The hints show the saved shortcuts, so they are read before the list is built.
    const [s, defs] = await Promise.all([call("settings_get"), call("hotkeys_default")]);
    if ($(".cmdk", app)) return;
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
      box.classList.add("out");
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
    const app = $(".app"); if (!app || $(".cmdk", app)) return;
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
    const c = card("System history · 24 hours", "activity");
    const summary = el("div", "sub", "Loading local history…"), track = el("div", "dvr-track"), range = el("input"), details = el("div"), actions = el("div", "pill"), msg = el("div", "msg");
    range.type = "range"; range.min = 0; range.max = 0; range.value = 0; range.setAttribute("aria-label", "History time");
    range.addEventListener("input", () => { dvrIndex = Number(range.value); drawDvrPoint(); });
    const procName = (entry) => { const v = Array.isArray(entry) ? entry[0] : entry; return v?.name ? `${v.name}${v.pid ? ` · ${v.pid}` : ""}` : typeof v === "string" ? v : "—"; };
    const point = (r) => { if (!r) return; const stamp = new Date(r.ts * 1000).toLocaleString(), top = r.top || {}; details.replaceChildren(kvEl([["Time", stamp], ["CPU", pct(r.cpu)], ["GPU", r.gpu == null ? "—" : pct(r.gpu)], ["Memory", r.mem == null ? "—" : gbn(r.mem) + " GB"], ["Disk read / write", `${rate(r.read)}/s · ${rate(r.write)}/s`], ["Network down / up", `${rate(r.down)}/s · ${rate(r.up)}/s`], ["Battery", r.battery == null ? "—" : pct(r.battery)], ["Temperature", r.temp == null ? "—" : tmp(r.temp)], ["Power · system / adapter", `${r.system_watts == null ? "—" : r.system_watts.toFixed(1) + " W"} · ${r.charger_watts == null ? "—" : r.charger_watts.toFixed(1) + " W"}`], ["Top CPU / memory / disk", `${procName(top.cpu)} · ${procName(top.mem)} · ${procName(top.disk)}`], ["Events", (r.marks || []).join(", ") || "None"]])); set(summary, stamp); };
    const drawDvrPoint = () => point(dvrRows[dvrIndex]);
    const exportSpan = el("select"), exportFormat = el("select");
    exportSpan.setAttribute("aria-label", "Incident report window");
    exportFormat.setAttribute("aria-label", "Incident report format");
    [[300, "±5 minutes"], [0, "Selected sample"], [900, "±15 minutes"], [3600, "±1 hour"]].forEach(([v, label]) => { const o = el("option", "", label); o.value = v; exportSpan.append(o); });
    [["md", "Markdown"], ["json", "JSON"]].forEach(([v, label]) => { const o = el("option", "", label); o.value = v; exportFormat.append(o); });
    const exportBtn = btn("Export incident report", async () => {
      const r = dvrRows[dvrIndex];
      if (!r) { msg.className = "msg"; msg.textContent = "No history to export yet."; return; }
      const out = await call("dvr_export", { ts: r.ts, span: Number(exportSpan.value), format: exportFormat.value });
      say(msg, out, "Incident report exported");
    }, "primary");
    exportBtn.disabled = true; // enabled once a history record is loaded
    actions.append(btn("Refresh", () => loadDvr(true)), exportSpan, exportFormat, exportBtn);
    c.append(summary, track, range, details, actions, msg); p.append(c);
    const batteryCard = card("Battery health · months", "batt"), diskCard = card("SSD health · days", "disk"), powerCard = card("System power · 24 hours", "bolt");
    batteryCard.append(el("div", "sub", "Health capacity and cycle trend"), el("div", "history-chart")); diskCard.append(el("div", "sub", "SMART wear and written data"), el("div", "history-chart")); powerCard.append(el("div", "sub", "System watts by sample"), el("div", "history-chart")); p.append(batteryCard, diskCard, powerCard);
    tools.dvr = { c, track, range, summary, drawDvrPoint, batteryCard, diskCard, powerCard, exportBtn };
  }
  function historyChart(c, rows, field, unit) {
    const chart = $(".history-chart", c); if (!chart) return;
    const values = (rows || []).filter((x) => Number.isFinite(x[field]));
    if (!values.length) { chart.replaceChildren(el("div", "sub", "No history available")); return; }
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
    if (dvrRows.length) tools.dvr.drawDvrPoint(); else set(tools.dvr.summary, "No history recorded yet.");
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

  // ------------------------------------------------------------ lid action (shared by the dashboard and settings)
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
    const flags = { "system stats": plat.system_stats, sensors: plat.sensors, battery: plat.battery, "Wi-Fi": plat.wifi, "hide icons": plat.icon_hiding, "keep awake": plat.keep_awake, "call and audio triggers": plat.call_audio_triggers, "charge limit": plat.charge_limit, "lid action": plat.lid_action };
    const missing = Object.keys(flags).filter((k) => !flags[k]);
    const card = existing || (() => {
      const c = tpl(`<div class="card pnote" id="platform-note"><div class="ch"><div class="ib sq" style="--t:#8e8e93">${icon("info")}</div><b>Portable build</b></div><div class="sub"></div><div class="msg"></div></div>`);
      host.prepend(c);
      return c;
    })();
    const where = plat.os === "windows" ? "on Windows" : plat.os === "linux" ? "on Linux" : "on this platform";
    set($(".sub", card), `Top Frame ${where} shares the dashboard, settings, plugins, history and CLI. The parts that talk to the system are still macOS only.`);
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
  const MODS = [["cpu", "CPU"], ["mem", "Memory"], ["gpu", "GPU"], ["disk", "Disk"], ["net", "Network speed"], ["batt", "Battery"], ["ping", "Ping"], ["temp", "CPU temperature"], ["wifi", "Wi-Fi signal"], ["clock", "Clock"], ["timer", "Timer"], ["awake", "Keep awake (click toggles)"], ["power", "Power draw (W)"], ["fan", "Fan speed"], ["date", "Date"], ["today", "Data used today"], ["load", "Load average"], ["privacy", "Camera and mic in use"], ["vpn", "VPN status and exit location"], ["meeting", "Next meeting (needs Calendars access)"], ["reminders", "Reminders due (needs Reminders access)"], ["focus", "Focus status (needs Full Disk Access)"], ["btbatt", "Bluetooth batteries"], ["audio", "Audio output"], ["weather", "Weather (set a location below)"], ["timemachine", "Time Machine"], ["countdown", "Countdown"]];
  const appNames = {};
  const EXTRA_NAMES = { airdrop: "AirDrop", lock: "Lock screen" };
  const isExtra = (id) => id in EXTRA_NAMES || /^(app|sc|sep):/.test(id);
  const modName = (id) => (MODS.find((m) => m[0] === id) || [])[1] || EXTRA_NAMES[id]
    || (id.startsWith("app:") ? "Open " + (appNames[id.slice(4)] || id.slice(4)) : id.startsWith("sc:") ? "Shortcut: " + id.slice(3) : id.startsWith("sep:") ? "Separator" : id);
  const STYLES = [["auto", "Default"], ["text", "Number only"], ["gauge", "Number + bar"], ["ring", "Number + ring"], ["pie", "Number + pie"], ["bars", "History bars"], ["line", "History line"], ["status", "Status dot (latency and loss)"]];
  // What each module can draw; modules missing here have one fixed look.
  const ONE = ["auto", "text", "gauge", "ring", "pie"], ALL = [...ONE, "bars", "line"];
  const STYLE_OPTS = { cpu: ALL, mem: ALL, gpu: ALL, ping: [...ALL, "status"], net: ["auto", "text", "bars", "line"], batt: ["auto", "text", "ring", "pie"], disk: ONE, temp: ONE, power: ONE, fan: ONE, timer: ONE, load: ONE, vpn: ["auto", "text"] };
  const MENU_NAMES = [["stats", "Stats rows"], ["sparkline", "Ping graph and loss"], ["copy", "Copy stats"], ["numbers", "Numbers only"], ["hide", "Hide icons"], ["awake", "Keep awake"], ["powerbank", "Power bank mode"], ["lid", "Lid action"], ["schedule", "Scheduled power"], ["timer", "Timer"], ["pause", "Pause monitoring"]];
  const SYS = [[2, "Clock"], [8, "Control Center"], [6, "Wi-Fi"], [1, "Bluetooth"], [0, "Battery"], [5, "Sound"], [3, "Displays"], [4, "Keyboard"], [7, "Screen Mirroring"]];
  const SYS_ICON = { 2: "clock", 8: "sliders", 6: "wifi", 1: "bt", 0: "batt", 5: "music", 3: "sun", 4: "keyboard", 7: "laptop" };
  const SPEEDS = [[1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"]];
  // [id, title, icon, tile colour, lead]
  // Grouped in the sidebar under the heading in NAV_GROUP (none for the everyday ones at the top).
  const SECTIONS = [
    ["general", "General", "sliders", "#8e8e93", "Startup, updates, timers, screenshots and monitoring."],
    ["appearance", "Appearance", "palette", "#ff2d55", "Themes, accent colour, text size and density."],
    ["dashboard", "Dashboard", "gauge", "#30b0c7", "Simple numbers or detailed cards, and what each one shows."],
    ["menubar", "Menu bar", "menubar", "#0a84ff", "What shows in the menu bar and how it looks."],
    ["hide", "Hide icons", "eyeoff", "#af52de", "Tuck other apps' menu bar icons away until you need them."],
    ["keys", "Shortcuts", "keyboard", "#64748b", "Keyboard shortcuts that work in any app."],
    ["battery", "Battery", "batt", "#34c759", "Charge, health, what charging gently saved, the time spent on AC, and the charge limit."],
    ["awake", "Keep awake", "power", "#ff9500", "Keep the Mac from sleeping, for a while or while something runs."],
    ["powerbank", "Power bank", "batt", "#ff9f0a", "Charge a phone from the Mac in a bag without heating it up."],
    ["lid", "Lid action", "laptop", "#5856d6", "Power off or restart when you close the lid. Arms itself at every launch once the power helper is installed."],
    ["schedule", "Scheduled power", "clock", "#ff9500", "Power off or restart at a clock time, every day or just once. Off by default; a missed time is skipped, never run late."],
    ["ping", "Network", "activity", "#34c759", "Ping hosts, packet loss, DNS and data usage."],
    ["alerts", "Alerts", "bell", "#ff3b30", "Notifications when something needs your attention. Off by default."],
    ["dvr", "System history", "activity", "#34c759", "The last 24 hours of CPU, memory, battery and disk, with an incident report you can export."],
    ["plugins", "Plugins", "plug", "#af52de", "Local plugin panels. They read the dashboard and never leave the Mac."],
    ["thanks", "Thanks", "heart", "#ff375f", "Top Frame is free because of the people and projects below."],
    ["about", "About", "info", "#636366", "Version, updates, backup and scripting."],
  ];
  const NAV_GROUP = { battery: "Power", ping: "Monitoring", plugins: "More" };
  /** Sections most people never open: listed only with "Show advanced settings" (search still finds them). */
  const NAV_ADV = new Set(["powerbank", "lid", "schedule"]);
  /** Marks a group or row as advanced: shown only with "Show advanced settings". */
  const adv = (n) => { n.classList.add("adv"); return n; };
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
  /** Rows that only act while a switch above them is on: dimmed and disabled while it is off. */
  const gateRows = (rows) => (on) => rows.forEach((r) => {
    r.style.opacity = on ? "" : ".5"; r.style.pointerEvents = on ? "" : "none";
    r.querySelectorAll("input, select, button").forEach((c) => (c.disabled = !on));
  });
  function row(title, sub, control) {
    const r = el("div", "set"), t = el("div", "t");
    const name = el("span", "", title); name.id = "set-t" + (++rowSeq); t.append(name);
    let subEl = null;
    if (sub) { subEl = el("small", "", sub); subEl.id = name.id + "-d"; t.append(subEl); }
    const isChangedSetting = control?._settingPath && (() => { const d = control._settingPath.reduce((v, k) => v?.[k], DEFAULTS); const current = control._settingPath.reduce((v, k) => v?.[k], S); return d !== undefined && JSON.stringify(d) !== JSON.stringify(current); })();
    const isChangedPref = control?._prefKey && pref(control._prefKey, control._prefDefault) !== control._prefDefault;
    r.append(t); if (control) { r.append(control); labelRow(control, name.id, subEl && subEl.id); }
    if (isChangedSetting || isChangedPref) {
      r.classList.add("modified"); t.append(el("span", "modified-mark", "Modified"));
      const reset = btn("Reset", () => resetRow(control), "mini"); reset.setAttribute("aria-label", "Reset to its default value"); reset.title = `Reset ${title} to its default`; r.append(reset);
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
  const group = (title, ...rows) => { const c = el("section", "group"); if (title) c.append(el("h2", "", title)); c.append(...rows); return c; };
  const note = (t, err) => el("div", "msg" + (err ? " err" : ""), t);
  /** Checkbox chips for a comma list in web storage (shared with the dashboard). `hiddenList`: the list names what is unticked. */
  /** A choice as picture cards (a tiny menu bar that shows the option), like a segmented control you can see. */
  function optionCards(opts, get, setv) {
    const box = el("div", "optcards"); box.setAttribute("role", "radiogroup");
    const draw = () => box.replaceChildren(...opts.map(([v, label, kind]) => {
      const on = String(get()) === String(v);
      const b = tpl(`<button class="optcard" role="radio"><div class="optprev"><div class="optbar"><i></i><i></i><i></i><em>›</em><i></i><i></i><i></i></div></div><span></span></button>`);
      b.dataset.kind = kind || v; $("span", b).textContent = label; b.classList.toggle("on", on); b.setAttribute("aria-checked", String(on)); b.tabIndex = on ? 0 : -1;
      b.addEventListener("click", () => { setv(v); draw(); box.querySelector(".on")?.focus(); });
      b.addEventListener("keydown", (e) => { const i = opts.findIndex(([x]) => String(x) === String(v)), n = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0; if (n) { e.preventDefault(); setv(opts[(i + n + opts.length) % opts.length][0]); draw(); box.querySelector(".on")?.focus(); } });
      return b;
    }));
    draw(); return box;
  }
  function prefChips(k, d, items, hiddenList) {
    const box = el("div", "mods"), cur = () => pref(k, d).split(",").filter(Boolean);
    items.forEach(([id, label]) => box.append(checkLabel(label, cur().includes(id) !== hiddenList, (on) => {
      const list = cur().filter((x) => x !== id);
      if (on !== hiddenList) list.push(id);
      setPref(k, list.join(",") || ","); // "," keeps an empty list from falling back to the default
      flash("Saved");
    })));
    return box;
  }

  function dashboardGroups() {
    const viewSel = prefSelect([["simple", "Simple: just the numbers"], ["detailed", "Detailed: cards with graphs"]], "view", "detailed");
    const tiles = el("div", "set col"); tiles.append(el("div", "t", "Numbers in the simple view"), prefChips("tiles", TILE_DEFAULT, TILES, false));
    const cards = el("div", "set col"); cards.append(el("div", "t", "Cards in the detailed view"), prefChips("cards", CARDS_OFF, CARDS, true));
    return [
      group("View",
        row("Dashboard style", "Simple shows only percentages and values, like a status board. Also on the Overview tab", viewSel),
        row("Tile size", "Compact fits three tiles per row", prefSelect([["", "Large"], ["compact", "Compact"]], "tilesize", "")),
        tiles, cards, note("Click a tile to see its details. Cards with no data on this Mac (no GPU, no battery…) stay hidden either way.")),
      group("History", row("Record local system history", "Stores 10-second samples on this Mac. Off by default; uses local disk while enabled.", onoff(S, "dvr_enabled")), row("Timeline replay", "Keep scrubbable gauge samples so the dashboard can look back at any moment. Off by default; shares the DVR's two-day window.", onoff(S, "timeline_enabled")), row("Keep recordings for", "Days of history kept on this Mac, today included; older recordings are deleted once a day. 2 is the old fixed 48 hours", amount(S, "dvr_keep_days", 1, 30, "days")), (() => { const u = el("div", "sub", "Reading disk use…"); call("dvr_usage").then((n) => { u.textContent = ok(n) ? `Recordings are using ${size(n)} on disk.` : ""; }); return u; })(), row("Track agent sessions", "Local session timeline and resource peaks", onoff(S, "agent_history")), row("Memory leak window", "0 disables trend alerts; 1–24 hours of process history", amount(S, "leak_hours", 0, 24, "h"))),
      group("Units",
        row("Temperature", null, prefSelect([["c", "Celsius"], ["f", "Fahrenheit"]], "temp", "c")),
        row("Network speeds", null, prefSelect([["bytes", "Bytes (MB/s)"], ["bits", "Bits (Mbit/s)"]], "units", "bytes"))),
      group("Motion", (() => { const w = el("div", "set col"); w.append(el("div", "t", "Animation"), optionCards([["off", "Instant", "m-off"], ["snappy", "Snappy", "m-snappy"], ["expressive", "Expressive", "m-expr"]], () => pref("animation", "snappy"), (v) => { setPref("animation", v); applyMotion(); flash("Saved"); })); return w; })()),
      adv(group("Memory",
        row("Keep the dashboard ready after closing", "Reopening within this time is instant; after it, all its memory is freed. Off is lightest", select([[0, "Off"], [5, "5 s"], [15, "15 s"], [30, "30 s"], [60, "1 min"]], () => S.ui_keep_s ?? 5, (v) => (S.ui_keep_s = v))))),
      (() => {
        const I = S.insights, box = el("div");
        const drawI = () => {
          const sw = onoff(I, "enabled"); sw.addEventListener("change", () => drawI());
          const rows = [row("System insights", "Disk fill forecast, disk health (SMART), thermal history, memory growth, crash digest and listening ports. Off by default: nothing is sampled or run while off", sw)];
          if (I.enabled) rows.push(
            ...["disk_forecast|Disk fill forecast|How fast the boot volume fills, and the date it would be full", "smart|Disk health (SMART)|The disk's own health verdict, in plain words", "thermal_history|Thermal history|Has the Mac been slowing itself down, and for how long", "memory_leaks|Memory growth|Which apps are growing, and how fast, in MB/min", "crash_digest|Crash digest|What has been crashing lately (DiagnosticReports)", "ports|Listening ports|Which TCP ports are listening, and what opened or closed"].map((s) => { const [k, t, sub] = s.split("|"); return row(t, sub, onoff(I, k)); }),
            row("Forecast window", "Days of disk history to average", amount(I, "forecast_days", 7, 365, "days")),
            row("Crash window", "Days of crash reports to scan", amount(I, "crash_days", 1, 90, "days")),
            row("Watch apps above", "Only processes using at least this much memory are watched for growth", amount(I, "leak_floor_mb", 50, 64000, "MB")));
          box.replaceChildren(...rows);
        };
        drawI();
        return group("System insights", box);
      })(),
    ];
  }

  // Gap between menu bar icons (NSStatusItemSpacing). Picking one applies it at once: it writes
  // the setting and restarts the system's menu bar items, so the change shows straight away.
  const GAPS = [[4, "Tight"], [8, "Compact"], [12, "Roomy"], [null, "macOS default"]];
  function spacingRow() {
    const prev = tpl(`<div class="mbprev" aria-hidden="true">${["activity", "bt", "wifi", "batt"].map(icon).join("")}<b>9:41</b></div>`);
    const seg = el("div", "vseg"); seg.setAttribute("role", "radiogroup"); seg.setAttribute("aria-label", "Icon spacing");
    let cur = null;
    // macOS draws its default at about 16 pt; the preview shows that.
    const show = (v) => { cur = v; prev.style.setProperty("--g", v ?? 16); $$("button", seg).forEach((b) => { const on = b.value === String(v); b.classList.toggle("on", on); b.setAttribute("aria-checked", on); }); };
    const draw = () => {
      const opts = GAPS.some(([v]) => v === cur) ? GAPS : [...GAPS.slice(0, -1), [cur, cur + " px"], GAPS.at(-1)].sort((a, b) => (a[0] ?? 99) - (b[0] ?? 99));
      seg.replaceChildren(...opts.map(([v, label]) => {
        const b = el("button", "", label); b.value = String(v); b.setAttribute("role", "radio");
        b.addEventListener("click", async () => {
          if (v === cur || seg.classList.contains("busy")) return;
          const was = cur; show(v); seg.classList.add("busy");
          const r = await call("icon_spacing_set", { px: v });
          const r2 = ok(r) ? await call("menubar_restart") : r;
          seg.classList.remove("busy");
          if (ok(r2)) flash(v == null ? "Back to macOS's spacing" : `Icons ${v} px apart`); else { show(was); flash(errText(r2)); }
        });
        return b;
      }));
      show(cur);
    };
    draw();
    call("icon_spacing_get").then((v) => { if (ok(v)) { cur = v; draw(); } });
    const r = el("div", "set col");
    const t = el("div", "t", "Icon spacing"); t.append(el("small", "", "Room between all menu bar icons. The system's icons change at once; other apps' follow when they restart."));
    r.append(t, wrapEl("spc", seg, prev));
    return r;
  }

  function menuBarGroups() {
    const order = () => [...S.bar, ...MODS.map((m) => m[0]).filter((m) => !S.bar.includes(m))];
    const wrap = el("div", "mods2");
    const redraw = () => {
      wrap.replaceChildren(...order().map((id) => {
        const on = S.bar.includes(id), name = modName(id), r = el("div", "modrow" + (on ? "" : " off")), extra = isExtra(id);
        const cb = checkbox("", on);
        cb.setAttribute("aria-label", name);
        cb.addEventListener("change", () => { S.bar = cb.checked ? [...S.bar, id] : S.bar.filter((m) => m !== id); save(); redraw(); });
        const opts = STYLE_OPTS[id], styles = STYLES.filter(([v]) => opts && opts.includes(v));
        const sel = extra || !opts ? el("span") : select(styles, () => (styles.some(([v]) => v === S.widgets[id]) ? S.widgets[id] : "auto"), (v) => { if (v === "auto") delete S.widgets[id]; else S.widgets[id] = v; });
        if (sel.tagName === "SELECT") sel.setAttribute("aria-label", name + " style");
        if (S.bar_text_only && opts) sel.disabled = true;
        const up = btn("↑", () => { const i = S.bar.indexOf(id); if (i > 0) { [S.bar[i - 1], S.bar[i]] = [S.bar[i], S.bar[i - 1]]; save(); redraw(); } }, "mini"); up.setAttribute("aria-label", "Move " + name + " up");
        const dn = btn("↓", () => { const i = S.bar.indexOf(id); if (i >= 0 && i < S.bar.length - 1) { [S.bar[i + 1], S.bar[i]] = [S.bar[i], S.bar[i + 1]]; save(); redraw(); } }, "mini"); dn.setAttribute("aria-label", "Move " + name + " down");
        // F13: an SF Symbol name or one emoji replaces the module's drawn face (drawn in Rust).
        let iconIn = null;
        if (!extra) {
          iconIn = el("input", "iconin"); iconIn.type = "text"; iconIn.value = (S.bar_icons || {})[id] || ""; iconIn.placeholder = "Icon"; iconIn.title = "SF Symbol name (like bolt.fill) or one emoji";
          iconIn.setAttribute("aria-label", name + " icon");
          iconIn.addEventListener("change", () => {
            S.bar_icons = S.bar_icons || {};
            const v = iconIn.value.trim();
            // Mirrors settings::valid_icon: an SF Symbol name (ASCII letters, digits and . - _, two
            // to sixteen characters) or one glyph. Anything else would be dropped on the next load.
            const good = !v || (v.length <= 16 && /^[A-Za-z0-9._-]{2,}$/.test(v)) || [...v].length === 1;
            if (!good) { iconIn.value = S.bar_icons[id] || ""; flash("Use an SF Symbol like bolt.fill, or one emoji"); return; }
            if (v) S.bar_icons[id] = v; else delete S.bar_icons[id];
            save();
          });
        }
        r.append(cb, el("span", "grow", name), iconIn || el("span"), sel, up, dn); up.disabled = dn.disabled = !on; return r;
      }));
    };
    redraw();
    const sel = choose([["items", "Separate items"], ["single", "One combined item"]], S, "bar_mode", "items");
    const modsRow = el("div", "set col"); modsRow.append(el("div", "t", "Tick what to show, then set the order and the look"), wrap);
    const add = (id) => { if (!S.bar.includes(id)) { S.bar = [...S.bar, id]; save(); redraw(); } };
    const appSel = el("select"), scIn = el("input");
    scIn.type = "text"; scIn.placeholder = "Shortcut name";
    call("running_apps").then((a) => { if (!ok(a)) return; a.forEach((x) => (appNames[x.id] = x.name)); redraw(); appSel.replaceChildren(el("option", "", "Pick an app…"), ...a.filter((x) => x.id !== "com.apple.systemuiserver").map((x) => { const o = el("option", "", x.name); o.value = x.id; return o; })); });
    appSel.addEventListener("change", () => { if (appSel.value) add("app:" + appSel.value); appSel.selectedIndex = 0; });
    const extrasRows = [
      row("App launcher", "The app's icon in the menu bar: a click opens it. Also the fix for apps whose own icon cannot be hidden", appSel),
      row("Shortcut button", "Runs a Shortcut from the Shortcuts app", wrapEl("pill", scIn, btn("Add", () => { const n = scIn.value.trim(); if (n) { add("sc:" + n); scIn.value = ""; } }))),
      row("Separator", "A thin divider; ⌘-drag it anywhere", btn("Add", () => { let n = 1; while (S.bar.includes("sep:" + n)) n++; add("sep:" + n); })),
      row("AirDrop · Lock screen", null, wrapEl("pill", btn("Add AirDrop", () => add("airdrop")), btn("Add Lock", () => add("lock")))),
    ];
    // F12: the countdown list editor. Rows with a blank label or a bad date are dropped by the backend.
    const cdEditor = () => {
      const list = el("div", "mods2");
      const draw = () => {
        S.countdowns = Array.isArray(S.countdowns) ? S.countdowns : [];
        const rows = S.countdowns.map((c, i) => {
          const r = el("div", "modrow"), label = el("input"), date = el("input");
          label.type = "text"; label.maxLength = 24; label.value = c.label || ""; label.placeholder = "Label"; label.setAttribute("aria-label", "Countdown label");
          label.addEventListener("change", () => { c.label = label.value.trim(); save(); });
          date.type = "date"; date.value = c.date || ""; date.setAttribute("aria-label", "Countdown date");
          date.addEventListener("change", () => { c.date = date.value; save(); });
          r.append(btn("Remove", () => { S.countdowns.splice(i, 1); save(); draw(); }, "mini"), label, date);
          return r;
        });
        list.replaceChildren(...rows, wrapEl("pill", btn("Add countdown", () => { S.countdowns = [...S.countdowns, { label: "", date: "" }]; draw(); })));
      };
      draw();
      return list;
    };
    // F14: priority order (highest first = created first = rightmost = trimmed last by macOS).
    const priWrap = el("div", "mods2");
    const priOrder = () => { const base = S.bar.filter((id) => !isExtra(id)), pr = (S.bar_priority || []).filter((id) => base.includes(id)); return [...pr, ...base.filter((id) => !pr.includes(id))]; };
    const drawPri = () => {
      const list = priOrder();
      priWrap.replaceChildren(...(list.length ? list.map((id, i) => {
        const r = el("div", "modrow"), name = modName(id);
        const up = btn("↑", () => { const l = priOrder(); [l[i - 1], l[i]] = [l[i], l[i - 1]]; S.bar_priority = l; save(); drawPri(); }, "mini"), dn = btn("↓", () => { const l = priOrder(); [l[i + 1], l[i]] = [l[i], l[i + 1]]; S.bar_priority = l; save(); drawPri(); }, "mini");
        up.disabled = i === 0; dn.disabled = i === list.length - 1;
        up.setAttribute("aria-label", "Give " + name + " higher priority"); dn.setAttribute("aria-label", "Give " + name + " lower priority");
        r.append(el("span", "grow", name), el("span", "mut small", i === 0 ? "kept longest" : i === list.length - 1 ? "dropped first" : ""), up, dn); return r;
      }) : [el("div", "sub", "No fixed modules in the bar yet.")]));
    };
    drawPri();
    return [
      group("Look",
        row("Numbers only", "Just the percentages and values: no graphs, bars or rings", toggle(() => S.bar_text_only, (v) => { S.bar_text_only = v; redraw(); })),
        row("Show labels", "A small CPU / MEM label above each value", onoff(S, "bar_labels")),
        row("12-hour clock", "For the Clock module", onoff(S, "clock_12h")),
        adv(row("Loss beside the ping", "Packet loss after the latency, shown only when it is above zero", onoff(S, "ping_loss_in_bar"))),
        adv(row("Power gauge full scale", "The wattage that fills the power gauge", amount(S, "power_full_w", 50, 1000, " W"))),
        adv(row("Temperature gauge full scale", "The temperature that fills the gauge", amount(S, "temp_full_c", 50, 150, " °C"))),
        adv(row("Separator strength", "How dark the separators are", amount(S, "sep_opacity", 10, 100, "%"))),
        row("Layout", "One item per module, or everything in one item", sel),
        spacingRow(),
        row("Update every", "Longer intervals use less energy", choose(SPEEDS, S, "bar_interval_s")),
        adv(row("On battery, update every", "Saves battery while unplugged", choose([[0, "Same as above"], [10, "10 s"], [30, "30 s"], [60, "1 min"]], S, "battery_interval_s", 0)))),
      group("Modules", modsRow, note("Type an SF Symbols name (like bolt.fill) or one emoji in a module's Icon box to replace its look. Leave it empty for the normal face.")),
      group("Countdowns", cdEditor(), note("The bar shows the nearest one as 12d, or today on the day. Past countdowns drop off the bar.")),
      group("When the bar runs out of room",
        row("Keep my priority modules", "Keep the modules you rank highest visible on the right, and let the lowest-priority ones be hidden first when the bar runs out of room", onoff(S, "bar_overflow")),
        priWrap,
        note("macOS decides what fits; Top Frame cannot count the room. Ranked highest = created rightmost, which is the end macOS trims last. A chevron listing the trimmed modules is not built yet.")),
      group("Weather & Time Machine",
        row("Weather location", "A city (Berlin) or literal lat,lon (52.52,13.41). Empty makes no request", (() => {
          // Mirrors weather::valid_location: empty, or valid lat,lon, or a name of letters, digits
          // and , . - ' ’ (at most 64). A value the tray would silently clear is refused here,
          // with the last good one put back and a line saying why.
          const locOk = (v) => {
            if (v === "") return true;
            if (v.length > 64) return false;
            const m = /^\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*$/.exec(v);
            if (m) { const lat = Number(m[1]), lon = Number(m[2]); return lat >= -90 && lat <= 90 && lon >= -180 && lon <= 180; }
            return /^[\p{L}\p{N} .,'-’]+$/u.test(v);
          };
          const wrapLive = el("span", "col"), i = el("input"), m = el("small", "mut");
          i.type = "text"; i.value = S.weather.location || ""; i.placeholder = "Berlin or 52.52,13.41"; i.setAttribute("aria-label", "Weather location");
          i.addEventListener("change", () => {
            const v = i.value.trim();
            if (!locOk(v)) {
              m.textContent = v.length > 64 ? "At most 64 characters." : "Use a city name (letters, spaces, . , - '), or coordinates like 52.52,13.41 (latitude -90 to 90, longitude -180 to 180).";
              i.value = S.weather.location || "";
              return;
            }
            m.textContent = ""; S.weather.location = v; save();
          });
          wrapLive.append(i, m); return wrapLive;
        })()),
        row("Temperature unit", null, choose([["C", "Celsius (°C)"], ["F", "Fahrenheit (°F)"]], S.weather, "unit", "C")),
        row("Refresh weather every", null, amount(S.weather, "refresh_min", 5, 120, "min")),
        row("Air quality (U.S. AQI)", "Show the U.S. EPA Air Quality Index with the weather. A second Open-Meteo request; off by default", onoff(S.weather, "air_quality")),
        row("Refresh air quality every", null, amount(S.weather, "air_refresh_min", 5, 120, "min")),
        row("Time Machine: warn when older than", "Hours since the last backup; 0 never warns", amount(S.timemachine, "stale_hours", 0, 8760, "h"))),
      group("Bluetooth & audio",
        row("Bluetooth batteries: show device", "Empty shows the connected device with the lowest battery. A device name picks that one", text(() => S.bt_device || "", (v) => (S.bt_device = v.trim()), "Magic Keyboard")),
        row("Read Bluetooth every", null, amount(S, "bt_interval_s", 15, 3600, "s")),
        row("Read the audio output every", null, amount(S, "audio_interval_s", 1, 3600, "s"))),
      group("Battery insights",
        row("Power log", "Read the macOS power log for sleep and wake reasons. Takes about 15 seconds of CPU and disk, is read at most every 5 minutes, and only while this is on", onoff(S.battery, "power_log")),
        row("End of life at", "% battery health that counts as worn out for the aging forecast (50\u201395)", amount(S.battery, "eol_pct", 50, 95, "%")),
        row("Charge graph window", "Minutes of battery history shown on the charge-rate graph (60\u20131440)", amount(S.battery, "graph_minutes", 60, 1440, "min"))),
      group("Right-click menu", (() => {
        const box = el("div", "mods"), w = el("div", "set col");
        MENU_NAMES.forEach(([id, label]) => box.append(checkLabel(label, !(S.menu_hide || []).includes(id), (on) => { S.menu_hide = (S.menu_hide || []).filter((x) => x !== id); if (!on) S.menu_hide.push(id); save(); })));
        w.append(el("div", "t", "Items the menu shows"), box); return w;
      })()),
      adv(group("Extras", ...extrasRows, note("App launchers, Shortcut buttons, separators, AirDrop and Lock. Each gets its own item; untick one above to remove it."))),
      group("Troubleshooting", row("Items not showing?", "macOS 26 and later ask you to allow each app under System Settings › Menu Bar. A full menu bar also hides items: show fewer modules.", btn("Open Menu Bar settings", () => call("open_menubar_settings")))),
    ];
  }

  // "to" may be 24 (midnight at the end of the day); the backend accepts 0-23 for "from" and 0-24 for "to" (#89).
  const hourSel = (o, k, end) => choose(Array.from({ length: end ? 25 : 24 }, (_, h) => [h, h === 24 ? "24:00 (midnight)" : String(h).padStart(2, "0") + ":00"]), o, k);
  // One row per mode: which alert kinds it still shows (settings `alerts.mode_groups`, keyed by mode).
  const ALERT_MODES = [["gaming", "Gaming"], ["work", "Work"], ["meeting", "Meeting"], ["battery_saver", "Battery Saver"], ["cooldown", "Cooldown"]];
  const ALERT_KINDS = [["battery", "Battery"], ["thermal", "Thermal"], ["network", "Network"], ["other", "Other"]];
  function modeAlertRows(A) {
    A.mode_groups = A.mode_groups || {};
    const all = () => ALERT_KINDS.map(([k]) => k);
    return ALERT_MODES.map(([key, label]) => {
      const box = el("div", "mods"), on = new Set(A.mode_groups[key] || all());
      ALERT_KINDS.forEach(([k, name]) => box.append(checkLabel(name, on.has(k), (v) => {
        const set = new Set(A.mode_groups[key] || all());
        if (v) set.add(k); else set.delete(k);
        A.mode_groups[key] = all().filter((x) => set.has(x));
        save();
      })));
      return row(label, null, box);
    });
  }
  const ALERT_OUTCOME = { shown: "Shown", held: "Held", blocked_by_mode: "Blocked by mode" };
  // The recent notices (alert_history), newest first. Kept in memory: Clear is the only way to drop them early.
  function alertHistoryGroup() {
    const list = el("div", "list");
    const draw = async () => {
      const r = await call("alert_history");
      if (!ok(r)) return;
      const when = (at) => new Date(at * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
      list.replaceChildren(...(r.length ? r.map((e) => liRow(e.title, `${when(e.at)} · ${ALERT_OUTCOME[e.outcome] || e.outcome}${e.reason ? ` (${e.reason})` : ""}`)) : [note("No alerts yet this session.")]));
    };
    const clear = btn("Clear", async () => { await call("alert_history_clear"); draw(); });
    draw();
    return group("Recent alerts", note("The last 50 notices, newest first. Kept in memory only: they are gone when Top Frame quits."), list, wrapEl("pill", clear));
  }
  // The optional webhook (alerts.webhook_url): each shown notice is POSTed as JSON. Saved before the test runs.
  function webhookRow(A) {
    const hookNote = el("div", "msg");
    const hookIn = text(() => A.webhook_url || "", (v) => { A.webhook_url = v.trim(); hookNote.textContent = ""; }, "https://example.com/hook");
    hookIn.setAttribute("aria-label", "Webhook address");
    const test = btn("Send test", async () => {
      await saveNow();
      say(hookNote, await call("alert_webhook_test"), "Sent. Check the receiving end.");
    });
    return row("Webhook", "Also POST each shown notice as JSON (title, text, time) to an https:// address. Empty = off. Each notice is sent once, with no retry.", wrapEl("field-col", wrapEl("pill", hookIn, test), hookNote));
  }
  function alertsGroups() {
    const A = S.alerts, rule = (title, sub, key, suffix, min, max) => row(title, sub, amount(A, key, min, max, suffix));
    return [
      alertHistoryGroup(),
      group("Notifications", row("Enable alerts", "Delivered through macOS notifications", onoff(A, "enabled")), rule("Quiet time between repeats", null, "cooldown_min", "min", 1, 1440),
        row("Quiet hours", "No notifications from the first hour to the second. The same hour twice = off", wrapEl("pill", hourSel(A, "quiet_from"), el("span", "mut small", "to"), hourSel(A, "quiet_to", true))),
        webhookRow(A)),
      group("Weekly summary", note("One notice a week: network uptime, outages with the longest, and battery health over the last seven days. Off by default."),
        row("Send a weekly summary", null, onoff(A, "weekly_summary")),
        row("Day", null, choose([[0, "Monday"], [1, "Tuesday"], [2, "Wednesday"], [3, "Thursday"], [4, "Friday"], [5, "Saturday"], [6, "Sunday"]], A, "weekly_day")),
        row("Time", "Sent on the first look after this time, even if the Mac was asleep", hourSel(A, "weekly_hour"))),
      group("System",
        rule("CPU above", "Sustained, not a spike. 0 = off", "cpu_pct", "%", 0, 100), rule("…for at least", null, "cpu_secs", "s", 5, 3600),
        row("Memory pressure critical", null, onoff(A, "mem_critical")),
        rule("Disk free below", "0 = off", "disk_free_pct", "%", 0, 90), rule("CPU temperature above", "0 = off", "temp_c", "°C", 0, 120), rule("Fan stopped while hot", "A fan reads 0 rpm while the CPU is at least this hot. 0 = off", "fan_stall_c", "°C", 0, 120),
        rule("Remind me to restart after", "Days of uptime, once a day. 0 = off", "restart_days", "days", 0, 365),
        rule("Swap used above", "0 = off", "swap_gb", "GB", 0, 512),
        row("Thermal throttling", "macOS slows the Mac down to cool it", onoff(A, "thermal")),
        row("Take a break", "After this long at the Mac; five minutes away resets it", choose([[0, "Off"], [20, "20 min"], [30, "30 min"], [45, "45 min"], [60, "1 h"], [90, "90 min"], [120, "2 h"]], A, "break_min"))),
      group("Repeat cooldown per rule", note("Minutes before the same rule may repeat. 0 = use the cooldown above."),
        ...[["cpu", "High CPU load"], ["mem", "Memory pressure"], ["disk", "Disk almost full"], ["batt_low", "Battery low"], ["batt_full", "Battery full"], ["temp", "Mac running hot"], ["ping", "Slow network"], ["loss", "Packet loss"], ["outage", "Network down"], ["outage_end", "Network back"], ["captive", "Captive portal"], ["swap", "Heavy swapping"], ["charged", "Battery charged"], ["wifi", "Wi-Fi changed"], ["vpn", "VPN changed"], ["thermal", "Thermal throttling"], ["bluetooth_low", "Bluetooth battery"], ["data", "Data limit"]].map(([k, title]) => row(title, null, amount(A.rule_cooldown, k, 0, 1440, "min")))),
      group("Notices per mode", note("Which kinds of notice still show in each mode. Held notices follow the same rule. Work shows everything."), ...modeAlertRows(A)),
      group("Battery", rule("Battery below", "Only while on battery. 0 = off", "battery_low", "%", 0, 90), row("Battery full", "When it reaches 100% on the charger", onoff(A, "battery_full")), rule("Charged to", "On the charger, e.g. 80 with a charge limit. 0 = off", "battery_charged", "%", 0, 100), rule("Suggest a stretch on battery", "Days parked at 95%+ on the charger: one quiet suggestion, then nothing until the charge dips below ~90% and climbs again. 0 = off", "battery_high_days", "days", 0, 60),
        row("Charger too weak", "Rated below what the Mac draws for five minutes, so the battery drains while plugged in", onoff(A, "charger_short")),
        row("Bluetooth battery low", "A connected accessory is low", onoff(A, "bluetooth_low")), rule("Bluetooth battery below", "Warns once per drop", "bluetooth_low_pct", "%", 5, 50)),
      group("Network", rule("Average ping above", "0 = off", "ping_ms", "ms", 0, 5000), rule("Packet loss above", "0 = off", "loss_pct", "%", 0, 100),
        row("Network outage", "Every host stopped answering, and when it is back", onoff(A, "outage")), row("Captive portal", null, onoff(A, "captive")),
        rule("Data used today above", "Download and upload together, once a day. 0 = off", "data_gb", "GB", 0, 10000),
        row("Wi-Fi network changed", null, onoff(A, "wifi_change")), row("VPN connected or disconnected", null, onoff(A, "vpn"))),
      group("Automatic modes", note("Automatic switches are reversible and off until enabled."), row("Meeting mode", "Switch when camera or microphone is active", onoff(S.mode_auto, "meeting")), row("Battery Saver", "Switch when unplugged", onoff(S.mode_auto, "battery")), row("Thermal Cooldown", "Switch at serious or critical thermal pressure", onoff(S.mode_auto, "thermal"))),
      rulesGroup(),
      webhooksGroup(),
    ];
  }

  // Rules engine (#287): a metric crossing a threshold for a while runs an action. The global command
  // permission and the per-rule opt-in must both be on before a rule may run a shell command or
  // Shortcut; a blocked rule still notifies, and every list call returns the fresh rules.
  function rulesGroup() {
    const rulesMsg = el("div", "msg"), ruleList = el("div"), DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const hhmmOf = (m) => String(Math.floor((m || 0) / 60)).padStart(2, "0") + ":" + String((m || 0) % 60).padStart(2, "0");
    const minsOf = (v) => { const [h, m] = String(v || "").split(":").map(Number); return Number.isFinite(h) ? h * 60 + (m || 0) : 0; };
    // F36/F41: the same condition summary the tray writes in the notification.
    const condDesc = (r) => {
      const parts = [], days = Array.isArray(r.days) ? r.days : [];
      if (days.length) parts.push(days.length === 7 ? "every day" : days.map((d) => DAYS[d]).join(", "));
      if ((r.from_min || 0) !== (r.to_min || 0)) parts.push(hhmmOf(r.from_min) + "–" + hhmmOf(r.to_min));
      if (r.on_ac === true) parts.push("on the charger"); else if (r.on_ac === false) parts.push("on battery");
      if (r.ssid) parts.push('on Wi-Fi "' + r.ssid + '"');
      if (r.external_display === true) parts.push("with an external display"); else if (r.external_display === false) parts.push("without an external display");
      return parts.length ? " · only " + parts.join(", ") : "";
    };

    // One row per rule: name + condition, an on/off switch, and a delete button.
    const ruleRow = (r) => {
      const label = r.name || (r.metric + " " + r.cmp + " " + r.value);
      const desc = `${r.metric} ${r.cmp} ${r.value} for ${r.hold_s}s → ${r.action}${condDesc(r)}` +
        (r.action === "command" && !r.allow_command ? " (blocked: rule opt-in off)" : "");
      const on = checkbox("sw", r.enabled);
      on.setAttribute("aria-label", "Rule enabled");
      on.addEventListener("change", async () => {
        const q = await call("rules_toggle", { id: r.id, enabled: on.checked });
        if (!ok(q) || q.found === false) { on.checked = !on.checked; return say(rulesMsg, ok(q) ? "That rule no longer exists." : q); }
        void drawRules();
      });
      const del = btn("Delete", async (b) => {
        b.disabled = true; const q = await call("rules_delete", { id: r.id }); b.disabled = false;
        if (ok(q) && q.removed !== false) { toast("Rule deleted"); void drawRules(); } else say(rulesMsg, ok(q) ? "That rule no longer exists." : q);
      });
      return row(label, desc, wrapEl("pill", on, del));
    };

    // The add form: metric / cmp / value / hold / action / arg, plus the per-rule command opt-in.
    const newRule = () => {
      const metric = el("select"), cmp = el("select"), action = el("select");
      metric.replaceChildren(...["cpu", "mem", "temp", "disk", "battery", "ping"].map((m) => new Option(m, m)));
      cmp.replaceChildren(...[">", "<", ">=", "<="].map((c) => new Option(c, c)));
      action.replaceChildren(...["notify", "command", "charge_limit", "dns"].map((a) => new Option(a, a)));
      metric.setAttribute("aria-label", "Rule metric"); cmp.setAttribute("aria-label", "Comparison"); action.setAttribute("aria-label", "Rule action");
      const value = el("input"); value.type = "number"; value.value = "90"; value.style.width = "6em"; value.setAttribute("aria-label", "Rule value");
      const hold = el("input"); hold.type = "number"; hold.value = "60"; hold.style.width = "6em"; hold.setAttribute("aria-label", "Seconds the condition must hold");
      const name = el("input"); name.placeholder = "Name (optional)"; name.setAttribute("aria-label", "Rule name");
      const arg = el("input"); arg.placeholder = "Arg (command, limit 80–100, or DNS preset)"; arg.setAttribute("aria-label", "Rule argument");
      const allow = checkbox("sw", false); allow.setAttribute("aria-label", "Allow this rule to run a command");
      // F36/F41 conditions: any of them may be left unset; the rule then applies always.
      const pickedDays = new Set();
      const daysBox = wrapEl("mods", ...DAYS.map((d, i) => checkLabel(d, false, (ticked) => (ticked ? pickedDays.add(i) : pickedDays.delete(i)))));
      const from = el("input"), to = el("input"); from.type = "time"; to.type = "time";
      from.setAttribute("aria-label", "Rule starts at (local time)"); to.setAttribute("aria-label", "Rule ends at (local time)");
      const power = el("select"); power.replaceChildren(new Option("Any power", ""), new Option("On the charger", "ac"), new Option("On battery", "battery"));
      power.setAttribute("aria-label", "Rule power condition");
      const ssid = el("input"); ssid.placeholder = "Wi-Fi name (optional)"; ssid.setAttribute("aria-label", "Rule Wi-Fi network name");
      const disp = el("select"); disp.replaceChildren(new Option("Any display", ""), new Option("External display connected", "ext"), new Option("No external display", "builtin"));
      disp.setAttribute("aria-label", "Rule display condition");
      const add = btn("Add rule", async (b) => {
        if (value.value.trim() === "" || hold.value.trim() === "") { say(rulesMsg, "Enter a number for the value and a hold time in seconds."); return; }
        const valueNum = Number(value.value), holdNum = Number(hold.value);
        if (!Number.isFinite(valueNum) || !Number.isFinite(holdNum) || holdNum < 0) { say(rulesMsg, "The value and hold time must be numbers (hold 0 or more)."); return; }
        b.disabled = true;
        const q = await call("rules_add", { rule: {
          name: name.value, metric: metric.value, cmp: cmp.value,
          value: valueNum, hold_s: holdNum,
          action: action.value, arg: arg.value, allow_command: allow.checked,
          days: [...pickedDays].sort(), from_min: minsOf(from.value), to_min: minsOf(to.value),
          on_ac: power.value === "ac" ? true : power.value === "battery" ? false : null,
          ssid: ssid.value.trim(),
          external_display: disp.value === "ext" ? true : disp.value === "builtin" ? false : null,
        } });
        b.disabled = false;
        if (ok(q)) { toast("Rule added"); void drawRules(); } else say(rulesMsg, q);
      });
      return wrapEl("div",
        wrapEl("pill", metric, cmp, value, hold, el("span", "mut small", "seconds"), action, arg, name),
        wrapEl("pill", daysBox, el("span", "mut small", "from"), from, el("span", "mut small", "to"), to, power, ssid, disp),
        wrapEl("pill", wrapEl("label", allow, document.createTextNode("Allow command")), add));
    };

    const checkNow = btn("Check now", async (b) => {
      b.disabled = true; const q = await call("rules_dry_run"); b.disabled = false;
      if (!ok(q)) return say(rulesMsg, q);
      rulesMsg.textContent = (q.would_fire || []).length
        ? "Would fire now: " + q.would_fire.map((f) => f.name + " → " + f.action + (f.allowed ? "" : " (blocked)")).join(", ")
        : "No rule would fire right now.";
    });

    // F36 templates: tested starter rules from the tray; adding one makes an ordinary editable rule.
    let templates = [];
    const tplSel = el("select"); tplSel.setAttribute("aria-label", "Rule template");
    const addTpl = btn("Add template", async (b) => {
      if (tplSel.value === "") { say(rulesMsg, "Choose a template first."); return; }
      const t = templates[Number(tplSel.value)];
      if (!t) { say(rulesMsg, "Choose a template first."); return; }
      b.disabled = true;
      const q = await call("rules_add", { rule: { ...t, id: "", name: t.name, enabled: true, allow_command: false } });
      b.disabled = false;
      if (ok(q)) { toast("Template added"); tplSel.value = ""; void drawRules(); } else say(rulesMsg, q);
    });

    const drawRules = async () => {
      const q = await call("rules");
      if (!ok(q)) return say(rulesMsg, q);
      templates = q.templates || [];
      tplSel.replaceChildren(new Option("Choose a template…", ""), ...templates.map((t, i) => new Option(t.name, String(i))));
      ruleList.replaceChildren(...(q.rules || []).map(ruleRow));
      if (!(q.rules || []).length) ruleList.textContent = "No rules yet.";
    };

    call("rules").then(drawRules);
    return group("Rules",
      row("Allow commands", "Lets an opted-in rule run a shell command or Shortcut. Off by default; a blocked rule still notifies", onoff(S, "rules_allow_commands")),
      ruleList, row("Templates", "Start from a tested rule, then edit or delete it like any other", wrapEl("pill", tplSel, addTpl)), newRule(),
      row("Test", "Show what would fire against the latest sample — nothing is run", checkNow), rulesMsg,
      note("Metrics: CPU %, memory %, CPU temperature, free disk %, battery %, or the best target's ping in ms. A rule fires once per sustained stretch. Conditions narrow when it may fire: weekdays, a local time window, on battery or on the charger, the joined Wi-Fi network (an \"at the office\" rule), and an external display. Time and days use this Mac's local clock."));
  }

  // Outgoing webhooks (F39). The list lives in S.webhooks and is saved with the rest of the settings;
  // the tray drops a row without a valid http(s) URL, so a blank row is only kept in the page until
  // it gets one. No hook, nothing leaves the Mac.
  function webhooksGroup() {
    if (!Array.isArray(S.webhooks)) S.webhooks = [];
    const list = el("div"), msg = el("div", "msg");
    const EVENTS = [["alert", "Alert"], ["rule", "Rule"], ["battery_low", "Battery low"], ["mode", "Mode"]];
    // Mirrors webhook::valid_url exactly: http(s) with a host, at most 300 characters, ASCII
    // graphic characters only (no spaces or non-ASCII), and none of the shell metacharacters. A
    // URL the page accepted and the tray then dropped would vanish on the next settings reload.
    const urlOk = (u) => u.length <= 300 && /^https?:\/\/[^\/\s]+/i.test(u) && /^[\x21-\x7e]+$/.test(u) && !/["'\\<>`{}|^$();&!*]/.test(u);

    const draw = () => {
      list.replaceChildren(...S.webhooks.map((h, i) => {
        const n = i + 1;
        const url = el("input"); url.type = "text"; url.placeholder = "https://example.com/hook"; url.value = h.url || "";
        url.addEventListener("change", () => {
          const next = url.value.trim();
          if (!urlOk(next)) {
            // Put the last good value back: leaving the bad text in S would let the next save
            // hand the tray a row it drops, losing the hook on the next reload.
            msg.className = "msg err";
            msg.textContent = next ? "The URL must start with http:// or https://, be at most 300 ASCII characters, and cannot contain spaces or \" ' \\ < > ` { } | ^ $ ( ) ; & ! *" : "A webhook needs a URL.";
            url.value = h.url || "";
            return;
          }
          h.url = next; msg.className = "msg"; msg.textContent = ""; save();
        });
        const on = checkbox("sw", h.enabled !== false);
        on.addEventListener("change", () => { h.enabled = on.checked; save(); });
        const secret = el("input"); secret.type = "password"; secret.value = h.secret || ""; secret.placeholder = "Optional"; secret.autocomplete = "off";
        secret.addEventListener("change", () => { h.secret = secret.value; save(); });
        if (!Array.isArray(h.events)) h.events = [];
        const chips = wrapEl("mods", ...EVENTS.map(([id, label]) => checkLabel(label, h.events.includes(id), (ticked) => {
          h.events = h.events.filter((e) => e !== id);
          if (ticked) h.events.push(id);
          save();
        })));
        const out = el("div", "msg");
        const test = btn("Test", async (b) => {
          if (!urlOk(h.url || "")) { out.className = "msg err"; out.textContent = "Enter a valid URL first"; return; }
          b.disabled = true;
          const q = await call("webhook_test", { url: h.url, secret: h.secret || "", events: h.events, enabled: true });
          b.disabled = false;
          if (!ok(q)) { out.className = "msg err"; out.textContent = errText(q); return; }
          out.className = "msg" + (q.ok ? "" : " err");
          out.textContent = q.ok ? "Test delivered — HTTP " + (q.status || 200) : "Test failed: " + (q.error || "no response");
        });
        const remove = btn("Remove", () => { S.webhooks.splice(i, 1); draw(); save(); });
        return wrapEl("div",
          row("Webhook " + n + " URL", "Where to POST events", url),
          row("Webhook " + n + " enabled", null, on),
          row("Webhook " + n + " signing secret", "Signs every request with HMAC-SHA256", secret),
          row("Webhook " + n + " events", "None ticked = every event", chips),
          row("Webhook " + n + " test", null, wrapEl("pill", test, remove)),
          out);
      }));
      if (!S.webhooks.length) list.append(note("No webhooks yet. Nothing leaves this Mac until you add one."));
      add.disabled = S.webhooks.length >= 8;
    };

    const add = btn("Add webhook", () => {
      if (S.webhooks.length >= 8) return;
      S.webhooks.push({ url: "", enabled: true, secret: "", events: [] });
      draw();
    });
    draw();
    return group("Webhooks",
      note("Top Frame POSTs JSON to these URLs when an alert, a rule, a low battery or a mode change happens. Signed with HMAC-SHA256 when a secret is set. Nothing is sent until a URL is added."),
      list, add, msg);
  }

  function pingGroups() {
    // The list is cleaned by the backend (bad entries dropped, four kept). After a save, say what was left out.
    const hostsNote = el("div", "msg"), hostsIn = el("input");
    hostsIn.type = "text"; hostsIn.value = S.ping_hosts.join(", "); hostsIn.placeholder = "1.1.1.1, 8.8.8.8"; hostsIn.setAttribute("aria-label", "Hosts");
    hostsIn.addEventListener("input", () => { hostsNote.textContent = ""; });
    hostsIn.addEventListener("change", async () => {
      const typed = hostsIn.value.split(",").map((h) => h.trim().toLowerCase().replace(/\/+$/, "")).filter(Boolean);
      S.ping_hosts = hostsIn.value.split(",");
      await saveNow();
      const r = await call("settings_get");
      if (!ok(r)) return say(hostsNote, r);
      const kept = (r.ping_hosts || []).map((h) => h.toLowerCase().replace(/\/+$/, ""));
      const dropped = typed.filter((t) => !kept.some((k) => k === t || k.startsWith(t)));
      const parts = [];
      if (dropped.length) parts.push(`Not kept: ${dropped.join(", ")}.`);
      if (typed.length > 4) parts.push("Only the first four are kept.");
      hostsNote.className = "msg" + (parts.length ? " err" : "");
      hostsNote.textContent = parts.join(" ");
    });
    const hostsCtl = el("div", "field-col"); hostsCtl.append(hostsIn, hostsNote);
    return [
      group("Probing",
        row("Hosts", "Up to four, comma separated: a host (ping), tcp:host:443 for hosts that drop ping, or an https:// address (HTTP HEAD, time to first byte, every 5 s at most).", hostsCtl),
        row("Ping every", null, choose(SPEEDS, S, "ping_interval_s")),
        row("Slower probes on battery", "Half as often on battery and in Low Power Mode", onoff(S, "slow_probes_on_battery")),
        row("Warn above", "Marks the menu bar item as slow", amount(S, "ping_warn_ms", 10, 5000, "ms")),
        row("Status dot: loss warning", "The ring of the Status style turns amber above this", amount(S, "loss_warn_pct", 1, 100, "%")),
        row("Status dot: loss alarm", "…and red above this", amount(S, "loss_bad_pct", 1, 100, "%")),
        adv(row("Loss window", "Probes used for loss, average and jitter", amount(S, "loss_window", 10, 500)))),
      adv(group("Packet loss",
        row("Measurement", "Passive uses the regular probes. Active sends short bursts.", choose([["passive", "Passive"], ["active", "Active bursts"]], S, "loss_mode")),
        row("Burst every", "Active mode only", amount(S, "active_interval_s", 5, 600, "s")),
        row("Burst size", "Active mode only", amount(S, "active_burst", 2, 20, "probes")))),
      group("DNS and portals",
        row("Custom resolver", "Your own DNS server (IPv4 or IPv6). Ranked with the others in the benchmark; Use fastest never applies it. Empty = none", text(() => S.dns_custom, (v) => (S.dns_custom = v.trim()), "192.168.1.1")),
        row("Plan speed", "Your download and upload plan in Mbit/s. The speed test compares its result with the plan. 0 = not set", (() => { const w = el("span"); w.append(amount(S, "plan_down_mbps", 0, 100000, "down"), " ", amount(S, "plan_up_mbps", 0, 100000, "up")); return w; })()),
        row("Name remote addresses", "Looks up names for the addresses an app connects to, through your first system DNS resolver, which then sees those addresses. Off by default", onoff(S, "ptr_lookups")),
        row("Probe DNS resolvers", "Latency of your resolvers and 1.1.1.1 / 8.8.8.8 / 9.9.9.9", onoff(S, "dns_probe")),
        row("Detect captive portals", "Asks captive.apple.com once a minute", onoff(S, "captive_check")),
        adv(row("Revert DNS on captive portals", "Switch to the default DNS while a portal is up, restore afterwards. Asks for your password each time.", onoff(S, "dns_auto_revert"))),
        row("Show public IP", "Asks api.ipify.org every 10 minutes (off by default)", onoff(S, "public_ip")),
        row("VPN exit location", "While a tunnel is up and the VPN stat or the dashboard is visible, asks ipinfo.io for the approximate city and country every 15 minutes", onoff(S, "vpn_geo")),
        row("Data usage per app", "A nettop reading every 5 s while traffic flows, once a minute when idle (about 20 ms of CPU each). Connections that open and close in between count as Other", onoff(S, "net_apps")),
        row("Per-app bandwidth history", "Keep 7 days of per-app bandwidth, one sample a minute while the network monitor runs. Nothing is stored until this is on", onoff(S, "net_apps_history"))),
    ];
  }

  function hideGroups() {
    const { hide, apps } = ctxData, H = S.hide;
    let redrawLanes = () => {};
    // Folders are drawn only in the macOS menu bar; elsewhere the editor would save folders nothing shows.
    const folderEditor = ctxData.platform?.native === false ? null : window.TopFrameLayouts?.editor(S, apps || [], save, () => redrawLanes());
    if (!ok(hide)) return [group(null, note("Could not read the hide status.")), ...(folderEditor ? [group("Folders & layouts", folderEditor)] : [])];
    if (!hide.supported) return [group("Not available", row("Needs macOS 27 or later", "macOS 27 hides menu bar items per app through a system mechanism that older versions do not have.", null)), ...(folderEditor ? [group("Folders & layouts", folderEditor)] : [])];
    const showNew = onoff(H, "show_new");
    showNew.addEventListener("change", () => redrawLanes());
    const out = [group("Hiding",
      note("Experimental (macOS 27). A newly launched app's icon can blink, and Always hidden icons can flash on a reveal."),
      row("Hide menu bar icons", "Pick the apps to hide under Layout below. Hidden apps come back on reveal; visible apps never hide.", onoff(H, "enabled")),
      row("Keep other apps visible", "On: only the apps you put in Hidden or Always hidden disappear. Off: every app you have not put in Visible hides", showNew),
      row("Hide again after", "After a normal reveal; Show every icon stays until you hide again", choose([[0, "Never"], [1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"], [60, "1 min"]], H, "auto_rehide_s")),
      row("Hide again when I click elsewhere", "Clicks inside menus and other apps' menu bar windows don't count", onoff(H, "click_away")))];
    // Hover, click-away and middle click need a global mouse monitor, which macOS only delivers with
    // Input Monitoring; without it they silently do nothing, so say so (#114).
    const im = hide.input_monitoring === false ? wrapEl("perm-hint", note("Hover, middle click and click-away need Input Monitoring. macOS does not tell apps without it about mouse clicks in the menu bar."),
      btn("Allow Input Monitoring", async () => { const r = await call("request_input_monitoring"); if (!done(r)) flash(errText(r)); else flash(r && r.input_monitoring ? "Input Monitoring allowed" : "Turn on Top Frame in System Settings › Privacy & Security › Input Monitoring"); }, "primary")) : null;
    // The Input Monitoring hint sits in Reveal, next to the options that need it.
    out.push(group("Reveal", ...(im ? [im] : []),
      row("Reveal on hover", "Rest the pointer in the right part of the menu bar", onoff(H, "hover")),
      adv(row("Hover delay", null, choose([...new Set([100, 200, 300, 500, 800, 1200, 2000, H.hover_delay_ms])].sort((a, b) => a - b).map((v) => [v, v < 1000 ? v + " ms" : v / 1000 + " s"]), H, "hover_delay_ms"))),
      row("Middle click in the menu bar", "Reveals or hides, wherever you click in the bar", onoff(H, "middle_click")),
      adv(row("Middle click reveals everything", "Always hidden apps too", onoff(H, "middle_click_all"))),
      adv(row("Click empty menu bar space", "Reveals or hides. Clicks that open a menu or hit an icon are ignored", onoff(H, "empty_click"))),
      adv(row("Right click empty menu bar space", "Reveals or hides too, the same as a left click there", onoff(H, "empty_right_click"))),
      adv(row("Hover width", "How much of the menu bar's right side reveals on hover", choose([...new Set([25, 45, 65, H.hover_width])].sort((a, b) => a - b).map((v) => [v, v + "%"]), H, "hover_width"))),
      row("Chevron in the menu bar", "Click reveals or hides, double-click reveals everything", onoff(H, "chevron")),
      adv(row("Chevron style", null, choose([["chevron", "Chevrons"], ["arrow", "Arrow"], ["dots", "Dots"], ["eye", "Eye"], ["line", "Line"], ["circle", "Circle"], ["grid", "Grid"], ["panel", "Panel"], ["twodots", "Two dots"]], H, "chevron_style"))),
      note("Keyboard shortcuts for revealing, hiding and finding an app are under Shortcuts.")));
    if (apps) {
      // Layout editor: drag app chips between the three sections (or use the arrow on a chip, or ← → on a focused chip).
      const LANES = [["visible", "Visible", "Always there when you need them", "eye"], ["hidden", "Hidden", "Out of the way, back with a hover or a click", "eyeoff"], ["always", "Always hidden", "Only when you reveal everything", "eyeoff"]];
      const lanes = el("div", "lanes");
      // Sorted apps that are not running stay in the editor (dimmed), so a quit app can still be moved or forgotten.
      const laneApps = () => { const on = new Set(apps.map((a) => a.id)); return [...apps, ...[...new Set([...H.visible, ...(H.hidden || []), ...H.always_hidden])].filter((id) => !on.has(id)).map((id) => ({ id, name: id.split(".").pop(), off: true }))]; };
      const forget = (id) => { H.visible = H.visible.filter((x) => x !== id); H.always_hidden = H.always_hidden.filter((x) => x !== id); H.hidden = (H.hidden || []).filter((x) => x !== id); save(); draw(); };
      // With many menu bar apps the lanes get long: a filter narrows every lane at once.
      const find = el("input", "lane-find"); find.type = "search"; find.placeholder = "Filter apps"; find.setAttribute("aria-label", "Filter apps");
      find.addEventListener("input", () => draw());
      // A live picture of the menu bar: the chevron and the Visible apps, as they will sit next to the clock.
      const preview = el("div", "mblive"); preview.setAttribute("aria-hidden", "true");
      const drawPreview = () => {
        const vis = laneApps().filter((a) => !a.off && SECTION_OF(H, a.id) === "visible").slice(0, 9);
        const clock = el("span", "mbclock", new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }));
        preview.replaceChildren(el("b", "", "Top Frame"), el("span", "grow"), ...(H.chevron ? [el("span", "mbchev", "›")] : []), ...vis.map((a) => { const i = appIcon(a); i.title = a.name; return i; }), clock);
      };
      const draw = () => { drawPreview(); lanes.replaceChildren(...LANES.map(([id, title, sub, ico], li) => {
        const lane = el("div", "lane"), box = el("div", "lane-box"), hd = tpl(`<div class="lane-hd">${icon(ico)}<b></b><small></small></div>`);
        $("b", hd).textContent = title; $("small", hd).textContent = sub; lane.append(hd, box);
        const move = (app, to) => { moveApp(H, app, to); save(); draw(); };
        const q = find.value.trim().toLowerCase();
        laneApps().filter((a) => !(S.layouts?.folders || []).some((f) => f.apps.includes(a.id)) && SECTION_OF(H, a.id) === id && (!q || a.name.toLowerCase().includes(q) || a.id.toLowerCase().includes(q))).forEach((a) => {
          const chip = el("div", a.off ? "achip off" : "achip"); chip.draggable = true; chip.tabIndex = 0; chip.title = (a.off ? `${a.id} (not running)` : a.name) + " · drag, or ← → to move";
          chip.setAttribute("aria-label", `${a.name}, ${title}`);
          const next = btn("›", () => move(a.id, LANES[(li + 1) % 3][0]), "mini amove"); next.title = "Move to " + LANES[(li + 1) % 3][1]; next.setAttribute("aria-label", next.title);
          const tile = el("span", "atile"), ic = appIcon(a); tile.append(ic); if (ic.classList.contains("none")) tile.append(el("em", "", (a.name || "?").trim().charAt(0).toUpperCase()));
          chip.append(tile, el("span", "grow", a.name), next);
          if (a.off) { const x = btn("×", () => forget(a.id), "mini aforget"); x.title = "Forget " + a.id; x.setAttribute("aria-label", x.title); chip.append(x); }
          chip.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/plain", a.id); e.dataTransfer.effectAllowed = "move"; chip.classList.add("drag"); });
          chip.addEventListener("dragend", () => chip.classList.remove("drag"));
          chip.addEventListener("keydown", (e) => { if (e.key === "ArrowRight" || e.key === "ArrowLeft") { e.preventDefault(); move(a.id, LANES[(li + (e.key === "ArrowRight" ? 1 : 2)) % 3][0]); } });
          box.append(chip);
        });
        if (!box.children.length) box.append(el("span", "lane-empty", q ? "No match" : "Drag apps here"));
        lane.addEventListener("dragover", (e) => { e.preventDefault(); lane.classList.add("over"); });
        lane.addEventListener("dragleave", (e) => { if (!lane.contains(e.relatedTarget)) lane.classList.remove("over"); });
        lane.addEventListener("drop", (e) => { e.preventDefault(); lane.classList.remove("over"); const app = e.dataTransfer.getData("text/plain"); if (app && SECTION_OF(H, app) !== id) move(app, id); });
        return lane;
      })); };
      redrawLanes = draw;
      draw();
      const r1 = el("div", "set col"); r1.append(preview, el("div", "t", "Drag apps between the sections (folder apps are managed below)"), ...(laneApps().length > 8 ? [find] : []), lanes);
      out.push(group("Layout", r1));
    }
    // System items (#657): the clock, Control Center and macOS's other items get the same three
    // sections as apps, one row each like System Settings › Menu Bar. Shown even when the app list
    // could not be read.
    H.system_always_hidden ||= [];
    const sysAt = (id) => (H.system_items.includes(id) ? "visible" : H.system_always_hidden.includes(id) ? "always" : "hidden");
    out.push(group("System items", note("Always hidden items only come back with Reveal all."), ...SYS.map(([id, label]) => {
      const r = row(label, null, select([["visible", "Visible"], ["hidden", "Hidden"], ["always", "Always hidden"]], () => sysAt(id), (to) => {
        H.system_items = H.system_items.filter((x) => x !== id); H.system_always_hidden = H.system_always_hidden.filter((x) => x !== id);
        if (to === "visible") H.system_items.push(id); else if (to === "always") H.system_always_hidden.push(id);
      }));
      r.classList.add("sysrow"); r.prepend(tpl(`<span class="sysico">${icon(SYS_ICON[id])}</span>`));
      return r;
    })));
    if (folderEditor) out.push(group("Folders & layouts", folderEditor));
    // Per-display bar (#265): AppKit has no per-screen status item, so Top Frame shows the item
    // list of the display hosting the menu bar. Everything here is the global `bar` unless a
    // display is named below.
    const MINIMAL_BAR = ["cpu", "mem", "clock"]; // what "minimal" means; the global bar is the rest
    const dispRows = el("div");
    const displays = group("Bar per display",
      dispRows,
      note("macOS shows one menu bar item across displays, so Top Frame follows the display you are on. A display left off follows the full bar."));
    (async () => {
      const r = await call("displays");
      if (!ok(r)) { say(dispRows, r); return; }
      dispRows.replaceChildren(...r.map((d) => {
        const box = el("input"); box.type = "checkbox"; box.checked = !!d.custom; box.setAttribute("aria-label", `Minimal bar on ${d.name}`);
        box.addEventListener("change", () => {
          S.bar_displays ||= {};
          if (box.checked) S.bar_displays[d.name] = [...MINIMAL_BAR];
          else delete S.bar_displays[d.name];
          save();
          toast(box.checked ? "Minimal bar on " + d.name : d.name + " follows the full bar");
        });
        return row(d.name + (d.active ? " (this one)" : ""), null, box);
      }));
    })();
    out.push(displays);
    // The quick actions come first: they are what you open this page for most often.
    const now = el("div", "pill");
    [["hidden", "Hide now"], ["revealed", "Reveal"], ["all", "Reveal all"]].forEach(([m, label]) => now.append(btn(label, async () => { const r = await call("hide_mode", { mode: m }); flash(ok(r) ? "Done" : errText(r)); })));
    out.unshift(group(null, row("Right now", null, now)));
    return out;
  }

  const hhmm = (m) => `${String(Math.floor(m / 60) % 24).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  // Checkboxes for the connected Bluetooth devices, plus any picked device that is now away so it can be unticked.
  function btDevicePicker(A) {
    const box = el("div", "mods"), picked = () => A.bluetooth_devices || [];
    const paint = (connected) => {
      const names = [...new Set([...connected, ...picked()])];
      box.replaceChildren(...(names.length ? names.map((n) => checkLabel(n, picked().includes(n), (on) => {
        const list = picked().filter((x) => x !== n);
        if (on) list.push(n);
        A.bluetooth_devices = list; save();
      })) : [el("span", "sub", "No Bluetooth devices connected")]));
    };
    paint([]);
    call("bluetooth_names").then((r) => paint(ok(r) && Array.isArray(r.names) ? r.names : []));
    return box;
  }
  function scheduleRow(A) {
    const days = el("div", "daychips"), w = el("div", "set col");
    A.schedule_days = A.schedule_days || [];
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].forEach((n, i) => {
      const l = el("label", A.schedule_days.includes(i) ? "on" : ""), cb = checkbox("", A.schedule_days.includes(i));
      cb.addEventListener("change", () => { A.schedule_days = A.schedule_days.filter((x) => x !== i); if (cb.checked) A.schedule_days.push(i); A.schedule_days.sort(); l.classList.toggle("on", cb.checked); save(); });
      l.append(cb, document.createTextNode(n)); days.append(l);
    });
    const time = (k, label) => { const i = el("input"); i.type = "time"; i.setAttribute("aria-label", label); i.value = hhmm(A[k] ?? 0); i.addEventListener("change", () => { const [h, m] = i.value.split(":").map(Number); if (i.value && Number.isFinite(h)) { A[k] = h * 60 + (m || 0); save(); } }); return i; };
    w.append(el("div", "t", "Schedule"), days, wrapEl("pill", el("span", "mut small", "From"), time("schedule_from", "From"), el("span", "mut small", "to"), time("schedule_to", "To")));
    return w;
  }
  function awakeGroups() {
    // Call and audio triggers need readers only macOS has: shown greyed out off macOS, not offered as working.
    const avOff = ctxData?.platform != null && ctxData.platform.call_audio_triggers === false;
    const avRow = (title, sub, key) => { const c = onoff(S.awake, key); if (avOff) c.disabled = true; return row(title, avOff ? "Not available on this platform yet" : sub, c); };
    const A = S.awake, list = (get, setv, ph) => text(() => (get() || []).join(", "), (v) => setv(v.split(",")), ph);
    const num = (title, sub, key, max, suffix) => row(title, sub, amount(A, key, 0, max, suffix));
    // Lid-closed keep-awake uses a process-scoped macOS assertion, not the privileged helper.
    const lidToggle = (agents) => {
      const i = checkbox("sw", agents ? A.agent_lid : A.lid);
      i.addEventListener("change", async () => {
        const on = i.checked;
        if (on && !(await askLidHelper())) { i.checked = false; return; }
        i.disabled = true; if (on) flash("Asking for your password once…");
        const r = await call("awake_lid_set", { on, agents }); i.disabled = false;
        if (ok(r)) { if (agents) A.agent_lid = r; else A.lid = r; i.checked = r; flash("Saved"); } else { i.checked = !on; flash(errText(r)); }
      });
      return i;
    };
    return [
      group("Sessions",
        row("Keep the display on", "Off lets the screen sleep while the Mac stays awake", onoff(A, "display")),
        row("Also with the lid closed", "On by default for sessions you start. The first one asks for your password once (a small helper); declining switches this off. Normal sleep comes back when the session ends", lidToggle(false)),
        row("Default session length", "Used by the menu switch, topframe awake and the launch option", choose([[0, "Until stopped"], [30, "30 min"], [60, "1 h"], [120, "2 h"], [240, "4 h"], [480, "8 h"]], A, "default_minutes", 0)),
        num("Add time adds", "Minutes the Add time button and menu item add to a running timed session", "extend_minutes", 480, "min"),
        row("When a timed session ends", null, choose([["none", "Do nothing"], ["display", "Sleep the display"], ["sleep", "Sleep the Mac"]], A, "end_action", "none")),
        row("Start a session when Top Frame starts", null, onoff(A, "start_at_launch")),
        row("Notify when a session starts or ends", null, onoff(A, "notify")),
        num("End on low battery", "On battery at or below this level. 0 = never", "low_battery", 90, "%"),
        adv(row("End when the CPU is hotter than", "Protects a closed Mac in a bag. 0 = never, else 50-110", amount(A, "max_temp_c", 0, 110, "°C", 50)))),
      group("Triggers",
        note("A session starts by itself while any trigger is true and ends when none is. Stopping it by hand pauses the triggers until they clear."),
        row("On the power adapter", null, onoff(A, "on_power")),
        row("While the timer runs", null, onoff(A, "timer")),
        adv(num("Battery at or above", "0 = off", "battery_above", 100, "%")),
        adv(num("CPU at or above", "0 = off", "cpu_above", 100, "%")),
        row("While these apps run", "Process names, comma separated", list(() => A.apps, (v) => (A.apps = v), "Xcode, Zoom")),
        row("On these Wi-Fi networks", "Network names, comma separated. macOS asks once to let Top Frame read the name (Location Services); your location is never read", list(() => A.wifi, (v) => (A.wifi = v), "Home, Office")),
        row("While an external display is connected", null, onoff(A, "external_display")),
        avRow("Full screen app", "While the frontmost app fills a screen, such as a presentation or a film. Screen sharing is not detected", "fullscreen"),
        row("While a Bluetooth device is connected","Tick the devices. The session ends a minute after the last one drops; names stay on this Mac", btDevicePicker(A)),
        avRow("During calls", "While the camera or the microphone is in use", "calls"),
        avRow("While audio plays", "Music, videos, calls: anything playing sound", "audio"),
        row("While a Time Machine backup runs", "Keeps the Mac awake until the backup finishes", onoff(A, "backup")),
        row("On a schedule", "On the days and between the hours below; a window past midnight works", onoff(A, "schedule")),
        scheduleRow(A),
        adv(num("While the network moves faster than", "A download or upload; held a minute after it slows, and the screen may sleep. 0 = off", "net_kbps", 1000000, "KB/s"))),
      group("AI agents",
        note("Keeps the Mac awake while a coding agent in a terminal works (Claude Code, OpenCode, Kilo Code, Codex, Gemini CLI, Aider…) and lets it sleep once it is done. Working means terminal output (the spinner) or 2% CPU or more from the agent and what it started; the screen may sleep meanwhile."),
        row("While an AI agent works", null, onoff(A, "agents")),
        row("Done after it is quiet for", null, choose([[1, "1 min"], [2, "2 min"], [5, "5 min"], [10, "10 min"], [30, "30 min"]], A, "agent_idle_min", 2)),
        row("When the agents are done", "Only when nothing else keeps the Mac awake", choose([["none", "Notify only"], ["display", "Sleep the display"], ["sleep", "Sleep the Mac"]], A, "agent_end_action", "none")),
        row("Keep agents working with the lid closed", "Uses macOS clamshell mode; requires AC power, an external display and input devices. No administrator access; the assertion ends when the agents are done.", lidToggle(true)),
        adv(row("Agent commands", "Process names, exact case (the Claude app is not the claude command)", list(() => A.agent_names, (v) => (A.agent_names = v), "claude, opencode, kilo")))),
      adv(group("Shortcuts", note("⌥⌘A starts or stops a session · Menu bar: Keep awake for…, or add the Keep awake module (a cup you click) · Terminal: topframe awake 30 · URL: topframe://awake?minutes=30"))),
    ];
  }

  const LID_ACTIONS = [["poweroff", "Power off"], ["reboot", "Restart"], ["hard", "Hard shut down"], ["hard-restart", "Hard restart"], ["nuke", "Cut power (no disk flush, can lose data)"]];
  const LID_PRESETS = [
    ["Default", "Power off after 1 s, always. Also turns off the script and the Lid page.", { action: "poweroff", delay_s: 1, when: "any", ignore_external: false, notify: false, dry_run: false, hook_enabled: false, page_enabled: false, cancel_on_open: true }],
    ["Safe", "Power off after 5 s, with a notification.", { action: "poweroff", delay_s: 5, when: "any", ignore_external: false, notify: true }],
    ["Desk", "Power off after 3 s, but not with an external display.", { action: "poweroff", delay_s: 3, when: "any", ignore_external: true }],
    ["Guard", "Hard shut down at once, without letting apps save and without a notice.", { action: "hard", delay_s: 0, when: "any", ignore_external: false, notify: false }],
    ["Battery", "Power off after 3 s, only on battery.", { action: "poweroff", delay_s: 3, when: "battery", ignore_external: false }],
  ];
  function lidGroups() {
    const L = S.lid, info = el("div", "msg"), ctl = el("div", "pill"), log = el("div", "list"), box = el("div"), helper = el("div", "pill"), hMsg = el("div", "sub");
    let key = "", hKey = null;
    const draw = (v) => {
      say(info, v, ok(v) && lidText(v));
      if (!ok(v)) return;
      if (hKey !== v.helper) {
        hKey = v.helper;
        hMsg.textContent = v.helper ? "The power helper is installed, so arming needs no password. On by default: the lid action arms itself at every launch." : "The first time you arm, macOS asks for your password once, to install the power helper.";
        helper.replaceChildren(v.helper ? btn("Remove helper", () => act("lid_helper_remove"), "danger") : btn("Install helper now", () => act("lid_helper_install")));
      }
      if (key !== lidKey(v)) { key = lidKey(v); ctl.replaceChildren(...lidButtons(v, act)); }
      swap(log, v.log.join("\n"), () => v.log.map((l) => { const i = l.indexOf("  "); return liRow(l.slice(i + 2), l.slice(0, i)); }));
    };
    const act = async (cmd, args) => draw(await call(cmd, args));
    const poll = async () => { if (!info.isConnected) return clearInterval(timer); draw(await call("lid_status")); };
    const timer = setInterval(poll, 1000); call("lid_status").then(draw);
    let presetBtns = []; // [preset, button] pairs, so the one that matches the settings can say Active
    const markPresets = () => presetBtns.forEach(([p, b]) => { const on = Object.keys(p).every((k) => L[k] === p[k]); b.textContent = on ? "Active" : "Use"; b.classList.toggle("primary", on); });
    const controls = () => { presetBtns = []; return [
      group("Action",
        row("When the lid closes", "Hard modes skip apps' save prompts: unsaved work is lost.", choose(LID_ACTIONS, L, "action")),
        row("Delay", "The lid must stay shut this long.", amount(L, "delay_s", 0, 60, "s")),
        row("Opening the lid cancels", "Off: the countdown keeps running. Cancel it from the menu or the Lid page.", onoff(L, "cancel_on_open")),
        ...(() => { const notifyRow = row("Notify when the countdown starts", null, onoff(L, "notify")), soundRow = row("…with a sound", null, onoff(L, "sound")); gateRows([soundRow])(!!L.notify); notifyRow.querySelector("input").addEventListener("change", (e) => gateRows([soundRow])(e.target.checked)); return [notifyRow, soundRow]; })(),
        row("Dry run", "Log what would happen instead of doing it. Use it to test.", onoff(L, "dry_run"))),
      group("Only when",
        row("Power source", null, choose([["any", "Always"], ["battery", "On battery only"], ["ac", "On the power adapter only"]], L, "when")),
        row("Ignore with an external display", "Closing the lid at a desk then keeps the Mac running", onoff(L, "ignore_external")),
        row("Arm again every time Top Frame starts", "On by default: with the power helper installed, the lid action is armed at every launch without a password. Turn it off to keep it off after a restart.", onoff(L, "arm_at_launch"))),
      adv(group("Hook script",
        note("Runs a script of yours right before the action, for example to save work or send a message. It runs as you, never as administrator, with no arguments; it gets TOPFRAME_LID_ACTION (and LIDKILL_MODE) and is stopped at the time limit. The action follows either way. It must belong to you and other users must not be able to change it. Not run in a dry run. Off unless you switch it on."),
        row("Run a script before the action", null, onoff(L, "hook_enabled")),
        row("Script", "Full path to an executable file", text(() => L.hook || "", (v) => (L.hook = v.trim()), "/Users/you/bin/before-lid.sh")),
        row("Time limit", "1-30 s", amount(L, "hook_timeout_s", 1, 30, "s")),
        (() => {
          const m = el("div", "msg");
          return row("Try it", "Runs the script now with TOPFRAME_LID_TEST=1. Nothing powers off", wrapEl("", btn("Run script now", async (b) => {
            b.disabled = true; m.className = "msg"; m.textContent = "Running…";
            const r = await call("lid_hook_test", { path: L.hook || "", timeout: L.hook_timeout_s }); b.disabled = false;
            say(m, r, r);
          }), m));
        })())),
      adv(group("Lid page",
        note("Like Lidkill's Lid Page: when the lid closes, a window shows this website with the countdown and a Cancel button (on an external display while the lid is shut). It stays on that site: no other sites, pop-ups or downloads. It runs in its own short-lived process."),
        row("Show a website on lid close", null, onoff(L, "page_enabled")),
        row("Website", "http:// or https://", text(() => L.page_url || "", (v) => (L.page_url = v.trim()), "https://example.com")),
        row("Countdown on the Lid page", "5 to 120 s, used instead of the delay.", amount(L, "page_secs", 5, 120, "s")))),
      group("Try it",
        (() => {
          const m = el("div", "msg");
          return wrapEl("", wrapEl("pill",
            btn("Preview countdown", async () => say(m, await call("lid_preview"), "Previewing: the menu (and the lid page) count down, then nothing happens.")),
            Object.assign(btn("Test the lid for 30 s", async () => say(m, await call("lid_test", { seconds: 30 }), "For 30 s, close and open the lid: each change is logged below. Nothing runs.")), { title: "Logs each lid close and open for 30 s. Nothing powers off or runs." }),
            btn("Copy diagnostics", async () => { const r = await call("lid_report"); const c = ok(r) && (await copyText(r)); say(m, r, c ? "Diagnostics copied." : "Could not copy the diagnostics."); })), m);
        })()),
      adv(group("Presets", ...LID_PRESETS.map(([name, sub, p]) => { const pb = btn("Use", async () => {
        // A preset that acts with no delay or with a hard action asks first: it overwrites the choices already made.
        if (p.delay_s === 0 || p.action.startsWith("hard") || p.action === "nuke") {
          const what = (LID_ACTIONS.find(([v]) => v === p.action) || [])[1] || p.action;
          const when = p.delay_s ? `after ${p.delay_s} s` : "with no delay";
          if (!(await window.TopFrameDialogs.confirm(`The ${name} preset sets the lid action to ${what}, ${when}${p.notify === false ? ", and turns notifications off" : ""}. It replaces the lid settings you have now.`, { title: `Apply ${name}?`, confirmLabel: "Apply", danger: true }))) return;
        }
        Object.assign(L, p); save(); box.replaceChildren(...controls()); markPresets();
      }); presetBtns.push([p, pb]); return row(name, sub, pb); }))),
    ]; };
    box.append(...controls());
    box.addEventListener("change", markPresets); box.addEventListener("click", markPresets); markPresets();
    return [
      group("Status", info, ctl, hMsg, helper, note("While armed, sleep is off so the Mac stays on with the lid shut until the action runs. Disarming needs no password and restores normal sleep, as does quitting Top Frame.")),
      box,
      group("Activity", log, note("Shortcuts: menu bar › Lid Action · Terminal: topframe lid on | lid 60 | lid off | lid skip | lid test 30 | lid preview | lid report")),
    ];
  }

  // ------------------------------------------------------------ scheduled power
  const SCHEDULE_ACTIONS = [["poweroff", "Power off"], ["reboot", "Restart"]];
  const SCHEDULE_REPEAT = [["daily", "Every day"], ["weekdays", "Weekdays (Mon-Fri)"], ["weekends", "Weekends (Sat-Sun)"], ["once", "Once, at the next time"]];
  function scheduleText(v) {
    if (!v.enabled) return v.next ? "Off. Turn it on to arm the schedule." : "Off. No clock action will run.";
    if (v.pending_left != null) return `${v.action} in ${v.pending_left} s, at ${v.at}. Cancel it from the menu or below.`;
    if (!v.next) return "On, but no occurrence in the next week.";
    return `${v.action} ${v.next_label} at ${v.at}${v.repeat === "once" ? ", once" : ""}.` + (v.skipped ? " The next one is skipped." : "");
  }
  function scheduleGroups() {
    const C = S.schedule, info = el("div", "msg"), ctl = el("div", "pill"), log = el("div", "list"), box = el("div"), helper = el("div", "pill"), hMsg = el("div", "sub");
    let key = "", hKey = null;
    const draw = (v) => {
      say(info, v, ok(v) ? scheduleText(v) : "");
      if (!ok(v)) return;
      if (hKey !== v.helper) {
        hKey = v.helper;
        hMsg.textContent = v.helper ? "Power helper installed: the action needs no password." : "The first time the schedule runs, macOS asks for your password once, to install the power helper.";
        helper.replaceChildren(v.helper ? btn("Remove helper", () => act("lid_helper_remove"), "danger") : btn("Install helper now", () => act("lid_helper_install")));
      }
      if (key !== skKey(v)) { key = skKey(v); ctl.replaceChildren(...scheduleButtons(v, act)); }
      swap(log, v.log.join("\n"), () => v.log.map((l) => { const i = l.indexOf("  "); return liRow(l.slice(i + 2), l.slice(0, i)); }));
    };
    const act = async (cmd, args) => draw(await call(cmd, args || {}));
    const poll = async () => { if (!info.isConnected) return clearInterval(timer); draw(await call("schedule_status")); };
    const timer = setInterval(poll, 1000); call("schedule_status").then(draw);
    const at = el("input"); at.type = "time"; at.value = hhmm(C.at ?? 0); at._settingPath = settingPath(C, "at");
    at.addEventListener("change", () => { const [h, m] = at.value.split(":").map(Number); if (at.value && Number.isFinite(h)) { C.at = h * 60 + (m || 0); save(); } });
    const controls = () => [
      group("Schedule",
        row("Run on a clock", "Off by default. Runs strictly at the scheduled time.", onoff(C, "enabled")),
        row("Time", "Local time, in the format your Mac uses.", at),
        row("Action", "Through the same power helper as the lid action", choose(SCHEDULE_ACTIONS, C, "action")),
        row("Repeat", "\u201cOnce\u201d waits for the next time, then it switches itself off.", choose(SCHEDULE_REPEAT, C, "repeat")),
        row("Specific days", "Ticked days only. Leave all unticked for the repeat above", (() => {
          const box = el("div", "mods"), set = new Set((C.repeat || "").split(",")), keys = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
          const names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
          keys.forEach((k, i) => box.append(checkLabel(names[i], set.has(k), (on) => {
            const days = new Set((C.repeat || "").split(",")); on ? days.add(k) : days.delete(k);
            const picked = keys.filter((d) => days.has(d));
            C.repeat = picked.length ? picked.join(",") : "daily"; save();
          })));
          return box;
        })())),
      group("Warning",
        row("Countdown before the action", "0-300 s. The screen counts down and the menu offers Cancel; the action still happens at the clock time", amount(C, "warn_s", 0, 300, "s")),
        row("Notify when the countdown starts", null, onoff(C, "notify")),
        row("Dry run", "Log what would happen and notify, instead of doing it. Use it to test", onoff(C, "dry_run")),
        note("A time missed while the Mac is asleep or Top Frame is closed is logged and skipped, never run late. Power off and restart only: a schedule should not cut power to a disk without warning.")),
      group("Power helper", hMsg, helper),
      group("Try it", (() => {
        const m = el("div", "msg");
        return wrapEl("", wrapEl("pill",
          btn("Copy diagnostics", async () => { const r = await call("schedule_report"); const c = ok(r) && (await copyText(r)); say(m, r, c ? "Diagnostics copied." : "Could not copy the diagnostics."); })), m);
      })()),
    ];
    box.append(...controls());
    return [
      group("Status", info, ctl, note("Shortcuts: menu bar \u203a Scheduled power \u00b7 Terminal: topframe schedule 23:30 reboot weekdays | schedule off | schedule skip | schedule cancel | schedule status | schedule dry on")),
      box,
      group("Activity", log, note("The last 30 entries, newest first. The countdown, what ran, and what was skipped is kept here.")),
    ];
  }
  const skKey = (v) => [v.enabled, v.pending_left != null, !!v.skipped, v.next].join();
  function scheduleButtons(v, act) {
    const out = [];
    if (v.pending_left != null) out.push(btn("Cancel countdown", () => act("schedule_cancel"), "danger"));
    if (v.pending_left != null) out.push(btn("Postpone 10 min", () => act("schedule_postpone")));
    if (v.enabled) out.push(btn(v.skipped ? "Don't skip" : "Skip next", () => act("schedule_skip", { on: !v.skipped })));
    out.push(btn(v.enabled ? "Turn off" : "Turn on", () => act("schedule_enable", { enabled: !v.enabled }), v.enabled ? "danger" : ""));
    return out;
  }

  function backupGroups() {
    const ta = el("textarea"), msg = el("div", "msg"), bar2 = el("div", "pill"), wrap = el("div", "set col");
    ta.rows = 7; ta.placeholder = "Paste exported settings here to import them";
    bar2.append(
      btn("Export", async () => { const r = await call("settings_export"); if (ok(r)) { ta.value = r; msg.textContent = (await copyText(r)) ? "Copied to the clipboard" : "Select and copy the text"; } }),
      btn("Save to Downloads", async () => {
        const r = await call("settings_export"); if (!ok(r)) return say(msg, r);
        const file = await call("export_file", { name: `topframe-settings-${isoDay()}.json`, text: r });
        say(msg, file, `Saved ${String(file).split("/").pop()} to Downloads`);
      }),
      btn("Import", async () => {
        let incoming; try { incoming = JSON.parse(ta.value); } catch (e) { return say(msg, { __error: "Not a settings file: " + e.message }); }
        if (!incoming || typeof incoming !== "object" || Array.isArray(incoming)) return say(msg, { __error: "Not a settings file" });
        const current = await call("settings_get"); if (!ok(current)) return say(msg, current);
        // A key missing from the file takes its default on import, so it counts when it differs from that.
        const target = (k) => (k in incoming ? incoming[k] : DEFAULTS?.[k]);
        const keys = new Set([...Object.keys(current), ...Object.keys(incoming)]);
        const changed = [...keys].filter((k) => JSON.stringify(current[k]) !== JSON.stringify(target(k))).length;
        if (!(await window.TopFrameDialogs.confirm(`Replace every setting? ${changed} of ${keys.size} keys differ from the current settings. The current settings are backed up first.`, { title: "Import settings?", confirmLabel: "Import", danger: true }))) return;
        const r = await call("settings_import", { json: ta.value });
        if (!ok(r)) return say(msg, r);
        // Keys that were not valid fall back to their defaults; say which ones before the page reloads.
        const kept = r.backup ? ` Previous settings kept as ${r.backup}.` : "";
        msg.textContent = r.reset?.length ? `Imported. Not taken, reset to defaults: ${r.reset.join(", ")}.${kept}` : `Imported.${kept} Reloading…`;
        setTimeout(() => location.reload(), r.reset?.length ? 4000 : 1500);
      }),
      btn("Reset to defaults", async () => {
        if (!(await window.TopFrameDialogs.confirm("Reset every Top Frame setting to its default? The current settings are copied to the settings backups first.", { title: "Reset settings?", confirmLabel: "Reset", danger: true }))) return;
        const r = await call("settings_reset");
        if (!ok(r)) return (msg.textContent = errText(r));
        msg.textContent = r.backup ? `Reset. The previous settings were saved to ${r.backup}.` : "Reset. There was no saved settings file to copy.";
        setTimeout(() => location.reload(), 4000);
      }, "danger"),
    );
    // Fields Top Frame had to change when it loaded the file (clamped or repaired). Dismissible for this session.
    const adjusted = el("div", "set col");
    call("settings_adjusted").then((fields) => {
      if (!ok(fields) || !Array.isArray(fields) || !fields.length) return;
      const list = el("ul");
      list.append(...fields.map((f) => el("li", "", `${f.field} is now ${f.value}`)));
      adjusted.append(el("p", "msg", "Some saved values were changed to valid ones when Top Frame loaded them:"), list, btn("Dismiss", () => adjusted.remove(), "mini"));
    });
    // The five automatic backups, newest first. A restore keeps a copy of the current file first.
    const backups = el("div", "set col"), backupMsg = el("div", "msg");
    const listBackups = async () => {
      const rows = await call("settings_backups");
      if (!ok(rows) || !Array.isArray(rows)) { backups.replaceChildren(el("p", "msg err", errText(rows))); return; }
      if (!rows.length) {
        const none = btn("Restore backup", () => {}); none.disabled = true;
        backups.replaceChildren(el("p", "muted", "No automatic backups yet."), none);
        return;
      }
      backups.replaceChildren(...rows.map((b) => {
        const row = el("div", "set"), when = `${b.date || b.name} · ${(b.bytes / 1024).toFixed(1)} KB`;
        row.append(el("div", "t", when), btn("Restore", async () => {
          if (!(await window.TopFrameDialogs.confirm(`Restore the settings saved ${b.date || b.name}? The current settings are backed up first.`, { title: "Restore backup?", confirmLabel: "Restore" }))) return;
          const r = await call("settings_restore_backup", { name: b.name });
          if (ok(r)) location.reload(); else say(backupMsg, r);
        }));
        return row;
      }));
    };
    listBackups();
    wrap.append(adjusted, ta, bar2, backups, backupMsg, msg);
    return [group("Backup", wrap)];
  }

  /** Thanks: the people, the projects and the apps Top Frame stands on. Links open in the browser. */
  const REPO = "https://github.com/top-frame/top-frame";
  const linkBtn = (label, url) => btn(label, () => call("open_url", { url }), "mini");
  function thanksGroups() {
    const hero = el("div", "thanks-hero");
    hero.append(tpl(`<div class="thanks-heart" aria-hidden="true">${icon("heart")}</div>`), el("b", "", "Thank you for using Top Frame"),
      el("p", "", "No account, no telemetry, no subscription. It stays that way because people build, test, report and share it."));
    const acts = el("div", "pill");
    acts.append(btn("Star on GitHub", () => call("open_url", { url: REPO }), "primary"), linkBtn("Report a bug", REPO + "/issues/new?template=bug_report.yml"), linkBtn("Suggest a feature", REPO + "/issues/new?template=feature_request.yml"),
      btn("Copy link to share", async () => flash((await copyText(REPO)) ? "Link copied" : "Could not copy"), "mini"));
    hero.append(acts);
    const people = [["OLLAMA123", "Creator and maintainer"], ["Sollama123", "Creator and maintainer"]];
    const BUILT = [["Rust", "The language every line of the menu bar process is written in", "https://www.rust-lang.org"], ["Tauri", "The on-demand dashboard and this window", "https://tauri.app"],
      ["sysinfo", "Processes, disks and network counters", "https://crates.io/crates/sysinfo"], ["Tokio", "The async runtime behind ping and the probes", "https://tokio.rs"],
      ["surge-ping", "ICMP ping without root", "https://crates.io/crates/surge-ping"], ["objc2", "Safe bindings to AppKit and CoreWLAN", "https://github.com/madsmtm/objc2"],
      ["Serde", "Settings, history and every message between the two processes", "https://serde.rs"], ["chrono & chrono-tz", "World clocks and schedules", "https://crates.io/crates/chrono"]];
    const IDEAS = [["Bartender, Ice and Dimble", "Showed that a menu bar can be tidy"], ["iStat Menus and Stats", "Set the bar for menu bar monitoring"], ["PingBar", "Network health at a glance"], ["Amphetamine", "Keep-awake done thoughtfully"]];
    return [
      group(null, hero),
      group("Made by", ...people.map(([n, what]) => row(n, what, linkBtn("GitHub", "https://github.com/" + n)))),
      group("You", row("Everyone who filed an issue", "Every bug report and idea shaped a release.", linkBtn("Issues", REPO + "/issues?q=is%3Aissue")),
        row("Testers of the Windows and Linux previews", "Running a preview build and saying what broke is the hardest help to give.", null),
        row("Plugin and theme authors", "The gallery exists because of you.", linkBtn("Plugins guide", REPO + "/blob/main/docs/PLUGINS.md"))),
      group("Built on", ...BUILT.map(([n, what, url]) => row(n, what, linkBtn("Open", url))), note("And the many more crates listed in Cargo.lock. Thank you to every maintainer.")),
      group("Inspired by", ...IDEAS.map(([n, what]) => row(n, what, null)), note("Different apps with their own makers. Top Frame is not affiliated with any of them.")),
    ];
  }
  function aboutGroups() {
    const msg = el("div", "msg"), bar2 = el("div", "pill");
    bar2.append(
      updateBtn(msg, "primary"),
      diagBtn(msg),
      btn("GitHub", () => call("open_url", { url: "https://github.com/top-frame/top-frame" })),
    );
    const cli = el("pre", "cli", "topframe toggle · reveal-all · hide · open · awake · timer 25 · schedule 23:30 reboot · search slack · status\nopen topframe://toggle    open topframe://timer?minutes=25");
    const about = group("Top Frame " + (ctxData.version || ""), row("One tiny menu bar app", "Hide icons, watch your network, monitor your Mac. GPL-3.0-or-later · © 2026 OLLAMA123 and Sollama123.", null), (() => { const w = el("div", "set col"); w.append(bar2, msg); return w; })());
    const ex = el("div", "pill"), exMsg = el("div", "msg"), exW = el("div", "set col");
    ex.append(btn("Data usage (CSV)", async () => say(exMsg, await exportUsage(), "Saved to Downloads")), btn("Snapshot (JSON)", async () => say(exMsg, await exportSnapshot(), "Saved to Downloads")));
    exW.append(ex, exMsg);
    // #B5: which power-helper backend this copy uses, and whether it is installed yet.
    const ph = ctxData.helper, phGroup = group("Power helper",
      row("Backend", ph ? `This copy uses the ${ph.backend === "smappservice" ? "SMAppService" : "LaunchDaemon"} path` : "Unknown", null),
      note(ph ? (ph.installed ? (ph.current ? "Installed and up to date." : "An older helper is installed; it is replaced the next time a privileged action needs a newer one.") : "Not installed yet. It is installed the first time a feature that needs it runs.") : "The backend could not be read."));
    const wnBox = el("div", "md-whatsnew"); wnBox.hidden = true;
    const wnBtn = btn("Show release notes", async () => {
      wnBox.hidden = !wnBox.hidden; wnBtn.setAttribute("aria-expanded", String(!wnBox.hidden));
      if (wnBox.hidden || wnBox.dataset.loaded) return;
      wnBox.replaceChildren(el("div", "sub", "Loading the changelog…"));
      const r = await call("changelog");
      if (!ok(r)) { wnBox.replaceChildren(el("div", "msg err", errText(r))); return; }
      wnBox.dataset.loaded = "1"; wnBox.replaceChildren(mdEl(String(r)));
    });
    wnBtn.setAttribute("aria-expanded", "false");
    const whatsNew = group("", row("What's new", "Release notes for this and earlier versions, bundled with the app.", wnBtn), wnBox);
    return [about, whatsNew, phGroup, group("Export", row("Your data", "Daily download and upload as a spreadsheet, or everything the dashboard shows right now", null), exW), ...backupGroups(), adv(group("Scripting", row("Command line and URLs", "Bind them to Shortcuts, Raycast or BetterTouchTool.", null), (() => { const w = el("div", "set col"); w.append(cli); return w; })()))];
  }

  // The permissions Top Frame can use, each with its state and the System Settings pane that changes it.
  function permissionsGroup() {
    const paint = (chip, granted, text) => { chip.className = "chip" + (granted ? "" : " warn"); chip.textContent = text; };
    const im = ok(ctxData.hide) ? ctxData.hide.input_monitoring === true : null;
    const imChip = el("span", "chip"); paint(imChip, im === true, im == null ? "Unknown" : im ? "Granted" : "Not granted");
    const locChip = el("span", "chip warn", "Checking…");
    const locText = { allowed: ["Granted", true], ask: ["Not asked yet", false], denied: ["Not granted", false], off: ["Location Services off", false] };
    call("location_status").then((s) => { const [text, granted] = locText[s] || ["Unknown", false]; paint(locChip, granted, text); });
    const g = group("Permissions",
      row("Input Monitoring", "Hover, middle click and click-away in the menu bar", wrapEl("pill", imChip, btn("Open System Settings", () => call("open_privacy_pane", { pane: "input" }), "mini"))),
      row("Location Services", "Only for the Wi-Fi network name. Top Frame never reads where you are", wrapEl("pill", locChip, btn("Open System Settings", () => call("open_privacy_pane", { pane: "location" }), "mini"))),
      note("Full Disk Access is not requested. Top Frame's Time Machine status reads do not need it."));
    g.id = "permissions";
    return g;
  }

  function generalGroups() {
    // A failed status check is "unknown" with its reason, not a quiet Off.
    const autoKnown = ok(ctxData.auto);
    const login = checkbox("sw", ctxData.auto === true);
    login.addEventListener("change", async () => { const r = await call("autostart_set", { on: login.checked }); if (r && r.__error) { login.checked = !login.checked; flash("Could not change login item"); } else flash("Saved"); });
    const out = [];
    if (ctxData.badNote) {
      // #B9: the same notice the dashboard shows, at the top of General. Saving settings clears it.
      const b = el("div", "msg err"), db = btn("Dismiss", async () => { await call("settings_clear_bad"); b.remove(); });
      b.append(el("span", "grow", ctxData.badNote), db);
      out.push(b);
    }
    if (window.__WELCOME) {
      const w = tpl(`<div class="hero-card"><div><h2>Welcome to Top Frame</h2><p>Your Mac, at a glance, in about 21 MB.</p><ol><li>CPU, memory and ping now live in your menu bar, top right.</li><li>Click any of them for the dashboard, right-click for the menu.</li><li>Allow Top Frame under <b>System Settings › Menu Bar</b> if items are hidden.</li></ol><p>Wi-Fi names need optional Location Services access. Experimental icon hiding can be enabled later in Settings › Hide icons.</p><div class="pill" data-r="act"></div><div class="msg" data-r="setup-msg"></div></div></div>`);
      const act = $("[data-r=act]", w);
      const setupMsg = $(`[data-r=setup-msg]`, w);
      act.append(btn("Open Menu Bar settings", () => call("open_menubar_settings")), btn("Optional: allow Wi-Fi name", async () => { const r = await call("wifi_name_access"); setupMsg.textContent = r === "asked" ? "Answer the macOS permission prompt." : r === "settings" ? "Enable Top Frame in Location Services." : ok(r) ? "Wi-Fi name access is ready." : errText(r); }), btn("All permissions", () => $("#permissions")?.scrollIntoView?.({ block: "start" })), btn("Got it", async () => { const r = await call("settings_set", { settings: S }); if (ok(r)) closeWindow(); else flash(errText(r)); }, "primary"));
      out.push(w);
    }
    out.push(
      group("Startup",
        row("Launch at login", autoKnown ? null : `Unknown: ${ctxData.auto.__error}`, login),
        adv(row("Show in the Dock", "Top Frame is a menu bar app and hides its Dock icon by default", onoff(S, "dock_icon"))),
        row("Install updates automatically", "Checks every 6 hours and installs a new version while Top Frame is idle, then restarts it. Downloads are checked against the release's SHA-256 hash and its ad-hoc signature.", onoff(S, "update_check")),
        adv(row("Beta updates", "Also offer pre-releases.", onoff(S, "update_beta")))),
      group("Timer", row("Play a sound when the timer ends", "Also at each Pomodoro switch.", onoff(S, "timer_sound"))),
      group("Screenshots", row("Also copy screenshots to the clipboard", "Screenshots are always saved to Downloads and shown in Finder", onoff(S, "screenshot_clipboard"))),
      group("Speed test", row("Run on a schedule", "Runs the speed test in the background and keeps each result for the Tools tab. Skipped on metered Wi-Fi and in power bank mode", (() => {
        const c = select([[0, "Off"], [1, "Every hour"], [2, "Every 2 hours"], [4, "Every 4 hours"], [6, "Every 6 hours"], [12, "Every 12 hours"], [24, "Once a day"]], () => S.speed_every_h ?? 0, (v) => (S.speed_every_h = v));
        c._settingPath = settingPath(S, "speed_every_h");
        return c;
      })())),
      group("Monitoring",
        row("Pause monitoring", "Stops sampling entirely", onoff(S, "paused")),
        adv(row("Clocks", "Extra time zones, e.g. Europe/Berlin, Asia/Tokyo. The first one feeds the Clock module.", text(() => S.clocks.join(", "), (v) => (S.clocks = v.split(",")), "America/New_York, Asia/Tokyo")))),
      profilesGroup(),
      permissionsGroup(),
    );
    return out;
  }

  // Focus / energy profiles (#293): one click flips several system settings at once. The tray
  // records the prior value of everything it changes, so switching profile or Restore puts the Mac
  // back. Battery is Low Power Mode alone, so automatic switching never opens a password prompt.
  function profilesGroup() {
    const P = S.profiles || (S.profiles = {});
    const msg = el("div", "msg"), pills = el("div", "pill");
    const HELP = {
      performance: "Low Power Mode off; Spotlight indexing and Time Machine backups paused",
      silent: "Low Power Mode on and notifications muted",
      battery: "Low Power Mode on",
    };
    const summary = (o) => {
      const failed = (o && o.failed) || [];
      if (!o || !o.profile) return failed.length ? "Some settings could not be changed" : "Back to how it was";
      const label = o.profile[0].toUpperCase() + o.profile.slice(1);
      return failed.length ? label + " on: " + failed.join(", ") + " could not be changed" : label + " profile on";
    };
    const draw = (st) => {
      if (!ok(st)) { say(msg, st); pills.replaceChildren(); return; }
      pills.replaceChildren(...(st.available || []).map((name) => {
        const b = btn(name[0].toUpperCase() + name.slice(1), async (el2) => {
          el2.disabled = true; const r = await call("profile_set", { name }); el2.disabled = false;
          if (ok(r)) { draw(r.status); toast(summary(r.outcome)); } else say(msg, r);
        });
        if (name === st.active) b.classList.add("on");
        return b;
      }), btn("Restore", async (el2) => {
        el2.disabled = true; const r = await call("profile_restore"); el2.disabled = false;
        if (ok(r)) { draw(r.status); toast(summary(r.outcome)); } else say(msg, r);
      }, "mini"));
      msg.className = "msg";
      const held = (st.applied || []).length;
      msg.textContent = st.active
        ? HELP[st.active] + (held ? ` \u00b7 ${held} setting${held === 1 ? "" : "s"} held; Restore puts them back.` : "")
        : "No profile: the Mac is as you left it.";
    };
    call("profiles").then(draw);
    return group("Focus & energy profiles", pills, msg,
      row("Follow the power adapter", "Performance on the adapter, Battery on battery. Only settings that need no password move by themselves", onoff(P, "auto")),
      note("Silent and Performance can pause Spotlight indexing and Time Machine backups, which asks for your password once. Battery only uses Low Power Mode, so automatic switching never interrupts you."));
  }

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
        box.append(head, el("div", "sub", "The other themes built into Top Frame. Click one to use it — the theme grid keeps the one you pick."), moreBox);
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
    const galRow = el("div", "set col"); galRow.append(el("div", "t", "Theme"), gal, wrapEl("pill", moreBtn));
    const pick = el("input"), sw = el("div", "swatches");
    pick.type = "color"; pick.title = "Any colour"; pick.setAttribute("aria-label", "Pick any accent colour");
    const drawSw = () => {
      const a = pref("accent", ""); if (a) pick.value = a;
      sw.replaceChildren(...["", ...ACCENTS].map((c) => {
        const b = el("button", c ? "" : "auto"); b.style.setProperty("--c", c || "transparent"); b.title = c ? c : "The theme's own accent"; b.setAttribute("aria-label", c ? "Accent " + c : "Theme accent");
        b.classList.toggle("on", a === c); b.setAttribute("aria-pressed", String(a === c)); b.addEventListener("click", () => { setPref("accent", c); applyTheme(); drawSw(); flash("Saved"); }); return b;
      }), pick);
    };
    pick.addEventListener("input", () => { setPref("accent", pick.value); applyTheme(); });
    pick.addEventListener("change", () => { drawSw(); flash("Saved"); });
    drawSw();
    const ta = el("textarea"), msg = el("div", "msg"), bar2 = el("div", "pill"), cw = el("div", "set col");
    ta.rows = 6; ta.placeholder = '{ "--accent": "#ff6b6b", "--panel": "#1b1b1f" }'; ta.value = pref("customtheme", "");
    bar2.append(
      btn("Export colours", async () => { const cs = getComputedStyle(document.documentElement); ta.value = JSON.stringify(Object.fromEntries(THEME_VARS.map((v) => [v, cs.getPropertyValue(v).trim()])), null, 2); msg.className = "msg"; msg.textContent = (await copyText(ta.value)) ? "Copied. Edit the colours, then Apply." : "Edit the colours, then Apply."; }),
      btn("Apply", () => {
        let o; try { o = JSON.parse(ta.value || "{}"); } catch (_) { msg.className = "msg err"; msg.textContent = "Not valid JSON"; return; }
        const v = cleanVars(o); setPref("customtheme", Object.keys(v).length ? JSON.stringify(v) : ""); applyTheme();
        msg.className = "msg"; msg.textContent = `${Object.keys(v).length} colour${Object.keys(v).length === 1 ? "" : "s"} applied on top of the theme`;
      }, "primary"),
      btn("Clear", () => { setPref("customtheme", ""); ta.value = ""; applyTheme(); msg.className = "msg"; msg.textContent = "Back to the theme's colours"; }));
    cw.append(ta, bar2, msg);
    const gallery = el("div", "set col"), galleryHead = wrapEl("pill", el("div", "t", "Theme gallery"), btn("Browse themes", async () => {
      gallery.replaceChildren(el("div", "sub", "Loading gallery…"));
      const result = await call("plugin_gallery");
      if (!ok(result)) { gallery.replaceChildren(el("div", "msg err", errText(result))); return; }
      const themes = Array.isArray(result.themes) ? result.themes : [];
      if (!themes.length) { gallery.replaceChildren(el("div", "sub", "No additional themes available.")); return; }
      gallery.replaceChildren(...themes.map((theme) => {
        const line = wrapEl("gallery-item", el("span", "", theme.name || theme.id), btn("Install", async () => {
          const installed = await call("theme_install", { source: theme.id });
          if (!ok(installed)) { flash(errText(installed)); return; }
          const record = installed.theme_install || installed;
          applyInstalledTheme(record); drawGal(); flash("Theme installed");
        }, "mini")); return line;
      }));
    }, "mini"));
    gallery.append(el("div", "sub", "Install curated themes or validated HTTPS colour schemes."));
    return [
      group("Theme", galRow, note("Themes colour the dashboard and this window. The menu bar keeps macOS's own look; its colours come from the Status style and the system. Fifteen sit here; the rest are under More themes.")),
      group("Theme gallery", galleryHead, gallery),
      group("Look",
        row("Theme during a Focus", "While a Focus is on, the whole window switches to this theme. No change leaves your theme alone", look([["", "No change"], ...THEMES.map((t) => [t.id, t.name])], "focus-theme", "")),
        row("Appearance", "For System, Graphite and High Contrast; the other themes are light or dark by design. On a schedule flips between the two at the times below", look([["auto", "Follow the Mac"], ["light", "Light"], ["dark", "Dark"], ["schedule", "On a schedule"]], "appearance", "auto")),
        row("Schedule", "Used when Appearance is On a schedule: dark from the first time until the second", (() => {
          const mk = (k, d, label) => { const i = el("input"); i.type = "time"; i.value = pref(k, d); i.setAttribute("aria-label", label); i._prefKey = k; i._prefDefault = d; i.addEventListener("change", () => { if (!i.value) { i.value = pref(k, d); return; } setPref(k, i.value); applyTheme(); flash("Saved"); }); return i; };
          return wrapEl("pill", mk("schedule-dark", "20:00", "Dark from"), el("span", "mut small", "dark until"), mk("schedule-light", "07:00", "Light from"));
        })()),
        (() => { const w = el("div", "set col"); w.append(el("div", "t", "Accent colour"), sw); return w; })(),
        row("Text size", null, look([["90", "Smaller"], ["100", "Default"], ["110", "Larger"], ["125", "125%"], ["150", "150%"], ["200", "200%"]], "textsize", "100")),
        row("Density", "Compact fits more cards on screen", look([["", "Comfortable"], ["compact", "Compact"]], "density", "")),
                row("Snow", "Flakes drifting down the window — compositor-only transform and opacity", (() => { const i = checkbox("sw", pref("snow", "") === "on"); i.addEventListener("change", () => { setPref("snow", i.checked ? "on" : ""); applyTheme(); flash(i.checked ? "Snow on" : "Snow off"); }); return i; })()),
        row("Christmas lights", "A string of twinkling bulbs across the top of the window. The String Lights theme is built for it", (() => { const i = checkbox("sw", pref("lights", "") === "on"); i.addEventListener("change", () => { setPref("lights", i.checked ? "on" : ""); applyTheme(); flash(i.checked ? "Lights on" : "Lights off"); }); return i; })())),
      adv(group("Custom theme", note("Any of the theme's colour variables, as JSON. They apply on top of the theme you picked."), cw)),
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
    const keys = el("div", "keys"), w = el("div", "set col");
    SHORTCUTS.forEach(([k, t, scope]) => keys.append(el("kbd", "", k), el("span", "", scope ? `${t} (${scope})` : t)));
    w.append(keys);
    return [
      group("Anywhere on the Mac", note("Click a shortcut, then press the new keys. Delete switches it off, Esc cancels. One another app already uses is skipped."), ...rows),
      group("In the dashboard", w),
    ];
  }

  function powerbankGroups() {
    const PB = S.powerbank || {};
    let setKids = () => {}; // the settings below follow the mode switch; set once they exist
    const pbToggle = () => {
      const i = checkbox("sw", false);
      i.addEventListener("change", async () => {
        const on = i.checked; i.disabled = true;
        const r = await call("powerbank_set", { on }); i.disabled = false;
        if (ok(r)) { i.checked = r; flash(on ? "Power bank mode: charging in a bag" : "Power bank mode off"); } else { i.checked = !on; flash(errText(r)); }
        setKids(i.checked);
      });
      call("powerbank_get").then((r) => { if (ok(r)) { i.checked = !!r; setKids(i.checked); } });
      return i;
    };
    const mode = pbToggle();
    const kids = [
      row("Stop at this battery level", "0 = never. The Mac then sleeps normally again.", amount(PB, "min_battery", 0, 90, "%")),
      row("CPU temperature limit", "Power bank mode stops when the CPU reaches this temperature, because a closed bag has no airflow to cool the Mac. 0 = never.", amount(PB, "max_temp_c", 0, 110, "°C", 50)),
      row("Let the screen sleep", "The Mac stays awake. The bag is dark anyway.", onoff(PB, "screen_off")),
      row("Quiet while charging", "No pings, icon scans or process scans. Reads only the battery and CPU.", onoff(PB, "slow_updates")),
      row("Low Power Mode while charging", "Needs the power helper. Turned back off when the mode stops.", onoff(PB, "low_power")),
      row("Notify when it starts or stops", null, onoff(PB, "notify")),
    ];
    setKids = gateRows(kids);
    setKids(mode.checked);
    return [
      group("Power bank mode",
        note("Carry the Mac in a bag and charge a phone from it. Top Frame keeps it awake with the lid closed, lets the screen sleep and turns on macOS Low Power Mode. It also stops its own network probes, icon scans and process scans, and reads only the battery and CPU temperature, so it adds as little heat as it can. It stops before the battery is drained or the Mac gets too hot. The dashboard's Keep awake card and `topframe powerbank on|off` switch it too."),
        row("Power bank mode", "Turn it on now.", mode),
        ...kids),
    ];
  }

  const BUILDERS = { general: generalGroups, appearance: appearanceGroups, keys: keyGroups, dashboard: dashboardGroups, menubar: menuBarGroups, ping: pingGroups, alerts: alertsGroups, awake: awakeGroups, powerbank: powerbankGroups, lid: lidGroups, schedule: scheduleGroups, hide: hideGroups, dvr: dvrGroups, plugins: pluginGroups, battery: batteryGroups, thanks: thanksGroups, about: aboutGroups };

  const SECTION_FIELDS = {
    general: ["paused", "dock_icon", "update_check", "update_beta", "timer_sound", "clocks", "profiles"], dashboard: ["dvr_enabled", "dvr_keep_days", "agent_history", "leak_hours", "ui_keep_s", "timeline_enabled", "insights"],
    menubar: ["bar", "bar_mode", "bar_labels", "bar_interval_s", "battery_interval_s", "widgets", "bar_text_only", "menu_hide", "sep_opacity", "clock_12h", "bar_templates", "bar_thresholds", "bar_icons", "bar_overflow", "bar_priority", "countdowns", "weather", "timemachine", "bt_device", "bt_interval_s", "audio_interval_s", "battery", "ping_loss_in_bar", "power_full_w", "temp_full_c"],
    alerts: ["alerts", "mode_auto", "rules_allow_commands", "webhooks"], ping: ["ping_hosts", "ping_interval_s", "ping_warn_ms", "loss_warn_pct", "loss_bad_pct", "loss_window", "loss_mode", "active_interval_s", "active_burst", "dns_probe", "captive_check", "public_ip", "vpn_geo", "dns_auto_revert", "net_apps", "net_apps_history", "dns_custom", "plan_down_mbps", "plan_up_mbps", "ptr_lookups"],
    awake: ["awake"], powerbank: ["powerbank"], hide: ["hide", "layouts", "bar_displays"], lid: ["lid"], schedule: ["schedule"], battery: ["charge_smart", "charge_full_by", "charge_hot_pause"], keys: ["hotkeys"], appearance: [] , about: [], thanks: []
  };
  const sectionPrefKeys = { dashboard: ["view", "tilesize", "tiles", "cards", "card-order", "tile-order", "units", "temp"], appearance: ["theme", "appearance", "accent", "textsize", "density", "customtheme", "animation", "lights", "snow", "schedule-dark", "schedule-light", "focus-theme", "theme-install"] };
  function resetSection(id, refresh) {
    if (!DEFAULTS) return;
    (SECTION_FIELDS[id] || []).forEach((key) => { if (key in DEFAULTS) S[key] = JSON.parse(JSON.stringify(DEFAULTS[key])); });
    const defaults = { view: "detailed", tilesize: "", tiles: TILE_DEFAULT, cards: CARDS_OFF, "card-order": "", "tile-order": "", units: "bytes", temp: "c", theme: "system", appearance: "auto", accent: "", textsize: "100", density: "", customtheme: "", animation: "snappy", lights: "", snow: "", "schedule-dark": "20:00", "schedule-light": "07:00", "focus-theme": "", "theme-install": "" };
    (sectionPrefKeys[id] || []).forEach((key) => setPref(key, defaults[key]));
    if (sectionPrefKeys[id]) { applyTheme(); applyMotion(); } // a reset is visible at once, not on the next tick (#79)
    if (refresh) saveNow().then(() => refresh());
  }

  /** Battery, one page: the charge read live, the pack's health, what charging gently has saved,
   *  how much of its life went on AC, and the charge limit. More than the Overview's card, and the
   *  numbers behind it rather than a summary. */
  function batteryGroups() {
    const pctEl = el("div", "battpct"), bar = el("div", "battbar"), fill = el("i"), state = el("div", "battstate"), flow = el("div", "kv");
    bar.append(fill);
    // #279: one subdued line, no red and no badge, shown only while the pack is parked high.
    const nudge = el("div", "sub"); nudge.style.marginTop = "10px"; nudge.hidden = true;
    const panel = el("div", "battb"); panel.append(pctEl, bar, state, flow, nudge);
    const charge = group("Charge", panel);
    const healthRows = el("div", "kv"), healthNote = el("div", "sub"); healthNote.style.marginTop = "10px";
    const lifeFill = el("i"), lifeBar = el("div", "battbar small"); lifeBar.append(lifeFill); lifeBar.hidden = true;
    // Export the record as one HTML page, or start the totals over after a battery swap.
    const batActs = el("div", "pill"), batMsg = el("div", "msg");
    batActs.append(
      btn("Export battery report", async (b) => {
        b.disabled = true; const r = await call("battery_report"); b.disabled = false;
        if (ok(r)) toast("Battery report saved to Downloads"); else say(batMsg, r);
      }),
      btn("Reset for a new battery", async (b) => {
        if (!(await window.TopFrameDialogs.confirm("Clear the energy, time and calendar totals and the day history? Health and design values stay, and the totals start again from today. This cannot be undone.", { title: "Reset battery totals?", confirmLabel: "Reset", danger: true }))) return;
        b.disabled = true; const r = await call("battery_cycles_reset"); b.disabled = false;
        if (ok(r)) toast("Battery totals reset"); else say(batMsg, r);
      }, "danger"),
    );
    const health = group("Health", healthRows, healthNote, batActs, batMsg);
    // Maximum capacity over months (#266): the daily `health` the history file keeps, drawn by the History chart.
    const trend = group("Health over time", el("div", "sub", "Maximum capacity against design, one point a day"), el("div", "history-chart"));
    call("battery_history").then((r) => historyChart(trend, ok(r) ? r : [], "health", "%"));
    // The estimates the Overview sums up, opened out: the band, the two halves of it, and the
    // measured AC time they are derived from.
    const saveRows = el("div", "kv"), saveNote = el("div", "sub"); saveNote.style.marginTop = "10px";
    const savings = group("Saved by charging gently", saveRows, saveNote);
    const acRows = el("div", "kv"), acNote = el("div", "sub"); acNote.style.marginTop = "10px";
    const ac = group("Time on AC", acRows, acNote);

    // #277: a plain recommendation from data already collected (time at high charge × heat), tailored
    // to whether this Mac can hold a charge limit. Advice only: the app cannot discharge the pack.
    const advice = el("div", "sub");
    const adviceGroup = group("Battery advice", advice); adviceGroup.hidden = true;
    let lastB = null, lastC = null, limitInfo = null;
    const spanDays = (secs) => {
      const days = secs / 86400;
      if (days < 1) { const h = Math.max(1, Math.round(secs / 3600)); return h + (h === 1 ? " hour" : " hours"); }
      const n = Math.floor(days);
      if (Math.abs(days - n - 0.5) < 0.25) return n + "½ days";
      const r = Math.round(days); return r + " " + (r === 1 ? "day" : "days");
    };
    const adviceText = (l) => {
      if (!l || !l.supported) return "This pack spends real time at a high charge on the adapter. Unplug once it is full, and don't park it at 100%: if it will sit plugged in, let it fall to about 50-60% first. Top Frame cannot discharge the pack itself, so this is a habit, not a button.";
      if (l.limit >= 100) return "This Mac can hold a charge limit, and it is off: set 80% in the Charge limit card above. A limit is the simplest way to stop the pack sitting at full, and a stretch on battery helps too. Top Frame cannot discharge the pack itself.";
      return `A charge limit is already set to ${l.limit}%: keep it there. That is the best lever for a pack that stays plugged in (80% suits most). Top Frame cannot discharge the pack itself, so the limit, plus the odd stretch on battery, is what helps.`;
    };
    const drawAdvice = () => {
      const worth = (lastC && lastC.calendar_cycles >= 0.5) || (lastB && lastB.plugged && lastB.percent >= 95);
      if (!worth) { adviceGroup.hidden = true; return; }
      advice.textContent = adviceText(limitInfo);
      adviceGroup.hidden = false;
    };

    // The same charge-limit RPC as the Tools card: macOS holds the limit after Top Frame quits.
    const limRow = el("div", "pill"), limMsg = el("div", "msg");
    const limNote = el("div", "sub", "Stops charging at the level you pick, and macOS keeps it after Top Frame quits. 80% suits a Mac that stays plugged in.");
    const drawLimit = (r) => {
      limitInfo = ok(r) ? r : null; drawAdvice();
      smart.hidden = !(ok(r) && r.supported); // smart charging needs a charge limit; runs after `smart` exists
      limMsg.className = "msg";
      if (!ok(r)) { say(limMsg, r); return; }
      if (!r.supported) { limMsg.textContent = "This Mac has no charge limit (a Mac laptop with macOS 26.4 or later has one)."; limRow.replaceChildren(); return; }
      limRow.replaceChildren(...r.limits.map((l) => btn(l >= 100 ? "Off" : l + "%", async (b) => {
        b.disabled = true; const q = await call("charge_set", { limit: l }); b.disabled = false;
        if (ok(q)) { drawLimit(q); toast(l >= 100 ? "Charge limit off" : "Charge limit " + l + "%"); } else say(limMsg, q);
      }, l === r.limit ? "primary" : "")), ...(r.limit < 100 ? [btn("Charge to 100% once", async (b) => {
        b.disabled = true; const q = await call("charge_full"); b.disabled = false;
        if (ok(q)) toast("Charging to 100% this time"); else say(limMsg, q);
      })] : []));
      limMsg.textContent = "";
      // macOS changed the limit outside Top Frame (System Settings, an update or another tool): offer the saved one back.
      const shown = (v) => (v >= 100 ? "off" : v + "%");
      if (r.saved && r.saved !== r.limit && !r.holding) {
        limMsg.textContent = `macOS has the charge limit ${shown(r.limit)}, not the ${shown(r.saved)} set here. `;
        limMsg.append(btn("Reapply " + shown(r.saved), async (b) => {
          b.disabled = true; const q = await call("charge_set", { limit: r.saved }); b.disabled = false;
          if (ok(q)) { drawLimit(q); toast("Charge limit " + shown(r.saved)); } else say(limMsg, q);
        }, "primary"));
      }
    };
    limMsg.textContent = "Reading the charge limit…"; call("charge_get").then(drawLimit);
    const limit = group("Charge limit", limRow, limMsg, limNote);

    // Smart charging: sit at the limit above and add ONE top-up so the pack is full by a set
    // time. macOS only accepts 80/85/90/95/100, so 80% is the floor: top Frame can add a top-up
    // or hold at 80-100, never hold the pack below 80%. That is macOS's own limit, not a bug.
    const smartMsg = el("div", "msg"), smartPill = el("div", "pill");
    const byIn = el("input"); byIn.type = "time"; byIn.value = hhmm(S.charge_full_by ?? 420);
    byIn._settingPath = settingPath(S, "charge_full_by");
    byIn.addEventListener("change", () => { const [h, m] = byIn.value.split(":").map(Number); if (byIn.value && Number.isFinite(h)) { S.charge_full_by = h * 60 + (m || 0); save(); } });
    const smart = group("Smart charging",
      row("Hold, then top up by a time", "Sits at the limit above and charges to 100% so the pack is full by the time you set; macOS drops back to the limit afterwards", onoff(S, "charge_smart")),
      row("Full by", "Local, 24-hour. The top-up starts about 45 minutes before this", byIn),
      row("Don't charge a hot pack", "Pauses the top-up above 35 \u00b0C and resumes once the pack cools", onoff(S, "charge_hot_pause")),
      row("Presets", null, smartPill),
      smartMsg,
      note("macOS only accepts limits of 80, 85, 90, 95 or 100, so 80% is the floor: Top Frame can add a top-up or hold at 80-100, never hold below 80%."));
    const drawSmart = (st) => {
      smartMsg.className = "msg";
      if (!ok(st)) { say(smartMsg, st); smartPill.replaceChildren(); return; }
      smartPill.replaceChildren(...(st.presets || []).map(([id, label]) => btn(label, async (b) => {
        b.disabled = true; const q = await call("charge_preset", { preset: id }); b.disabled = false;
        if (ok(q)) { toast(label); location.reload(); } else say(smartMsg, q);
      })));
      const what = { off: "Off: holding at the limit only", holding: "Holding at the limit", topping: "Topping up to 100%", paused: "Paused: the pack is hot" }[st.state] || "";
      smartMsg.textContent = [what, st.next ? "next top-up " + st.next : "", st.temp != null ? "pack " + tmp(st.temp) : ""].filter(Boolean).join(" \u00b7 ") + ".";
    };
    const smartTimer = setInterval(async () => { if (!smart.isConnected) return clearInterval(smartTimer); drawSmart(await call("charge_status")); }, 2000);
    call("charge_status").then(drawSmart);

    // Calibration: an optional full cycle keeps the fuel gauge honest. It does not change battery
    // health (modern Macs manage that themselves), so this is opt-in and the copy says so.
    const calRows = el("div", "kv"), calMsg = el("div", "msg"), calExports = el("div", "pill");
    const calExport = (fmt, label) => btn(label, async (b) => {
      b.disabled = true;
      const r = await call("calibration_export", { format: fmt });
      b.disabled = false;
      if (!ok(r)) return say(calMsg, r);
      const w = await call("export_file", { name: "topframe-calibration." + fmt, text: r.data });
      toast(ok(w) ? "Saved to Downloads" : errText(w));
    }, "mini");
    calExports.append(calExport("csv", "Export CSV"), calExport("json", "Export JSON"));
    const calLift = btn("Charge to 100% once", async (b) => {
      b.disabled = true; const r = await call("calibration_full"); b.disabled = false;
      if (ok(r)) toast("Charging to 100% this time"); else say(calMsg, r);
    });
    const calStamp = btn("I calibrated today", async (b) => {
      b.disabled = true; const r = await call("calibration_stamp"); b.disabled = false;
      if (ok(r)) { toast("Calibration logged"); void loadCal(); } else say(calMsg, r);
    });
    const calibration = group("Calibration", calRows, calMsg,
      row("I calibrated today", "Log a full cycle by hand, dated today", calStamp),
      row("Remind me every", "0 = off. For gauge accuracy only; modern Macs manage battery health themselves", amount(S.alerts, "battery_calibration_days", 0, 365, "days")),
      row("Charge limit in the way?", "Calibrating needs one unimpeded charge to 100%; macOS puts the limit back after", calLift),
      row("Export the log", "Beside battery history, as JSON or CSV", calExports),
      el("div", "sub", "Optional: a full cycle — run down to the floor, then one uninterrupted charge to 100% — keeps the fuel gauge accurate. It does not change battery health."));
    async function loadCal() {
      const r = await call("calibration");
      if (!ok(r)) { say(calMsg, r); return; }
      calRows.replaceChildren(...kvEl([
        ["Last calibrated", r.last ? r.last.date + (r.last.manual ? " (by hand)" : "") : "never"],
        ["Reminder", r.days > 0 ? (r.due ? "due now" : "not due") : "off"],
        ["Logged cycles", String(r.entries.length)],
      ]).childNodes);
      // Offer the lift only when macOS actually holds a limit below 100%.
      const c = await call("charge_get");
      calLift.hidden = !(ok(c) && c.supported && c.limit < 100);
    }
    loadCal();

    const draw = (d) => {
      const b = d && d.snap && d.snap.battery;
      const c = d && d.snap && d.snap.cycles;
      if (!b) {
        pctEl.textContent = "—"; state.textContent = "No battery on this Mac."; fill.style.width = "0%";
        flow.replaceChildren(); healthRows.replaceChildren(); healthNote.textContent = "";
        saveRows.replaceChildren(); acRows.replaceChildren(); saveNote.textContent = ""; acNote.textContent = "";
        nudge.hidden = true; lastB = lastC = null; drawAdvice();
        return;
      }
      const band = (lo, hi) => (lo != null && hi != null ? `${cyc(lo)} to ${cyc(hi)}` : null);
      pctEl.textContent = pct(b.percent);
      fill.style.width = Math.max(0, Math.min(100, b.percent)) + "%";
      bar.classList.toggle("low", !b.on_ac && !b.charging && b.percent <= (d.battery_low_pct ?? 20));
      state.textContent = b.full ? "Charged" : b.charging ? (b.minutes != null ? "Charging · " + hm(b.minutes) + " to full" : "Charging")
        : b.plugged && !b.on_ac ? "Plugged in · holding the limit" : b.plugged ? "Plugged in" : b.minutes != null ? "On battery · " + hm(b.minutes) + " left" : "On battery";
      // Any of the three design values (capacity, cycles, voltage) falling back to a built-in one.
      const estimated = c && (c.capacity_source === "fallback" || c.cycles_source === "fallback" || c.voltage_source === "fallback") ? " (estimated)" : "";
      const measured = c && c.energy_measured;
      const designWh = b.design_mah && b.design_mv ? (b.design_mah / 1000) * (b.design_mv / 1000) : null;
      const sysW = d.snap.sensors && d.snap.sensors.system_w;
      const packT = d.snap.temps.find((t) => t.label.toLowerCase().includes("battery"));
      // macOS reports minutes to full or empty; the rate that implies answers what those minutes
      // do not: how long a top-up or a stretch to 80% actually takes.
      const rateRaw = b.minutes ? (b.charging ? 100 - b.percent : b.percent) / (b.minutes / 60) : null;
      const rateH = rateRaw != null && Number.isFinite(rateRaw) && rateRaw > 0 ? rateRaw : null;
      flow.replaceChildren(...kvEl([
        b.adapter_watts ? ["Adapter", b.adapter_watts + " W"] : null,
        sysW != null ? ["System power", sysW.toFixed(1) + " W"] : null,
        b.adapter_watts && sysW != null ? ["Charger headroom", (b.adapter_watts - sysW).toFixed(1) + " W"] : null,
        b.watts != null && (b.charging || b.watts > 0.05) ? [b.charging ? "Battery charging at" : "Battery draw", b.watts.toFixed(1) + " W"] : null,
        rateH != null ? [b.charging ? "Charge rate" : "Drain rate", rateH.toFixed(1) + " %/h"] : null,
        rateH != null && b.charging ? ["20% → 80% at this rate", hm(Math.round((60 / rateH) * 60))] : null,
        rateH != null && !b.charging ? ["Empty in (est.)", hm(Math.round((b.percent / rateH) * 60))] : null,
        b.charging && designWh ? ["To full (est.)", (((100 - b.percent) / 100) * designWh).toFixed(1) + " Wh"] : null,
        b.temp_c != null ? ["Pack temperature", tmp(b.temp_c)] : packT ? ["Pack temperature", tmp(packT.c)] : null,
      ]).childNodes);
      if (d.snap.charger_deficit) { const [rated, draw] = d.snap.charger_deficit; flow.append(el("div", "banner", `Charger rated ${rated} W, Mac drawing ${draw.toFixed(0)} W, so the battery is draining.`)); }
      healthRows.replaceChildren(...kvEl([
        b.health != null ? ["Health", pct(b.health)] : null,
        b.health != null ? ["Condition", b.health >= 80 ? "Normal" : "Service recommended"] : null,
        c && c.actual_cycles ? ["Cycles", `${c.actual_cycles} used of ${Number(c.design_cycles).toLocaleString()}${estimated}`]
          : b.cycles != null ? ["Cycles", b.cycles + (b.design_cycles ? " of " + b.design_cycles : "")] : null,
        c && c.used_pct != null ? ["Rated life used", `${c.used_pct.toFixed(1)}%${estimated}`] : null,
        c && c.design_cycles && c.actual_cycles ? ["Cycles left", `${c.design_cycles - c.actual_cycles} of ${Number(c.design_cycles).toLocaleString()}${estimated}`] : null,
        b.design_mah ? ["Design capacity", b.design_mah.toLocaleString() + " mAh"] : null,
        b.design_mv ? ["Rated voltage", (b.design_mv / 1000).toFixed(1) + " V"] : null,
        c && c.design_voltage_v ? ["Voltage used", `${c.design_voltage_v.toFixed(1)} V (${c.voltage_source === "pack" ? "from the pack" : "nominal"})`] : null,
      ]).childNodes);
      if (c && c.used_pct != null) {
        lifeFill.style.width = Math.max(0, Math.min(100, c.used_pct)) + "%";
        healthRows.append(lifeBar);
        lifeBar.hidden = false;
      } else {
        lifeBar.hidden = true;
      }
      healthNote.textContent = b.health != null
        ? "Health is the pack's maximum capacity against its design capacity, as macOS reports it; Apple calls a battery normal at 80% or above. The bar is the rated charge cycles used so far."
        : "This pack does not report a capacity, so health cannot be read here.";

      saveRows.replaceChildren(...kvEl([
        measured ? ["Saved on AC (est.)", band(c.saved_low, c.saved_high) + " cycles"] : null,
        measured ? ["Wear avoided", band(c.avoided_low, c.avoided_high) + " cycles"] : null,
        c && !measured ? ["Cycles avoided", "not measured on this platform"] : null,
        c ? ["Calendar wear", band(c.calendar_low, c.calendar_high) + " cycles at high charge"] : null,
        measured ? ["Today (est.)", `${cyc(c.today_saved)} cycles`] : null,
        measured ? ["At this rate", `≈${cyc(c.per_30d, 0)} net cycles saved per 30 days`] : null,
      ]).childNodes);
      saveNote.textContent = c
        ? "Estimated from this Mac's own counters since " + c.since + ". The band is the spread the model supports, and the figure is net: sitting at a high charge costs calendar wear, so a negative saving is a real result, not a bug."
        : "No history yet: these need a few hours of samples on this Mac.";

      acRows.replaceChildren(...kvEl([
        c ? ["On AC", `${c.ac_hours.toFixed(1)} h`] : null,
        // The let-it-drain nudge (#279): advice only, and only once the pack has sat near full for days.
        c ? ["Daily average on AC", `${c.ac_hours_per_day.toFixed(1)} h`] : null,
        c ? ["Average AC power", `${c.avg_ac_w.toFixed(1)} W`] : null,
        c ? ["Energy on AC", `${c.energy_wh.toFixed(1)} Wh`] : null,
        c ? ["Tracked", `${Math.round(c.tracked_days)} days, since ${c.since}`] : null,
        c ? ["Samples", `${Number(c.samples).toLocaleString()} (${c.reset_gaps} counter reset${c.reset_gaps === 1 ? "" : "s"})`] : null,
      ]).childNodes);
      acNote.textContent = c
        ? "Measured while Top Frame was running, so time with the app closed is not counted; the daily average divides by the days that logged samples. Counters that reset are skipped rather than guessed."
        : "";

      const days = Number((S.alerts && S.alerts.battery_high_days) || 0);
      const stretch = c && c.high_ac_s ? c.high_ac_s : 0;
      nudge.hidden = !(days > 0 && stretch >= days * 86400);
      nudge.textContent = nudge.hidden ? "" : `Plugged in at ${pct(b.percent)} for the last ${spanDays(stretch)}. A stretch on battery helps the pack more than sitting at full.`;
      lastB = b; lastC = c; drawAdvice();
    };
    // Live while the page is open, and quiet again once it is gone.
    const timer = setInterval(async () => {
      if (!charge.isConnected) return clearInterval(timer);
      const d = await call("dash"); if (ok(d)) draw(d);
    }, 2000);
    call("dash").then((d) => ok(d) && draw(d));
    // Energy attribution (#289): which apps used the battery since the last unplug. The tray
    // estimates this from each app's CPU share, since the real per-process energy counters need
    // root. GPU and disk work is not counted, so the note says so and the ranking is honest.
    const energyRows = el("div", "list"), energyMsg = el("div", "msg"), energyNote = el("div", "sub");
    energyNote.style.marginTop = "10px";
    const energy = group("Energy", energyRows, energyMsg, energyNote);
    const drawEnergy = (r) => {
      energyMsg.className = "msg";
      if (!ok(r)) { say(energyMsg, r); energyRows.replaceChildren(); return; }
      if (!r.session_start) {
        energyRows.replaceChildren(el("div", "sub", "No battery session yet: unplug the Mac and this fills in."));
        energyNote.textContent = "";
        return;
      }
      energyMsg.textContent = `${r.drain_pct > 0 ? pct(r.drain_pct) + " of battery used" : "No measurable drain"} ${r.on_battery ? "so far" : "in the last session"}, over ${dur(r.elapsed_secs)}${r.apps ? " · " + r.apps + (r.apps === 1 ? " app" : " apps") : ""}.`;
      energyRows.replaceChildren(...(r.top && r.top.length
        ? r.top.map((e) => liRow(e.name, `${e.share_pct.toFixed(0)}% · ${e.pct.toFixed(1)}% of battery`))
        : [el("div", "sub", "Nothing used measurable CPU yet.")]));
      energyNote.textContent = "Estimated from each app's CPU share, sampled every 10 s while the dashboard is open or the Mac is on battery. Real per-process energy counters need root, which Top Frame never asks for; GPU and disk work is not counted, so a game or video encoder can rank lower than it should."
        + (r.gpu_pct != null && r.gpu_pct >= 40 ? ` GPU was at ${Math.round(r.gpu_pct)}% — GPU work is not attributed to apps, so a GPU-heavy app may sit lower than it deserves.` : "");
    };
    const energyTimer = setInterval(async () => {
      if (!energy.isConnected) return clearInterval(energyTimer);
      drawEnergy(await call("energy"));
    }, 5000);
    call("energy").then(drawEnergy);
    return [charge, adviceGroup, health, trend, savings, ac, limit, smart, calibration, energy];
  }

  // System history and Plugins used to be dashboard tabs; they live here now.
  function dvrGroups() {
    const host = el("div", "dvr-host");
    buildDvr(host); loadDvr(true);
    return [host];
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
    const perms = (m) => { const p = (m && (m.permissions || (m.manifest && m.manifest.permissions))) || {}, bits = []; if (p.network) bits.push("network"); if (p.data) bits.push("read your recordings"); return bits.length ? `asks for ${bits.join(" and ")}` : "no permissions"; };
    // Store facts: how well it works out of the box (1-5 stars) and what one run costs in memory.
    // A plugin is a short script that exits: it keeps no RAM between runs.
    const stars = (q) => (typeof q === "number" ? "★".repeat(q) + "☆".repeat(5 - q) : "");
    const every = (s) => (s >= 3600 ? Math.round(s / 3600) + " h" : s >= 120 ? Math.round(s / 60) + " min" : s + " s");
    // A plugin is a short script that runs and exits, so the app's own memory does not change. The
    // manifest's ramMb is the peak of one measured run, shown beside that zero.
    const ramLine = (e) => {
      const adds = e.addsRamMb == null ? 0 : e.addsRamMb;
      return e.ramMb != null
        ? `adds ${adds} MB to Top Frame; a run is a short process peaking at ~${e.ramMb} MB, then it exits (every ${every(e.refreshSeconds || 60)})`
        : `adds ${adds} MB to Top Frame (a run is a short process that exits)`;
    };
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
      msg.className = "msg"; msg.textContent = `${r.name || nameOf(entry)} installed, switched off. Turn it on below.`;
      drawList();
      if (openEntry && openEntry.id === entry.id) drawDetail(entry);
    };
    const installBtn = (entry, cls) => {
      const has = installed.has(entry.id);
      const b = btn(has ? "Reinstall plugin" : "Install plugin", (x) => install(entry, x), cls);
      // The visible words stay in the accessible name; the plugin name tells the buttons apart.
      b.setAttribute("aria-label", `${has ? "Reinstall" : "Install"} plugin: ${nameOf(entry)}`);
      return b;
    };
    // Every entry in the store is verified (it ships with the app and passes the plugin lint in CI);
    // an entry without the flag is labelled unverified rather than borrowing the badge.
    const metaOf = (entry) => {
      const m = el("div", "store-meta");
      if (entry.quality) m.append(el("span", "store-stars", `${stars(entry.quality)} quality`));
      const ok = entry.verified !== false;
      const v = el("span", "chip-verified" + (ok ? "" : " unverified"), ok ? "✓ Verified" : "Unverified");
      v.title = ok ? "Checked, sandboxed and tested with Top Frame and the other store plugins" : "Not checked by Top Frame";
      m.append(v, el("span", "chip-ram", `+${entry.addsRamMb == null ? 0 : entry.addsRamMb} MB RAM`));
      return m;
    };
    const card = (entry) => {
      const c = el("article", "store-card");
      const tile = el("span", "store-icon"); tile.innerHTML = icon(iconOf(entry));
      tile.setAttribute("aria-hidden", "true");
      const open = el("button", "store-open", nameOf(entry));
      open.type = "button";
      open.addEventListener("click", (ev) => { ev.stopPropagation(); openDetail(entry); });
      const foot = el("div", "store-foot");
      if (catOf(entry)) foot.append(el("span", "tag", CAT_LABEL[catOf(entry)] || catOf(entry)));
      foot.append(installBtn(entry, "mini"));
      c.append(tile, open, el("p", "store-desc", entry.description || "No description."), metaOf(entry), foot);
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
      if (catOf(entry)) sub.append(el("span", "tag", CAT_LABEL[catOf(entry)] || catOf(entry)));
      if (entry.bundled) sub.append(el("span", "tag", "built in"));
      copy.append(sub);
      const side = el("div", "store-dside");
      side.append(installBtn(entry, ""));
      if (installed.has(entry.id)) {
        side.append(btn("Remove plugin", async (b) => {
          const dlg = window.TopFrameDialogs;
          if (!dlg || !(await dlg.confirm(`Remove ${nameOf(entry)}? Its script, saved environment values and history will be permanently deleted.`, { title: "Remove plugin?", confirmLabel: "Remove", danger: true }))) return;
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
      side.append(el("small", "sub", installed.has(entry.id) ? "Installed · switch it on below, or remove it here." : "Copies it to this Mac. Nothing runs until you switch it on below."));
      head.append(tile, copy, side);
      detailView.append(back, head);
      if (typeof entry.preview === "string" && entry.preview) {
        const img = el("img", "store-shot");
        img.alt = `${nameOf(entry)} preview: what it shows in the menu bar and dashboard`;
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(entry.preview);
        detailView.append(img);
      }
      detailView.append(el("h4", "store-h", "Facts"), kvEl([
        entry.quality ? ["Quality", `${stars(entry.quality)} ${entry.quality}/5 — how well it works out of the box`] : null,
        ["Verified", entry.verified === false ? "Not verified — installed at your own risk" : "✓ Verified by Top Frame — checked, run under the app's sandbox, and tested with the app and the other store plugins"],
        ["RAM", ramLine(entry)],
        ["Add / remove", "One click: install or reinstall here; remove from this page or the manager below, which deletes its script, saved values and history"],
        entry.refreshSeconds ? ["Refreshes", `every ${every(entry.refreshSeconds)}`] : null,
        ["Permissions", perms(entry)],
        catOf(entry) ? ["Category", CAT_LABEL[catOf(entry)] || catOf(entry)] : null,
        ["License", entry.license || "unknown"],
        ["Source", entry.bundled ? "built in · license " + (entry.license || "GPL-3.0-or-later") : `license ${entry.license || "unknown"} · not bundled, not verified by Top Frame`],
        ["Status", installed.has(entry.id) ? "installed" : "not installed"],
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
    load();
    const head = el("div", "set col"); head.append(el("div", "t", "Search the store"), search);
    return group("Plugin store", head, rows, msg,
      note("Every plugin in this store is verified by Top Frame: checked against the plugin rules, run under the app's sandbox, tested to work with the app and alongside the other store plugins, and removed in one click together with its script, saved values and history. They add 0 MB to Top Frame — a plugin is a short script that runs and exits; the RAM on a card is the peak of one measured run, and the stars say how well it works out of the box (5 = a local read with nothing to set up). Plugins you install from outside the store (a folder, pasted JSON, a gallery id) are not verified by Top Frame and are your own responsibility."));
  }

  function pluginGroups() {
    const host = el("div", "dvr-host");
    buildPlugins(host); loadPlugins();
    return [pluginStoreGroup(), host];
  }

  async function buildSettings() {
    document.body.classList.add("solid", "settings-body");
    S = await call("settings_get");
    if (!ok(S)) { root.textContent = "Could not load settings: " + errText(S); return; }
    applyInstalledTheme(S.theme_install);
    S.clocks = S.clocks || []; S.widgets = S.widgets || {}; S.mode_auto = S.mode_auto || { meeting: false, battery: false, thermal: false }; S.layouts = S.layouts || { folders: [], snapshots: {}, internal: "", external: "" }; base = snapLive(S);
    S.weather = S.weather || { location: "", unit: "C", refresh_min: 15, air_quality: false, air_refresh_min: 30 };
    S.timemachine = S.timemachine || { stale_hours: 24 };
    S.battery = S.battery || { power_log: false, eol_pct: 80, graph_minutes: 720 };
    S.countdowns = Array.isArray(S.countdowns) ? S.countdowns : []; S.bar_icons = S.bar_icons || {}; S.bar_priority = Array.isArray(S.bar_priority) ? S.bar_priority : [];
    S.insights = S.insights || { enabled: false, disk_forecast: true, smart: true, thermal_history: true, memory_leaks: true, crash_digest: true, ports: true, forecast_days: 30, crash_days: 7, leak_floor_mb: 200 };
    // running_apps is the slow one (~60 ms): ask for it alongside the rest instead of after them.
    const [defs, auto, hide, dash, hotkeys, appsR] = await Promise.all([call("settings_defaults"), call("autostart_get"), call("hide_status"), call("dash"), call("hotkeys_default"), call("running_apps")]);
    DEFAULTS = ok(defs) ? defs : null;
    const apps = ok(hide) && hide.supported && ok(appsR) ? appsR : null;
    ctxData = { auto, hide, apps, hotkeys: ok(hotkeys) ? hotkeys : [], version: ok(dash) ? dash.version : "", badNote: ok(dash) && dash.settings_bad ? dash.settings_bad : null, helper: ok(dash) ? dash.power_helper : null, platform: ok(dash) ? dash.platform : null };
    // Focus theme rule applies here too: the whole window follows the same rule as the dashboard.
    lastDash = ok(dash) ? dash : null;
    applyTheme();
    setInterval(async () => { const d = await call("dash"); if (ok(d)) { lastDash = d; applyTheme(); } }, 20000);

    const shell = tpl(`<div class="shell"><aside class="side"><div class="brand">${brandLogo}<div><b>Top Frame</b><span data-r="ver"></span></div></div><div data-r="nav" style="display:contents"></div></aside><div class="content" data-r="content"></div></div>`);
    const r = refs(shell); set(r.ver, ctxData.version ? "Version " + ctxData.version : "");
    let cur = "general";
    const show = (id) => {
      cur = id;
      const [, title, , , lead] = SECTIONS.find((s) => s[0] === id);
      $$(".nav", shell).forEach((n) => n.classList.toggle("on", n.dataset.id === id));
      r.content.classList.remove("q"); // cards rise in again (not while typing a search)
      const groups = BUILDERS[id]();
      const heading = wrapEl("settings-heading", el("h1", "", title), btn("Reset section", () => resetSection(id, () => show(id)), "mini"));
      if (id === "thanks" || id === "about") $(".btn", heading)?.remove(); // nothing to reset
      r.content.replaceChildren(heading, el("p", "lead", lead), ...groups);
      const changed = !!$$(".modified", r.content).length;
      const nav = $(`.nav[data-id=${id}]`, shell); if (nav) { nav.classList.toggle("changed", changed); nav.title = changed ? "Has settings changed from defaults" : title; }
      r.content.scrollTop = 0;
      try { sessionStorage.setItem("bw-section", id); } catch (_) { /* private mode */ }
    };
    SECTIONS.forEach(([id, title, ico, color]) => {
      if (NAV_GROUP[id]) r.nav.append(el("div", NAV_ADV.has(id) ? "nav-h adv" : "nav-h", NAV_GROUP[id]));
      if (id === "thanks") r.nav.append(el("hr", "nav-sep"));
      const n = tpl(`<button class="nav" data-id="${id}"><div class="ib sq" style="--t:${color}">${icon(ico)}</div><span></span></button>`); $("span", n).textContent = title; n.addEventListener("click", () => show(id)); if (NAV_ADV.has(id)) n.classList.add("adv"); r.nav.append(n);
    });
    // Fewer choices by default: the rarely needed ones wait behind one switch.
    const advSw = checkbox("sw sm", pref("adv", "") === "1");
    const applyAdv = () => { r.content.classList.toggle("adv-on", advSw.checked); shell.classList.toggle("adv-on", advSw.checked); };
    advSw.addEventListener("change", () => { setPref("adv", advSw.checked ? "1" : ""); applyAdv(); });
    const advRow = el("label", "advsw"); advRow.append(el("span", "", "Show advanced settings"), advSw); shell.querySelector(".side").append(advRow);
    applyAdv();
    // Search every section at once: rows whose text (or group title) matches, advanced ones included.
    const find = el("input"); find.type = "search"; find.className = "find side-find"; find.placeholder = "Search settings"; find.setAttribute("aria-label", "Search settings");
    shell.querySelector(".side").insertBefore(find, r.nav);
    // Sections are built once per search, not per keystroke; the live ones (history, plugins, lid
    // countdown) poll or fetch, so search lists them by name only and opens them on click (#88).
    const LIVE_SECTIONS = new Set(["dvr", "plugins", "lid", "schedule", "battery"]);
    let index = null;
    const search = () => {
      const q = find.value.trim().toLowerCase();
      if (!q) { index = null; show(cur); applyAdv(); return; }
      $$(".nav", shell).forEach((n) => n.classList.toggle("on", false));
      const parts = [el("h1", "", "Search"), el("p", "lead", "Settings matching “" + find.value.trim() + "”")];
      if (!index) index = SECTIONS.map(([id, title]) => [id, title, LIVE_SECTIONS.has(id) ? null : BUILDERS[id]()]);
      index.forEach(([id, title, built]) => {
        if (!built) {
          if (title.toLowerCase().includes(q)) { const h = el("button", "search-sec", title + " ›"); h.addEventListener("click", () => { find.value = ""; index = null; show(id); applyAdv(); }); parts.push(h); }
          return;
        }
        const groups = built.filter((g) => {
          const head = $("h2", g), whole = !!head && head.textContent.toLowerCase().includes(q);
          let any = whole;
          $$(".set", g).forEach((rw) => { const m = whole || rw.textContent.toLowerCase().includes(q); rw.hidden = !m; any = any || m; });
          return any;
        });
        if (groups.length) { const h = el("button", "search-sec", title + " ›"); h.addEventListener("click", () => { find.value = ""; index = null; show(id); applyAdv(); }); parts.push(h, ...groups); }
      });
      if (parts.length === 2) parts.push(el("div", "empty", "Nothing matches. Try “ping”, “battery” or “shortcut”."));
      r.content.classList.add("adv-on", "q");
      r.content.replaceChildren(...parts); r.content.scrollTop = 0;
    };
    find.addEventListener("input", () => { clearTimeout(search.t); search.t = setTimeout(search, 120); });
    redrawSettings = () => { if (find.value.trim()) { index = null; search(); } else show(cur); };
    document.addEventListener("keydown", (e) => { if (e.metaKey && e.key.toLowerCase() === "f") { e.preventDefault(); find.focus(); find.select(); } });
    const saved = el("div", "saved"); saved.id = "saved"; saved.setAttribute("role", "status"); saved.setAttribute("aria-live", "polite");
    saveStatus.setAttribute("role", "alert");
    root.replaceChildren(shell, saved, saveStatus);
    let start = "general"; try { start = window.__WELCOME ? "general" : window.__FOCUS || sessionStorage.getItem("bw-section") || "general"; } catch (_) { /* ignore */ }
    show(SECTIONS.some((s) => s[0] === start) ? start : start === "backup" ? "about" : "general");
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
