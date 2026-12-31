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
  /** Off macOS there is no Mac, Finder or menu bar: the same sentence speaks of the computer and the tray. */
  const plainText = (t) => (typeof t === "string" && /Mac\b|Finder|[Mm]enu bar/.test(t) && portable()
    ? t.replace(/\b(the|this|your|a|a closed) Mac\b/gi, "$1 computer").replace("Show in Finder", "Show in folder").replace("Sleep Mac", "Sleep computer").replace(/^Mac on /, "Computer on ")
      // "menu bar" only where it names where Top Frame sits: the credits keep their words.
      .replace(/\b((?:in|to|from|changes) (?:the|your)) menu bar\b/gi, "$1 tray").replace(/\b([Mm])enu bar (item|app)\b/g, "tray $2").replace(/^Menu bar$/, "Tray").replace("Settings › Menu bar", "Settings › Tray") : t);
  const plainTree = (root) => { const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT); while (w.nextNode()) { const n = w.currentNode, t = plainText(n.data); if (t !== n.data) n.data = t; } };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = plainText(text);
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
  // macOS 12 ships WebKit 15.0–15.3, and `Object.hasOwn`, `Array.prototype.at` and `structuredClone`
  // only arrived in 15.4: on macOS 12.0–12.2 they are missing, not slow, and a call throws. The app
  // supports macOS 12 (tauri.conf.json `minimumSystemVersion`), so these three stand in for it and
  // hand the work to the browser's own function wherever there is one.
  const hasOwn = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const at = (list, i) => (list == null ? undefined : list[i < 0 ? list.length + i : i]);
  /** A deep copy of a settings value. `Object.fromEntries` defines own properties, so a key named
   *  `__proto__` stays a key (as with structuredClone) instead of replacing the prototype. */
  const clone = (v) => (typeof structuredClone === "function" ? structuredClone(v)
    : v == null || typeof v !== "object" ? v
      : Array.isArray(v) ? v.map(clone) : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, clone(x)])));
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
  /** On Windows and Linux, where `[data-mac]` parts are hidden: their commands are not asked either. */
  const portable = () => document.documentElement.classList.contains("portable");
  if (initialState.dash?.platform?.native === false) document.documentElement.classList.add("portable");
  if (initialState.dash?.platform?.app_traffic) document.documentElement.classList.add("app-traffic");
  /** Traffic per app: macOS, and Linux where `ss` is installed. */
  const appTraffic = () => !portable() || document.documentElement.classList.contains("app-traffic");
  const trafficOnly = (n) => { n.dataset.traffic = "1"; return n; };
  /** The shortcuts that do something here: those for menu bar icons need macOS (`register_hotkeys` in app.rs). */
  const usableKeys = (defs) => (portable() ? defs.filter((h) => !["toggle", "reveal_all", "reveal_always", "bar", "find", "notifications", "color"].includes(h.id)) : defs);
  const macOnly = (n) => { n.dataset.mac = "1"; return n; };
  /** The backend's message when there is one; otherwise names the action, so "Could not start the timer" beats "Failed". */
  const errText = (v, action) => (v && v.__error) || (action ? `Could not ${action}` : "Failed");
  /** Shows the outcome of an action in a .msg line: `text` when it worked, the error otherwise. */
  const say = (n, r, text) => { n.className = done(r) ? "msg" : "msg err"; n.textContent = plainText(done(r) ? text : errText(r)); };
  // View preferences live in web storage, shared by the dashboard and the settings window.
  const pref = (k, d) => { try { return localStorage.getItem("bw-" + k) || d; } catch (_) { return d; } };
  const setPref = (k, v) => { try { localStorage.setItem("bw-" + k, v); } catch (_) { /* private mode */ } };
  /** "HH:MM" -> minutes after midnight, or null when the saved value is not a real clock time. */
  const hhmmMin = (v) => {
    const m = /^(\d{1,2}):(\d{2})$/.exec(String(v || "").trim()), h = m && Number(m[1]), min = m && Number(m[2]);
    return m && h < 24 && min < 60 ? h * 60 + min : null;
  };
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
  const LAYOUT_PREFS = ["view", "tiles", "cards", "tile-order", "card-order"];
  const readLayouts = () => { try { const v = JSON.parse(localStorage.getItem("bw-layout-presets") || "{}"); return v && typeof v === "object" && !Array.isArray(v) ? v : {}; } catch (_) { return {}; } };
  const writeLayouts = (all) => { try { localStorage.setItem("bw-layout-presets", JSON.stringify(all)); } catch (_) { /* private mode */ } };
  const currentLayout = () => Object.fromEntries(LAYOUT_PREFS.map((k) => [k, pref(k, k === "view" ? "detailed" : k === "tiles" ? TILE_DEFAULT : "")]));
  /** Puts a saved Overview arrangement back: which view, tiles, cards and both orders. */
  function applyLayout(L) {
    LAYOUT_PREFS.forEach((k) => setPref(k, L && L[k] != null ? String(L[k]) : k === "view" ? "detailed" : k === "tiles" ? TILE_DEFAULT : ""));
    applyView();
    const p = $("#p-ov"); if (p && p._reorderApply) p._reorderApply();
    if (ov.tiles && ov.tiles._reorderApply) ov.tiles._reorderApply();
    if (lastDash) { updateTiles(lastDash); updateOverview(lastDash); }
    if (ov.customRebuild) ov.customRebuild();
  }

  // ------------------------------------------------------------ themes (Settings › Appearance)
  // id, name, scheme (auto: follows the Mac or the Appearance choice) and three preview colours: page, bar and
  // accent. The colours themselves live in themes.css.
  const THEMES = [
    {"id": "system", "name": "System", "scheme": "auto", "c": ["#f2f2f7", "#1c1c1e", "#0a84ff"]},
    {"id": "graphite", "name": "Graphite", "scheme": "auto", "c": ["#e5e5ea", "#2c2c2e", "#8e8e93"]},
    {"id": "contrast", "name": "High Contrast", "scheme": "auto", "c": ["#ffffff", "#000000", "#0040dd"]},
    {"id": "midnight", "name": "Midnight", "scheme": "dark", "c": ["#0f162b", "#18213d", "#5b8cff"]},
    {"id": "nord", "name": "Nord", "scheme": "dark", "c": ["#323946", "#3b4252", "#88c0d0"]},
    {"id": "dracula", "name": "Dracula", "scheme": "dark", "c": ["#282a36", "#343746", "#bd93f9"]},
    {"id": "solarized-light", "name": "Solarized Light", "scheme": "light", "c": ["#fdf6e3", "#fffbee", "#268bd2"]},
    {"id": "solarized-dark", "name": "Solarized Dark", "scheme": "dark", "c": ["#032f3b", "#073642", "#268bd2"]},
    {"id": "latte", "name": "Catppuccin Latte", "scheme": "light", "c": ["#eff1f5", "#ffffff", "#8839ef"]},
    {"id": "mocha", "name": "Catppuccin Mocha", "scheme": "dark", "c": ["#1e1e2e", "#313244", "#cba6f7"]},
    {"id": "tokyo-night", "name": "Tokyo Night", "scheme": "dark", "c": ["#1a1b26", "#24283b", "#7aa2f7"]},
    {"id": "gruvbox", "name": "Gruvbox", "scheme": "dark", "c": ["#282828", "#3c3836", "#fe8019"]},
    {"id": "rose-pine", "name": "Rosé Pine", "scheme": "dark", "c": ["#1f1d2e", "#26233a", "#ebbcba"]},
    {"id": "monokai", "name": "Monokai", "scheme": "dark", "c": ["#272822", "#3e3d32", "#a6e22e"]},
    {"id": "ocean", "name": "Ocean", "scheme": "dark", "c": ["#08222f", "#0d3040", "#22d3ee"]},
    {"id": "forest", "name": "Forest", "scheme": "dark", "c": ["#13211a", "#1b2e24", "#4ade80"]},
    {"id": "sunset", "name": "Sunset", "scheme": "light", "c": ["#fff4ee", "#ffffff", "#f2643d"]},
    {"id": "paper", "name": "Paper", "scheme": "light", "c": ["#fbfbf8", "#ffffff", "#0969da"]},
    {"id": "candy-cane", "name": "Candy Cane", "scheme": "light", "c": ["#fff1f2", "#ffe4e6", "#d81e3f"]},
    {"id": "snowfall", "name": "Snowfall", "scheme": "light", "c": ["#f3f7fd", "#e6effc", "#2f6fed"]},
    {"id": "evergreen", "name": "Evergreen", "scheme": "dark", "c": ["#07130d", "#122c1e", "#d4af37"]},
    {"id": "midnight-gold", "name": "Midnight Gold", "scheme": "dark", "c": ["#08080f", "#1a1a28", "#e6b450"]},
    {"id": "string-lights", "name": "String Lights", "scheme": "dark", "c": ["#07180f", "#0e2718", "#e5484d"]},
    { id: "nord-light", name: "Nord Light", scheme: "light", c: ["#e5e9f0", "#fff", "#5e81ac"] },
    { id: "gruvbox-light", name: "Gruvbox Light", scheme: "light", c: ["#f2e5bc", "#fbf1c7", "#af3a03"] },
    { id: "synthwave-84", name: "Synthwave ’84", scheme: "dark", c: ["#241b2f", "#342744", "#ff7edb"] },
    { id: "kanagawa", name: "Kanagawa", scheme: "dark", c: ["#1f1f28", "#363646", "#7e9cd8"] },
    { id: "everforest", name: "Everforest", scheme: "dark", c: ["#2d353b", "#343f44", "#a7c080"] },
    { id: "ayu-mirage", name: "Ayu Mirage", scheme: "dark", c: ["#1f2430", "#2d3343", "#ffcc66"] },
    { id: "solar-flare", name: "Solar Flare", scheme: "dark", c: ["#18262f", "#29434e", "#f5a623"] },
    { id: "oled-pure-black", name: "OLED Pure Black", scheme: "dark", c: ["#000000", "#090909", "#0a84ff"] },
    { id: "matcha", name: "Matcha", scheme: "light", c: ["#e8f0df", "#fff", "#4f8a5b"] },
    { id: "blueprint", name: "Blueprint", scheme: "dark", c: ["#102a43", "#1e4b73", "#53b1fd"] },
    { id: "bubbly", name: "Bubbly", scheme: "light", c: ["#fdf1fb", "#ffe6f6", "#ff4fb3"] },
    { id: "sunrise", name: "Sunrise", scheme: "light", c: ["#fff2e3", "#ffffff", "#ff7a1a"] },
    { id: "sakura", name: "Sakura", scheme: "light", c: ["#fff4f8", "#ffe9f1", "#e8618c"] },
    { id: "aurora", name: "Aurora", scheme: "dark", c: ["#0a1526", "#10203a", "#2ee8b5"] },
    { id: "cocoa", name: "Cocoa", scheme: "dark", c: ["#241a14", "#30231b", "#f2a65a"] },
    { id: "gingerbread", name: "Gingerbread", scheme: "light", c: ["#fffaf3", "#f7e3cc", "#c0562b"] },
    { id: "frosted", name: "Frosted", scheme: "light", c: ["#ffffff", "#dfeefb", "#2e86c8"] }];
  /** Colour variables a custom theme may set (export writes these, import accepts any --name). */
  const THEME_VARS = ["--bg", "--panel", "--bar", "--fg", "--fg2", "--accent", "--ok", "--warn", "--bad", "--gray"];
  const cleanVars = (o) => Object.fromEntries(Object.entries(o && typeof o === "object" ? o : {}).filter(([k, v]) => /^--[a-z0-9-]{1,40}$/.test(k) && typeof v === "string" && v.length < 200 && !/[;{}<>]/.test(v)));
  /** Colours that came with an installed theme go when another theme is chosen; the user's own stay. */
  const dropInstalledVars = () => { const v = pref("theme-vars", ""); if (v && v === pref("customtheme", "")) setPref("customtheme", ""); if (v) setPref("theme-vars", ""); };
  const pickTheme = (id) => { dropInstalledVars(); setPref("theme", id); };
  function applyInstalledTheme(record) {
    if (!record || !record.id) return;
    const marker = `${record.id}:${record.installed_at || ""}`;
    if (pref("theme-install", "") === marker) return;
    const t = THEMES.find((x) => x.id === record.id);
    if (!t && record.vars) {
      const vars = cleanVars(record.vars);
      const colours = Object.keys(vars).length ? JSON.stringify(vars) : "";
      setPref("customtheme", colours); setPref("theme-vars", colours);
      if (record.scheme === "light" || record.scheme === "dark") setPref("appearance", record.scheme);
    }
    if (t) dropInstalledVars();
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
    h.classList.toggle("text-up", textScale > 1);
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
    if (!e.key || e.key === "bw-card-order") $("#p-ov")?._reorderApply?.();
    if (!e.key || e.key === "bw-tile-order") ov.tiles?._reorderApply?.();
    if (!e.key || /^bw-(view|cards|tiles|tile-order|tilesize|units|temp|sensors)$/.test(e.key)) { syncUnits(); sensorsOpen = pref("sensors", "grouped") === "all"; if (typeof lastDash !== "undefined" && lastDash) scheduleRender(lastDash); }
    if (!e.key || e.key === "bw-speed") onSpeedStorage();
  });
  /** "Alt+Cmd+Comma" → "⌥⌘,". */
  const KEYSYM = { Comma: ",", Period: ".", Slash: "/", Semicolon: ";", Quote: "'", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Minus: "-", Equal: "=", Backquote: "`", Space: "Space" };
  const MAC_MODS = { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Cmd: "⌘" }, PC_MODS = { Ctrl: "Ctrl+", Alt: "Alt+", Shift: "Shift+", Cmd: "Win+" };
  const accelText = (a) => (!a ? "Off" : a.split("+").map((p) => (portable() ? PC_MODS : MAC_MODS)[p] || KEYSYM[p] || p.replace(/^(Key|Digit)/, "")).join(""));
  /** The pages' own shortcuts use ⌘ on a Mac and Ctrl elsewhere: the key itself, and how a hint writes it. */
  const cmdKey = (e) => (portable() ? e.ctrlKey : e.metaKey);
  const keyHint = (t) => (portable() ? t.replace(/⌥/g, "Alt+").replace(/⌘/g, "Ctrl+").replace(/⇧/g, "Shift+") : t);
  /** A KeyboardEvent.code Top Frame can bind (the tray checks the same list). */
  const bindable = (c) => /^(Key[A-Z]|Digit[0-9]|F([1-9]|1[0-9]|20))$/.test(c) || c in KEYSYM;
  // Local date, not UTC: an export made at 19:00 in California is still the 9th, not the 10th.
  /** "2026-10-25" as this Mac writes a date, such as "Oct 25, 2026". Anything else stays as it is. */
  const niceDay = (day) => (/^\d{4}-\d\d-\d\d$/.test(day) ? new Date(day + "T12:00").toLocaleDateString([], { dateStyle: "medium" }).replace(/ /g, "\u00a0") : day); // never cut in two at the end of a line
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
    ["mic_mute", "Mute or unmute the microphone", "mic input silence", "Mute mic"], ["eject", "Eject all external disks", "unmount usb drive", "Eject disks"],
    ["pick_color", "Pick a colour from the screen", "colour color picker eyedropper hex", "Pick colour"]];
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
    return (i === 0 || v >= 9.95 ? v.toFixed(0) : v.toFixed(1)) + (bits ? ["b", "Kb", "Mb", "Gb"] : ["B", "K", "M", "G"])[i];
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
  const set = (node, text) => { const t = plainText(text); if (node && node.textContent !== t) node.textContent = t; };
  /** Writes an inline style / attribute / hidden flag only when it changed: no style invalidation on quiet ticks. */
  const css = (n, p, v) => { if (n["_" + p] !== v) { n["_" + p] = v; n.style[p] = v; } };
  /** A meter (ring arc or bar fill) moved to `frac` (0–1) as CSS value `v`. A visible jump animates; the
   *  tick-to-tick wobble under 3 % lands at once, so an idle dashboard is not repainting a transition
   *  every second (that alone cost ~10 % of a core in WebKit). */
  const meter = (n, p, frac, v) => {
    if (n._f === frac) return;
    const jump = n._f == null || Math.abs(frac - n._f) >= 0.08;
    n._f = frac; css(n, "transition", jump ? "" : "none"); css(n, p, v);
  };
  const attr = (n, k, v) => { if (n["_a" + k] !== v) { n["_a" + k] = v; n.setAttribute(k, v); } };
  const hide = (n, h) => { if (n.hidden !== h) n.hidden = h; };
  /** "<big><i>unit</i></big>" updated in place: a text node and an <i>, never rebuilt. */
  const bigUnit = (n, v, u) => {
    // A placeholder ("—") is a lone text node: it would serve as both number and unit.
    if (n.lastChild?.tagName !== "I") n.replaceChildren(document.createTextNode(""), el("i"));
    if (n.firstChild.data !== v) n.firstChild.data = v;
    set(n.lastChild, u);
  };
  // What a held pointer is on: rebuilding that between press and release would lose the click.
  let pressed = null;
  const unpress = () => setTimeout(() => { pressed = null; });
  addEventListener("pointerdown", (e) => { pressed = e.target; }, true);
  addEventListener("pointerup", unpress, true); addEventListener("pointercancel", unpress, true);
  addEventListener("blur", unpress); // the window's own: an element's blur is part of every press
  addEventListener("pointermove", (e) => { if (pressed && !e.buttons) pressed = null; }, { capture: true, passive: true });
  // The press is over once its handlers run, and those may redraw. A select menu swallows the release.
  ["click", "change", "keydown"].forEach((t) => addEventListener(t, () => { pressed = null; }, true));
  const held = (node) => !!pressed && node.contains(pressed);
  const FOCUSABLE = "button, input, select, textarea, a[href], [tabindex]";
  /** Rebuilds `node`'s children only when `key` changed: no DOM churn on quiet ticks. A rebuild waits while
   *  the pointer is held on `node`, and the focus moves on to the control that replaces the focused one. */
  const swap = (node, key, build) => {
    if (node.dataset.k === key || held(node)) return;
    node.dataset.k = key; rebuild(node, build);
  };
  const rebuild = (node, build) => {
    const had = document.activeElement, at = had && had !== node && node.contains(had) ? $$(FOCUSABLE, node).indexOf(had) : -1;
    node.replaceChildren(...build());
    if (at < 0) return;
    const name = (n) => n.dataset.focus || n.getAttribute("aria-label") || n.textContent, all = $$(FOCUSABLE, node);
    const same = all.map((n, i) => [Math.abs(i - at), n]).filter(([, n]) => name(n) === name(had)).sort((a, b) => a[0] - b[0])[0];
    (same ? same[1] : all[at])?.focus({ preventScroll: true });
  };

  async function copyText(t) {
    try { await navigator.clipboard.writeText(t); return true; } catch (_) { /* fall through */ }
    const ta = el("textarea"); ta.value = t; ta.style.cssText = "position:fixed;opacity:0"; document.body.append(ta); ta.select();
    let done = false; try { done = document.execCommand("copy"); } catch (_) { /* ignore */ }
    ta.remove(); return done;
  }
  window.__copyText = copyText; // the plugins page copies the same way
  const copyToast = async (text, said = "Copied") => { const yes = !!text && (await copyText(text)); toast(yes ? said : "Could not copy", !yes); };

  // ------------------------------------------------------------ icons (24px, stroked)
  const ICON = {
    more: '<circle cx="6" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="18" cy="12" r="1.2"/>',
    bolt: '<path d="M13 2.5 4.8 13.4h6.4L10 21.5l8.2-10.9h-6.4z"/>',
    gauge: '<path d="M4.6 17a8.5 8.5 0 1 1 14.8 0"/><path d="M12 13.5l3.6-4.2"/><circle cx="12" cy="14.6" r="1.2"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.9 3 2.9 15 0 18M12 3c-2.9 3-2.9 15 0 18"/>',
    list: '<path d="M9 6h11M9 12h11M9 18h11"/><circle cx="4.6" cy="6" r=".9"/><circle cx="4.6" cy="12" r=".9"/><circle cx="4.6" cy="18" r=".9"/>',
    sliders: '<path d="M4 6h7M17 6h3M4 12h3M13 12h7M4 18h9M19 18h1"/><circle cx="14" cy="6" r="2.2"/><circle cx="10" cy="12" r="2.2"/><circle cx="16" cy="18" r="2.2"/>',
    cpu: '<path d="M11 6.5h2c4.09 0 4.5 .4 4.5 4.5v2c0 4.09 -.4 4.5 -4.5 4.5h-2c-4.09 0 -4.5 -.4 -4.5 -4.5v-2c0 -4.09 .4 -4.5 4.5 -4.5z"/><path d="M9.5 3v3.5M14.5 3v3.5M9.5 17.5V21M14.5 17.5V21M3 9.5h3.5M3 14.5h3.5M17.5 9.5H21M17.5 14.5H21"/>',
    mem: '<path d="M6.1 7h11.8c3.28 0 3.6 .32 3.6 3.6v1.8c0 3.28 -.32 3.6 -3.6 3.6h-11.8c-3.28 0 -3.6 -.32 -3.6 -3.6v-1.8c0 -3.28 .32 -3.6 3.6 -3.6z"/><path d="M6.5 16v2.5M10.5 16v2.5M14.5 16v2.5M18.5 16v2.5M6.5 10.5v2M10.5 10.5v2M14.5 10.5v2M18.5 10.5v2"/>',
    gpu: '<path d="M7 6.5h10c4.09 0 4.5 .4 4.5 4.5v2c0 4.09 -.4 4.5 -4.5 4.5h-10c-4.09 0 -4.5 -.4 -4.5 -4.5v-2c0 -4.09 .4 -4.5 4.5 -4.5z"/><circle cx="9" cy="12" r="2.8"/><path d="M15 10.2h3M15 13.8h3"/>',
    disk: '<path d="M8.76 4.5h6.48c5.24 0 5.76 .52 5.76 5.76v3.48c0 5.24 -.52 5.76 -5.76 5.76h-6.48c-5.24 0 -5.76 -.52 -5.76 -5.76v-3.48c0 -5.24 .52 -5.76 5.76 -5.76z"/><path d="M3 14h18"/><circle cx="17.2" cy="16.9" r=".8"/>',
    net: '<path d="M8 20V5M8 5L4.8 8.2M8 5l3.2 3.2M16 4v15M16 19l-3.2-3.2M16 19l3.2-3.2"/>',
    wifi: '<path d="M2.6 9.2a14 14 0 0 1 18.8 0M5.7 12.6a9.4 9.4 0 0 1 12.6 0M8.9 16a4.8 4.8 0 0 1 6.2 0"/><circle cx="12" cy="19.2" r="1.1"/>',
    hotspot: '<circle cx="12" cy="17.2" r="1.4"/><path d="M8.4 13.6a5.1 5.1 0 0 1 7.2 0M5.6 10.8a9.1 9.1 0 0 1 12.8 0M2.8 8a13.1 13.1 0 0 1 18.4 0"/>',
    batt: '<path d="M7.18 7h7.64c4.26 0 4.68 .42 4.68 4.68v.64c0 4.26 -.42 4.68 -4.68 4.68h-7.64c-4.26 0 -4.68 -.42 -4.68 -4.68v-.64c0 -4.26 .42 -4.68 4.68 -4.68z"/><path d="M22 10.4v3.2M6 10.5v3"/>',
    temp: '<path d="M10 14.4V5.2a2 2 0 0 1 4 0v9.2a4 4 0 1 1-4 0z"/>',
    bt: '<path d="M7 7.5l10 9-5 4.2V3.3L17 7.5l-10 9"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5.2l3.2 1.9"/>',
    gear: '<circle cx="12" cy="12" r="3.2"/><path d="M12 2.8v2.5M12 18.7v2.5M2.8 12h2.5M18.7 12h2.5M5.5 5.5l1.8 1.8M16.7 16.7l1.8 1.8M5.5 18.5l1.8-1.8M16.7 7.3l1.8-1.8"/>',
    pause: '<path d="M9 6v12M15 6v12"/>',
    play: '<path d="M8 5.5v13l10.5-6.5z"/>',
    laptop: '<path d="M7.38 5h9.24c2.62 0 2.88 .26 2.88 2.88v4.74c0 2.62 -.26 2.88 -2.88 2.88h-9.24c-2.62 0 -2.88 -.26 -2.88 -2.88v-4.74c0 -2.62 .26 -2.88 2.88 -2.88z"/><path d="M2.5 19h19"/>',
    power: '<path d="M12 3v8.5"/><path d="M6.6 6.9a8 8 0 1 0 10.8 0"/>',
    bell: '<path d="M6 16.5V11a6 6 0 1 1 12 0v5.5l1.6 2H4.4z"/><path d="M10 21a2.2 2.2 0 0 0 4 0"/>',
    eyeoff: '<path d="M3.5 3.5l17 17"/><path d="M10.7 5.1c.4-.1.8-.1 1.3-.1 5 0 8.4 3.9 9.5 7a14.5 14.5 0 0 1-2.6 3.8M6.2 6.9C4.4 8.3 3.2 10.2 2.5 12c1.1 3.1 4.5 7 9.5 7 1.4 0 2.7-.3 3.8-.8"/>',
    archive: '<path d="M5.5 4h13c2.27 0 2.5 .22 2.5 2.5c0 2.27 -.22 2.5 -2.5 2.5h-13c-2.27 0 -2.5 -.22 -2.5 -2.5c0 -2.27 .22 -2.5 2.5 -2.5z"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9M10 13h4"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.6v.1"/>',
    menubar: '<path d="M7.18 4h9.64c4.26 0 4.68 .42 4.68 4.68v6.64c0 4.26 -.42 4.68 -4.68 4.68h-9.64c-4.26 0 -4.68 -.42 -4.68 -4.68v-6.64c0 -4.26 .42 -4.68 4.68 -4.68z"/><path d="M2.5 8.6h19M6.5 6.3h.1M9.3 6.3h.1"/>',
    activity: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
    plug: '<path d="M8 3v5M16 3v5M6 8h12v3a6 6 0 0 1-6 6v4M4 8h16"/>',
    pin: '<path d="M9 3.5h6l-1 5.5 3.5 3.5v1.5h-11V12.5L10 9z"/><path d="M12 14v6.5"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
    palette: '<path d="M12 3a9 9 0 1 0 0 18c1.4 0 2-1 2-2 0-1.4-1.2-1.6-1.2-2.8 0-1 .8-1.7 1.8-1.7H17a4 4 0 0 0 4-4C21 6.4 17 3 12 3z"/><circle cx="7.5" cy="11" r="1"/><circle cx="10" cy="7" r="1"/><circle cx="15" cy="7.2" r="1"/>',
    keyboard: '<path d="M6.82 6h10.36c3.93 0 4.32 .39 4.32 4.32v3.36c0 3.93 -.39 4.32 -4.32 4.32h-10.36c-3.93 0 -4.32 -.39 -4.32 -4.32v-3.36c0 -3.93 .39 -4.32 4.32 -4.32z"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7.5 14h9"/>',
    music: '<path d="M9 17.5V5.5l11-2v12"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="17.5" cy="15.5" r="2.5"/>',
    wrench: '<path d="M15 4a5 5 0 0 0-4.6 6.9L3.5 17.8a1.8 1.8 0 0 0 2.6 2.6l6.9-6.9A5 5 0 0 0 20 9l-3 1.2L14.8 8 16 5z"/>',
    eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
    heart: '<path d="M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0 1 12 7.4 4.3 4.3 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z"/>',
    gift: '<path d="M6.6 8.5h10.8c3.28 0 3.6 .32 3.6 3.6v5.3c0 3.28 -.32 3.6 -3.6 3.6h-10.8c-3.28 0 -3.6 -.32 -3.6 -3.6v-5.3c0 -3.28 .32 -3.6 3.6 -3.6z"/><path d="M2.5 8.5h19v3.6h-19zM12 8.5v12.5M12 8.5S10.7 3.5 8.2 3.5a2.3 2.3 0 0 0 0 5M12 8.5s1.3-5 3.8-5a2.3 2.3 0 0 1 0 5"/>',
    chat: '<path d="M20 12a8 8 0 0 1-11.6 7.1L4 20l1-4.2A8 8 0 1 1 20 12z"/>',
    box: '<path d="M3.5 7.5 12 3l8.5 4.5v9L12 21l-8.5-4.5z"/><path d="M3.5 7.5 12 12l8.5-4.5M12 12v9"/>',
    coin: '<circle cx="12" cy="12" r="8.5"/><path d="M14.6 9.4c-.5-.8-1.5-1.3-2.6-1.3-1.5 0-2.6.8-2.6 1.9s1 1.6 2.6 1.9 2.6.8 2.6 2-1.1 1.9-2.6 1.9c-1.2 0-2.2-.5-2.7-1.3M12 6.5v1.6M12 15.9v1.6"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
    fan: '<circle cx="12" cy="12" r="1.6"/><path d="M12 10.4c-.6-4.4.6-6.9 3-6.9s3.3 3.2-1.6 7.5M13.5 12.9c4.1 1.6 5.6 3.9 4.4 6s-4.6 1.5-5.6-4.9M10.4 12.6c-3.5 2.7-6.3 2.9-7.4.8s1-4.6 7.3-2.8"/>',
    shield: '<path d="M12 3 4.5 6v5.5c0 4.6 3.2 8 7.5 9.5 4.3-1.5 7.5-4.9 7.5-9.5V6z"/>',
    news: '<path d="M7.1 4.5h9.8c3.28 0 3.6 .32 3.6 3.6v7.8c0 3.28 -.32 3.6 -3.6 3.6h-9.8c-3.28 0 -3.6 -.32 -3.6 -3.6v-7.8c0 -3.28 .32 -3.6 3.6 -3.6z"/><path d="M7 9h10M7 12.5h10M7 16h6"/>',
    moon: '<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5z"/>',
    lock: '<path d="M8.6 10.5h6.8c3.28 0 3.6 .32 3.6 3.6v2.8c0 3.28 -.32 3.6 -3.6 3.6h-6.8c-3.28 0 -3.6 -.32 -3.6 -3.6v-2.8c0 -3.28 .32 -3.6 3.6 -3.6z"/><path d="M8 10.5v-3a4 4 0 0 1 8 0v3"/>',
    chart: '<path d="M3.5 20.5h17M5 16l4.5-4.5 3.5 3 6.5-7M15.5 7.5h4v4"/>',
    link: '<path d="M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1 1M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1-1"/>',
    code: '<path d="M8.5 7 3.5 12l5 5M15.5 7l5 5-5 5"/>',
    snow: '<path d="M12 2.5v19M3.8 7.2l16.4 9.6M20.2 7.2 3.8 16.8M9.6 4.2 12 6.4l2.4-2.2M9.6 19.8 12 17.6l2.4 2.2"/>'
  };
  const sprite = document.createElementNS(NS, "svg"); sprite.setAttribute("class", "icon-sprite"); sprite.setAttribute("aria-hidden", "true");
  sprite.innerHTML = `<defs>${Object.entries(ICON).map(([name, paths]) => `<symbol id="tf-icon-${name}" viewBox="0 0 24 24">${paths}</symbol>`).join("")}</defs>`; document.body.prepend(sprite);
  const icon = (name) => `<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><use href="#tf-icon-${name}"></use></svg>`;
  const badge = (name) => `<div class="ib">${icon(name)}</div>`;

  // ------------------------------------------------------------ small components
  let gid = 0;
  function ringEl() {
    const C = 2 * Math.PI * 38;
    const e = tpl(`<div class="ring"><svg viewBox="0 0 92 92"><circle class="trk" cx="46" cy="46" r="38"/><circle class="prg" cx="46" cy="46" r="38" stroke-dasharray="${C}" stroke-dashoffset="${C}" transform="rotate(-90 46 46)"/></svg><div class="mid"><b data-r="v"></b><small data-r="s"></small></div></div>`);
    const r = refs(e), prg = $(".prg", e);
    e.set = (frac, big, unit, small) => {
      const f = Math.min(1, Math.max(0, frac || 0)); meter(prg, "strokeDashoffset", f, C * (1 - f));
      bigUnit(r.v, big, unit);
      set(r.s, small || "");
    };
    return e;
  }
  /** Activity rings: CPU, memory, disk and battery (or GPU) as concentric rings, like Apple Watch. */
  const RINGS = [
    ["cpu", "CPU", "--accent", (s) => s.cpu],
    ["mem", "Memory", "--s2", (s) => (100 * s.mem_used) / Math.max(1, s.mem_total)],
    ["disk", "Disk", "--gray", (s) => (100 * s.disk_used) / Math.max(1, s.disk_total)],
    ["batt", "Battery", "--ok", (s) => (s.battery ? s.battery.percent : s.gpu)],
  ];

  // What the theme grid in Settings shows: fifteen. The other twenty-five built-in themes sit
  // behind "More themes" so the page stays a page; all forty keep their palette command.
  const FEATURED_THEMES = ["system", "graphite", "contrast", "midnight", "nord", "dracula", "solarized-light", "solarized-dark", "latte", "mocha", "tokyo-night", "gruvbox", "rose-pine", "monokai", "ocean"];
  function ringsCard() {
    const R = [52, 40, 28, 16], C = R.map((r) => 2 * Math.PI * r);
    const arcs = RINGS.map(([k, , a], i) => `<circle class="art" cx="60" cy="60" r="${R[i]}"/><circle class="arp" data-k="${k}" cx="60" cy="60" r="${R[i]}" style="stroke:var(${a})" stroke-dasharray="${C[i].toFixed(1)}" stroke-dashoffset="${C[i].toFixed(1)}" transform="rotate(-90 60 60)"/>`).join("");
    const rows = RINGS.map(([k, label, a]) => `<div class="arow" style="--c:var(${a})"><i></i><span data-l="${k}">${label}</span><b data-v="${k}">—</b></div>`).join("");
    const c = nameCard(tpl(`<section class="card rings-card"><div class="ch">${badge("activity")}<div class="ct">At a glance</div><div class="grow"></div><span class="chip" data-r="verdict">—</span></div>
      <div class="rings"><svg viewBox="0 0 120 120">${arcs}</svg><div class="alist">${rows}</div></div></section>`));
    const r = refs(c);
    const ct = $(".ct", c); ct.id = c._ctId = "card-t" + (++gid);
    const arcEls = RINGS.map(([k]) => $(`.arp[data-k=${k}]`, c));
    const valEls = RINGS.map(([k]) => $(`[data-v=${k}]`, c));
    const battLbl = $("[data-l=batt]", c);
    c.update = (d) => {
      const s = d.snap, busy = [];
      RINGS.forEach(([k, label, , f], i) => {
        const v = f(s), has = v != null, frac = has ? Math.min(1, Math.max(0, v / 100)) : 0;
        meter(arcEls[i], "strokeDashoffset", frac, (C[i] * (1 - frac)).toFixed(1));
        if (k === "batt") set(battLbl, s.battery ? "Battery" : "GPU");
        set(valEls[i], has ? pct(v) : "—");
        if (has && k !== "batt" && v >= 90) busy.push(label + " high");
      });
      if (s.battery && !s.battery.on_ac && !s.battery.charging && s.battery.percent <= (d.battery_low_pct ?? 20)) busy.push("Battery low");
      if (memLevel(s.mem_pressure) === "bad") busy.push("Memory critical");
      const t = d.paused ? ["Paused", "warn"] : busy.length ? [busy.join(" · "), "bad"] : memLevel(s.mem_pressure) === "warn" ? ["Memory tight", "warn"] : ["All good", ""];
      set(r.verdict, t[0]); r.verdict.className = "chip " + t[1];
    };
    return c;
  }
  // ------------------------------------------------------------ 5.0: health check, quick actions, report
  /** What needs attention, worst first: [{ lv: "bad" | "warn" | "info", t, s, go }] plus a 0–100 score.
      `go` names an action the card maps to a button. Pure: reads only the dash it is given. */
  function healthCheck(d) {
    const s = d.snap || {}, out = [], add = (lv, t, sub, go) => out.push({ lv, t, s: sub || "", go: go || "" });
    if (d.paused) add("warn", "Monitoring is paused", "The numbers below are frozen", "resume");
    const p = d.ping || {}, best = bestTarget(p.targets), state = (p.captive || {}).state;
    if (state === "offline" || (best && best.last == null && best.samples > 0)) add("bad", "No internet connection", best ? `${best.host} does not answer` : "Every host is unreachable", "net");
    else if (state === "portal") add("warn", "Network wants a sign-in", "A captive portal holds the connection", "net");
    else if (best && best.last != null) {
      const warn = d.loss_warn_pct ?? 3, bad = d.loss_bad_pct ?? 10;
      if (best.loss >= bad) add("bad", `Packet loss ${best.loss.toFixed(0)}%`, `To ${best.host}: calls and games will stutter`, "net");
      else if (best.loss >= warn) add("warn", `Packet loss ${best.loss.toFixed(1)}%`, `To ${best.host}`, "net");
      if (best.last > (d.ping_warn_ms || 200)) add("warn", `Slow network: ${ms(best.last)}`, `Round trip to ${best.host}`, "net");
    }
    if (s.cpu >= 90) add("bad", `CPU at ${pct(s.cpu)}`, "Something is working hard", "proc");
    else if (s.cpu >= 75) add("warn", `CPU busy at ${pct(s.cpu)}`, "See what is using it", "proc");
    const ml = memLevel(s.mem_pressure);
    if (ml) add(ml, ml === "bad" ? "Memory pressure critical" : "Memory is tight", `${gbn(s.mem_used || 0)} of ${gbn(s.mem_total || 0)} GB in use`, "proc");
    if (s.swap_total && s.swap_used > 0.75 * s.swap_total) add("warn", `Swap at ${size(s.swap_used)}`, "Memory is paged to disk, which is slow", "proc");
    if (s.disk_total) {
      const free = s.disk_total - s.disk_used, fp = (100 * free) / s.disk_total;
      if (fp < 5) add("bad", "Startup disk almost full", `${gbn(free)} GB free: updates and swap can fail`, "disk");
      else if (fp < 10) add("warn", "Startup disk filling up", `${gbn(free)} GB free (${fp.toFixed(0)}%)`, "disk");
    }
    if (s.thermal >= 2) add(s.thermal >= 3 ? "bad" : "warn", `Thermal state: ${THERMAL[s.thermal]}`, "macOS is slowing the Mac to cool it", "temp");
    else if (s.cpu_temp >= 95) add("bad", `CPU at ${tmp(s.cpu_temp)}`, "Running very hot", "temp");
    else if (s.cpu_temp >= 85) add("warn", `CPU at ${tmp(s.cpu_temp)}`, "Running warm", "temp");
    const b = s.battery;
    if (b) {
      const low = d.battery_low_pct ?? 20;
      if (!b.on_ac && !b.charging && b.percent <= low) add(b.percent <= Math.max(5, low / 2) ? "bad" : "warn", `Battery at ${pct(b.percent)}`, b.minutes != null ? `About ${hm(b.minutes)} left` : "Plug in soon", "batt");
      if (b.health != null && b.health < 80) add("warn", `Battery health ${b.health.toFixed(0)}%`, "Below 80%: Apple recommends service", "battery");
    }
    (s.bluetooth || []).filter((x) => x.percent != null && x.percent <= 15).forEach((x) => add("warn", `${x.name} at ${x.percent}%`, "Charge it soon", "bt"));
    if (s.uptime > 14 * 86400) add("info", `Up ${uptime(s.uptime)}`, "A restart clears memory leaks and pending updates", "");
    const day = Math.floor(Date.now() / 1000) - 86400, drops = d.drops_24h ?? (d.outages || []).filter((o) => o.start >= day).length;
    if (drops) add("info", `${drops} connection drop${drops === 1 ? "" : "s"} in 24 hours`, "See the outage log", "net");
    const rank = { bad: 0, warn: 1, info: 2 };
    out.sort((a, z) => rank[a.lv] - rank[z.lv]);
    const score = Math.max(0, 100 - out.reduce((n, f) => n + (f.lv === "bad" ? 25 : f.lv === "warn" ? 9 : 2), 0));
    return { score, items: out };
  }
  /** Highest value per metric since the dashboard opened (cleared when the window is reopened). */
  const peaks = { since: Date.now(), cpu: 0, mem: 0, down: 0, up: 0, temp: 0 };
  function trackPeaks(s) {
    peaks.cpu = Math.max(peaks.cpu, s.cpu || 0);
    peaks.mem = Math.max(peaks.mem, (100 * (s.mem_used || 0)) / Math.max(1, s.mem_total || 1));
    peaks.down = Math.max(peaks.down, s.net_down || 0); peaks.up = Math.max(peaks.up, s.net_up || 0);
    if (s.cpu_temp != null) peaks.temp = Math.max(peaks.temp, s.cpu_temp);
  }
  const HEALTH_VERDICT = (n) => (n >= 90 ? "Healthy" : n >= 70 ? "Needs a look" : n >= 40 ? "Struggling" : "In trouble");
  /** The whole state as Markdown, for a chat, an issue or a note. */
  function reportText(d) {
    const s = d.snap || {}, h = healthCheck(d), now = new Date();
    const mark = { bad: "🔴", warn: "🟠", info: "🔵" };
    const rows = TILES.map(([, label, f]) => { try { const v = f(s, d); return v ? `| ${label} | ${v[0]} | ${v[1] || ""} |` : null; } catch (_) { return null; } }).filter(Boolean);
    return [
      `# ${s.host || "Mac"} — Top Frame report`, "",
      `${[s.os, s.uptime ? "up " + uptime(s.uptime) : "", now.toLocaleString()].filter(Boolean).join(" · ")}`, "",
      `## Health: ${h.score}/100 (${HEALTH_VERDICT(h.score)})`, "",
      ...(h.items.length ? h.items.map((f) => `- ${mark[f.lv]} **${f.t}**${f.s ? " — " + f.s : ""}`) : ["- ✅ Nothing needs attention"]), "",
      "## Now", "", "| Metric | Value | Detail |", "| --- | --- | --- |", ...rows, "",
      `## Peaks since ${new Date(peaks.since).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`, "",
      `CPU ${pct(peaks.cpu)} · Memory ${pct(peaks.mem)} · ↓ ${rate(peaks.down)}/s · ↑ ${rate(peaks.up)}/s${peaks.temp ? " · " + tmp(peaks.temp) : ""}`, "",
    ].join("\n");
  }
  const copyReport = () => copyToast(lastDash && reportText(lastDash), "Report copied as Markdown");
  function healthCard() {
    const c = nameCard(tpl(`<section class="card health-card"><div class="ch">${badge("heart")}<div class="ct">Health check</div><div class="grow"></div><span class="chip" data-r="verdict">—</span></div>
      <div class="health"><div class="hscore" data-r="score"><svg viewBox="0 0 64 64" aria-hidden="true"><circle class="trk" cx="32" cy="32" r="27"/><circle class="prg" data-r="arc" cx="32" cy="32" r="27"/></svg><b><span data-r="n">—</span><small aria-hidden="true">of 100</small></b></div><div class="hlist" data-r="list"></div></div>
      <div class="hfoot"><span class="sub grow" data-r="peaks">—</span><button class="link" data-r="copy">Copy report</button></div></section>`));
    const r = refs(c), C = 2 * Math.PI * 27;
    r.arc.style.strokeDasharray = C.toFixed(1);
    r.copy.addEventListener("click", copyReport);
    r.copy.title = "Copy health, numbers and peaks as Markdown (⌘⇧R)";
    const GO = {
      proc: ["Processes", () => selectTab("proc")], net: ["Network", () => selectTab("net")], resume: ["Resume", () => $("#b-pause").click()],
      disk: ["Disk", () => focusModule("disk")], temp: ["Sensors", () => focusModule("temp")], batt: ["Battery", () => focusModule("batt")],
      battery: ["Settings", () => call("open_settings", { section: "battery" })], bt: ["Devices", () => focusModule("bt")],
    };
    c.update = (d) => {
      const h = healthCheck(d), lv = h.score >= 90 ? "" : h.score >= 60 ? "warn" : "bad";
      meter(r.arc, "strokeDashoffset", h.score / 100, (C * (1 - h.score / 100)).toFixed(1));
      if (c._hc !== lv) { c._hc = lv; c.style.setProperty("--hc", `var(--${lv || "ok"})`); }
      set(r.n, String(h.score));
      set(r.verdict, HEALTH_VERDICT(h.score)); r.verdict.className = "chip " + lv;
      attr(r.score, "aria-label", `Health score ${h.score} of 100`);
      swap(r.list, JSON.stringify(h.items), () => (h.items.length ? h.items.slice(0, 5) : [{ lv: "ok", t: "Everything looks healthy", s: "CPU, memory, disk, network and power are fine", go: "" }]).map((f) => {
        const row = tpl(`<div class="hrow"><i class="hdot"></i><div class="grow"><b></b><small></small></div></div>`); row.classList.add(f.lv);
        $("b", row).textContent = f.t; $("small", row).textContent = f.s;
        if (GO[f.go]) row.append(btn(GO[f.go][0], GO[f.go][1], "mini"));
        return row;
      }));
      set(r.peaks, `Peaks · CPU ${pct(peaks.cpu)} · Mem ${pct(peaks.mem)} · ↓ ${rate(peaks.down)}/s${peaks.temp ? " · " + tmp(peaks.temp) : ""}`);
    };
    return c;
  }
  /** One-tap actions that otherwise live in menus, Tools or the palette. Each button shows its state. */
  function quickCard() {
    const c = nameCard(tpl(`<section class="card quick-card"><div class="ch">${badge("bolt")}<div class="ct">Quick actions</div><div class="grow"></div><button class="link" data-r="more" title="All commands (⌘K)">More</button></div><div class="qgrid" data-r="grid"></div></section>`));
    const r = refs(c), did = (t) => (x) => toast(done(x) ? t : errText(x), !done(x));
    r.more.addEventListener("click", (e) => palette(e.currentTarget));
    // [id, icon, name, state, on, action, macOS only]
    const left = (x) => (x == null ? "" : ` · ${hm(Math.max(1, Math.round(x / 60)))} left`);
    const Q = [
      ["awake", "power", "Keep awake", (d) => (d.awake ? "On" + left(d.awake_left) : "Off"), (d) => !!d.awake, async (d) => did(d.awake ? "Sleep allowed" : "Staying awake")(await call("awake_set", { on: !d.awake }))],
      ["timer", "clock", "Focus timer", (d) => (d.timer ? mmss(d.timer[0]) + " left" : "25 min"), (d) => !!d.timer, async (d) => did(d.timer ? "Timer stopped" : "Focus timer started")(await (d.timer ? call("timer_stop") : call("timer_start", { secs: 1500 })))],
      ["hide", "eyeoff", "Hide icons", (d) => (d.hide === "hidden" ? "Hidden" : "Shown"), (d) => d.hide === "hidden", async (d) => did(d.hide === "hidden" ? "Icons shown" : "Icons hidden")(await call("hide_mode", { mode: d.hide === "hidden" ? "all" : "hidden" })), true],
      ["speed", "activity", "Speed test", () => tools.lastSpeed?.() || "Not run yet", () => false, () => { selectTab("net"); setTimeout(() => $$("#p-net button").find((b) => /run speed test/i.test(b.textContent))?.click(), 80); }, true],
    ];
    const btns = Q.map(([id, ico, name, , , act, mac]) => {
      const b = tpl(`<button class="qbtn" aria-pressed="false"><span class="ib">${icon(ico)}</span><span class="qt"><span class="ql">${name}</span><small></small></span></button>`);
      b.dataset.q = id; if (mac) b.dataset.mac = "1";
      b.addEventListener("click", async () => { if (!lastDash || b.disabled) return; b.disabled = true; try { await act(lastDash); } finally { b.disabled = false; } });
      return b;
    });
    r.grid.append(...btns);
    c.update = (d) => Q.forEach(([, , , state, on], i) => { set($("small", btns[i]), state(d)); const v = on(d); btns[i].classList.toggle("on", v); attr(btns[i], "aria-pressed", String(v)); });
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
  /** A history as a line over a soft area, in the accent unless `color` names another variable. */
  function sparkEl(color) {
    const id = "sg" + ++gid;
    const w = el("div", "sparkwrap"); if (color) w.style.setProperty("--c", `var(${color})`);
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("class", "spark"); svg.setAttribute("viewBox", "0 0 180 40"); svg.setAttribute("preserveAspectRatio", "none");
    svg.innerHTML = '<path class="area"/><path class="line"/><path class="marks"/>';
    const dot = el("i", "dot"), tip = el("span", "spark-tip");
    // The keyboard hint lives on a hidden node that aria-describedby points at: a generic div would drop a name.
    const hint = el("span", "", "Use Left and Right to inspect samples, Home and End for the ends, Page Up and Page Down to jump ten."); hint.id = id + "-hint"; hint.hidden = true;
    w.append(svg, dot, tip, hint);
    const area = $(".area", svg), line = $(".line", svg), marks = $(".marks", svg);
    const ys = new Map(); let ytop = 0; // y strings by value: the window slides one sample a tick, so most values repeat
    let current = [], currentStamps = [], currentUnit = "", cursor = 0, currentMax, currentSmall;
    w.tabIndex = 0;
    w.setAttribute("role", "group"); w.setAttribute("aria-label", "History chart"); w.setAttribute("aria-describedby", id + "-hint");
    tip.setAttribute("aria-live", "polite");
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
      if (last >= 0) { css(dot, "left", (100 * (W - (n - 1 - last) * (W / (HIST - 1)))) / W + "%"); css(dot, "top", (100 * yn(vals[last])) / H + "%"); }
      hide(dot, last < 0 || n < 2); // one sample draws no line yet, and a dot on its own says nothing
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
    if (ok(r) && r.newer) msg.append(" ", portable() ? btn("Open the download page", () => call("open_url", { url: r.url }).then(failToast), "primary")
      : btn("Install now", async (b2) => { b2.disabled = true; msg.textContent = "Downloading and installing…"; const u = await call("update_install"); say(msg, u, "Nothing to install: you are up to date."); }, "primary"));
  }, cls);
  const diagBtn = (msg) => btn("Copy diagnostics", async () => { const r = await call("diagnostics"); const yes = ok(r) && (await copyText(r)); msg.className = yes ? "msg" : "msg err"; msg.textContent = yes ? "Copied" : ok(r) ? "Could not copy" : errText(r); });
  /** Names a card from its title, and makes the title a heading so heading navigation reaches each card. */
  const nameCard = (c) => { const t = $(".ct", c); t.id = "ct" + ++gid; t.setAttribute("role", "heading"); t.setAttribute("aria-level", "3"); c.setAttribute("role", "group"); c.setAttribute("aria-labelledby", t.id); return c; };
  // Cards and menu bar modules that only macOS can fill; Bluetooth and temperatures depend on the platform.
  const MAC_READINGS = ["meeting", "reminders", "focus", "personal", "audio", "timemachine"];
  const readable = ([id]) => {
    if (!portable()) return true;
    const p = (lastDash || ctxData)?.platform || {};
    if (id === "privacy") return p.os === "windows"; // Linux has no reading for the camera
    return !(MAC_READINGS.includes(id) || (p.bluetooth === false && ["bt", "btbatt"].includes(id)) || (p.sensors === false && ["temp", "fan"].includes(id)));
  };
  const MAC_CARDS = new Set(["Charge limit", "Lid action", "Mac", "Starts at login", "Menu bar icons", "Speed test", "Clipboard history", "Plugins"]);
  const card = (title, ico, right) => {
    const c = tpl(`<section class="card"><div class="ch">${badge(ico)}<div class="ct"></div><div class="grow"></div><div class="cv" data-r="cv"></div></div></section>`);
    const ct = $(".ct", c); ct.textContent = title; ct.id = c._ctId = "card-t" + (++gid); ct.setAttribute("role", "heading"); ct.setAttribute("aria-level", "3"); c.setAttribute("role", "group"); c.setAttribute("aria-labelledby", ct.id); const r = refs(c); if (right != null) r.cv.textContent = right; c.cv = r.cv;
    // Cards that only exist on macOS: hidden on a portable build (see `.portable [data-mac]`).
    if (MAC_CARDS.has(title)) c.dataset.mac = "1";
    if (title === "Network by app" || title === "App bandwidth history") c.dataset.traffic = "1";
    return c;
  };
  /** A card that starts hidden with one empty div as its body (filled by swap()). */
  const bodyCard = (...a) => { const c = card(...a); c.hidden = true; c.body = el("div"); c.append(c.body); return c; };
  const bar = (frac, color) => { const x = el("div", "bar"), i = el("i"); i.style.width = Math.min(100, Math.max(0, frac * 100)) + "%"; if (color) i.style.background = `var(${color})`; x.append(i); return x; };

  // ------------------------------------------------------------ simple view tiles (dashboard + settings)
  const lvl = (v, warn = 70, bad = 90) => (v >= bad ? "bad" : v >= warn ? "warn" : "");
  // macOS memory pressure (0 unknown, 1 normal, 2 rising, 3 critical): one mapping for the tile, the chip and the verdict.
  const memLevel = (p) => (p >= 3 ? "bad" : p === 2 ? "warn" : "");
  /** The first interface's first address, or null: the header and the Copy IP command both read it. */
  // The interface that carries the default route (net_extra's `iface`), else the first one with an address.
  let defaultIface = "";
  const primaryIface = (snap, def) => { const ifs = (snap && snap.ifaces) || []; return ifs.find((x) => x.name === def && x.ips && x.ips[0]) || ifs.find((x) => x.ips && x.ips[0]) || null; };
  const primaryIp = (snap, def) => { const i = primaryIface(snap, def); return (i && i.ips[0]) || null; };
  const wifiBars = (rssi) => rssi >= -55 ? 4 : rssi >= -65 ? 3 : rssi >= -75 ? 2 : rssi >= -85 ? 1 : 0;
  // Battery estimates are usually under an hour: "47m", not "0h 47m".
  const hm = (m) => (m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${m % 60}m`);
  /** The healthiest ping target (lowest loss, then latency), like the menu bar and `topframe status`; the first one when none answers. */
  const bestTarget = (ts) => (ts || []).filter((t) => t.last != null).sort((a, b) => a.loss - b.loss || a.last - b.last)[0] || (ts || [])[0] || null;
  // [id, label, (snapshot, dash) => [value, detail, "" | "warn" | "bad"] or null when there is no data]
  const TILES = [
    ["cpu", "CPU", (s) => [pct(s.cpu), `${pct(s.cpu_user)} user · ${pct(s.cpu_system)} system`, lvl(s.cpu)]],
    ["mem", "Memory", (s) => [pct((100 * s.mem_used) / Math.max(1, s.mem_total)), `${gbn(s.mem_used)} of ${gbn(s.mem_total)} GB`, memLevel(s.mem_pressure)]],
    ["gpu", "GPU", (s) => (s.gpu == null ? null : [pct(s.gpu), s.gpu_temp != null ? tmp(s.gpu_temp) : s.gpu_name || "Graphics", lvl(s.gpu)])],
    ["disk", "Disk", (s) => { const p = (100 * s.disk_used) / Math.max(1, s.disk_total); return [pct(p), `${gbn(Math.max(0, s.disk_total - s.disk_used))} GB free`, lvl(p, 85, 95)]; }],
    ["batt", "Battery", (s, d) => { const b = s.battery; if (!b) return null; const lowBattery = !b.on_ac && !b.charging, threshold = d.battery_low_pct ?? d.alerts?.battery_low ?? 20, low = lowBattery && b.percent <= Math.max(5, Math.floor(threshold / 2)) ? "bad" : lowBattery && b.percent <= threshold ? "warn" : ""; const status = b.full ? "Charged" : b.charging ? (b.minutes != null ? hm(b.minutes) + " to full" : "Charging") : b.plugged && !b.on_ac ? "On battery (plugged)" : b.plugged ? "Plugged in" : b.minutes != null ? hm(b.minutes) + " left" : "On battery"; return [pct(b.percent), status, low]; }],
    ["ping", "Ping", (s, d) => { const t = bestTarget(d.ping && d.ping.targets); if (!t) return null; const warn = d.loss_warn_pct ?? 3, bad = d.loss_bad_pct ?? 10; return [ms(t.last), `${t.host} · ${t.loss.toFixed(t.loss > 0 && t.loss < 1 ? 1 : 0)}% loss`, t.last == null && t.samples ? "bad" : t.loss >= bad ? "bad" : t.loss >= warn || t.last > (d.ping_warn_ms || 200) ? "warn" : ""]; }],
    ["down", "Download", (s) => [rate(s.net_down) + "/s", "Today " + size(s.today_down), ""]],
    ["up", "Upload", (s) => [rate(s.net_up) + "/s", "Today " + size(s.today_up), ""]],
    ["temp", "CPU temp", (s) => (s.cpu_temp == null ? null : [tmp(s.cpu_temp), "", lvl(s.cpu_temp, 85, 95)])],
    ["wifi", "Wi-Fi", (s) => { const w = s.wifi; if (!w || !w.on || !w.rssi) return null; const n = wifiBars(w.rssi); return [w.rssi + " dBm", w.ssid || bandText(w.band), n <= 1 ? "bad" : n === 2 ? "warn" : ""]; }],
    ["power", "Power", (s) => (s.sensors && s.sensors.system_w != null ? [s.sensors.system_w.toFixed(0) + " W", "Whole Mac", ""] : null)],
    ["fan", "Fans", (s) => { const f = s.sensors && s.sensors.fans; if (!f || !f.length) return null; const r = Math.max(...f.map((x) => x.rpm)); return [r > 0 ? r.toFixed(0) + " rpm" : "Off", f.length > 1 ? f.length + " fans" : "", ""]; }],
    ["load", "Load", (s) => [s.load[0].toFixed(2), "1-minute average", ""]],
    ["uptime", "Uptime", (s) => (s.uptime ? [uptime(s.uptime), "Since the last restart", ""] : null)],
    ["swap", "Swap", (s) => (s.swap_total ? [size(s.swap_used), `of ${size(s.swap_total)}`, s.swap_used > 0.75 * s.swap_total ? "warn" : ""] : null)],
    ["thermal", "Thermal", (s) => (s.thermal == null ? null : [THERMAL[s.thermal] || "—", s.low_power ? "Low Power Mode" : "macOS thermal state", s.thermal >= 3 ? "bad" : s.thermal === 2 ? "warn" : ""])],
    ["diskio", "Disk I/O", (s) => (s.disk_read == null ? null : [rate(s.disk_read + s.disk_write) + "/s", `R ${rate(s.disk_read)}/s · W ${rate(s.disk_write)}/s`, ""])],
    ["vpn", "VPN", (s, d) => [s.vpn ? "On" : "Off", s.vpn ? `${s.vpn[0]} · ${s.vpn[1]}` + (d.vpn_geo ? ` · ${d.vpn_geo}` : "") : "No tunnel", ""]],
  ];
  // VPN rides with the network numbers: the state, the tunnel and the exit location when one is known.
  const TILE_DEFAULT = "cpu,mem,gpu,disk,batt,ping,down,up,vpn";
  // Cards of the detailed view, by menu bar module id (the first word of data-m).
  /** Cards hidden until you pick them in Customize: a first look shows only what most people check. */
  const CARDS_OFF = "rings,timeline,gpu,temp,power,bt,audio,clock,vpn,weather,timemachine,countdown,personal,battin,wifi";
  const CARDS = [["health", "Health check"], ["quick", "Quick actions"], ["rings", "Activity rings"], ["timeline", "Timeline"], ["cpu", "CPU"], ["mem", "Memory"], ["net", "Network"], ["wifi", "Wi-Fi"], ["disk", "Disk"], ["batt", "Battery"], ["gpu", "GPU"], ["temp", "Sensors"], ["power", "Power & fans"], ["bt", "Bluetooth"], ["audio", "Audio output"], ["clock", "Clocks"], ["vpn", "VPN"], ["weather", "Weather"], ["timemachine", "Time Machine"], ["countdown", "Countdowns"], ["personal", "Calendar & Focus"], ["battin", "Battery insights"], ["hotspot", "Phone hotspot"]];

  // ------------------------------------------------------------ popover
  let tab = "ov", procTimer = null, netInit = false, lastDash = null, smart = null, sensorsOpen = pref("sensors", "grouped") === "all", procsMoreBuilt = false, focusWasOn = false;
  const tools = {}, ov = {};
  const sheets = new Set(); // how to close each open sheet, the newest last
  const TABS = ["ov", "net", "proc", "tools"];
  const volEls = new Map();

  const brandLogo = `<picture class="brand-logo"><source media="(prefers-color-scheme: dark)" srcset="logo-dark.png"><img src="logo.png" alt=""></picture>`;

  function buildPopover() {
    document.body.classList.remove("solid");
    document.documentElement.dataset.m = window.__MATERIAL || ""; // native backdrop: glass | frosted | solid
    root.innerHTML = `<div class="app">
      <header class="hd">${brandLogo}<div class="ttl"><b>Top Frame</b><span id="sub">Starting…</span></div><button class="status off" id="status" title="Network details (2)"><i></i><span id="status-txt">…</span></button><button class="pinb" id="b-pin" title="Keep the dashboard open (⌘P)" aria-label="Keep the dashboard open" aria-pressed="false">${icon("pin")}</button><button class="pinb" id="b-cmd" title="Commands (⌘K)" aria-label="Commands">${icon("search")}</button></header>
      <nav class="seg" id="tabs" role="tablist" aria-label="Dashboard"><i class="thumb" aria-hidden="true"></i>
        <button id="tab-ov" role="tab" data-t="ov" class="on" aria-controls="p-ov" aria-selected="true" tabindex="0">${icon("gauge")}Overview<kbd aria-hidden="true">⌘1</kbd></button>
        <button id="tab-net" role="tab" data-t="net" aria-controls="p-net" aria-selected="false" tabindex="-1">${icon("globe")}Network<kbd aria-hidden="true">⌘2</kbd></button>
        <button id="tab-proc" role="tab" data-t="proc" aria-controls="p-proc" aria-selected="false" tabindex="-1">${icon("list")}Processes<kbd aria-hidden="true">⌘3</kbd></button>
        <button id="tab-tools" role="tab" data-t="tools" aria-controls="p-tools" aria-selected="false" tabindex="-1">${icon("sliders")}Tools<kbd aria-hidden="true">⌘4</kbd></button></nav>
      <main><div id="badnote" class="msg err" hidden></div><section id="p-ov" role="tabpanel" aria-labelledby="tab-ov" class="pane on"></section><section id="p-net" role="tabpanel" aria-labelledby="tab-net" class="pane"></section><section id="p-proc" role="tabpanel" aria-labelledby="tab-proc" class="pane"></section><section id="p-tools" role="tabpanel" aria-labelledby="tab-tools" class="pane"></section></main>
      <footer class="ft"><button class="btn" id="b-set">${icon("gear")}Settings</button><button class="btn" id="b-pause" title="Pause or resume monitoring"></button><span class="sp"></span><button class="btn" id="b-quit" title="Quit Top Frame">${icon("power")}Quit</button></footer><div class="toast" id="toast" role="status" aria-live="polite"></div><div class="toast" id="toast-alert" role="alert"></div></div>`;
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
    const gear = $("#b-set"), soon = () => { clearTimeout(gear.t); call("settings_soon"); };
    gear.addEventListener("click", () => call("open_settings"));
    // Its window starts loading once the pointer rests here, so the click only has to show it.
    gear.addEventListener("pointerenter", () => { gear.t = setTimeout(soon, 70); });
    gear.addEventListener("pointerleave", () => clearTimeout(gear.t));
    gear.addEventListener("pointerdown", soon);
    $("#status").addEventListener("click", () => selectTab("net"));
    // Pinned: stays open when you click elsewhere (it still closes with Esc or ⌘W).
    const pin = (on) => { const b = $("#b-pin"); b.classList.toggle("on", on); b.setAttribute("aria-pressed", on); try { window.__TAURI__.core.invoke("set_pinned", { on }).catch(() => {}); } catch (_) { /* mock */ } };
    $("#b-pin").addEventListener("click", () => pin(!$("#b-pin").classList.contains("on")));
    $("#b-quit").addEventListener("click", () => call("quit"));
    $("#b-cmd").addEventListener("click", (e) => palette(e.currentTarget)); // Safari does not focus a clicked button
    $("#b-pause").addEventListener("click", async () => { const s = await call("settings_get"); if (!ok(s)) return toast(errText(s), true); const r = await call("settings_set", { settings: { ...s, paused: !s.paused } }); if (!ok(r)) toast(errText(r), true); });
    document.addEventListener("keydown", (e) => {
      if (cmdKey(e) && e.key.toLowerCase() === "w") { e.preventDefault(); closeWindow(); return; }
      // An open dialog or sheet owns the keys; hidden sheets stay in the DOM (the Overview pop-out), so only visible ones count.
      const modal = [...document.querySelectorAll('[aria-modal="true"]')].some((m) => m.getClientRects().length > 0);
      if (e.key === "Escape") {
        // The top sheet closes first, also when the focus has left it; then the window.
        const top = [...sheets].pop();
        if (top) { e.preventDefault(); top(); } else if (!modal) closeWindow();
        return;
      }
      if (modal) return;
      if ((cmdKey(e) && e.key >= "1" && e.key <= "4") || (!e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey && /^[1-4]$/.test(e.key) && !/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || ""))) { e.preventDefault(); selectTab(TABS[+e.key - 1]); }
      if (cmdKey(e) && e.shiftKey && e.key.toLowerCase() === "r") { e.preventDefault(); copyReport(); }
      if (cmdKey(e) && e.shiftKey && e.key.toLowerCase() === "c") { e.preventDefault(); if (lastDash) copyToast(JSON.stringify(lastDash, null, 2), "Snapshot copied"); }
      const editable = /^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || "");
      if (!editable && tab === "proc" && e.key === "/") { e.preventDefault(); tools.procQ?.focus(); }
      if (!editable && (tab === "proc" || tab === "net") && ["j", "k"].includes(e.key)) {
        // Only rows with a layout box: a row on another tab has none, so focus would not land there.
        const rows = $$(tab === "proc" ? "#proc-live .proc-row" : "#p-net .hostc").filter((r) => r.offsetParent !== null), i = rows.indexOf(document.activeElement), next = Math.max(0, Math.min(rows.length - 1, i + (e.key === "j" ? 1 : -1)));
        rows[next]?.focus();
      }
      if (cmdKey(e) && e.key === ",") { e.preventDefault(); call("open_settings"); }
      if (cmdKey(e) && e.key.toLowerCase() === "p") { e.preventDefault(); $("#b-pin").click(); }
      if (cmdKey(e) && e.key.toLowerCase() === "k") { e.preventDefault(); palette(); }
      if (cmdKey(e) && e.key.toLowerCase() === "f" && tab === "ov") { e.preventDefault(); openFinder(); }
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
    buildOverview(); buildNetwork(); buildTools(); buildMode(); buildAgentAudit();
    keepPacked($("#p-net"), $("#net-live")); $$("#p-tools > .tsec").forEach((n) => keepPacked(n));
    selectTab(window.__TAB && TABS.includes(window.__TAB) ? window.__TAB : "ov", true);
  }

  // ------------------------------------------------------------ finding things by everyday words
  // Settings search and the command palette share this. Each word of the query has to start a word of
  // the text, or one of its other names has to: "start at login" finds "Launch at login".
  /** Lower case, one spelling per term, words apart by single spaces, with a space at both ends. */
  const plainWords = (t) => " " + String(t).toLowerCase().replace(/wi-?\s?fi/g, "wifi").replace(/colour/g, "color").replace(/time zone/g, "timezone")
    .replace(/shut(ting)?[ -]?down|power(ing)? off|turn off (the |my )?(mac|computer)/g, "poweroff").replace(/[^\p{L}\p{N}]+/gu, " ").trim() + " ";
  /** Words that say nothing about which setting is meant; dropped while others remain. */
  const FILLER = new Set("a an the to my at in on of for when if is it i how do can with and or from me mac set change setting settings enable disable turn make".split(" "));
  const OTHER_NAMES = {
    start: ["launch"], startup: ["login", "launch"], open: ["launch"], boot: ["login"], autostart: ["launch at login"],
    font: ["text"], bigger: ["larger", "size"], smaller: ["size"], stop: ["keep", "limit"], prevent: ["keep"],
    caffeine: ["keep awake"], caffeinate: ["keep awake"], amphetamine: ["keep awake"], hotkey: ["shortcut"], keybinding: ["shortcut"],
    ram: ["memory"], notification: ["alert", "notify"], alert: ["notification"], space: ["free", "storage"], storage: ["disk"],
    cap: ["limit", "metered", "quota"], heat: ["temperature", "hot"], hot: ["temperature"], internet: ["network"], reboot: ["restart"], "24": ["12"],
    claude: ["ai agent"], codex: ["ai agent"], item: ["icon", "module"],
    floating: ["below"], second: ["below"], drawer: ["below"],
  };
  /** The query as a list of words, each with the beginnings that count as a match. */
  function queryWords(q) {
    const all = plainWords(q).trim().split(" ").filter(Boolean), real = all.filter((w) => !FILLER.has(w));
    return (real.length ? real : all).map((w) => {
      const stem = w.replace(/(ing|s)$/, ""), base = stem.length >= 3 ? stem : w;
      return [base, ...(hasOwn(OTHER_NAMES, w) ? OTHER_NAMES[w] : hasOwn(OTHER_NAMES, base) ? OTHER_NAMES[base] : [])];
    });
  }
  // One or two letters have to be the whole word: "no" is not the start of "notify".
  const wordsHit = (words, text) => { const hay = plainWords(text); return words.length > 0 && words.every((names) => names.some((n) => hay.includes(" " + n + (n.length < 3 ? " " : "")))); };
  /** The text of a node with a space between its parts: `textContent` runs a row's title into its description. */
  const spacedText = (n) => { const w = document.createTreeWalker(n, NodeFilter.SHOW_TEXT), out = []; while (w.nextNode()) out.push(w.currentNode.data); return out.join(" "); };
  /** What people look for in each Settings section, beyond the words written on it. One phrase per entry. */
  const TOPICS = {
    general: ["launch at login", "check for updates", "automatic updates", "permissions", "location services", "full disk access", "timezone clocks", "screenshot", "speed test schedule", "low power mode energy profile"],
    appearance: ["theme", "dark mode", "light mode", "accent color", "text font size", "compact density", "snow christmas lights"],
    dashboard: ["simple numbers", "detailed cards", "temperature unit celsius fahrenheit", "units"],
    menubar: ["menu bar items", "menu bar colour tint gradient", "icon spacing", "numbers only", "graph style", "weather", "calendar next meeting", "clock 12 hour", "separator"],
    hide: ["hide menu bar icons", "hidden icons", "bartender ice dimble hidden bar", "hidden icons in a floating second bar below the menu bar", "chevron", "icon order", "reveal", "show an icon when a condition rule trigger", "switch menu bar layout profile snapshot by itself automatically"],
    keys: ["keyboard shortcuts hotkeys"],
    battery: ["charge limit", "stop charging at 80 85 90 95 percent", "smart charging", "battery health cycles", "calibration", "energy use by app"],
    awake: ["prevent sleep", "stop sleeping", "no sleep", "ai agents", "keep awake with the lid closed"],
    powerbank: ["power bank mode", "charge a phone"],
    lid: ["close the lid", "closing the lid", "poweroff restart when the lid closes", "arm every day at a time", "disarm every day at a time", "auto arm lid action daily"],
    schedule: ["scheduled poweroff", "restart at a set time", "sleep timer"],
    ping: ["ping hosts", "packet loss", "dns servers", "internet connection", "public ip address", "data usage cap", "metered wifi", "vpn location", "monthly data plan limit allowance hotspot tethering"],
    alerts: ["notifications", "quiet hours", "disk space", "low battery", "cpu temperature", "webhook", "automation rules", "weekly summary", "automatic modes", "switch to gaming work meeting mode automatically while an app runs"],
    dvr: ["system history", "recording", "timeline replay", "incident report", "memory leak"],
    plugins: ["plugin store", "add-ons extensions widgets"],
    about: ["version", "release notes", "changelog", "backup restore", "export import settings", "reset all settings", "diagnostics", "command line terminal"],
  };
  const topicHit = (words, id, title) => wordsHit(words, title) || (TOPICS[id] || []).some((t) => wordsHit(words, t));

  // ------------------------------------------------------------ command palette (⌘K)
  /** [icon, label, hint, action, keywords, Settings section]: everything the dashboard can do, one search away. */
  const COMMANDS = (keys = {}) => {
    const kb = (id) => (keys[id] ? accelText(keys[id]) : "");
    const d = lastDash || {}, did = (t) => (r) => toast(done(r) ? t : errText(r), !done(r)); // unit commands answer null on success
    const sec = (id, label, ico) => [ico, "Settings › " + label, "", () => call("open_settings", { section: id }), "", id];
    return [
      ["gauge", "Overview", "⌘1", () => selectTab("ov"), "cpu memory battery bluetooth sensors fans gpu disk"],
      ["search", "Find a card…", "⌘F", () => { selectTab("ov"); setTimeout(() => openFinder(), 220); }, "find card tile more stats pop out overview"],
      ["gear", "Settings", "⌘,", () => call("open_settings"), "preferences options"],
      ["globe", "Network", "⌘2", () => selectTab("net")],
      ["list", "Processes", "⌘3", () => selectTab("proc")],
      ["sliders", "Tools", "⌘4", () => selectTab("tools")],
      sec("dvr", "System history", "activity"),
      sec("plugins", "Plugins", "plug"),
      [d.paused ? "play" : "pause", d.paused ? "Resume monitoring" : "Pause monitoring", kb("pause"), () => $("#b-pause").click()],
      ["power", d.awake ? "Stop keeping awake" : "Keep the Mac awake", kb("awake"), async () => did(d.awake ? "Sleep allowed" : "Staying awake")(await call("awake_set", { on: !d.awake }))],
      ["clock", "Timer: 5 minutes", "", async () => did("Timer started")(await call("timer_start", { secs: 300 }))],
      ["clock", "Timer: 25 minutes (focus)", "", async () => did("Timer started")(await call("timer_start", { secs: 1500 }))],
      ...(d.timer ? [["clock", "Stop the timer", "", async () => did("Timer stopped")(await call("timer_stop"))]] : []),
      ["eyeoff", "Hide menu bar icons", kb("toggle"), async () => did("Icons hidden")(await call("hide_mode", { mode: "hidden" }))],
      ["eyeoff", "Reveal hidden icons", "", async () => did("Icons revealed")(await call("hide_mode", { mode: "revealed" }))],
      ["eyeoff", "Show every icon", kb("reveal_all"), async () => did("All icons shown")(await call("hide_mode", { mode: "all" }))],
      ["activity", "Run a speed test", "", () => { selectTab("net"); setTimeout(() => $$("#p-net button").find((b) => /run speed test/i.test(b.textContent))?.click(), 80); }],
      ["globe", "Flush the DNS cache", "", async () => did("DNS cache flushed")(await call("dns_flush"))],
      ["globe", "Copy IP address", "", async () => { const nx = await call("net_extra"); const ip = primaryIp(d.snap, ok(nx) ? nx.iface : ""); toast(ip && (await copyText(ip)) ? `Copied ${ip}` : "No network address", !ip); }, "ip address local lan copy"],
      ["heart", "Copy health report (Markdown)", "⌘⇧R", copyReport, "report markdown summary share issue bug"],
      ["heart", "Health check", "", () => { selectTab("ov"); focusModule("health"); }, "doctor diagnose slow problems score"],
      ["archive", "Copy stats as text", "", () => copyToast(lastDash && tileText(lastDash))],
      ["list", "Open Activity Monitor", "", () => call("open_activity_monitor").then(failToast)],
      ["pin", "Pin the dashboard open", "⌘P", () => $("#b-pin").click()],
      ["gauge", pref("view", "detailed") === "simple" ? "Show detailed cards" : "Show simple numbers", "", () => { setPref("view", pref("view", "detailed") === "simple" ? "detailed" : "simple"); selectTab("ov"); }],
      ["clock", d.pomodoro ? "Stop the Pomodoro" : "Pomodoro: 25 min focus, 5 min break", "", async () => did(d.pomodoro ? "Pomodoro stopped" : "Pomodoro started")(await (d.pomodoro ? call("timer_stop") : call("pomodoro_start", { work: 25, rest: 5, rounds: 4 }))), "focus tomato work"],
      ...MAC_ACTIONS.map(([id, label, kw]) => ["wrench", label, "", () => runMac(id, label), kw]),
      ["music", "Play or pause music", "", () => mediaCmd("playpause"), "spotify song track"],
      ["music", "Next track", "", () => mediaCmd("next"), "spotify music song skip"],
      ["music", "Previous track", "", () => mediaCmd("previous"), "spotify music song back"],
      ["archive", "Export data usage (CSV)", "", async () => { const r = await exportUsage(); toast(ok(r) ? "Saved to Downloads" : errText(r, "export the file"), !ok(r)); }, "download history spreadsheet"],
      ["archive", "Export a snapshot (JSON)", "", async () => { const r = await exportSnapshot(); toast(ok(r) ? "Saved to Downloads" : errText(r, "export the file"), !ok(r)); }, "download"],
      ["keyboard", "Keyboard shortcuts", "?", () => cheats(), "help keys hotkeys cheat sheet"],
      ...(THEMES.map((t) => ["palette", "Theme: " + t.name, pref("theme", "system") === t.id ? "✓" : "", () => { pickTheme(t.id); if (t.id === "string-lights") setPref("lights", "on"); applyTheme(); toast("Theme: " + t.name); }, "appearance colour color look"])),
        ["gift", pref("lights", "") === "on" ? "Christmas lights: on" : "Christmas lights: off", "", () => { const on = pref("lights", "") !== "on"; setPref("lights", on ? "on" : ""); applyTheme(); toast(on ? "Christmas lights on" : "Christmas lights off"); }, "twinkle festive holiday xmas string lights"],
        ["snow", pref("snow", "") === "on" ? "Snow: on" : "Snow: off", "", () => { const on = pref("snow", "") !== "on"; setPref("snow", on ? "on" : ""); applyTheme(); toast(on ? "Snow on" : "Snow off"); }, "snowfall flakes winter festive holiday xmas"],
        ["gift", pref("lights", "") === "on" && pref("snow", "") === "on" ? "Festive mode: off" : "Festive mode: on — snow and Christmas lights", "", () => { const on = !(pref("lights", "") === "on" && pref("snow", "") === "on"); setPref("lights", on ? "on" : ""); setPref("snow", on ? "on" : ""); applyTheme(); toast(on ? "Festive mode on — snow and Christmas lights" : "Festive mode off"); }, "christmas xmas festive holiday snow lights winter"],
      ["info", "Show the welcome guide", "", () => call("open_welcome").then(failToast), "welcome guide intro setup first run help"],
      sec("appearance", "Appearance", "palette"), sec("keys", "Shortcuts", "keyboard"),
      sec("general", "General", "sliders"), sec("dashboard", "Dashboard", "gauge"), sec("menubar", "Menu bar", "menubar"),
      sec("awake", "Keep awake", "power"), sec("battery", "Battery", "batt"), sec("hide", "Hide icons", "eyeoff"), sec("alerts", "Alerts", "bell"),
      sec("ping", "Network", "activity"), sec("lid", "Lid action", "laptop"), sec("powerbank", "Power bank", "batt"), sec("schedule", "Scheduled power", "clock"), sec("about", "About", "info"),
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
    const box = tpl(`<div class="cmdk" role="dialog" aria-modal="true" aria-label="Commands"><div class="cmdk-p"><div class="cmdk-q">${icon("search")}<input type="text" role="combobox" aria-expanded="true" aria-controls="cmdk-list" aria-autocomplete="list" placeholder="Search commands" aria-label="Search commands" spellcheck="false"><kbd>esc</kbd></div><div class="cmdk-l" id="cmdk-list" role="listbox" aria-label="Matching commands"></div><div id="cmdk-count" role="status" aria-live="polite" style="position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)"></div></div></div>`);
    // Most used first; a search also matches keywords and aliases, and use breaks ties.
    const freq = cmdFreq(), mac = !portable();
    let all = COMMANDS(keys).filter((c) => mac || !MAC_ACTIONS.some(([, label]) => label === c[1]) && !/^(Hide menu bar|Reveal hidden|Show every icon|Run a speed test|Flush the DNS|Open Activity Monitor|Play or pause|Next track|Previous track|Settings › (Lid action|Hide icons|Plugins))/.test(c[1])).map((c, i) => [c, i]).sort((a, b) => (freq[b[0][1]] || 0) - (freq[a[0][1]] || 0) || a[1] - b[1]).map(([c]) => c);
    const q = $("input", box), list = $(".cmdk-l", box);
    let shown = all, sel = 0;
    const score = (t, c) => {
      const hay = c[1] + " " + (c[4] || ""), alt = ALIAS[t], words = queryWords(t);
      // A known alias first, then the words of the label, a Settings section about it, letters in the label, keywords; null: no match.
      const s = [[fuzzy(t, c[1]), 0], [fuzzy(t, hay), 30], [alt ? fuzzy(alt, hay) : -1, -100], [wordsHit(words, c[1]) ? 0 : -1, -30], [c[5] && topicHit(words, c[5], c[1]) ? 0 : -1, -20]].filter(([v]) => v >= 0).map(([v, n]) => v + n);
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
      clearTimeout(countT);
      if (keep) count.textContent = (pins.includes(keep) ? "Pinned " : "Unpinned ") + keep;
      else countT = setTimeout(() => { count.textContent = shown.length ? `${shown.length} command${shown.length === 1 ? "" : "s"}` : "No matching commands"; }, 300);
      sel = Math.min(sel, Math.max(0, shown.length - 1));
      // Toggling a pin reorders the list (or changes a search score): keep the highlight on the command.
      if (keep) { const k = shown.findIndex((c) => c[1] === keep); if (k >= 0) sel = k; }
      list.replaceChildren(...(shown.length ? shown.map(([ico, label, hint], i) => {
        const b = tpl(`<button class="cmdk-i${i === sel ? " on" : ""}" role="option" id="cmdk-o${i}" aria-selected="${i === sel}"><span class="ib">${icon(ico)}</span><span class="grow"></span>${hint ? `<kbd>${keyHint(hint)}</kbd>` : ""}</button>`);
        $(".grow", b).textContent = label; b.addEventListener("click", () => run(i)); b.addEventListener("pointermove", () => { if (sel !== i) { sel = i; mark(); } });
        const pinned = pins.includes(label), pin = el("button", "cmdk-pin", pinned ? "★" : "☆");
        pin.type = "button"; pin.tabIndex = -1; pin.setAttribute("aria-label", (pinned ? "Unpin " : "Pin ") + label);
        pin.setAttribute("aria-keyshortcuts", "Shift+Enter"); pin.title = (pinned ? "Unpin this command" : "Pin this command to the top") + " (" + keyHint("⇧Enter") + ")";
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
      sheets.delete(close);
      box.classList.add("out"); box.removeAttribute("aria-modal"); q.blur(); q.disabled = true; // while it fades it must not take or block the next keys
      setTimeout(() => {
        box.remove();
        if (shouldRestoreFocus) focusLauncher();
      }, 160);
    };
    const run = (i) => { const c = shown[i]; if (!c) return; close(false); focusLauncher(); cmdUsed(c[1]); c[3](); };
    q.addEventListener("input", () => { sel = 0; draw(); });
    q.addEventListener("keydown", (e) => {
      if (e.isComposing) return; // Return and the arrows belong to the input method
      if (e.key === "Tab") { e.preventDefault(); q.focus(); }
      else if (["ArrowDown", "ArrowUp"].includes(e.key)) { e.preventDefault(); sel = (sel + (e.key === "ArrowDown" ? 1 : shown.length - 1)) % Math.max(1, shown.length); mark(); }
      else if (e.key === "Enter" && e.shiftKey) {
        e.preventDefault();
        if (!e.repeat) list.children[sel]?.querySelector(".cmdk-pin")?.click();
      }
      else if (e.key === "Enter") { e.preventDefault(); run(sel); }
      else if (e.key === "Escape" || (cmdKey(e) && e.key.toLowerCase() === "k")) { e.preventDefault(); e.stopPropagation(); close(); }
    });
    box.addEventListener("pointerdown", (e) => { if (e.target === box) close(); });
    box.addEventListener("mousedown", (e) => { if (e.target !== q) e.preventDefault(); }); // the field keeps the focus
    draw(); app.append(box); sheets.add(close); q.focus();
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
  const SHORTCUTS = [["⌘1 – ⌘4", "Dashboard tabs"], ["⌘K", "Command palette"], ["⌘P", "Keep the dashboard open"], ["⌘⇧C", "Copy the snapshot as JSON"], ["⌘⇧R", "Copy the health report as Markdown"], ["⌘,", "Settings"], ["?", "This list"],
    ["esc  ⌘W", "Close"], ["⇧Enter", "Pin or unpin a command", "Command palette"], ["/", "Filter processes", "Processes tab"], ["j  k", "Move through lists", "Processes and Network tabs"], ["⌘F", "Search settings", "Settings window"]];
  console.assert(new Set(SHORTCUTS.map(([k]) => k)).size === SHORTCUTS.length, "duplicate shortcut keys");
  /** The keyboard shortcut cheat sheet (? in the dashboard). */
  async function cheats() {
    const app = $(".app"); if (!app || $(".cmdk:not(.out)", app)) return; // the palette that opened this is still fading
    const previous = document.activeElement;
    const box = tpl(`<div class="cmdk" role="dialog" aria-modal="true" aria-label="Keyboard shortcuts" tabindex="-1"><div class="cmdk-p"><div class="cmdk-q"><b class="grow">Keyboard shortcuts</b><kbd>esc</kbd></div><div class="cmdk-l"></div></div></div>`);
    const grid = el("div", "keys"), add = (k, what) => grid.append(el("kbd", "", keyHint(k)), el("span", "", what));
    SHORTCUTS.forEach(([k, w, scope]) => add(k, scope ? `${w} (${scope})` : w));
    $(".cmdk-l", box).append(grid);
    const close = () => {
      sheets.delete(close);
      box.classList.add("out"); box.removeAttribute("aria-modal");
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
    app.append(box); sheets.add(close);
    box.focus();
    const [s, defs] = await Promise.all([call("settings_get"), call("hotkeys_default")]);
    if (!ok(defs)) return;
    const head = el("div", "sub", "Anywhere on the Mac (change them in Settings › Shortcuts)"); head.style.cssText = "grid-column:1/-1;margin-top:8px";
    grid.append(head);
    usableKeys(defs).forEach((h) => add(accelText(ok(s) && s.hotkeys && h.id in s.hotkeys ? s.hotkeys[h.id] : h.default), h.what));
  }

  // A switch is a dissolve: the new page is there at once, and the one you leave fades off the top of it.
  // Only the opacity of a layer that is already painted changes, so the display animates it at its full
  // rate and nothing slides, blinks or waits for the new page. Starting one ends the one before, so fast
  // clicks never queue.
  const FADE_MS = { snappy: 130, expressive: 220 };
  let endFade = null;
  /** Fades `old` out, away from clicks, focus and VoiceOver from the start, then calls `done`. */
  function dissolve(old, done) {
    endFade?.();
    const m = document.documentElement.dataset.motion;
    if (m === "off" || matchMedia("(prefers-reduced-motion: reduce)").matches) { done(); return; }
    old.classList.add("out"); old.inert = true; old.setAttribute("aria-hidden", "true"); // both: inert needs Safari 15.5
    // fill: it stays at 0 until the clean-up below, which can come a little after the last frame.
    const a = old.animate([{ opacity: 1 }, { opacity: 0 }], { duration: FADE_MS[m] || FADE_MS.snappy, easing: "cubic-bezier(.3, 0, .6, 1)", fill: "forwards" });
    const end = () => { if (endFade !== end) return; endFade = null; old.classList.remove("out"); old.inert = false; old.removeAttribute("aria-hidden"); a.cancel(); done(); };
    endFade = end; a.onfinish = end;
  }
  /**
   * Cards of a wide dashboard, in columns without holes: a plain grid starts every row below the tallest card of the last one.
   * Here a card takes as many 2 px rows as it is high, in the column that is shortest when the page opens. It keeps that column,
   * so a result that arrives moves only the cards below it.
   */
  let packIds = 0;
  function pack(box, items) {
    const all = items(), cards = all.filter((n) => n.getClientRects().length), look = getComputedStyle(box);
    const cols = look.display === "grid" && cards.length ? look.gridTemplateColumns.split(" ").filter((w) => parseFloat(w) > 0).length : 1;
    const wide = (n) => !n.classList.contains("card"); // a heading or a banner goes across
    const on = cols > 1 && cards.filter((n) => !wide(n)).length > cols, key = on ? cols + ":" + cards.map((n) => (n.packId ||= ++packIds)).join() : "";
    const tall = on ? cards.map((n) => { const m = wide(n) ? getComputedStyle(n) : null; return n.offsetHeight + (m ? parseFloat(m.marginTop) + parseFloat(m.marginBottom) : 0); }) : [];
    const keep = box.packKey === key, ends = Array(cols).fill(0);
    box.packKey = key;
    box.classList.toggle("packed", on);
    if (!keep) for (const n of all) n.style.gridRow = n.style.gridColumn = "";
    if (!on) return;
    cards.forEach((n, i) => {
      const rows = Math.ceil((tall[i] + 12) / 2); // 12: the gap below
      if (wide(n)) ends.fill(Math.max(...ends) + rows);
      else {
        const col = keep ? n.packCol : ends.indexOf(Math.min(...ends));
        ends[col] += rows; n.packCol = col; n.style.gridColumn = String(col + 1);
      }
      n.style.gridRow = `span ${rows}`;
    });
  }
  /** Keeps `box` packed: cards come and go, and change height when results arrive. `inner` holds more of its cards. */
  function keepPacked(box, inner) {
    if (!window.ResizeObserver) return;
    const items = () => [...box.children].flatMap((n) => (n === inner ? [...n.children] : [n]));
    const seen = new WeakSet(), sizes = new ResizeObserver(() => pack(box, items));
    const watch = () => { for (const n of items()) if (!seen.has(n)) { seen.add(n); sizes.observe(n); } };
    const added = new MutationObserver(watch); added.observe(box, { childList: true });
    if (inner) added.observe(inner, { childList: true });
    watch();
  }

  function selectTab(t, instant) {
    if (t === "dvr" || t === "plugins") { call("open_settings", { section: t }); return; } // moved into Settings
    const old = $("#p-" + tab), pane = $("#p-" + t), main = pane.parentElement, y = main.scrollTop;
    tab = t;
    if (t === "tools" && tools.loadApps) { tools.loadApps(); tools.macRefresh(); tools.npRefresh(); tools.visit(); loadMode(); loadAgentAudit(); tools.refreshNotes?.(); }
    const i = TABS.indexOf(t);
    $$("#tabs button").forEach((b) => { const on = b.dataset.t === t; b.classList.toggle("on", on); b.setAttribute("aria-selected", String(on)); b.tabIndex = on ? 0 : -1; });
    const thumb = $("#tabs .thumb");
    if (instant) thumb.style.transition = "none";
    thumb.style.transform = `translateX(${i * 100}%)`;
    if (instant) requestAnimationFrame(() => (thumb.style.transition = ""));
    // Not for the very first show, which must never wait for an animation.
    if (!instant && old !== pane) dissolve(old, () => (old.style.transform = ""));
    $$(".pane").forEach((p) => p.classList.toggle("on", p === pane));
    main.classList.toggle("ov-on", pane.id === "p-ov");
    clearInterval(procTimer);
    if (t === "proc") { if (!procSnapshot) renderProcs({ cpu: [], mem: [], disk: [] }); pollProcs(); procTimer = setInterval(pollProcs, 2000); } else call("procs_stop");
    if (t === "net") { tools.netOpen(); if (!netInit && !portable()) { netInit = true; loadDns(); } }
    if (lastDash) render(lastDash);
    // In a wide window the Overview scrolls with `main`, so `main` moves when that tab comes or goes: the page that fades does not.
    const moved = main.scrollTop - y; if (moved && old.classList.contains("out")) old.style.transform = `translateY(${moved}px)`;
  }

  // ---- Overview (built once, updated in place so rings and bars animate)
  function buildOverview() {
    const p = $("#p-ov");

    ov.cpu = tpl(`<section class="card"><div class="ch">${badge("cpu")}<div class="ct">CPU</div><div class="grow"></div><div class="cv mut" data-r="cores">—</div></div>
      <div class="hero"><div data-r="ring"></div><div><div class="sub" data-r="split">—</div><div data-r="sw"></div>
        <div class="stats3"><div><small>Load</small><b data-r="load">—</b></div><div><small>Temp</small><b data-r="temp">—</b></div><div><small>Uptime</small><b data-r="up">—</b></div></div></div></div>
      <div class="coreswrap" data-r="coreswrap"></div></section>`);
    ov.cpu.r = refs(ov.cpu); ov.cpu.ring = ringEl(); ov.cpu.r.ring.replaceWith(ov.cpu.ring);
    ov.cpu.spark = sparkEl(); ov.cpu.r.sw.replaceWith(ov.cpu.spark);

    ov.mem = tpl(`<section class="card"><div class="ch">${badge("mem")}<div class="ct">Memory</div><div class="grow"></div><div class="cv mut" data-r="tot">—</div></div>
      <div class="hero"><div data-r="ring"></div><div><div class="sub" data-r="line">—</div><div class="stack" data-r="stack"></div><div class="legend" data-r="legend"></div></div></div>
      <div class="row small" style="margin-top:9px"><span class="mut" data-r="swap">—</span><span data-r="chip"></span></div><div data-r="sw" style="margin-top:6px"></div></section>`);
    ov.mem.r = refs(ov.mem); ov.mem.ring = ringEl(); ov.mem.r.ring.replaceWith(ov.mem.ring);
    ov.mem.spark = sparkEl(); ov.mem.r.sw.replaceWith(ov.mem.spark);

    ov.net = tpl(`<section class="card"><div class="ch">${badge("net")}<div class="ct">Network</div><div class="grow"></div><div class="cv mut small" data-r="if">—</div></div>
      <div class="pair"><div><div class="lbl">↓ Download</div><div class="big" data-r="down">—</div><div data-r="sd"></div></div><div><div class="lbl">↑ Upload</div><div class="big" data-r="up">—</div><div data-r="su"></div></div></div>
      <div data-r="kv"></div></section>`);
    ov.net.r = refs(ov.net); ov.net.sd = sparkEl(); ov.net.su = sparkEl("--gray");
    ov.net.r.sd.replaceWith(ov.net.sd); ov.net.r.su.replaceWith(ov.net.su);

    // VPN rides next to the network card: the state, the tunnel and the exit location.
    ov.vpn = bodyCard("VPN", "globe", "");
    ov.vpn.dataset.m = "vpn"; ov.vpn.dataset.orderId = "vpn"; ov.vpn.tabIndex = 0; ov.vpn.setAttribute("aria-labelledby", ov.vpn._ctId);
    { const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", ov.vpn)?.append(grip); }

    ov.wifi = card("Wi-Fi", "wifi", ""); ov.wifi.hidden = true;
    {
      const w = ov.wifi, sw = checkbox("sw sm"); sw.title = "Turn Wi-Fi on or off"; sw.setAttribute("aria-label", "Wi-Fi");
      sw.addEventListener("change", async () => {
        const on = sw.checked; sw.disabled = true; const r = await call("wifi_power", { on }); sw.disabled = false;
        if (r != null && !ok(r)) { sw.checked = !on; toast(errText(r), true); } else toast(on ? "Wi-Fi on" : "Wi-Fi off");
      });
      w.cv.replaceWith(sw); w.sw = sw;
      w.body = tpl(`<div><div class="wf"><span class="signal lg" data-r="sig"><i></i><i></i><i></i><i></i></span><div class="wfn"><b data-r="name"></b><small data-r="meta"></small></div><span data-r="q"></span></div><div data-r="kv"></div></div>`);
      w.r = refs(w.body); w.append(w.body);
      // Wi-Fi off for a while; it comes back on by itself (the backend keeps the timer).
      const wOff = el("div", "pill"), wLeft = el("div", "sub"); let backAt = 0;
      const offFor = (m) => async () => {
        const r = await call("wifi_power", { on: false, minutes: m });
        if (!done(r)) { toast(errText(r), true); return; }
        sw.checked = false; backAt = 0; w.drawBack(false); toast(`Wi-Fi off for ${m} min`);
      };
      // The tray holds the timer, so a reopened dashboard shows it too, and why switching on failed.
      w.drawBack = async (on) => {
        if (on) { backAt = 0; set(wLeft, ""); return; }
        if (Date.now() - backAt < 5000) return;
        backAt = Date.now();
        const t = await call("wifi_timer"); if (!done(t)) return;
        set(wLeft, !t ? "" : t.error ? "Could not switch back on: " + t.error : t.left > 0 ? `Back on in ${Math.ceil(t.left / 60)} min` : "Switching back on…");
      };
      w.sws = [sw, wOff];
      wOff.append(el("span", "sub", "Off for"), btn("30 min", offFor(30), "mini"), btn("1 h", offFor(60), "mini"), wLeft);
      w.append(wOff, scanPanel());
    }
    ov.disk = card("Disk", "disk", ""); ov.disk.vols = el("div"); ov.disk.extra = el("div"); ov.disk.append(ov.disk.vols, ov.disk.extra);
    ov.batt = bodyCard("Battery", "batt", "");
    ov.gpu = card("GPU", "gpu", ""); ov.gpu.hidden = true; ov.gpu.spark = sparkEl(); ov.gpu.extra = el("div"); ov.gpu.append(ov.gpu.spark, ov.gpu.extra);
    ov.sens = bodyCard("Sensors", "temp", "");
    ov.pwr = bodyCard("Power & fans", "power", "");
    ov.bt = bodyCard("Bluetooth", "bt", "");
    ov.audio = bodyCard("Audio output", "music", ""); ov.audio.hidden = true;
    ov.clk = bodyCard("Clocks", "clock", "");
    // Personal glanceables (F3/F4/F5): the next meeting, reminders and Focus. Opt-in bar modules;
    // when macOS has not granted access the card says which pane to open instead of guessing a value.
    ov.personal = bodyCard("Calendar & Focus", "clock", "");
    ov.personal.dataset.m = "personal meeting reminders focus"; ov.personal.dataset.orderId = "personal"; ov.personal.tabIndex = 0; ov.personal.setAttribute("aria-labelledby", ov.personal._ctId);
    { const grip = el("span", "drag-grip"); $(".ch", ov.personal)?.append(grip); }
    ov.personal.draw = (p) => {
      const rows = [], m = p && p.meeting, r = p && p.reminders, f = p && p.focus, now = (m && m.now) || Math.floor(Date.now() / 1000);
      if (m && m.enabled) rows.push(["Next meeting", m.next ? `${clean(m.next.title)} · ${m.next.start <= now ? "now" : "in " + hm(Math.round((m.next.start - now) / 60))}` : m.message || "No more events today"]);
      if (r && r.enabled) rows.push(["Reminders", r.access === "granted" ? `${r.overdue || 0} overdue · ${r.due_today || 0} due today` : r.message || "Reminders are unavailable"]);
      if (f && f.enabled) rows.push(["Focus", f.state === "active" ? clean(f.name || "On") + (f.until ? " · until " + new Date(f.until * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : "") : f.message || "No Focus mode is on"]);
      // macOS answers not_granted until it has asked once. The button fires the real permission prompt.
      const asks = [];
      // Once it was refused macOS never asks again: then the button opens the pane that holds the switch.
      for (const [x, kind, name] of [[m, "events", "Calendars"], [r, "reminders", "Reminders"]]) {
        if (x && x.enabled && x.access === "not_granted") asks.push([kind, `Allow ${name} access`]);
        if (x && x.enabled && x.access === "denied") asks.push([kind, `Open ${name} settings`, name.toLowerCase()]);
      }
      hide(ov.personal, !rows.length);
      swap(ov.personal.body, JSON.stringify(rows) + asks.join(), () => [
        listEl(rows),
        ...(asks.length ? [wrapEl("pill", ...asks.map(([kind, label, pane]) => btn(label, async () => { if (pane) { failToast(await call("open_privacy_pane", { pane })); return; } const t = await call("personal_request", { kind }); toast(t === "asked" ? "Answer the macOS prompt" : errText(t), t !== "asked"); }, "mini")))] : []),
      ]);
    };
    // Weather (F1, with air quality), Time Machine (F2) and Countdowns (F12): opt-in bar modules that
    // get a card here, shown only while there is something to say.
    const glanceCard = (title, ico, m, draw) => {
      const c = bodyCard(title, ico, ""); c.dataset.m = m; c.dataset.orderId = m; c.tabIndex = 0; c.setAttribute("aria-labelledby", c._ctId);
      { const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", c)?.append(grip); }
      c.draw = draw; return c;
    };
    ov.weather = glanceCard("Weather", "globe", "weather", drawWeatherCard);
    ov.tm = glanceCard("Time Machine", "archive", "timemachine", drawTmCard);
    ov.countdown = glanceCard("Countdowns", "clock", "countdown", drawCountdownCard);
    // Phone hotspot: only while the Mac's internet goes through one.
    ov.hotspot = glanceCard("Phone hotspot", "hotspot", "hotspot", drawHotspotCard);
    // Battery insights (F15-F19): the charger flow, charge-rate graph, sleep/wake, overnight drain
    // and the aging forecast, in one RPC. Fetched at most every 15 s and only while the card is on.
    ov.battin = glanceCard("Battery insights", "bolt", "battin", drawBattInsightsCard);
    ov.rings = ringsCard(); ov.rings.dataset.m = "rings";
    ov.health = healthCard(); ov.quick = quickCard();
    [["health", ov.health], ["quick", ov.quick]].forEach(([k, c]) => { c.dataset.m = k; c.dataset.orderId = k; c.tabIndex = 0; const g = el("span", "drag-grip"); g.title = "Drag to reorder"; g.setAttribute("aria-hidden", "true"); $(".ch", c).append(g); });
    // Menu bar module ids, so a click on a menu bar item can open its card.
    Object.entries({ cpu: ov.cpu, mem: ov.mem, net: ov.net, wifi: ov.wifi, disk: ov.disk, batt: ov.batt, gpu: ov.gpu, temp: ov.sens, "power fan": ov.pwr, bt: ov.bt, audio: ov.audio, clock: ov.clk }).forEach(([k, c]) => { c.dataset.m = k; c.dataset.orderId = k.split(" ")[0]; c.tabIndex = 0; c.setAttribute("aria-labelledby", c._ctId); const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", c)?.append(grip); });
    ov.rings.dataset.orderId = "rings"; ov.rings.tabIndex = 0; ov.rings.setAttribute("aria-labelledby", ov.rings._ctId); const ringsGrip = el("span", "drag-grip"); ringsGrip.title = "Drag to reorder"; $(".ch", ov.rings).append(ringsGrip);
    // Timeline replay (#288): scrub back over the recorded gauges. The slider is the whole window;
    // dragging it re-reads the sample at that moment. Nothing is recorded or shown until the
    // "Timeline replay" setting is on.
    ov.timeline = (() => {
      const cardEl = card("Timeline", "clock", "");
      cardEl.dataset.m = "timeline"; cardEl.dataset.orderId = "timeline"; cardEl.tabIndex = 0; cardEl.setAttribute("aria-labelledby", cardEl._ctId);
      { const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", cardEl)?.append(grip); }
      const range = el("input"); range.type = "range"; range.min = "0"; range.max = "100"; range.value = "100";
      range.setAttribute("aria-label", "Scrub through recorded history");
      const when = el("div", "sub", "—");
      const readout = el("div");
      let lastAt = 0, lastData = null;
      range.addEventListener("input", paint);          // the slider re-reads the cached samples, no poll
      cardEl.append(range, when, readout);
      cardEl.draw = drawTimeline;
      return cardEl;

      // The scrub readout: the sample nearest the slider position, in the same units the cards use.
      function paint() {
        if (!lastData) return;
        if (!lastData.samples.length) { when.textContent = "No samples recorded in this window yet."; readout.replaceChildren(); return; }
        const s = lastData.samples[Math.round((lastData.samples.length - 1) * (Number(range.value) / 100))];
        when.textContent = new Date(s.ts * 1000).toLocaleString() + (s.marks?.length ? " · " + s.marks.join(", ") : "");
        readout.replaceChildren(kvEl([
          ["CPU", pct(s.cpu)],
          ["Memory", gb(s.mem)],
          ...(s.gpu != null ? [["GPU", pct(s.gpu)]] : []),
          ...(s.temp != null ? [["Temp", tmp(s.temp)]] : []),
          ["Down", rate(s.down)],
          ["Up", rate(s.up)],
          ...(s.battery != null ? [["Battery", pct(s.battery)]] : []),
        ]));
      }

      async function drawTimeline(force) {
        const at = Date.now();
        if (!force && at - lastAt < 10000) return;     // the recorder stores one sample every 10 s
        lastAt = at;
        const to = Math.floor(at / 1000), from = to - 6 * 3600;
        const r = await call("timeline", { from, to });
        if (!ok(r)) { say(when, r); readout.replaceChildren(); return; }
        lastData = r;
        if (!r.enabled) { when.textContent = "Off. Turn on Timeline replay in Settings › System history."; readout.replaceChildren(); return; }
        paint();
      }
    })();
    // Simple (just the numbers) or Detailed (cards with graphs); Customize picks the tiles and cards.
    ov.view = el("div", "viewbar");
    const vbtn = (v, label) => { const b = el("button", "", label); b.dataset.v = v; b.addEventListener("click", () => { setPref("view", v); if (lastDash) render(lastDash); }); return b; };
    ov.vseg = wrapEl("vseg", vbtn("simple", "Simple"), vbtn("detailed", "Detailed"));
    // Customize opens the panel right below the bar: cards, tiles, reset, and how dragging works.
    const cust = el("button", "link", "Customize"); cust.type = "button"; cust.setAttribute("aria-expanded", "false"); cust.setAttribute("aria-controls", "ov-custom");
    ov.view.append(ov.vseg, el("span", "grow"), cust);
    ov.tiles = el("section", "tiles");
    ov.plugins = overviewPluginsCard();
    p.append(ov.view, ov.customPanel = (() => {
      const box = el("section", "ov-custom"); box.id = "ov-custom"; box.hidden = true;
      const head = el("div", "rowhead"), title = el("b", "", "Customize Overview");
      title.id = "ov-custom-title"; box.setAttribute("aria-labelledby", "ov-custom-title");
      const done = el("button", "link", "Done"); done.type = "button"; done.addEventListener("click", () => ov.toggleCustom(false));
      head.append(title, el("span", "grow"), done);
      // A chip row bound to a comma list pref; `hiddenList` is true for "cards", where the pref
      // names the hidden cards rather than the shown ones.
      const rowOf = (label, prefKey, def, items, hiddenList) => {
        const chips = el("div", "mods"), cur = () => pref(prefKey, def).split(",").filter(Boolean);
        const sync = () => { const list = cur(); [...chips.children].forEach((lab, i) => { const cb = lab.querySelector("input"); if (cb) cb.checked = list.includes(items[i][0]) !== hiddenList; }); };
        chips.items = items;
        items.forEach(([id, name]) => chips.append(checkLabel(name, cur().includes(id) !== hiddenList, (on) => {
          const list = cur().filter((x) => x !== id);
          if (on !== hiddenList) list.push(id);
          setPref(prefKey, list.join(",") || ",");
          // Apply at once: the cards/tiles change on screen without waiting for the next tick.
          applyView(); if (lastDash) { if (prefKey === "tiles") updateTiles(lastDash); updateOverview(lastDash); }
          sync();
        })));
        return wrapEl("", el("div", "t", label), chips);
      };
      const tilesRow = rowOf("Numbers (Simple view)", "tiles", TILE_DEFAULT, TILES, false);
      const cardsRow = rowOf("Cards (Simple view shows only Health check and Quick actions)", "cards", CARDS_OFF, CARDS, true);
      const hint = el("div", "hint", "To arrange: drag a card by its header or grip, and drag tiles left, right, up or down. With a grip or a tile focused, the arrow keys move it too. The order is saved on this Mac.");
      const reset = btn("Reset layout", () => {
        setPref("card-order", ""); setPref("tile-order", "");
        if (p._reorderApply) p._reorderApply();
        if (ov.tiles._reorderApply) ov.tiles._reorderApply();
        if (lastDash) { updateTiles(lastDash); }
        toast("Layout reset");
      }, "mini");
      // Layout presets: name the current arrangement (view, tiles, cards and both orders) and bring it back.
      const presetBox = el("div", "ov-presets"), pIn = el("input"), pChips = el("div", "pill");
      pIn.type = "text"; pIn.placeholder = "Preset name (Travel, Desk…)"; pIn.maxLength = 24; pIn.setAttribute("aria-label", "Layout preset name");
      const drawPresets = () => {
        const all = readLayouts(), names = Object.keys(all);
        pChips.replaceChildren(...(names.length ? names.map((nm) => {
          const del = btn("×", () => { const cur = readLayouts(); delete cur[nm]; writeLayouts(cur); drawPresets(); toast(`Layout “${nm}” removed`); }, "mini danger");
          del.setAttribute("aria-label", "Remove preset " + nm);
          const w = el("span", "ov-preset");
          w.append(btn(nm, () => { applyLayout(all[nm]); toast(`Layout “${nm}” applied`); }, "mini"), del);
          return w;
        }) : [el("span", "mut small", "No presets yet — arrange the Overview, name it and save.")]));
      };
      const savePreset = btn("Save layout", () => {
        const nm = pIn.value.trim(); if (!nm) { toast("Name the layout first"); pIn.focus(); return; }
        const all = readLayouts(); all[nm] = currentLayout(); writeLayouts(all); pIn.value = ""; drawPresets(); toast(`Layout “${nm}” saved`);
      }, "mini");
      drawPresets();
      presetBox.append(el("div", "t", "Layout presets"), wrapEl("pill", pIn, savePreset), pChips);
      box.append(head, tilesRow, cardsRow, hint, wrapEl("pill", reset, btn("Open Dashboard settings", () => call("open_settings", { section: "dashboard" }), "link")), presetBox);
      return box;
    })(), ov.health, ov.tiles, ov.quick, ov.rings, ov.timeline, ov.cpu, ov.mem, ov.net, ov.vpn, ov.wifi, ov.disk, ov.batt, ov.battin, ov.gpu, ov.sens, ov.pwr, ov.bt, ov.audio, ov.clk, ov.weather, ov.tm, ov.countdown, ov.hotspot, ov.personal, ov.plugins);
    {
      // Open/close the Customize panel; its chips are rebuilt from the stored list when it opens,
      // so a change made in Settings while it was closed shows up ticked.
      const panel = ov.customPanel, chips = () => panel.querySelectorAll(".mods");
      const rebuild = () => {
        const defs = [[TILE_DEFAULT, "tiles", false], [CARDS_OFF, "cards", true]];
        chips().forEach((box, n) => {
          const list = pref(defs[n][1], defs[n][0]).split(",").filter(Boolean);
          [...box.children].forEach((lab, i) => { const cb = lab.querySelector("input"); lab.hidden = !readable(box.items[i]); if (cb) cb.checked = list.includes(box.items[i][0]) !== defs[n][2]; });
        });
      };
      ov.customRebuild = rebuild;
      ov.toggleCustom = (open) => {
        panel.hidden = open == null ? !panel.hidden : !open;
        const shown = !panel.hidden;
        cust.setAttribute("aria-expanded", String(shown));
        if (shown) rebuild();
      };
      cust.addEventListener("click", () => ov.toggleCustom());
    }
    // More-stats pop-out: a tile click or a double-click on a card header opens it over the
    // Overview with an animation. Escape, the backdrop or Close puts it away.
    {
      const pop = el("div", "ov-pop"); pop.hidden = true;
      const panel = el("div", "ov-pop-p");
      panel.setAttribute("role", "dialog"); panel.setAttribute("aria-modal", "true"); panel.setAttribute("aria-labelledby", "ov-pop-t");
      const head = el("div", "rowhead"), hTitle = el("b", "", "");
      hTitle.id = "ov-pop-t";
      const closeBtn = el("button", "link", "Close"); closeBtn.type = "button"; closeBtn.setAttribute("aria-label", "Close details");
      head.append(hTitle, el("span", "grow"), closeBtn);
      const bigEl = el("div", "ov-pop-big"), subEl = el("div", "sub"), bodyEl = el("div");
      panel.append(head, bigEl, subEl, bodyEl); pop.append(panel); $(".app").append(pop);
      let prevFocus = null, cur = "";
      const LOAD = { bt: () => freshBt(), audio: () => freshAudio(), countdown: () => loadCountdowns(), battin: () => loadBattInsights(false), plugins: () => pluginList() }; // each keeps its own pace
      const draw = () => {
        LOAD[cur]?.(); panel.dataset.of = cur;
        const st = popStats(cur), extra = st.extra.slice(0, 12), vals = [...st.rows, ...extra].map((r) => String(r[1]));
        set(hTitle, st.title); set(bigEl, st.big); set(subEl, st.sub); hide(subEl, !st.sub);
        // Rebuilt only when other figures appear; a new reading is written into its place.
        const key = JSON.stringify([cur, st.rows.map((r) => r[0]), extra.map((r) => r[0])]);
        swap(bodyEl, key, () => [
          ...(st.rows.length ? [kvEl(st.rows)] : []),
          ...(extra.length ? [el("div", "sub pop-more", "Details"), listEl(extra)] : []),
          ...(vals.length ? [] : [el("div", "sub", "No further readings for this module right now.")]),
        ]);
        if (bodyEl.dataset.k === key) $$(".kv > :nth-child(even), .li > :last-child", bodyEl).forEach((n, i) => set(n, vals[i]));
      };
      const close = (restore = true) => {
        sheets.delete(close);
        if (pop.hidden) return;
        pop.hidden = true; pop.classList.remove("in");
        if (restore && prevFocus && prevFocus.isConnected) { try { prevFocus.focus({ preventScroll: true }); } catch (_) { /* gone */ } }
      };
      const open = (key) => {
        if (!key) return;
        if (pop.hidden) prevFocus = document.activeElement;
        cur = key; draw(); sheets.add(close);
        pop.hidden = false; pop.classList.remove("in"); void pop.offsetWidth; pop.classList.add("in");
        panel.scrollTop = 0; closeBtn.focus({ preventScroll: true });
      };
      ov.popDraw = () => { if (!pop.hidden) draw(); };
      ov.popOut = open; ov.popClose = close; ov.popIsOpen = () => !pop.hidden;
      closeBtn.addEventListener("click", () => close());
      pop.addEventListener("pointerdown", (e) => { if (e.target === pop) close(); });
      pop.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); } });
      // Tab stays inside the dialog while it is open.
      pop.addEventListener("keydown", (e) => {
        if (e.key !== "Tab") return;
        const f = $$("button, a[href], input, select, [tabindex='0']", panel).filter((n) => !n.disabled && n.offsetParent !== null);
        if (!f.length) return; const i = f.indexOf(document.activeElement);
        e.preventDefault(); f[(i + (e.shiftKey ? f.length - 1 : 1)) % f.length].focus();
      });
      // Double-click a card's header (not a button in it, and not at the end of a drag).
      p.addEventListener("dblclick", (e) => {
        if (e.target.closest("button, a, input, select, [role=button]")) return;
        const card = e.target.closest(".card[data-order-id]"); if (!card || !e.target.closest(".ch")) return;
        e.preventDefault(); open((card.dataset.orderId || card.dataset.m || "").split(" ")[0]);
      });
    }
    setupDragOrder(p, ".card[data-order-id]", "card-order");
  }

  /** The names of the two core groups, the faster one first: macOS's own, as they differ by chip. */
  const coreNames = (s) => s.core_names || ["Performance", "Efficiency"];

  /** More stats for one Overview module. A tile click or a double-click on a card header opens the
   *  pop-out with this: every figure the dashboard has for that module, in one place. */
  function popStats(key) {
    const d = lastDash || {}, s = d.snap || {}, T = s.temps || [], X = s.sensors || {}, rows = [], extra = [];
    const fixed = (v, n) => (v == null || !isFinite(v) ? "—" : Number(v).toFixed(n == null ? 1 : n));
    const joined = (a, f) => (a || []).map(f).join(" · ") || "—";
    let title = "Details", big = "—", sub = "";
    const set = (t, b, sb) => { title = t; big = b == null ? "—" : String(b); sub = sb || ""; };
    const kv = (n) => rows.push([n[0], n[1]]);
    switch (key) {
      case "cpu": case "load": {
        set("CPU", pct(s.cpu), `Load ${joined(s.load, (x) => Number(x).toFixed(2))}`);
        kv(["User", pct(s.cpu_user)]); kv(["System", pct(s.cpu_system)]); kv(["Idle", pct(s.cpu_idle)]);
        kv(["Load 1 / 5 / 15 min", joined(s.load, (x) => Number(x).toFixed(2))]);
        kv(["Cores", s.cores ? `${s.cores.length}${s.pcores && s.ecores ? ` (${s.pcores} ${coreNames(s)[0].toLowerCase()}, ${s.ecores} ${coreNames(s)[1].toLowerCase()})` : ""}` : "—"]);
        kv(["CPU temperature", s.cpu_temp != null ? tmp(s.cpu_temp) : "—"]); kv(["Uptime", s.uptime ? uptime(s.uptime) : "—"]);
        break;
      }
      case "rings": {
        set("At a glance", pct(s.cpu), "CPU, memory, disk and battery");
        RINGS.forEach(([k, label, , f]) => { const v = f(s); kv([k === "batt" && !s.battery ? "GPU" : label, v == null ? "—" : pct(v)]); });
        break;
      }
      case "mem": {
        set("Memory", pct((100 * (s.mem_used || 0)) / Math.max(1, s.mem_total || 1)), `${gbn(s.mem_used || 0)} of ${gbn(s.mem_total || 0)} GB used`);
        kv(["Used", gbn(s.mem_used || 0) + " GB"]); kv(["App memory", gbn(s.mem_app || 0) + " GB"]);
        if (s.mem_wired) { kv(["Wired", gbn(s.mem_wired) + " GB"]); kv(["Compressed", gbn(s.mem_compressed || 0) + " GB"]); } // macOS only
        kv(["Cached files", gbn(s.mem_cached || 0) + " GB"]); kv(["Free", gbn(s.mem_free || 0) + " GB"]);
        kv(["Swap", `${size(s.swap_used || 0)} of ${size(s.swap_total || 0)}`]); kv(["Pressure", ["—", "Normal", "Rising", "Critical"][s.mem_pressure || 0] || "—"]);
        break;
      }
      case "gpu": {
        set(s.gpu_name || "GPU", s.gpu == null ? "—" : pct(s.gpu), s.gpu == null ? "No GPU readings on this Mac" : "Current utilisation");
        kv(["GPU", s.gpu_name || "—"]); kv(["Temperature", s.gpu_temp != null ? tmp(s.gpu_temp) : "not reported"]);
        kv(["Peak in view", s.gpu_hist && s.gpu_hist.length ? pct(Math.max(...s.gpu_hist)) : "—"]);
        kv(["Average in view", s.gpu_hist && s.gpu_hist.length ? pct(s.gpu_hist.reduce((a, b) => a + b, 0) / s.gpu_hist.length) : "—"]);
        break;
      }
      case "disk": case "diskio": {
        const used = (100 * (s.disk_used || 0)) / Math.max(1, s.disk_total || 1);
        set("Disk", pct(used), `${gbn(Math.max(0, (s.disk_total || 0) - (s.disk_used || 0)))} GB free`);
        kv(["Used", gbn(s.disk_used || 0) + " GB"]); kv(["Free", gbn(Math.max(0, (s.disk_total || 0) - (s.disk_used || 0))) + " GB"]); kv(["Total", gbn(s.disk_total || 0) + " GB"]);
        kv(["Read now", rate(s.disk_read || 0) + "/s"]); kv(["Write now", rate(s.disk_write || 0) + "/s"]);
        (s.disks || []).forEach((v) => extra.push([v.name || v.mount || "Volume", `${pct((100 * (v.used || 0)) / Math.max(1, v.total || 1))} · ${gbn(Math.max(0, (v.total || 0) - (v.used || 0)))} GB free`]));
        break;
      }
      case "batt": case "power": {
        const b = s.battery;
        if (key === "power") {
          set("Power & fans", X.system_w != null ? Math.round(X.system_w) + " W" : "—", "Whole Mac");
          (X.fans || []).forEach((f, i) => kv([`Fan ${(X.fans || []).length > 1 ? i + 1 : ""}`.trim(), f.rpm > 0 ? `${Math.round(f.rpm)} rpm` : `off (${Math.round(f.min)}–${Math.round(f.max)} rpm)`]));
          (X.cpu_mhz || []).forEach(([n, v]) => kv([n, v >= 1000 ? (v / 1000).toFixed(2) + " GHz" : Math.round(v) + " MHz"]));
          if (X.gpu_mhz != null) kv(["GPU clock", X.gpu_mhz >= 1000 ? (X.gpu_mhz / 1000).toFixed(2) + " GHz" : Math.round(X.gpu_mhz) + " MHz"]);
          (X.power || []).forEach(([n, v]) => kv([n, fixed(v, 1) + " W"])); (X.voltage || []).forEach(([n, v]) => kv([n + " voltage", fixed(v, 2) + " V"])); (X.current || []).forEach(([n, v]) => kv([n + " current", fixed(v, 2) + " A"]));
          if (!rows.length) kv(["Sensors", "No power or fan sensors reported"]);
          break;
        }
        if (!b) { set("Battery", "—", "No battery on this Mac"); break; }
        const st = b.charging ? "Charging" : b.full ? "Fully charged" : b.on_ac ? "On adapter" : "On battery";
        set("Battery", pct(b.percent), st);
        kv(["State", st]); if (b.health != null) kv(["Health", fixed(b.health, 1) + " %"]); if (b.cycles != null) kv(["Cycles", String(b.cycles)]);
        if (b.temp_c != null) kv(["Temperature", tmp(b.temp_c)]); if (b.adapter_watts != null) kv(["Adapter", b.adapter_watts + " W"]);
        if (b.watts != null) kv([b.charging ? "Into the pack" : "Out of the pack", fixed(b.watts, 1) + " W"]);
        if (b.minutes != null && !b.full) kv([b.charging ? "Time to full" : "Time left", hm(b.minutes)]);
        if (s.thermal != null) kv(["Low Power Mode", s.low_power ? "On" : "Off"]);
        break;
      }
      case "ping": {
        const ts = (d.ping && d.ping.targets) || [], t = bestTarget(ts);
        set("Ping", t ? ms(t.last) : "—", t ? `${t.host} · ${fixed(t.loss, t.loss < 1 && t.loss > 0 ? 1 : 0)}% loss` : "No ping targets answered");
        ts.forEach((x) => extra.push([x.host || "target", x.last == null ? `no reply · ${fixed(x.loss, 0)}% loss` : `${ms(x.last)} · avg ${ms(x.avg)} · min ${ms(x.min)} · max ${ms(x.max)} · jitter ${ms(x.jitter)} · loss ${fixed(x.loss, 1)}%`.replace(/ /g, "\u00a0").replace(/·\u00a0/g, "· ")])); // the line breaks only after a "·"
        break;
      }
      case "net": {
        set("Network", `↓ ${rate(s.net_down || 0)}/s`, `↑ ${rate(s.net_up || 0)}/s · Today ↓ ${size(s.today_down || 0)} · ↑ ${size(s.today_up || 0)}`);
        kv(["Download now", rate(s.net_down || 0) + "/s"]); kv(["Upload now", rate(s.net_up || 0) + "/s"]);
        kv(["Today", `↓ ${size(s.today_down || 0)} · ↑ ${size(s.today_up || 0)}`]); kv(["This session", `↓ ${size(s.session_down || 0)} · ↑ ${size(s.session_up || 0)}`]);
        (s.apps_today || []).forEach((a) => extra.push([String(a[0]), `↓ ${size(a[1] || 0)} · ↑ ${size(a[2] || 0)}`]));
        break;
      }
      case "down": case "up": {
        const isDown = key === "down";
        set(isDown ? "Download" : "Upload", rate(isDown ? s.net_down || 0 : s.net_up || 0) + "/s", `Today ${size(isDown ? s.today_down || 0 : s.today_up || 0)}`);
        kv(["Now", rate(isDown ? s.net_down || 0 : s.net_up || 0) + "/s"]); kv(["Today", size(isDown ? s.today_down || 0 : s.today_up || 0)]); kv(["This session", size(isDown ? s.session_down || 0 : s.session_up || 0)]);
        kv(["Today download", size(s.today_down || 0)]); kv(["Today upload", size(s.today_up || 0)]);
        (s.apps_today || []).forEach((a) => extra.push([String(a[0]), `↓ ${size(a[1] || 0)} · ↑ ${size(a[2] || 0)}`]));
        break;
      }
      case "fan": {
        const fans = X.fans || [];
        if (!fans.length) { set("Fans", "—", "No fan sensors reported"); break; }
        const rpm = Math.max(...fans.map((f) => f.rpm || 0));
        set("Fans", rpm > 0 ? Math.round(rpm) + " rpm" : "Off", fans.length > 1 ? fans.length + " fans" : "1 fan");
        fans.forEach((f, i) => kv([`Fan ${fans.length > 1 ? i + 1 : ""}`.trim(), f.rpm > 0 ? `${Math.round(f.rpm)} rpm` : `off (${Math.round(f.min)}–${Math.round(f.max)} rpm)`]));
        break;
      }
      case "temp": case "thermal": {
        set("Temperature", s.cpu_temp != null ? tmp(s.cpu_temp) : "—", s.thermal == null ? "" : `Thermal state: ${THERMAL[s.thermal] || "?"}${s.low_power ? " · Low Power Mode" : ""}`);
        kv(["CPU temperature", s.cpu_temp != null ? tmp(s.cpu_temp) : "—"]);
        if (s.thermal != null) { kv(["Thermal state", THERMAL[s.thermal] || "?"]); kv(["Low Power Mode", s.low_power ? "On" : "Off"]); }
        kv(["Sensors", String(T.length)]); T.slice(0, 8).forEach((x) => kv([x.label || "Sensor", tmp(x.c)]));
        break;
      }
      case "wifi": {
        const w = s.wifi;
        if (!w || !w.on) { set("Wi-Fi", w ? "Off" : "—", w ? "Wi-Fi is switched off" : "No Wi-Fi reading"); break; }
        set("Wi-Fi", w.rssi ? w.rssi + " dBm" : "—", w.ssid || (w.name_access === "ask" ? "Name needs Location access" : w.rssi ? "Connected" : "Not on Wi-Fi"));
        kv(["Network", w.ssid || "not shared"]); kv(["Signal", w.rssi ? `${w.rssi} dBm (${wifiBars(w.rssi)} of 4 bars)` : "—"]); kv(["Noise", w.noise ? w.noise + " dBm" : "—"]);
        kv(["Link rate", w.tx_rate ? w.tx_rate + " Mbit/s" : "—"]); kv(["Channel", w.channel ? `${w.channel} (${bandText(w.band)})` : "—"]); kv(["PHY", w.phy || "—"]);
        (d.wifi_roam || []).slice(0, 5).forEach((r) => extra.push(["Roam", `${r.ssid || r.to || "?"} · ${r.ts ? agoText(r.ts) : ""}`.trim()]));
        break;
      }
      case "swap": {
        const p2 = (100 * (s.swap_used || 0)) / Math.max(1, s.swap_total || 1);
        set("Swap", size(s.swap_used || 0), `of ${size(s.swap_total || 0)} (${pct(p2)})`);
        kv(["Used", size(s.swap_used || 0)]); kv(["Total", size(s.swap_total || 0)]); kv(["Free", size(Math.max(0, (s.swap_total || 0) - (s.swap_used || 0)))]); kv(["Memory pressure", ["—", "Normal", "Rising", "Critical"][s.mem_pressure || 0] || "—"]);
        break;
      }
      case "uptime": {
        set("Uptime", s.uptime ? uptime(s.uptime) : "—", `${s.host || "This Mac"} · ${s.os || ""}`.trim());
        kv(["Host", s.host || "—"]); kv(["System", s.os || "—"]); kv(["Uptime", s.uptime ? uptime(s.uptime) : "—"]);
        kv(["Cores", s.cores ? String(s.cores.length) : "—"]); kv(["Memory", gbn(s.mem_total || 0) + " GB"]); kv(["Load", joined(s.load, (x) => Number(x).toFixed(2))]);
        break;
      }
      case "vpn": {
        const vd = d.vpn_detail || {}, sn = vd.session || null, on = !!(sn || s.vpn);
        set("VPN", on ? "On" : "Off", on ? `${sn ? sn.name : (s.vpn && s.vpn[0]) || "Tunnel"}${d.vpn_geo ? " · " + d.vpn_geo : ""}` : (d.vpn_error || "No VPN tunnel is carrying traffic"));
        kv(["Interface", (s.vpn && s.vpn[0]) || (sn && sn.interface) || "—"]); kv(["Address", (s.vpn && s.vpn[1]) || d.vpn_ip || "—"]); kv(["Exit location", d.vpn_geo || "—"]);
        kv(["MTU", d.vpn_mtu != null ? String(d.vpn_mtu) : "—"]); kv(["Connected for", d.vpn_up_s != null ? dur(d.vpn_up_s) : "—"]);
        (vd.services || []).forEach((sv) => extra.push([sv.name, sv.connected ? "connected" : "disconnected"]));
        break;
      }
      case "weather": {
        const w = d.weather;
        if (!w) { set("Weather", "—", d.weather_error || "Set a location in Settings › Menu bar"); break; }
        set("Weather", wxTemp(w.temp_c), `${w.place || "Weather"} · ${w.condition || ""}`);
        kv(["Feels like", w.apparent_c != null ? wxTemp(w.apparent_c) : "—"]); kv(["High / low", w.high_c != null && w.low_c != null ? `${wxTemp(w.high_c)} / ${wxTemp(w.low_c)}` : "—"]);
        kv(["Precipitation", fixed(w.precip_mm, 1) + " mm"]); kv(["Updated", w.fetched ? agoText(w.fetched) : "—"]);
        if (d.air) kv(["Air quality", `${d.air.aqi} · ${d.air.band || ""}`]);
        (w.hourly || []).slice(0, 6).forEach((h) => extra.push([(h.time || "").slice(11, 16) || "next", `${wxTemp(h.temp_c)} · ${h.condition || ""}`]));
        break;
      }
      case "timemachine": {
        const tm = d.timemachine;
        if (!tm) { set("Time Machine", "—", "No reading"); break; }
        set("Time Machine", tm.off ? "Off" : tm.running ? (tm.percent != null ? Math.round(tm.percent) + "%" : "Running") : tm.last ? agoText(tm.last).replace(" ago", "") : "—", tm.running ? (tm.phase || "Backing up") : tm.off ? "No destinations configured" : "Last backup");
        kv(["Running", tm.running ? "Yes — " + (tm.phase || "working") : "No"]); kv(["Last backup", tm.last ? agoText(tm.last) : "unknown"]); kv(["Destinations", String((tm.destinations || []).length)]);
        (tm.destinations || []).forEach((x) => extra.push([x.name || "Backup", [x.kind, x.mount].filter(Boolean).join(" · ")]));
        if (tm.error) kv(["Note", tm.error]);
        break;
      }
      case "countdown": {
        const rowsC = cdCache.rows || [];
        set("Countdowns", rowsC.length ? String(rowsC.length) : "—", rowsC.length ? "Saved in Settings › Menu bar" : "No countdowns yet");
        rowsC.forEach((r) => extra.push([r.label || "—", r.days > 0 ? `${r.days} day${r.days === 1 ? "" : "s"} · ${niceDay(r.date)}` : r.days === 0 ? `today · ${niceDay(r.date)}` : `${-r.days} day${r.days === -1 ? "" : "s"} ago`]));
        break;
      }
      case "battin": {
        const r = battInData;
        if (!r) { set("Battery insights", "—", "Reading the battery…"); break; }
        const ch = r.charger || {}, sl = r.sleep || {}, ovn = r.overnight || {}, fc = r.forecast || {};
        set("Battery insights", ch.pack_watts != null ? fixed(Math.abs(ch.pack_watts), 1) + " W" : "—", ({ charging: "Charging", full: "Fully charged", "on-adapter": "On adapter", "on-battery": "On battery" })[ch.state] || "—");
        kv(["Adapter", ch.rated_watts != null ? ch.rated_watts + " W" : "—"]); kv(["System draw", ch.system_in_watts != null ? fixed(ch.system_in_watts, 1) + " W" : "—"]);
        if (sl.available) kv(["Last 24 h", `${sl.sleeps_24h} sleep${sl.sleeps_24h === 1 ? "" : "s"} · ${sl.darkwakes_24h} dark wake${sl.darkwakes_24h === 1 ? "" : "s"} · asleep ${dur(sl.asleep_24h_s || 0)}`]);
        if (ovn.available) kv(["Overnight drain", `${fixed(ovn.drop_pct, 1)}% over ${fixed(ovn.hours, 1)} h`]);
        if (fc.available && fc.health_now != null) kv(["Health / forecast", `${fixed(fc.health_now, 1)}%${fc.months_to_eol != null ? ` · ${Math.round(fc.months_to_eol)} months to ${fc.eol_pct}%` : ""}`]);
        break;
      }
      case "bt": case "audio": {
        const bt = btRt.data || s.btbatt, au = audioRt.data || s.audio;
        if (key === "bt") {
          set("Bluetooth", bt && bt.available !== false ? String((bt.devices || []).filter((x) => x.connected).length) + " connected" : "—", "Bluetooth batteries");
          ((bt && bt.devices) || []).forEach((x) => extra.push([x.name || "Device", x.percent != null ? x.percent + "%" + (x.connected ? "" : " · not connected") : "no battery reading" + (x.connected ? "" : " · not connected")]));
        } else {
          set("Audio output", au && au.volume != null ? au.volume + "%" : "—", au && au.name ? au.name + (au.muted ? " · muted" : "") : "No output device");
          if (au) { kv(["Device", au.name || "—"]); kv(["Volume", au.volume != null ? au.volume + "%" : "—"]); kv(["Muted", au.muted ? "Yes" : "No"]); (au.devices || []).forEach((dn) => extra.push(["Output", dn === au.name ? dn + " (current)" : dn])); }
        }
        break;
      }
      case "clock": {
        const cs = d.clocks || [];
        set("Clocks", cs.length ? (clockTime(cs[0]) || "—") : "—", cs.length ? "World clocks on the bar" : "No clocks picked");
        cs.forEach((z) => extra.push([z.split("/").pop().replace(/_/g, " "), clockTime(z) || "?"]));
        break;
      }
      case "personal": {
        const p2 = d.personal || {};
        set("Calendar & Focus", p2.focus && p2.focus.state === "active" ? p2.focus.name || "Focus on" : (p2.meeting && p2.meeting.next ? clean(p2.meeting.next.title) : "—"), "Next meeting, reminders and Focus");
        if (p2.meeting && p2.meeting.enabled) kv(["Next meeting", p2.meeting.next ? `${clean(p2.meeting.next.title)}` : (p2.meeting.message || "none today")]);
        if (p2.reminders && p2.reminders.enabled) kv(["Reminders", `${p2.reminders.overdue || 0} overdue · ${p2.reminders.due_today || 0} due today`]);
        if (p2.focus && p2.focus.enabled) kv(["Focus", p2.focus.state === "active" ? clean(p2.focus.name || "On") : (p2.focus.message || "Off")]);
        break;
      }
      case "timeline": {
        set("Timeline", "Replay", "Scrub the recorded history on the Timeline card");
        kv(["How to use", "Drag the slider on the card to step through the recorded readings"]); break;
      }
      case "health": {
        const h = healthCheck(d);
        set("Health check", `${h.score} / 100`, HEALTH_VERDICT(h.score));
        kv(["Peak CPU", pct(peaks.cpu)]); kv(["Peak memory", pct(peaks.mem)]); kv(["Peak download", rate(peaks.down) + "/s"]); kv(["Peak upload", rate(peaks.up) + "/s"]);
        if (peaks.temp) kv(["Peak CPU temperature", tmp(peaks.temp)]);
        h.items.forEach((x) => extra.push([x.t, x.s]));
        break;
      }
      case "quick": {
        set("Quick actions", d.awake ? "Awake" : "—", d.awake ? d.awake_why || "Keep awake is on" : "Nothing is running");
        kv(["Keep awake", d.awake ? (d.awake_left != null ? hm(Math.max(1, Math.round(d.awake_left / 60))) + " left" : "On") : "Off"]);
        kv(["Timer", d.timer ? mmss(d.timer[0]) + " left" : "Off"]); if (!portable()) kv(["Menu bar icons", d.hide === "hidden" ? "Hidden" : "Shown"]);
        if (tools.lastSpeed?.()) kv(["Last speed test", tools.lastSpeed()]);
        break;
      }
      case "hotspot": {
        const h = s.hotspot;
        if (!h) { set("Phone hotspot", "—", "Not connected through a phone"); break; }
        set("Phone hotspot", size((h.down || 0) + (h.up || 0)), `via ${h.iface} · ${h.ip}`);
        kv(["Connected", dur(Math.max(0, Math.floor(Date.now() / 1000) - h.since))]); kv(["Data used", `↓ ${size(h.down)} · ↑ ${size(h.up)}`]); kv(["Speed now", `↓ ${rate(h.rate_down)}/s · ↑ ${rate(h.rate_up)}/s`]);
        if (h.drain_w != null) kv(["Mac on battery", `${fixed(h.drain_w, 1)} W average`]);
        break;
      }
      case "plugins": {
        const on = (plugins.list || []).filter((x) => x.enabled);
        set("Plugins", String(on.length), on.length === 1 ? "plugin is on" : "plugins are on");
        on.forEach((x) => extra.push([x.name || x.id, x.paused ? "paused" : `every ${dur(x.refreshSeconds || 0)}`]));
        break;
      }
      default: {
        const found = CARDS.find(([id]) => id === key) || TILES.find(([id]) => id === key);
        set((found && found[1]) || "Details", "—", "");
      }
    }
    return { title, big, sub, rows: rows.filter(Boolean), extra: extra.filter(Boolean) };
  }

  /** Find a card (⌘F on the Overview, or from the palette): type a few letters, press Enter, and
   *  its more-stats pop-out opens. Every card and tile is listed once, under its module key. */
  function openFinder() {
    const app = $(".app"); if (!app || $(".cmdk:not(.out)", app)) return;
    const seen = new Set(), items = [];
    CARDS.filter(readable).forEach(([id, label]) => { if (!seen.has(id)) { seen.add(id); items.push([id, label]); } });
    TILES.filter(readable).forEach(([id, label]) => { const key = TILE_CARD[id] || id; if (!seen.has(key)) { seen.add(key); items.push([key, label]); } });
    const box = tpl(`<div class="cmdk cmdk-find" role="dialog" aria-modal="true" aria-label="Find a card"><div class="cmdk-p"><div class="cmdk-q">${icon("search")}<input type="text" role="combobox" aria-expanded="true" aria-controls="find-list" aria-autocomplete="list" placeholder="Find a card… (type a name, Enter opens more stats)"></div><div class="cmdk-l" id="find-list" role="listbox"></div></div></div>`);
    const q = $("input", box), list = $(".cmdk-l", box), previous = document.activeElement;
    let shown = items, sel = 0;
    const draw = () => {
      const t = q.value.trim().toLowerCase();
      shown = t ? items.map(([id, label]) => [fuzzy(t, label + " " + id), [id, label]]).filter(([sc]) => sc >= 0).sort((a, b) => a[0] - b[0]).map(([, it]) => it) : items;
      sel = Math.min(sel, Math.max(0, shown.length - 1));
      list.replaceChildren(...(shown.length ? shown.map(([id, label], i) => {
        const b = tpl(`<button class="cmdk-i${i === sel ? " on" : ""}" role="option" id="find-o${i}" aria-selected="${i === sel}"><span class="ib">${icon("gauge")}</span><span class="grow"></span></button>`);
        $(".grow", b).textContent = label; b.addEventListener("click", () => { close(); ov.popOut(id); }); b.addEventListener("pointermove", () => { if (sel !== i) { sel = i; mark(); } });
        return b;
      }) : [el("div", "empty", "No matching card")]));
      mark();
    };
    const mark = () => {
      $$(".cmdk-i", list).forEach((b, i) => { b.classList.toggle("on", i === sel); b.setAttribute("aria-selected", String(i === sel)); if (i === sel) b.scrollIntoView({ block: "nearest" }); });
      if (shown[sel]) q.setAttribute("aria-activedescendant", "find-o" + sel); else q.removeAttribute("aria-activedescendant");
    };
    const close = (restore = true) => { sheets.delete(close); box.remove(); if (restore && previous && previous.focus && previous.isConnected) previous.focus(); };
    q.addEventListener("input", () => { sel = 0; draw(); });
    q.addEventListener("keydown", (e) => {
      if (e.isComposing) return;
      if (e.key === "Escape" || (cmdKey(e) && e.key.toLowerCase() === "f")) { e.preventDefault(); e.stopPropagation(); close(); }
      else if (["ArrowDown", "ArrowUp"].includes(e.key)) { e.preventDefault(); sel = (sel + (e.key === "ArrowDown" ? 1 : shown.length - 1)) % Math.max(1, shown.length); mark(); }
      else if (e.key === "Enter") { e.preventDefault(); const it = shown[sel]; if (it) { close(); ov.popOut(it[0]); } }
      else if (e.key === "Tab") { e.preventDefault(); q.focus(); }
    });
    box.addEventListener("pointerdown", (e) => { if (e.target === box) close(); });
    box.addEventListener("mousedown", (e) => { if (e.target !== q) e.preventDefault(); }); // the field keeps the focus
    app.append(box); sheets.add(close); draw(); q.focus();
  }

  // Weather (F1 + air quality), Time Machine (F2) and the countdown list (F12).
  // The display unit comes from the `weather.unit` setting (`tickOnce` reads it with the clocks).
  let weatherUnit = "C", weatherRefreshMin = 15;
  // Rounded first: -0.4 on its own would read "-0°".
  const wxTemp = (c, d = 0) => (+(weatherUnit === "F" ? (c * 9) / 5 + 32 : c).toFixed(d)).toFixed(d) + "°" + weatherUnit;
  function drawWeatherCard(d) {
    const w = d.weather, air = d.air, err = d.weather_error, aerr = d.air_error;
    hide(ov.weather, !(w || err));
    if (!(w || err)) return;
    const now = Math.floor(Date.now() / 1000);
    // Stale: older than three refresh intervals, never flagged under 30 minutes.
    const stale = !!w && !!w.fetched && now - w.fetched > Math.max(3 * (weatherRefreshMin || 15) * 60, 1800);
    set(ov.weather.cv, w ? wxTemp(w.temp_c) : "—");
    swap(ov.weather.body, JSON.stringify([w, air, err, aerr, weatherUnit]) + "|" + Math.floor(now / 60), () => {
      if (!w) return [el("div", "sub", !err || err === "set a location" ? "Set a location in Settings › Menu bar." : err)];
      const out = [];
      out.push(el("div", "sub", `${w.place || "Weather"}${stale ? " · stale" : ""}${w.fetched ? " · updated " + agoText(w.fetched) : ""}`));
      const rows = [["Now", `${wxTemp(w.temp_c)} · ${w.condition || ""}`.trim()]];
      if (w.apparent_c != null) rows.push(["Feels like", wxTemp(w.apparent_c)]);
      if (w.high_c != null && w.low_c != null) rows.push(["Today", `${wxTemp(w.high_c)} / ${wxTemp(w.low_c)}`]);
      if (w.precip_mm) rows.push(["Precipitation", `${Number(w.precip_mm).toFixed(1)} mm`]);
      out.push(kvEl(rows));
      if (w.hourly && w.hourly.length) out.push(listEl(w.hourly.slice(0, 12).map((h) => [`${(h.time || "").slice(11, 16)} · ${wxTemp(h.temp_c)}`, h.condition || ""])));
      if (air) {
        out.push(el("div", "sub", "Air quality"));
        out.push(kvEl([["US AQI", `${air.aqi}${air.band ? " · " + air.band : ""}`], air.pm2_5 != null ? ["PM2.5", Number(air.pm2_5).toFixed(1) + " µg/m³"] : null, air.pm10 != null ? ["PM10", Number(air.pm10).toFixed(1) + " µg/m³"] : null]));
        out.push(el("div", "mut small", "U.S. EPA Air Quality Index."));
      } else if (aerr) out.push(el("div", "sub", "Air quality: " + aerr));
      if (err) out.push(el("div", "sub", "Last weather update failed: " + err + " — showing the last reading."));
      return out;
    });
  }
  function drawTmCard(d) {
    const tm = d.timemachine, staleH = d.timemachine_stale_hours ?? 24;
    hide(ov.tm, !tm);
    if (!tm) return;
    const now = Math.floor(Date.now() / 1000);
    set(ov.tm.cv, tm.off ? "Off" : tm.running ? (tm.percent != null ? Math.round(tm.percent) + "%" : "Running") : tm.last ? agoText(tm.last).replace(" ago", "") : "—");
    swap(ov.tm.body, JSON.stringify([tm, staleH]) + "|" + Math.floor(now / 60), () => {
      const out = [];
      if (tm.off) return [el("div", "sub", "Time Machine off — no backup destinations are configured.")];
      const rows = [];
      if (tm.running) rows.push(["Backup", (tm.phase || "Running") + (tm.percent != null ? ` — ${Math.round(tm.percent)}%` : "")]);
      rows.push(["Last backup", tm.last ? `${agoText(tm.last)} · ${new Date(tm.last * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })}` : "last backup unknown"]);
      out.push(kvEl(rows));
      if (!tm.running && tm.last && staleH > 0 && now - tm.last > staleH * 3600) out.push(el("div", "msg err", `No backup for more than ${staleH} h.`));
      if ((tm.destinations || []).length) {
        out.push(el("div", "sub", "Destinations"));
        out.push(listEl(tm.destinations.map((x) => [x.name || "Backup", [x.kind, x.mount].filter(Boolean).join(" · ")])));
      }
      if (tm.error) out.push(el("div", "msg err", tm.error));
      return out;
    });
  }
  const cdCache = { at: 0, rows: null, busy: false };
  /** countdown_list once every 30 s: the list only changes in the settings window. */
  async function loadCountdowns() {
    if (cdCache.busy || Date.now() - cdCache.at < 30000) return;
    cdCache.busy = true;
    cdCache.at = Date.now();
    try {
      const r = await call("countdown_list");
      if (ok(r) && Array.isArray(r)) { cdCache.rows = r; drawCountdownCard(); }
      else cdCache.at = 0;
    } finally { cdCache.busy = false; }
  }
  function drawCountdownCard() {
    loadCountdowns();
    const rows = cdCache.rows || [];
    hide(ov.countdown, !rows.length);
    if (!rows.length) return;
    // Show the nearest upcoming countdown regardless of array order (matches the menu bar).
    const up = rows.filter((r) => r.days >= 0).reduce((best, r) => (!best || r.days < best.days ? r : best), null);
    set(ov.countdown.cv, up ? (up.days === 0 ? "today" : up.days + "d") : "");
    swap(ov.countdown.body, JSON.stringify(rows), () => [listEl(rows.map((r) => [`${r.label} — ${niceDay(r.date)}`, r.days > 0 ? `${r.days} day${r.days === 1 ? "" : "s"}` : r.days === 0 ? "today" : `${-r.days} day${r.days === -1 ? "" : "s"} ago`]))]);
  }

  // Phone hotspot: the Mac's internet through an iPhone or iPad Personal Hotspot (Wi-Fi or USB).
  // Counted on the hotspot interface since Top Frame first saw it; the card hides when there is none.
  function drawHotspotCard(d) {
    const h = d.snap && d.snap.hotspot;
    hide(ov.hotspot, !h);
    if (!h) return;
    const now = Math.floor(Date.now() / 1000), w = d.snap.wifi, b = d.snap.battery;
    set(ov.hotspot.cv, size(h.down + h.up));
    swap(ov.hotspot.body, JSON.stringify([h, w, b && b.percent, b && b.plugged]) + "|" + Math.floor(now / 5), () => {
      const out = [el("div", "sub", `Phone hotspot via ${h.iface} · ${h.ip}`)];
      const rows = [
        ["Connected", dur(Math.max(0, now - h.since))],
        ["Data used", `↓ ${size(h.down)} · ↑ ${size(h.up)}`],
        ["Speed now", `↓ ${rate(h.rate_down)}/s · ↑ ${rate(h.rate_up)}/s`],
      ];
      if (w && w.rssi) {
        const parts = [`${w.rssi} dBm`];
        if (w.snr) parts.push(`SNR ${w.snr} dB`);
        if (w.tx_rate > 0) parts.push(`${w.tx_rate.toFixed(0)} Mbit/s`);
        if (w.channel) parts.push(`ch ${w.channel}${bandText(w.band) ? ` (${bandText(w.band)})` : ""}`);
        rows.push(["Signal", parts.join(" · ")]);
      }
      if (h.drain_w != null) rows.push(["Mac on battery", `${Number(h.drain_w).toFixed(1)} W average${b && b.percent != null ? ` · ${pct(b.percent)}` : ""}`]);
      else if (b && b.percent != null) rows.push(["Mac battery", `${pct(b.percent)}${b.plugged ? " · on adapter" : ""}`]);
      out.push(kvEl(rows));
      out.push(el("div", "mut small", "Data counted on this Mac since Top Frame first saw the hotspot."));
      return out;
    });
  }

  // F6 Bluetooth batteries + F7 Audio output: the card reads the fresh RPC on a short throttle and
  // falls back to the sampler's copy; a missing reading is said in words, never shown as 0%.
  let btRt = { at: 0, data: null }, audioRt = { at: 0, data: null, msg: "", mine: 0 };
  const freshBt = async () => {
    if (Date.now() - btRt.at < 15000) return;
    btRt.at = Date.now();
    const r = await call("bt_batteries");
    if (ok(r) && r) { btRt.data = r; if (lastDash) drawBtCard(lastDash); }
  };
  const freshAudio = async () => {
    if (Date.now() - audioRt.at < 5000) return;
    audioRt.at = Date.now();
    const r = await call("audio_output");
    if (ok(r) && r) { audioRt.data = r.available === false ? { available: false, name: null, volume: null, muted: false, devices: [] } : r; audioRt.msg = ""; }
    else if (!ok(r)) audioRt.msg = errText(r);
    if (lastDash) drawAudioCard(lastDash);
  };
  function drawBtCard(d) {
    const b = btRt.data || d.snap.btbatt;
    if (!b) { // no btbatt module: keep the old list from snap.bluetooth, when present
      const list = d.snap.bluetooth || [];
      hide(ov.bt, !list.length);
      if (list.length) {
        const rows = list.map((x) => [x.name, x.percent + "%"]);
        set(ov.bt.cv, String(rows.length));
        swap(ov.bt.body, JSON.stringify(rows), () => [listEl(rows)]);
      }
      return;
    }
    freshBt();
    hide(ov.bt, false);
    const rows = b.available === false ? [["Bluetooth", "Could not read Bluetooth devices"]]
      : !b.on ? [["Bluetooth", "Bluetooth is off"]]
      : !(b.devices || []).length ? [["Bluetooth", "No Bluetooth devices paired"]]
      : (b.devices || []).slice().sort((x, y) => (y.connected ? 1 : 0) - (x.connected ? 1 : 0)).map((x) => [x.name, (x.percent == null ? "no battery" : x.percent + "%") + (x.connected ? "" : " · not connected")]);
    set(ov.bt.cv, rows.length === 1 && rows[0][0] === "Bluetooth" ? "" : String(rows.length));
    swap(ov.bt.body, JSON.stringify(b), () => [listEl(rows)]);
  }
  const audioSet = (r) => {
    if (done(r)) { audioRt.msg = ""; audioRt.at = 0; audioRt.mine = Date.now() + 3000; freshAudio(); }
    else { audioRt.msg = errText(r); if (lastDash) drawAudioCard(lastDash); }
  };
  function drawAudioCard(d) {
    // A fresh snapshot may show an output again after a temporary "unavailable" cache entry; prefer
    // it over the stale cached object, and let the availability check retry (Astra F10).
    // Right after a change made here the answer to it is newer than the snapshot.
    const a = d.snap.audio && d.snap.audio.available !== false && Date.now() > audioRt.mine ? d.snap.audio : (audioRt.data || d.snap.audio);
    hide(ov.audio, !a || a.available === false);
    if (!a || a.available === false) {
      if (audioRt.data && audioRt.data.available === false && Date.now() - audioRt.at >= 5000) audioRt.at = 0;
      freshAudio();
      return;
    }
    freshAudio();
    set(ov.audio.cv, a.muted ? "Muted" : a.volume != null ? Math.round(a.volume) + "%" : "—");
    swap(ov.audio.body, JSON.stringify([a, audioRt.msg]), () => {
      const out = [kvEl([["Output", a.name || "No audio output device"], ["Volume", a.volume == null ? "no volume control" : Math.round(a.volume) + "%"]])];
      out.push(wrapEl("pill", btn(a.muted ? "Unmute" : "Mute", async (b) => { b.disabled = true; const r = await call("audio_set_mute", { muted: !a.muted }); b.disabled = false; audioSet(r); }, "mini")));
      const devs = a.devices || [];
      if (devs.length) {
        out.push(el("div", "sub", "Output devices"));
        const l = el("div", "list");
        devs.forEach((name) => {
          const li = el("div", "li"); li.append(el("span", "", name), name === a.name ? chip("current") : btn("Use", async (b) => { b.disabled = true; const r = await call("audio_set_output", { name }); b.disabled = false; audioSet(r); }, "mini"));
          l.append(li);
        });
        out.push(l);
      }
      if (audioRt.msg) out.push(wrapEl("pill", el("div", "msg err", audioRt.msg), btn("Open Sound Settings", () => call("open_sound_settings").then(failToast), "mini")));
      return out;
    });
  }

  /** Drag-and-drop (and arrow-key) reordering for one container of cards or tiles.
   *  Pointer events rather than HTML5 drag: they behave the same inside WKWebView, work in two
   *  dimensions (tiles sit in a wrapping grid, so left/right matters as much as up/down) and move
   *  the item live while dragging. A press only becomes a drag after 6 px of travel, so a click on
   *  a tile still clicks. Cards drag by their header (.ch) or grip; tiles by anywhere on the tile. */
  function setupDragOrder(container, selector, key) {
    const children = () => $$(selector, container);
    const ids = () => children().map((n) => n.dataset.orderId);
    // The order the page was built with, so an empty pref or a reset can put it back.
    if (!container.dataset.orderDefault) container.dataset.orderDefault = ids().join(",");
    // The new order is already on screen: update swap()'s key too, or the next tick rebuilds every node.
    const saveOrder = () => { const list = ids().join(","); setPref(key, list); if (container.dataset.k != null) container.dataset.k = list; };
    const applySaved = () => {
      const byId = (id) => children().find((x) => x.dataset.orderId === id);
      const order = pref(key, "").split(",").filter(Boolean), def = container.dataset.orderDefault.split(",").filter(Boolean), seen = new Set();
      for (const id of [...order, ...def]) {
        if (seen.has(id)) continue;
        const n = byId(id);
        if (n) { container.append(n); seen.add(id); }
      }
      for (const n of children()) if (!seen.has(n.dataset.orderId)) container.append(n);
    };
    const labelOf = (n) => {
      const ct = $(".ct", n);
      if (ct && ct.textContent.trim()) return ct.textContent.trim();
      const small = n.querySelector("small");
      return ((small && small.textContent) || n.dataset.orderId || "item").trim();
    };
    children().forEach((n) => {
      if (n.dataset.orderReady) return;
      n.dataset.orderReady = "1";
      n.draggable = false; n.removeAttribute("draggable"); // pointer events drag; native drag would only fight them
      // One visible grip per item. A card's grip is a real button for the keyboard (the tile is
      // already a focusable button, so its grip stays decorative inside it).
      let grip = $(".drag-grip", n);
      if (!grip) { grip = el("span", "drag-grip"); ($(".ch", n) || n).append(grip); }
      if (!n.classList.contains("tile") && !grip.dataset.gripReady) {
        grip.dataset.gripReady = "1";
        grip.tabIndex = 0; grip.setAttribute("role", "button"); grip.removeAttribute("aria-hidden");
        grip.setAttribute("aria-label", "Move " + labelOf(n) + " — use the arrow keys");
      }
      grip.title = "Drag to move, or focus and use the arrow keys";
    });
    if (container.dataset.dragOrderReady) { container._reorderApply = applySaved; applySaved(); return; }
    container.dataset.dragOrderReady = "1";
    let drag = null;
    const canStart = (n, t) => {
      if (n.classList.contains("tile")) return true;
      if (t.closest(".drag-grip")) return true; // the grip is role=button for the keyboard, but drags too
      if (t.closest("button, a, input, select, textarea, [role=button]")) return false;
      return !!t.closest(".drag-grip, .ch");
    };
    container.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      const n = e.target.closest(selector); if (!n || !container.contains(n)) return;
      if (!canStart(n, e.target)) return;
      drag = { n, id: e.pointerId, x: e.clientX, y: e.clientY, active: false, base: null };
    });
    // While dragging, the pointer is matched against the rects captured when the drag started, not
    // the live ones: moving the item changes the layout under the pointer, and live rects made the
    // drop jump one place further on every reflow (dragging a tile right landed it two across).
    const place = (e) => {
      const n = drag.n, base = drag.base;
      // The card under the pointer wins; otherwise the nearest centre (tall cards in columns made
      // "nearest centre" pick a neighbour while the pointer sat inside another card).
      let best = base.find((g) => g.n !== n && e.clientX >= g.r.left && e.clientX <= g.r.right && e.clientY >= g.r.top && e.clientY <= g.r.bottom) || null, bestD = best ? -1 : Infinity;
      for (const g of base) {
        if (g.n === n || bestD < 0) continue;
        const cx = g.r.left + g.r.width / 2, cy = g.r.top + g.r.height / 2;
        const d = (cx - e.clientX) ** 2 + (cy - e.clientY) ** 2;
        if (d < bestD) { bestD = d; best = g; }
      }
      if (!best) return;
      const r = best.r;
      // Is this a multi-column layout (two cards side by side, or the tile grid)? Then order
      // left/right; a single column of cards is ordered up/down. Decided from the layout, not by
      // counting row-mates around the target (which counted the target itself and made every
      // single-column drag horizontal — Astra F16).
      const sideways = drag.grid;
      // In a multi-column box the order runs down each column, so up/down decides; across the
      // middle third of a card the right half means "after", like the grid.
      const cy = r.top + r.height / 2, third = r.height / 6;
      const after = drag.multicol ? (Math.abs(e.clientY - cy) < third ? e.clientX > r.left + r.width / 2 : e.clientY > cy)
        : sideways ? e.clientX > r.left + r.width / 2 : e.clientY > cy;
      const next = after ? best.n.nextSibling : best.n;
      if (next !== n) container.insertBefore(n, next);
    };
    addEventListener("pointermove", (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      if (!drag.active) {
        if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 6) return;
        drag.active = true; drag.base = children().map((x) => ({ n: x, r: boxOf(x) }));
        drag.multicol = getComputedStyle(container).columnWidth !== "auto";
        drag.grid = drag.base.some((a) => drag.base.some((b) => a.n !== b.n && a.r.top < b.r.bottom - 8 && b.r.top < a.r.bottom - 8));
        drag.n.classList.add("dragging"); container.classList.add("reordering");
        document.body.classList.add("reordering");
        try { drag.n.setPointerCapture(e.pointerId); } catch (_) { /* the window listeners still see it */ }
      }
      e.preventDefault();
      place(e);
    }, { passive: false });
    const finish = (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      const was = drag.active, n = drag.n;
      drag = null;
      n.classList.remove("dragging"); container.classList.remove("reordering"); document.body.classList.remove("reordering");
      try { n.releasePointerCapture(e.pointerId); } catch (_) { /* not captured */ }
      if (!was) return;
      saveOrder();
      // Letting go of a dragged tile is not a click on it.
      const swallow = (c) => { c.preventDefault(); c.stopPropagation(); };
      container.addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() => container.removeEventListener("click", swallow, true));
    };
    addEventListener("pointerup", finish);
    addEventListener("pointercancel", finish);
    container.addEventListener("keydown", (e) => {
      const n = e.target.closest(selector); if (!n) return;
      if (!n.classList.contains("tile") && !e.target.closest(".drag-grip")) return;
      const step = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[e.key]; if (!step) return;
      const a = children(), i = a.indexOf(n), dest = i + step, title = n.querySelector(".ct")?.textContent || "Card";
      if (dest < 0 || dest >= a.length) { announce(`${title} is already at the ${step < 0 ? "start" : "end"}`); return; }
      e.preventDefault(); container.insertBefore(n, step > 0 ? a[dest].nextSibling : a[dest]); saveOrder(); n.focus();
      announce(`${title} moved to position ${dest + 1} of ${a.length}`);
    });
    container._reorderApply = applySaved;
    applySaved();
  }

  /** Applies the view preference; true for the simple view. Read every tick: the settings window may change it. */
  function applyView() {
    const simple = pref("view", "detailed") === "simple", off = pref("cards", CARDS_OFF);
    const p = $("#p-ov"), key = (simple ? "s" : "d") + off;
    if (p.dataset.view !== key) {
      p.dataset.view = key;
      p.classList.toggle("simple", simple);
      $$("button", ov.vseg).forEach((b) => { const on = (b.dataset.v === "simple") === simple; b.classList.toggle("on", on); b.setAttribute("aria-pressed", on); });
      const hidden = off.split(",");
      $$("#p-ov > .card").forEach((c) => { if (c.dataset.m) c.classList.toggle("off", hidden.includes(c.dataset.m.split(" ")[0])); });
    }
    return simple;
  }

  const tileRows = (d) => { const want = pref("tiles", TILE_DEFAULT).split(","), order = pref("tile-order", "").split(","); return TILES.filter(([id]) => want.includes(id)).map(([id, label, f]) => [id, label, f(d.snap, d)]).filter((r) => r[2]).sort((a, b) => { const ai = order.indexOf(a[0]), bi = order.indexOf(b[0]); return (ai < 0 ? 999 : ai) - (bi < 0 ? 999 : bi); }); };
  const tileText = (d) => tileRows(d).map(([, label, [big]]) => `${label} ${big}`).join(" · ");
  // The small graph in a tile: a history as a line, or how full the disk and the battery are.
  const TILE_GRAPH = {
    cpu: ["--accent", (s) => s.cpu_hist, 100], mem: ["--accent", (s) => s.mem_hist, 100], gpu: ["--accent", (s) => s.gpu_hist, 100],
    ping: ["--accent", (s, d) => bestTarget(d.ping && d.ping.targets)?.hist], down: ["--accent", (s) => s.down_hist], up: ["--gray", (s) => s.up_hist],
    disk: ["--accent", (s) => s.disk_used / Math.max(1, s.disk_total)], batt: ["--ok", (s) => s.battery && s.battery.percent / 100],
  };
  /** `vals` (null = a gap) as an SVG path in a 100 x 24 box, newest at the right edge. */
  function tinyPath(vals, max) {
    const top = max || Math.max(1, ...vals.map((v) => v || 0)), step = 100 / Math.max(1, HIST - 1); let pen = "M";
    return vals.map((v, i) => { if (v == null) { pen = "M"; return ""; } const p = `${pen}${(100 - (vals.length - 1 - i) * step).toFixed(1)} ${(22 - (Math.min(v, top) / top) * 20).toFixed(1)}`; pen = "L"; return p; }).join("");
  }
  // The card that covers a tile's module.
  const TILE_CARD = { down: "net", up: "net", load: "cpu", uptime: "cpu", fan: "power", swap: "mem", thermal: "temp", diskio: "disk" };

  function updateTiles(d) {
    const rows = tileRows(d), before = ov.tiles.dataset.k;
    ov.tiles.classList.toggle("compact", pref("tilesize", "") === "compact");
    swap(ov.tiles, rows.map((r) => r[0]).join() || "-", () => rows.length
      ? rows.map(([id, label]) => {
        const t = tpl(`<button class="tile" type="button"><small></small><b></b><span></span><i class="drag-grip" aria-hidden="true"></i></button>`); t.dataset.id = id; t.dataset.orderId = id; t.tabIndex = 0; t.firstChild.textContent = label; t.title = "Click for more stats · drag to reorder"; t.addEventListener("click", () => ov.popOut(id));
        const g = TILE_GRAPH[id];
        if (g) {
          t.style.setProperty("--c", `var(${g[0]})`);
          t.append(tpl(id === "disk" || id === "batt" ? '<i class="tfill" aria-hidden="true"><i></i></i>' : '<svg class="tline" viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true"><path/></svg>'));
        }
        return t;
      })
      : [el("div", "sub", "No tiles picked. Use Customize to choose them.")]);
    // Only after a rebuild: re-ordering every tick moved focus away and could put a new tile first.
    if (ov.tiles.dataset.k !== before && ov.tiles.firstElementChild?.classList.contains("tile")) setupDragOrder(ov.tiles, ".tile[data-order-id]", "tile-order");
    rows.forEach(([id, , [big, small, lv]]) => {
      const t = ov.tiles.querySelector(`.tile[data-id="${id}"]`); if (!t) return; set(t.children[1], big); set(t.children[2], small || "");
      t.classList.toggle("warn", lv === "warn"); t.classList.toggle("bad", lv === "bad"); // keeps .flash/.dragging
      const g = TILE_GRAPH[id], v = g && g[1](d.snap, d);
      if (Array.isArray(v)) attr($("path", t), "d", tinyPath(v, g[2])); else if (g && typeof v === "number") css($(".tfill > i", t), "width", pct(100 * Math.min(1, v)));
    });
  }

  /** Opened from a menu bar item: show that module's tab and card, with a short highlight. */
  function focusModule(m) {
    if (!/^[a-z]+$/.test(m)) return;
    if (m === "search") {
      selectTab("tools", true);
      call("search_take").then((q) => { if (ok(q) && q && tools.hideFind) { tools.hideFind.value = q; tools.hideFind.dispatchEvent(new Event("input")); } });
      setTimeout(() => { if (tools.hideFind) { tools.hideFind.scrollIntoView({ block: "center" }); tools.hideFind.focus(); tools.hideFind.select(); } }, 60);
      return;
    }
    if (MODULE_TAB[m]) { selectTab(MODULE_TAB[m], true); return; }
    if (tab !== "ov") selectTab("ov", true);
    const key = MODULE_CARD[m] || m, onScreen = (n) => !!n && n.getClientRects().length > 0;
    const tile = [m, key, key === "net" ? "down" : key].map((id) => $(`#p-ov .tile[data-id="${id}"]`)).find(onScreen);
    const c = tile || $$(`#p-ov .card[data-m~="${key}"]`).find(onScreen);
    // Not on the Overview (switched off, or Simple view without its tile): the same figures in the pop-out.
    if (!c) { if ([...CARDS, ...TILES].some(([id]) => id === key)) ov.popOut(key); return; }
    c.scrollIntoView({ block: tile ? "nearest" : "start" });
    c.classList.add("flash"); setTimeout(() => c.classList.remove("flash"), 1300);
  }
  // Menu bar items whose card has another id, and those whose details are on another tab.
  const MODULE_CARD = { btbatt: "bt", load: "cpu", today: "net", date: "clock", meeting: "personal", reminders: "personal", focus: "personal" };
  const MODULE_TAB = { ping: "net", timer: "tools", awake: "tools" };

  const SENSOR_GROUPS = [
    ["CPU cores", (l) => l.includes("tdie") || l.includes("cpu"), "avg"],
    ["Power management", (l) => l.includes("tdev") || l.includes("tcal"), "max"],
    ["SSD", (l) => l.includes("nand"), "max"],
    ["Battery", (l) => l.includes("battery"), "max"],
    ["GPU", (l) => l.includes("gpu"), "avg"],
  ];
  function sensorRows(temps) {
    const lower = temps.map((t) => [t, t.label.toLowerCase()]);
    const used = new Set(), rows = [];
    SENSOR_GROUPS.forEach(([name, test, how]) => {
      const m = [];
      for (const [t, l] of lower) if (test(l)) { m.push(t); used.add(t); }
      if (m.length) { const v = how === "avg" ? m.reduce((a, t) => a + t.c, 0) / m.length : Math.max(...m.map((t) => t.c)); rows.push([name, tmp(v)]); }
    });
    temps.filter((t) => !used.has(t)).forEach((t) => rows.push([t.label, tmp(t.c)]));
    return rows;
  }

  const tzFmt = new Map(); // one Intl formatter per zone: building one per clock per tick was the slowest part of the Overview
  const clockTime = (z) => {
    if (!tzFmt.has(z)) { try { tzFmt.set(z, new Intl.DateTimeFormat([], { timeZone: z, hour: "2-digit", minute: "2-digit" })); } catch { tzFmt.set(z, null); } }
    const f = tzFmt.get(z); return f && f.format(new Date());
  };
  const ramParts = [["App", "mem_app", "--s1"], ["Wired", "mem_wired", "--s2"], ["Compressed", "mem_compressed", "--s3"], ["Cached", "mem_cached", "--s4"], ["Free", "mem_free", "--track"]];

  function updateCpu(s) {
    const c = ov.cpu, cr = c.r;
    // The ring and the User/System/Idle line come from the same tick sample, so they always add up.
    const split = s.cpu_user + s.cpu_system + s.cpu_idle > 0, u = Math.round(s.cpu_user), sy = Math.round(s.cpu_system);
    const busy = split ? Math.min(100, u + sy) : Math.round(s.cpu);
    c.ring.set(busy / 100, String(busy), "%", "CPU");
    set(cr.split, split ? `User ${u}% · System ${sy}% · Idle ${100 - busy}%` : "");
    c.spark.set(s.cpu_hist, 100, false, s.cpu_hist_times, "pct");
    const load = "Load average 1 / 5 / 15 min: " + s.load.map((v) => v.toFixed(2)).join(" / ");
    set(cr.load, s.load[0].toFixed(2)); if (cr.load.parentElement.title !== load) cr.load.parentElement.title = load;
    set(cr.temp, s.cpu_temp != null ? tmp(s.cpu_temp) : "—"); set(cr.up, s.uptime ? uptime(s.uptime) : "—");
    set(cr.cores, s.cores.length ? `${s.cores.length} core${s.cores.length === 1 ? "" : "s"}` : "");
    if (!s.cores.length) return;
    const groups = s.ecores && s.pcores && s.ecores + s.pcores === s.cores.length ? [[coreNames(s)[1], s.cores.slice(0, s.ecores), "e"], [coreNames(s)[0], s.cores.slice(s.ecores), "p"]] : [["Cores", s.cores, "e"]];
    if (cr.coreswrap.children.length !== groups.length || +cr.coreswrap.dataset.n !== s.cores.length) {
      cr.coreswrap.dataset.n = s.cores.length; cr.coreswrap.classList.toggle("many", s.cores.length > 24);
      cr.coreswrap.replaceChildren(...groups.map(([name, cs, k]) => { const g = el("div", "coregroup"); g.style.flex = cs.length + " 1 auto"; g.append(el("small", "", `${name} · ${cs.length}`)); const cores = el("div", "cores " + k); cs.forEach(() => cores.append(el("i"))); g.append(cores); return g; }));
      cr.coreEls = $$(".cores i", cr.coreswrap);
    }
    cr.coreEls.forEach((i, k) => { const h = Math.max(2, (s.cores[k] / 100) * 28).toFixed(1) + "px"; if (i._h !== h) { i._h = h; i.style.setProperty("--h", h); } });
    $$(".coregroup small", cr.coreswrap).forEach((sm, k) => { const [name, cs] = groups[k]; set(sm, `${name} · ${cs.length} · avg ${pct(cs.reduce((a, b) => a + b, 0) / Math.max(1, cs.length))}`); });
  }

  function updateMem(s) {
    const m = ov.mem, mr = m.r, mp = (100 * s.mem_used) / Math.max(1, s.mem_total);
    m.ring.set(mp / 100, String(Math.round(mp)), "%", "Used");
    set(mr.tot, `${gbn(s.mem_used)} of ${gbn(s.mem_total)} GB`);
    set(mr.line, `${gb(s.mem_free + s.mem_cached)} available`);
    if (!mr.stackEls) {
      mr.stackEls = ramParts.map(([, , col]) => { const i = el("i"); i.style.background = `var(${col})`; mr.stack.append(i); return i; });
      mr.legendVals = ramParts.slice(0, 4).map(([n, , col]) => {
        const sp = el("span"), dot = el("i"), v = el("b"); dot.style.background = `var(${col})`; v.style.cssText = "font-weight:600;color:var(--fg)";
        sp.append(dot, v, document.createTextNode(n)); mr.legend.append(sp); return v;
      });
    }
    mr.stackEls.forEach((i, k) => { const f = s[ramParts[k][1]] / Math.max(1, s.mem_total); meter(i, "width", f, 100 * f + "%"); });
    mr.legendVals.forEach((v, k) => { set(v, gb(s[ramParts[k][1]]) + " "); hide(v.parentElement, (k === 1 || k === 2) && !s.mem_wired); }); // wired and compressed: macOS only
    const pg = s.paging || {}, moving = [["compressed", pg.compress], ["decompressed", pg.decompress], ["swapped in", pg.swap_in], ["swapped out", pg.swap_out]].filter(([, v]) => v >= 1).map(([n, v]) => `${Math.round(v)} ${n}/s`);
    set(mr.swap, (s.swap_total ? `Swap ${gb(s.swap_used)} of ${gb(s.swap_total)}` : "No swap in use") + (moving.length ? ` · ${moving.join(", ")}` : ""));
    const pr = ["", "Pressure normal", "Pressure rising", "Pressure critical"][s.mem_pressure];
    swap(mr.chip, pr || "", () => (pr ? [chip(pr, memLevel(s.mem_pressure))] : []));
    m.spark.set(s.mem_hist, 100, true, s.mem_hist_times, "pct");
  }

  /** When each interface last carried traffic, so the Network card can list those seen in the last minute. */
  const ifaceSeen = new Map();
  function updateNet(s) {
    const n = ov.net, nr = n.r;
    set(nr["if"], s.ifaces.length ? `${(primaryIface(s, defaultIface) || s.ifaces[0]).name} · ${primaryIp(s, defaultIface) || "no address"}` : "offline");
    for (const [k, b] of [["down", s.net_down], ["up", s.net_up]]) { const [, v, u] = rate(b).match(/^([\d.]+)(.*)$/); bigUnit(nr[k], v, u + "/s"); }
    n.sd.set(s.down_hist, 0, true, s.down_hist_times, "rate"); n.su.set(s.up_hist, 0, true, s.up_hist_times, "rate");
    const now = Date.now(), lanes = (s.iface_rates || []).filter(([name, d, u]) => { if (d + u > 0) ifaceSeen.set(name, now); return now - (ifaceSeen.get(name) || 0) < 60000; }).map(([name, d, u]) => [name, `↓ ${rate(d)}/s   ↑ ${rate(u)}/s`]);
    const usage = [["Today", `↓ ${size(s.today_down)}   ↑ ${size(s.today_up)}`], ["Since app launch", `↓ ${size(s.session_down)}   ↑ ${size(s.session_up)}`], ...lanes];
    swap(nr.kv, usage.join(), () => [kvEl(usage)]);
  }

  /** Largest folders on a volume: one walk, started by its button, stopped by the same button. Never on the sampling tick. */
  async function findFolders(vol, box, scanBtn) {
    if (scanBtn.dataset.busy) { call("folders_cancel"); return; }
    scanBtn.dataset.busy = "1"; scanBtn.querySelector("span").textContent = "Cancel scan"; set(box, "Scanning…");
    const r = await call("folders_scan", { path: vol.mount });
    delete scanBtn.dataset.busy; scanBtn.querySelector("span").textContent = "Find large folders";
    if (!ok(r)) { set(box, errText(r)); return; }
    const notes = [r.cancelled && "Stopped early.", r.unreadable && `${r.unreadable} folders could not be read.`].filter(Boolean);
    box.replaceChildren(...(r.folders.length ? r.folders.map((f) => { const row = el("div", "li"); row.append(el("span", "", `${size(f.bytes)}  ${f.path}`), btn("Show in Finder", () => call("reveal_path", { path: f.path }).then(failToast))); return row; }) : [el("div", "sub", "No folders found.")]), ...notes.map((n) => el("div", "sub", n)));
  }
  const volRow = (v) => {
    const row = el("div", "vol"), top = el("div", "top"), b = bar(0);
    top.append(el("span", "", v.name), el("span", "mut small", "")); row.append(top, b);
    if (v.mount) { const found = el("div", "sub"), scan = btn("Find large folders", () => findFolders(v, found, scan), "mini"); row.append(scan, found); }
    return { row, name: top.firstChild, top: top.lastChild, fill: $("i", b) };
  };
  function updateDisk(s) {
    const disk = ov.disk, vols = s.disks.length ? s.disks : [{ name: "Startup disk", used: s.disk_used, total: s.disk_total }];
    set(disk.cv, pct((100 * s.disk_used) / Math.max(1, s.disk_total)));
    const sig = vols.map((v) => v.mount).join("|");
    if (disk.sig !== sig) {
      disk.sig = sig;
      // A volume that stays keeps its row, and with it a folder scan and its result.
      const rows = new Map(vols.map((v) => [v.mount, volEls.get(v.mount) || volRow(v)]));
      volEls.clear(); rows.forEach((r, mount) => volEls.set(mount, r));
      disk.vols.replaceChildren(...[...rows.values()].map((r) => r.row));
    }
    vols.forEach((v) => { const r = volEls.get(v.mount); if (r) { set(r.name, v.name); set(r.top, `${size(v.used)} of ${size(v.total)}`); const f = v.used / Math.max(1, v.total); meter(r.fill, "width", f, 100 * f + "%"); } });
    const io = [["Read", rate(s.disk_read) + "/s"], ["Write", rate(s.disk_write) + "/s"], smart ? ["Health (SMART)", smart] : null];
    // All physical disks, shown only when they read differently from the startup volume above.
    if (s.disk_read_all != null && (rate(s.disk_read_all) !== rate(s.disk_read) || rate(s.disk_write_all) !== rate(s.disk_write))) io.splice(2, 0, ["All disks, read · write", `${rate(s.disk_read_all)}/s · ${rate(s.disk_write_all)}/s`]);
    swap(disk.extra, io.join(), () => [kvEl(io)]);
  }

  /** The Overview card is a glance, not the battery page: the charge, what the Mac is doing with it,
   *  and the temperature. Health, cycles and what charging gently saved live in Settings → Battery,
   *  where the numbers and the model behind them are. */
  function updateBatt(b, temps) {
    const bt = temps.find((t) => t.label.toLowerCase().includes("battery"));
    set(ov.batt.cv, pct(b.percent));
    const rows = [
      ["Status", b.full ? "Fully charged" : b.charging ? "Charging" : b.plugged && !b.on_ac ? "On battery (plugged)" : b.plugged ? "Plugged in" : "On battery"],
      b.minutes != null ? [b.charging ? "Time to full" : "Time left", hm(b.minutes)] : null,
      b.watts != null && (b.charging || b.watts > 0.05) ? [b.charging ? "Charging power" : "Power draw", b.watts.toFixed(1) + " W"] : null,
      bt ? ["Temperature", tmp(bt.c)] : b.temp_c != null ? ["Temperature", tmp(b.temp_c, 1)] : null,
    ];
    swap(ov.batt.body, Math.round(b.percent) + rows.join(), () => [
      bar(b.percent / 100, "--ok"),
      kvEl(rows),
      (() => { const d = el("div", "sub", "Health, cycles and what charging gently saved are in "); d.append(btn("Settings → Battery", () => call("open_settings", { section: "battery" }), "link inline"), "."); return d; })(),
    ]);
  }

  // Battery insights (F15-F19). One `battery_insights` call per 15 s while the card is visible;
  // the reply is drawn once per change (swap keys on the whole JSON).
  let battInAt = 0, battInData = null, battInBusy = false;
  function loadBattInsights(force) {
    if (battInBusy || (!force && Date.now() - battInAt < 15000)) return;
    battInAt = Date.now(); battInBusy = true;
    call("battery_insights").then((r) => { battInBusy = false; if (ok(r)) battInData = r; drawBattInsightsCard(); });
  }
  function drawBattInsightsCard() {
    const c = ov.battin, r = battInData;
    loadBattInsights(false);
    if (!r) { set(c.cv, "—"); swap(c.body, "loading", () => [el("div", "sub", "Reading the battery…")]); return; }
    const ch = r.charger || {}, cg = r.charge_graph || {}, sl = r.sleep || {}, ovn = r.overnight || {}, fc = r.forecast || {};
    const stNames = { charging: "Charging", full: "Fully charged", "on-adapter": "On adapter", "on-battery": "On battery", unknown: "Unknown" };
    const w = (v) => (v == null ? null : Number(v).toFixed(1) + " W");
    set(c.cv, stNames[ch.state] || "—");
    swap(c.body, JSON.stringify(r), () => {
      const out = [];
      const chRows = [["State", stNames[ch.state] || "—"]];
      if (ch.rated_watts != null) chRows.push(["Adapter", ch.rated_watts + " W"]);
      if (ch.pack_watts != null) chRows.push([ch.state === "charging" ? "Into the pack" : "Out of the pack", w(ch.pack_watts)]);
      if (ch.system_in_watts != null) chRows.push(["System draw", w(ch.system_in_watts)]);
      out.push(kvEl(chRows));
      if (ch.note) out.push(el("div", "msg err", ch.note));
      out.push(el("div", "sub", "Charge over the last " + Math.round((cg.minutes || 0) / 60) + " h"));
      if (cg.available && cg.rate_pct_per_h != null) {
        out.push(kvEl([["Rising at", Number(cg.rate_pct_per_h).toFixed(1) + " %/h"], cg.watts_avg != null ? ["Average power", w(cg.watts_avg)] : null]));
      } else out.push(el("div", "sub", cg.reason || "No charge graph yet."));
      out.push(el("div", "sub", "Sleep & wake"));
      if (sl.available) {
        const sRows = [["Last 24 h", `${sl.sleeps_24h} sleep${sl.sleeps_24h === 1 ? "" : "s"} · ${sl.darkwakes_24h} dark wake${sl.darkwakes_24h === 1 ? "" : "s"} · asleep ${dur(sl.asleep_24h_s || 0)}`]];
        if (sl.last_sleep) sRows.push(["Last sleep", (sl.last_sleep.reason || "?") + " · " + agoText(sl.last_sleep.ts)]);
        if (sl.last_wake) sRows.push(["Last wake", (sl.last_wake.reason || "?") + " · " + agoText(sl.last_wake.ts)]);
        if (sl.top_wake_reason) sRows.push(["Noisiest waker", sl.top_wake_reason]);
        out.push(kvEl(sRows));
      } else out.push(el("div", "sub", sl.reason || "Sleep diagnostics are off."));
      out.push(el("div", "sub", "Overnight drain"));
      if (ovn.available) {
        out.push(kvEl([["Loss", `${Number(ovn.drop_pct || 0).toFixed(1)}% over ${Number(ovn.hours || 0).toFixed(1)} h (${Number(ovn.rate_pct_per_h || 0).toFixed(2)} %/h)`], ovn.top_drainer ? ["Busiest app", ovn.top_drainer] : null]));
        out.push(el("div", "mut small", ovn.kind === "night" ? "From the last completed 23:00–07:00 night." : "From the longest gap-free recorded stretch that lost charge."));
      } else out.push(el("div", "sub", ovn.reason || "No overnight drain recorded."));
      out.push(el("div", "sub", "Aging forecast"));
      if (fc.available) {
        const fRows = [];
        if (fc.health_now != null) fRows.push(["Health now", Number(fc.health_now).toFixed(1) + "%" + (fc.cycles_now != null ? ` · ${fc.cycles_now} cycles` : "")]);
        if (fc.health_per_30d != null) fRows.push(["Trend", Number(fc.health_per_30d).toFixed(2) + "% per 30 days"]);
        if (fc.months_to_eol != null) fRows.push(["Reaches " + fc.eol_pct + "%", `about ${Math.round(fc.months_to_eol)} months${fc.eol_at ? " · " + niceDay(fc.eol_at) : ""}`]);
        out.push(kvEl(fRows));
      } else out.push(el("div", "sub", fc.reason || "No aging forecast yet."));
      return out;
    });
  }

  function updatePower(x) {
    const w = (v) => (Math.abs(v) < 10 ? v.toFixed(2) : v.toFixed(1)) + " W", mhz = (v) => (v >= 1000 ? (v / 1000).toFixed(2) + " GHz" : v.toFixed(0) + " MHz");
    set(ov.pwr.cv, x.system_w != null ? x.system_w.toFixed(0) + " W" : "");
    // A payload may omit any list: a missing one means no rows, not a thrown error that stops the Overview.
    const fans = x.fans || [], cpuMhz = x.cpu_mhz || [], power = x.power || [], voltage = x.voltage || [], current = x.current || [];
    const rows = [
      ...fans.map((f, i) => [`Fan ${fans.length > 1 ? i + 1 : ""}`.trim(), f.rpm > 0 ? `${f.rpm.toFixed(0)} rpm` : `off (${f.min.toFixed(0)}–${f.max.toFixed(0)} rpm)`]),
      ...cpuMhz.map(([n, v]) => [n, mhz(v)]),
      x.gpu_mhz != null ? ["GPU clock", mhz(x.gpu_mhz)] : null,
      ...power.map(([n, v]) => [n, w(v)]),
      ...voltage.map(([n, v]) => [n + " voltage", v.toFixed(2) + " V"]),
      ...current.map(([n, v]) => [n + " current", v.toFixed(2) + " A"]),
    ];
    swap(ov.pwr.body, rows.join(), () => [kvEl(rows)]);
  }

  /** One card per module; a card unticked in Customize (class "off") is not updated at all. */
  /** The VPN card: on or off, the tunnel behind the default route, and the exit location. */
  /** Days for a long connection, hours and minutes under it. */
  const durLong = (s) => (s >= 86_400 ? `${Math.floor(s / 86_400)}d ${Math.floor((s % 86_400) / 3600)}h` : dur(s));
  function updateVpnCard(d) {
    const s = d.snap, v = s.vpn, place = d.vpn_geo, ip = d.vpn_ip, mtu = d.vpn_mtu, up = d.vpn_up_s;
    const vd = d.vpn_detail || {}, services = vd.services || [], session = vd.session || null, bytes = vd.bytes || null;
    if (!ov.vpn.msg) ov.vpn.msg = el("div", "msg");
    ov.vpn.hidden = false;
    set($(".cv", ov.vpn), session || v ? "On" : "Off");
    // F8: the confirmed session (only when macOS itself says Connected), bytes on the tunnel, and
    // one connect/disconnect row per configured service. A refusal from `vpn_set` shows in `msg`.
    const key = JSON.stringify([v, place, ip, mtu, up == null ? null : Math.floor(up / 60), services, session, bytes]);
    swap(ov.vpn.body, key, () => {
      const rows = [["Status", session || v ? "Connected" : "Not connected"]];
      if (session) {
        rows.push(["Session", session.name || "VPN"]);
        if (session.interface) rows.push(["Interface", session.interface]);
        if (session.since) rows.push(["Up since", new Date(session.since * 1000).toLocaleString([], { hour: "2-digit", minute: "2-digit", month: "short", day: "numeric" })]);
      }
      if (v) {
        if (!session || session.interface !== v[0]) rows.push(["Interface", v[0]]);
        rows.push(["Tunnel address", v[1]]);
        if (place) rows.push(["Exit location", place]);
        if (ip) rows.push(["Public IP", ip]);
        if (mtu) rows.push(["MTU", `${mtu} bytes`]);
        if (up != null) rows.push(["Connected for", durLong(up)]);
      }
      if (bytes) rows.push(["Tunnel traffic", `↓ ${size(bytes[0])} · ↑ ${size(bytes[1])}`]);
      const out = [listEl(rows)];
      if (services.length) {
        out.push(el("div", "sub", "VPN services"));
        const svList = el("div", "list");
        services.forEach((sv) => {
          const li = el("div", "li"), on = sv.connected && (!session || session.name === sv.name);
          li.append(el("span", "", sv.name + (sv.enabled === false ? " (off)" : "")), btn(on ? "Disconnect" : "Connect", async (b) => {
            b.disabled = true; ov.vpn.msg.className = "msg";
            const r = await call("vpn_set", { name: sv.name, connect: !on }); b.disabled = false;
            if (done(r)) { ov.vpn.msg.textContent = ""; toast(on ? `Disconnect requested: ${sv.name}` : `Connect requested: ${sv.name}`); } else { ov.vpn.msg.className = "msg err"; ov.vpn.msg.textContent = errText(r); }
          }, "mini"));
          svList.append(li);
        });
        out.push(svList);
      }
      out.push(ov.vpn.msg);
      if (session && !place) out.push(el("div", "sub", "The exit location follows the public IP; the lookup runs every 15 minutes while a tunnel is up."));
      if (!v && !session) out.push(el("div", "sub", "A VPN shows here while its tunnel carries the default route."));
      return out;
    });
  }

  function updateOverview(d) {
    const simple = applyView(), on0 = (c) => !c.classList.contains("off");
    if (on0(ov.health)) ov.health.update(d);
    if (on0(ov.quick)) ov.quick.update(d);
    if (simple) { syncPluginSurfaces(); updateTiles(d); return; } // the simple view skips all the graphs
    syncPluginSurfaces();
    const s = d.snap, on = (c) => !c.classList.contains("off");
    if (on(ov.rings)) ov.rings.update(d);
    if (on(ov.cpu)) updateCpu(s);
    if (on(ov.mem)) updateMem(s);
    if (on(ov.net)) updateNet(s);
    if (on(ov.vpn)) updateVpnCard(d);
    if (on(ov.wifi)) { hide(ov.wifi, !s.wifi); if (s.wifi) updateWifi(s.wifi, d.wifi_roam); }
    if (on(ov.weather)) ov.weather.draw(d);
    if (on(ov.tm)) ov.tm.draw(d);
    if (on(ov.countdown)) drawCountdownCard();
    if (on(ov.hotspot)) drawHotspotCard(d);
    if (on(ov.disk)) updateDisk(s);
    if (on(ov.batt)) { hide(ov.batt, !s.battery); if (s.battery) updateBatt(s.battery, s.temps); }
    if (on(ov.battin)) { hide(ov.battin, !s.battery); if (s.battery) drawBattInsightsCard(); }
    if (on(ov.gpu)) {
      hide(ov.gpu, s.gpu == null);
      if (s.gpu != null) { set($(".ct", ov.gpu), s.gpu_name || "GPU"); set(ov.gpu.cv, pct(s.gpu)); ov.gpu.spark.set(s.gpu_hist, 100, false, s.gpu_hist_times, "pct"); const gpuRows = [...(s.gpu_temp != null ? [["Temperature", tmp(s.gpu_temp)]] : []), ...((s.gpus || []).length > 1 ? s.gpus.map((g, i) => [g.name || `GPU ${i + 1}`, g.usage == null ? "—" : pct(g.usage)]) : [])];
        swap(ov.gpu.extra, JSON.stringify(gpuRows), () => (gpuRows.length ? [kvEl(gpuRows)] : [])); }
    }
    if (on(ov.sens)) {
      hide(ov.sens, !s.temps.length);
      if (s.temps.length) {
        const rows = [...(s.thermal != null ? [["Thermal state", THERMAL[s.thermal] || "?"]] : []), ...(s.cpu_temp_max ? [["Hottest sensor", `${s.cpu_temp_max.label} · ${tmp(s.cpu_temp_max.c)}`]] : []), ...(s.low_power ? [["Low Power Mode", "On"]] : []), ...(sensorsOpen ? s.temps.map((x) => [x.label, tmp(x.c)]) : sensorRows(s.temps))];
        swap(ov.sens.body, sensorsOpen + rows.join(), () => {
          const t = el("button", "link", sensorsOpen ? "Group sensors" : `Show all ${s.temps.length}`); t.addEventListener("click", () => { sensorsOpen = !sensorsOpen; setPref("sensors", sensorsOpen ? "all" : "grouped"); updateOverview(lastDash); });
          return [listEl(rows), t];
        });
      }
    }
    const x = s.sensors, has = x && (x.fans?.length || x.power?.length || x.cpu_mhz?.length || x.voltage?.length || x.current?.length || x.gpu_mhz != null || x.system_w != null);
    if (on(ov.pwr)) { hide(ov.pwr, !has); if (has) updatePower(x); }
    if (on(ov.bt)) drawBtCard(d);
    if (on(ov.audio)) drawAudioCard(d);
    if (on(ov.clk)) {
      hide(ov.clk, !(d.clocks && d.clocks.length));
      if (d.clocks && d.clocks.length) { const rows = d.clocks.map((z) => { const t = clockTime(z); return t == null ? [z, "?"] : [z.split("/").pop().replace(/_/g, " "), t]; }); swap(ov.clk.body, rows.join(), () => [listEl(rows)]); }
    }
    if (on(ov.timeline)) ov.timeline.draw();
    if (on(ov.personal)) ov.personal.draw(d.personal);
  }

  /** macOS shares the Wi-Fi name only with apps allowed to use Location Services. The words live off screen
   *  with the id the button names, so VoiceOver reads why the button is there (it used to name nothing). */
  const nameWhy = () => {
    let n = $("#wifi-why");
    if (!n) {
      n = el("span", "", "macOS shares the Wi-Fi name only with apps allowed under Location Services. Top Frame never reads your location.");
      n.id = "wifi-why";
      n.style.cssText = "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)";
      document.body.append(n);
    }
    return n;
  };
  const nameBtn = (access) => {
    nameWhy();
    const b = el("button", "link inline", access === "ask" ? "Show name" : "Allow in Settings");
    b.setAttribute("aria-describedby", "wifi-why");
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
      list.replaceChildren(...(r.networks.length ? r.networks.map((n) => liRow(`${n.ssid || (r.name_access === "allowed" ? "Hidden network" : "Hidden or needs Location access")}${n.joined ? " (joined)" : ""}`, `${bandText(n.band)} · ch ${n.channel} · ${n.rssi} dBm · ${n.security}`)) : [el("div", "sub", "No networks found.")]));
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
  /** "not reported" when macOS withholds a Wi-Fi value (F9): RSSI 0, channel 0, band 0, empty phy. */
  const orNot = (v, raw) => (raw == null || raw === "" || raw === 0 ? "not reported" : v);
  const agoText = (ts) => {
    const s = Math.max(0, Math.floor(Date.now() / 1000) - (ts || 0));
    return s < 90 ? dur(s) + " ago" : s < 5400 ? Math.floor(s / 60) + " min ago" : s < 172800 ? Math.floor(s / 3600) + " h ago" : Math.floor(s / 86400) + " d ago";
  };
  function updateWifi(w, roam) {
    // macOS withholds the signal number as 0 while still joined: association is shown by the SSID /
    // BSSID, so an RSSI of 0 alone must not turn the card into "Not connected" (Astra F21).
    const r = ov.wifi.r, conn = w.on && (w.rssi !== 0 || !!(w.ssid || w.bssid));
    if (!ov.wifi.sw.disabled) ov.wifi.sw.checked = w.on;
    // Windows: the reading is there, a switch is not.
    ov.wifi.sws.forEach((n) => { n.hidden = lastDash?.platform?.os === "windows"; });
    ov.wifi.drawBack(w.on);
    const bars = !conn ? 0 : wifiBars(w.rssi);
    [...r.sig.children].forEach((b, i) => b.classList.toggle("on", i < bars));
    r.sig.classList.toggle("off", !conn);
    const q = !conn ? null : w.rssi === 0 ? ["Signal not reported", ""] : bars >= 4 ? ["Excellent", ""] : bars === 3 ? ["Good", ""] : bars === 2 ? ["Fair", "warn"] : bars === 1 ? ["Weak", "bad"] : ["Poor", "bad"];
    const qk = q ? q[0] : "";
    swap(r.q, qk, () => (q ? [chip(q[0], q[1])] : []));
    swap(r.name, !w.on ? "off" : !conn ? "idle" : w.ssid ? "n:" + w.ssid : "a:" + w.name_access, () => (
      !w.on ? ["Wi-Fi is off"] : !conn ? ["Not connected"] : w.ssid ? [w.ssid] : w.name_access === "allowed" ? ["Connected"] : w.name_access === "restricted" ? [el("span", "mut", "Name hidden by a profile on this Mac")] : [el("span", "mut", "Name hidden "), nameBtn(w.name_access)]));
    set(r.meta, conn ? `${w.rssi} dBm${w.snr ? ` · SNR ${w.snr} dB` : ""} · ${w.band ? bandText(w.band) + " · " : ""}${w.channel ? "channel " + w.channel : "channel not reported"}` : w.on ? (portable() ? "Pick a network in the system's network menu" : "Pick a network in Control Center") : lastDash?.platform?.os === "windows" ? "Switch it on in Windows to connect" : "Switch it on to connect");
    // F9: the full detail (BSSID, PHY mode, band, link speed, noise) with "not reported" for anything macOS hides.
    const rows = conn ? [
      ["BSSID", w.bssid || "not reported"],
      ["PHY mode", w.phy || "not reported"],
      ["Channel", orNot(String(w.channel), w.channel)],
      ["Band", w.band ? bandText(w.band) : "not reported"],
      ["Link speed", orNot(w.tx_rate ? w.tx_rate.toFixed(0) + " Mbit/s" : "", w.tx_rate)],
      ["Signal", orNot(w.rssi + " dBm", w.rssi)],
      ["Noise", orNot(w.noise + " dBm", w.noise)],
      ["Signal-to-noise", w.noise && w.rssi ? `${w.rssi - w.noise} dB` : "not reported"],
    ] : [];
    const log = roam || [], key = JSON.stringify([rows, log]) + "|" + Math.floor(Date.now() / 60000);
    swap(r.kv, key, () => {
      const out = [];
      if (rows.length) out.push(kvEl(rows));
      if (log.length) {
        out.push(el("div", "sub", "Roaming log"));
        out.push(listEl(log.map((e) => {
          const what = e.event === "joined" ? "joined" : e.event === "roamed" ? "new access point" : "network changed";
          return [`${e.ssid || e.bssid || "Network"} · ${what}`, agoText(e.ts)];
        })));
      } else if (conn) out.push(el("div", "sub", "No Wi-Fi changes recorded yet."));
      return out;
    });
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
  function buildNetwork() {
    const p = $("#p-net");
    p.append(el("div", "", ""), tpl(`<section class="card" id="dns-card" data-mac="1"><div class="ch">${badge("globe")}<div class="ct">DNS</div><div class="grow"></div><div class="cv mut small" id="dns-svc"></div></div>
      <div class="sub" id="dns-cur">Using the system default</div>
      <div class="pill"><select id="dns-sel" aria-label="DNS resolver"></select><button class="btn primary" id="dns-go">Apply</button></div>
      <div class="pill"><input type="text" id="dns-custom" placeholder="Custom: 1.1.1.1, 9.9.9.9"><button class="btn" id="dns-go2">Use</button></div>
      <div class="msg" id="dns-msg">Changing DNS asks for your administrator password.</div></section>`));
    p.firstChild.style.display = "contents"; p.firstChild.id = "net-live";
    // Data usage: today live, earlier days from the saved daily totals.
    const du = card("Data usage", "activity", "");
    tools.usage = { cv: du.cv, plan: el("div", "dplan"), bars: el("div", "ubars"), kv: el("div"), key: "", apps: el("div", "list"), akey: "" };
    const range = select([["1", "Today"], ["7", "7 days"], ["30", "30 days"]], () => pref("usage-range", "1"), (v) => { setPref("usage-range", v); tools.usage.akey = ""; if (lastDash) drawUsage(lastDash.snap); });
    range.setAttribute("aria-label", "Data usage time range");
    const head = el("div", "pill"); range.style.flex = "none"; range.style.width = "auto"; head.append(trafficOnly(el("div", "sub grow", "Apps")), range); tools.usage.range = range; trafficOnly(tools.usage.apps);
    du.append(tools.usage.plan, tools.usage.bars, tools.usage.kv, head, tools.usage.apps); p.append(du);
    // Live per-app bandwidth (#290): the tray keeps a rolling nettop window, so a poll is a rate,
    // not a cumulative total. Sortable: tap a header to rank by total, download, upload or name.
    // This only measures; blocking an app needs the Network Extension from #262, so there is no
    // Block button here.
    const na = card("Network by app", "activity", "");
    const naMsg = el("div", "sub", "Measuring…"), naList = el("div", "list"), naHead = el("div", "pill");
    // What `ss` cannot see, said where the list is read.
    const naLimits = el("div", "mut small", "Counts the TCP connections of your own programs. HTTP/3 and other users' traffic are not seen.");
    naLimits.hidden = true;
    let naSort = "bps", naLast = null;
    const naCols = { bps: "Total", rx_bps: "Download", tx_bps: "Upload", name: "App" };
    const naBtns = Object.entries(naCols).map(([k, label]) =>
      btn(label, () => { naSort = k; naBtns.forEach((b, j) => b.classList.toggle("primary", Object.keys(naCols)[j] === k)); drawByApp(); }, "mini"));
    naHead.append(el("span", "mut small", "Sort by"), ...naBtns);
    function drawByApp() {
      const r = naLast; if (!r) return;
      naLimits.hidden = lastDash?.platform?.os !== "linux";
      set(na.cv, r.top ? clean(r.top.name) : "");
      set(naMsg, [r.span_s ? `Over the last ${r.span_s.toFixed(0)} s.` : "Warming up — a rate needs a second reading.", r.monitor_only ? "Monitor only: Top Frame measures per-app traffic but cannot block an app's network." : ""].filter(Boolean).join(" "));
      const rows = (r.apps || []).slice().sort((a, b) => (naSort === "name" ? a.name.localeCompare(b.name) : b[naSort] - a[naSort]));
      naList.replaceChildren(...(rows.length
        ? rows.slice(0, 12).map((x, i) => liRow(`${i === 0 ? "▲ " : ""}${clean(x.name)}`, `↓ ${rate(x.rx_bps)}/s · ↑ ${rate(x.tx_bps)}/s`))
        : [liRow(r.span_s ? "Nothing is using the network" : "Measuring…", "")]));
    }
    const naTimer = setInterval(async () => {
      if (!na.isConnected) return clearInterval(naTimer);
      if (tab !== "net" || window.__hidden || !appTraffic()) return;
      const r = await call("net_mon");
      if (ok(r)) { naLast = r; drawByApp(); } else say(naMsg, r);
      drawHist();
    }, 2000);
    na.append(naHead, naMsg, naList);
    p.append(na);
    // App bandwidth history (#F32): per-app bytes over the last 7 days, sampled once a minute while
    // the live monitor above is reporting. Off by default: nothing is written, and nothing is read.
    const ah = card("App bandwidth history", "archive", "");
    const ahMsg = el("div", "sub", "Reading…"), ahKv = el("div"), ahBars = el("div", "ubars"), ahList = el("div", "list"), ahHead = el("div", "pill");
    let ahHours = 24, ahAt = 0, ahGen = 0;
    const ahSel = select([["1", "1 hour"], ["6", "6 hours"], ["24", "24 hours"], ["168", "7 days"]], () => String(ahHours), (v) => { ahHours = Number(v); ahAt = 0; ahGen += 1; drawHist(); });
    ahSel.setAttribute("aria-label", "Bandwidth history period");
    ahSel.style.flex = "none"; ahSel.style.width = "auto";
    ahHead.append(ahSel, el("span", "mut small", "The last 7 days are kept. Older samples are deleted automatically."));
    async function drawHist() {
      if (Date.now() - ahAt < 30000) return;   // a 30 s poll is plenty for a per-minute series
      ahAt = Date.now();
      const gen = ahGen;
      const r = await call("net_apps_history", { hours: ahHours });
      if (gen !== ahGen) return; // a newer period was picked while this reply was in flight
      if (!ok(r)) { say(ahMsg, r); return; }
      const apps = r.apps || [], buckets = r.buckets || [], empty = !r.enabled || !apps.length;
      ahMsg.className = "sub";
      set(ahMsg, !r.enabled ? "No history yet. Per-app bandwidth history is off; turn it on in Settings › Network, then open the Network tab to start recording." : empty ? "Nothing recorded in this period yet — it records while this tab is open." : "");
      set(ah.cv, r.enabled ? `${size(r.received)} ↓ · ${size(r.sent)} ↑` : "Off");
      ahKv.replaceChildren(...(empty ? [] : [kvEl([["Download", size(r.received)], ["Upload", size(r.sent)], ["Period", ahHours === 168 ? "7 days" : `${ahHours} hour${ahHours === 1 ? "" : "s"}`]])]));
      ahBars.hidden = buckets.length < 2;
      ahBars.style.gridTemplateColumns = `repeat(${Math.max(1, buckets.length)}, 1fr)`;
      const max = Math.max(1, ...buckets.map((x) => x.received + x.sent));
      ahBars.replaceChildren(...buckets.map((x) => {
        const col = el("div", "ub"), bar = el("i");
        bar.style.height = Math.max(3, (100 * (x.received + x.sent)) / max) + "%";
        col.title = `${new Date(x.ts * 1000).toLocaleString()} · ↓ ${size(x.received)} ↑ ${size(x.sent)}`;
        col.append(bar); return col;
      }));
      ahList.replaceChildren(...apps.slice(0, 8).map((a) => liRow(clean(a.name), `↓ ${size(a.received)} · ↑ ${size(a.sent)}`)));
    }
    ah.append(ahHead, ahMsg, ahKv, ahBars, ahList, el("div", "mut small", "One sample a minute, taken only while the network monitor is reporting. A minute with no traffic is left out, and anything past the top 8 apps that minute is grouped as other. A program that could not be named is grouped as unknown."));
    na.append(naLimits);
    p.append(ah);
    tools.netOpen = () => { if (!appTraffic()) return; drawHist(); call("net_mon").then((r) => { if (ok(r)) { naLast = r; drawByApp(); } }); };
    naBtns[0].classList.add("primary");
    $("#dns-go").addEventListener("click", () => applyDns("dns_set", { preset: $("#dns-sel").value }));
    $("#dns-go2").addEventListener("click", () => applyDns("dns_set_custom", { servers: $("#dns-custom").value }));
    $("#dns-custom").addEventListener("keydown", (e) => { if (e.key === "Enter") $("#dns-go2").click(); });
  }
  let usageDays = [], appDays = [], usageAt = 0, onSpeedStorage = () => {};
  /** Top apps for the chosen range, plus what no app was seen for (short connections). */
  function drawApps(s) {
    const u = tools.usage, n = Number(u.range.value), tot = new Map();
    const add = (list) => (list || []).forEach(([a, dn, up]) => { const t = tot.get(a) || [0, 0]; tot.set(a, [t[0] + dn, t[1] + up]); });
    if (n > 1) appDays.filter(([day]) => day >= isoDay(n - 1)).forEach(([, list]) => add(list));
    add(s.apps_today);
    const rows = [...tot].sort((a, b) => b[1][0] + b[1][1] - a[1][0] - a[1][1]).slice(0, 8).map(([a, [dn, up]]) => [a, `↓ ${size(dn)} ↑ ${size(up)}`]);
    const [ad, au] = s.apps_total || [0, 0], other = s.today_down + s.today_up - ad - au;
    if (n === 1 && rows.length && other > (s.today_down + s.today_up) * 0.02) rows.push(["Other (short connections)", size(other)]);
    const key = n + JSON.stringify(rows); if (u.akey === key) return; u.akey = key;
    u.apps.replaceChildren(...(rows.length ? rows.map(([a, b]) => liRow(a, b)) : [liRow(lastDash && lastDash.snap && (s.apps_total || [0, 0])[0] === 0 ? "Counting… (Settings › Network turns it on or off)" : "No traffic yet", "")]));
  }
  /** The monthly data plan: a meter with a mark for today, what is left, and where the month is heading. */
  function drawPlan(p) {
    const box = tools.usage.plan; box.hidden = !p; if (!p) return;
    const day = (iso) => new Date(iso + "T12:00").toLocaleDateString([], { month: "short", day: "numeric" });
    const left = p.limit - p.used, frac = p.used / Math.max(1, p.limit), over = p.pace != null && p.pace > p.limit;
    const month = (new Date(p.resets + "T12:00") - new Date(p.from + "T12:00")) / 864e5, gone = Math.min(1, Math.max(0, 1 - p.days_left / Math.max(1, month)));
    swap(box, JSON.stringify([size(p.used), p.limit, p.resets, p.days_left, p.since, p.pace && size(p.pace), p.level, p.only_metered]), () => {
      const line = bar(frac, p.level === 100 ? "--bad" : p.level === 80 || over ? "--warn" : ""), mark = el("b", "dplan-now"), gbs = (n) => `${Math.round(n / 1073741824)} GB`,
        words = `${p.used >= 1099511627776 ? gbs(p.used) : size(p.used)} of ${gbs(p.limit)} used`; // both in GB, as the plan is set
      line.setAttribute("role", "meter"); line.setAttribute("aria-label", "Data plan"); line.setAttribute("aria-valuemin", "0"); line.setAttribute("aria-valuemax", "100");
      line.setAttribute("aria-valuenow", String(Math.min(100, Math.round(frac * 100)))); line.setAttribute("aria-valuetext", words);
      mark.style.left = gone * 100 + "%"; mark.title = "Today, if you spread the plan evenly";
      const head = wrapEl("dplan-head", el("b", "", "Data plan"), el("span", "mut small", p.only_metered ? "Hotspots and metered Wi-Fi" : "All networks"), el("span", "dplan-used", words));
      const rows = [[left >= 0 ? "Left" : "Over the plan", size(Math.abs(left)) + (left > 0 && p.days_left > 1 ? ` · ${size(left / p.days_left)} a day` : "")], ["Starts again", `${day(p.resets)} · ${p.days_left === 1 ? "tomorrow" : `in ${p.days_left} days`}`]];
      if (p.pace != null) rows.push(["At this pace", size(p.pace) + (over ? ", more than the plan" : "")]);
      if (p.since) rows.push(["Counted since", day(p.since)]);
      return [head, wrapEl("dplan-bar", line, mark), kvEl(rows)];
    });
  }
  function drawUsage(s) {
    const u = tools.usage; if (!u) return;
    drawPlan(s.plan);
    if (Date.now() - usageAt > 60000) { usageAt = Date.now(); call("usage_history").then((h) => { if (ok(h)) { usageDays = Array.isArray(h) ? h : h.days || []; appDays = h.app_days || []; u.key = ""; u.akey = ""; } }); }
    drawApps(s);
    // One bar per day of the chosen range; a day with no saved total is an empty bar, not a missing one.
    const n = Math.max(1, Number(u.range.value) || 1), saved = new Map(usageDays.map((x) => [x[0], x]));
    const week = Array.from({ length: n }, (_, i) => (i === n - 1 ? ["today", s.today_down, s.today_up] : saved.get(isoDay(n - 1 - i)) || [isoDay(n - 1 - i), 0, 0]));
    const sum = (list) => list.reduce((a, [, dn, up]) => a + dn + up, 0);
    const key = n + week.map((x) => x[1] + x[2]).join();
    set(u.cv, size(s.today_down + s.today_up) + " today");
    if (key === u.key) return; u.key = key;
    const max = Math.max(1, ...week.map(([, dn, up]) => dn + up));
    u.bars.hidden = week.length < 2; // one day is the row below, not a chart
    u.bars.replaceChildren(...week.map(([day, dn, up]) => {
      const col = el("div", "ub"), bar = el("i"), lbl = day === "today" ? "Today" : new Date(day + "T12:00").toLocaleDateString(undefined, { weekday: "short" });
      bar.style.height = Math.max(3, (100 * (dn + up)) / max) + "%"; col.title = `${lbl}: ↓ ${size(dn)} ↑ ${size(up)}`;
      col.append(bar, el("span", "", lbl)); return col;
    }));
    // "Last 1 days" is not a range; with only today, the row above already says it.
    const rows = [["Today", `↓ ${size(s.today_down)} ↑ ${size(s.today_up)}`]];
    if (week.length > 1) rows.push([`Last ${week.length} days`, size(sum(week))]);
    if (usageDays.length > week.length) rows.push([`Last ${usageDays.length + 1} days`, size(sum(usageDays) + s.today_down + s.today_up)]);
    u.kv.replaceChildren(kvEl(rows));
  }
  // Cards of the Network tab live across ticks: only what changed is touched, so nothing flickers.
  const netCards = new Map(), netParts = {};
  let netHosts = "";
  /** The node for `name`, rebuilt only when `key` changes, and not while the pointer is held on it. */
  const keyed = (name, key, build) => { const k = netParts[name]; if (k && (k.key === key || held(k.node))) return k.node; const node = build(); netParts[name] = { key, node }; return node; };
  // Hover text for the two readings on a ping card that are not plain words.
  const PING_WORDS = { Jitter: "How much the ping time varies. Calls and games stutter when it is high.", "Packet loss": "The share of pings that got no reply" };
  function hostCard(t, i) {
    let c = netCards.get(i);
    if (!c) {
      c = card(hostLabel(t.host), "activity", ""); c.classList.add("hostc"); c.tabIndex = -1;
      c.q = el("span"); $(".ct", c).after(c.q);
      c.sp = sparkEl(); c.kv = el("div"); c.append(c.sp, c.kv);
      netCards.set(i, c);
    }
    set(c.cv, t.last == null ? (t.samples ? "lost" : "…") : ms(t.last));
    c.cv.title = t.last == null && t.fail ? t.fail : "";
    const q = quality(t), qk = q ? q.join() : "";
    swap(c.q, qk, () => (q ? [chip(q[0], q[1])] : []));
    c.sp.set(t.hist, 0, false, t.hist_times, "ms");
    const any = t.loss < 100, m = (v) => ms(any ? v : null);
    const kv = [["Average", m(t.avg)], ["Min / Max", `${m(t.min)} / ${m(t.max)}`], ["Jitter", m(t.jitter)], ["Packet loss", t.loss.toFixed(1) + "%"], t.via_tcp ? ["Measured by", "TCP 443 (ICMP blocked, e.g. by a VPN)"] : null];
    swap(c.kv, kv.filter(Boolean).map((x) => x[1]).join(), () => {
      const box = kvEl(kv);
      [...box.children].forEach((x) => { const why = PING_WORDS[x.textContent]; if (why) x.title = why; });
      return [box];
    });
    return c;
  }
  let netExtra = null, netExtraAt = 0;
  // Public resolvers Top Frame can switch to in one click (same names as `topframe dns <preset>`).
  const RESOLVER_NAME = { "1.1.1.1": "Cloudflare", "1.0.0.1": "Cloudflare", "8.8.8.8": "Google", "8.8.4.4": "Google", "9.9.9.9": "Quad9", "149.112.112.112": "Quad9" };
  const hostLabel = (h) => (RESOLVER_NAME[h] ? `${RESOLVER_NAME[h]} (${h})` : h);
  const DNS_PRESET_OF = { "1.1.1.1": "cloudflare", "1.0.0.1": "cloudflare", "8.8.8.8": "google", "8.8.4.4": "google", "9.9.9.9": "quad9", "149.112.112.112": "quad9", "94.140.14.14": "adguard", "94.140.15.15": "adguard" };
  function dnsLatencyList(rows) {
    const l = el("div", "list"), best = rows.filter((r) => r.ms != null).reduce((a, r) => (!a || r.ms < a.ms ? r : a), null);
    rows.forEach((r) => {
      const li = liRow(hostLabel(r.server) + (r.system ? "  (system)" : "") + (r === best && rows.length > 1 ? " · fastest" : ""), r.ms == null ? "no reply" : ms(r.ms)), preset = !r.system && !portable() && DNS_PRESET_OF[r.server];
      // The tag says which resolver was asked: the Mac's own setting, or a public one queried directly.
      if (r.system) li.title = plainText("The DNS server your Mac uses by default");
      if (preset && r.ms != null) {
        const b = btn("Use", async () => { b.disabled = true; const x = await call("dns_set", { preset }); b.disabled = false; toast(done(x) ? `DNS: ${preset}` : errText(x), !done(x)); if (done(x)) loadDns(); }, "mini qb");
        b.title = `Use ${preset} for this network (asks for your password)`; b.setAttribute("aria-label", `Use ${r.server} as DNS`);
        li.insertBefore(b, li.lastChild);
      }
      l.append(li);
    });
    return l;
  }
  function renderNet(d, quiet) {
    drawUsage(d.snap);
    const p = d.ping, out = [], st = p.captive.state;
    if (st === "portal") {
      out.push(keyed("banner", st + p.captive.url, () => {
        const b = el("div", "banner"); b.append(el("b", "", "Captive portal: sign in to use this network"));
        if (p.captive.url) { const url = p.captive.url; b.append(btn("Open login", () => call("open_url", { url }).then(failToast), "primary")); }
        return b;
      }));
    } else if (st === "offline") out.push(keyed("banner", st, () => { const b = el("div", "banner bad"); b.append(el("b", "", "No connection")); return b; }));
    const hosts = p.targets.map((t) => t.host).join();
    if (hosts !== netHosts) { netHosts = hosts; netCards.clear(); }
    p.targets.forEach((t, i) => out.push(hostCard(t, i)));
    if (!p.targets.length) out.push(keyed("empty", "", () => { const n = tpl('<div class="empty"><b>No hosts are set</b>Add up to four under Hosts in Settings › Network to see their ping, loss and latency here.</div>'); n.append(wrapEl("pill", btn("Open Hosts in Settings", () => call("open_settings", { section: "ping" }), "mini"))); return n; }));
    if (p.dns.length) {
      const c = keyed("dns", "", () => bodyCard("DNS latency", "globe")); c.hidden = false;
      swap(c.body, JSON.stringify(p.dns), () => [dnsLatencyList(p.dns)]);
      out.push(c);
    }
    if (d.net_up) {
      // Reliability: share of time up (from the outage log), then the last outages.
      const upTxt = (v) => (v >= 99.995 ? "100" : v.toFixed(v >= 99 ? 2 : 1)) + "%", up = d.net_up.map(upTxt);
      out.push(keyed("out", JSON.stringify([d.outages, up]), () => {
        const c = card("Reliability", "bell", up[0]);
        c.append(kvEl([["Up, last 24 hours", up[0]], ["Up, last 7 days", up[1]]]));
        c.append(btn("Export outages (CSV)", async () => { const r = await call("outages_export"); toast(ok(r) ? "Saved to Downloads" : errText(r), !ok(r)); }));
        const o = d.outages || [];
        c.append(o.length ? wrapEl("", el("div", "sub", "Recent outages"), listEl(o.map((x) => [new Date(x.start * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), x.end ? (x.end === x.start ? "unknown length" : dur(x.end - x.start)) : "ongoing"]))) : el("div", "sub", "No outages logged. Top Frame notes one when every host stops answering."));
        return c;
      }));
    }
    if (!quiet && Date.now() - netExtraAt > 15000) { netExtraAt = Date.now(); call("net_extra").then((x) => { if (ok(x)) { netExtra = x; defaultIface = x.iface || ""; if (tab === "net" && lastDash) renderNet(lastDash); } }); }
    const nx = netExtra;
    if (nx && (nx.gateway || nx.vpn)) {
      out.push(keyed("route", JSON.stringify([nx.gateway, nx.vpn]), () => {
        const c = card("Router and VPN", "globe", nx.vpn ? "VPN on" : "");
        c.append(kvEl([nx.gateway ? ["Router", nx.gateway] : null, ["VPN", nx.vpn ? `${nx.vpn[0]} · ${nx.vpn[1]}` : "Off"]]));
        return c;
      }));
    }
    const ifs = d.snap.ifaces;
    if (ifs.length || p.public_ip) {
      out.push(keyed("addr", JSON.stringify([ifs, p.public_ip]), () => {
        const c = card("Addresses", "net"), rows = ifs.map((i) => [i.name, i.ips.join(", ")]);
        if (p.public_ip) rows.unshift(["Public", p.public_ip]);
        const l = listEl(rows);
        $$(".li", l).forEach((r) => { r.classList.add("copy"); r.title = "Click to copy"; r.tabIndex = 0; r.setAttribute("role", "button"); r.addEventListener("click", () => copyToast(r.lastChild.textContent)); r.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); r.click(); } }); });
        c.append(l); return c;
      }));
    }
    // Only new or gone cards move: replacing them all restarted the icon animation and dropped the focus every second.
    const live = $("#net-live"), kids = live.children;
    [...kids].forEach((k) => out.includes(k) || k.remove());
    out.forEach((n, i) => { if (kids[i] !== n) live.insertBefore(n, kids[i] || null); });
  }
  async function loadDns() {
    const info = await call("dns_info"), msg = $("#dns-msg");
    if (!ok(info)) {
      // Say so, let the next visit retry, and keep Apply off: there is no preset to apply.
      netInit = false; say(msg, info); msg.append(" ", btn("Retry", () => loadDns()));
      $("#dns-go").disabled = true; return;
    }
    msg.className = "msg"; msg.textContent = "Changing DNS asks for your administrator password.";
    $("#dns-go").disabled = !info.presets.length;
    set($("#dns-svc"), info.service ? `${info.service} · ${info.interface}` : "no active service");
    set($("#dns-cur"), info.active ? `Using ${info.active} (active) · ${info.servers.join(", ")}` : info.servers.length ? "Using " + info.servers.join(", ") : "Using the system default");
    const sel = $("#dns-sel"), was = sel.value;
    sel.replaceChildren(...info.presets.map((x) => { const o = el("option", "", (x === "default" ? "System default" : x) + (x === info.active ? " (active)" : "")); o.value = x; return o; }));
    const pick = [was, info.active].find((x) => x && info.presets.includes(x)); if (pick) sel.value = pick; // not always the first one
  }
  async function applyDns(cmd, args) {
    const msg = $("#dns-msg"), btns = $$("#dns-card .btn");
    btns.forEach((b) => (b.disabled = true)); msg.className = "msg"; msg.textContent = "Waiting for authorization…";
    const r = await call(cmd, args);
    btns.forEach((b) => (b.disabled = false));
    say(msg, ok(r) && typeof r === "string" ? r : { __error: errText(r) }, r); if (ok(r) && typeof r === "string") loadDns();
  }

  // ---- Processes tab
  // Activity Monitor style: Quit asks twice so a stray click never ends a process.
  let armed = null;
  const procCards = {};
  const quitBtn = (r) => {
    const live = () => armed && armed.pid === r.pid && armed.until > Date.now();
    const b = btn("Quit", async () => {
      if (live()) { armed = null; const x = await call("proc_quit", { pid: r.pid }); toast(ok(x) ? `Asked ${clean(r.name)} to quit` : errText(x), !ok(x)); return; }
      armed = { pid: r.pid, until: Date.now() + 3500 }; b.sync(); toast(`Press Quit again to quit ${clean(r.name)}`);
    }, "mini danger qb");
    b.setAttribute("aria-label", `Quit ${clean(r.name)}`);
    // The name stays on the button: a screen reader hears which process the armed Quit will end.
    b.sync = () => { const on = !!live(); set($("span", b), on ? "Sure?" : "Quit"); b.setAttribute("aria-label", on ? `Confirm quit of ${clean(r.name)}` : `Quit ${clean(r.name)}`); b.classList.toggle("armed", on); }; // a stale "Sure?" falls back after 3.5 s
    b.sync();
    return b;
  };
  const signalBtn = (r, signal, label, danger = false, title = "") => Object.assign(btn(label, async () => {
    if (signal === "kill" && !(await window.TopFrameDialogs.confirm(`Force quit ${clean(r.name)} (pid ${r.pid})? Unsaved work may be lost.`, { title: "Force quit process?", confirmLabel: "Force quit", danger: true }))) return;
    // A dashboard pause comes back on by itself after 5 minutes (or when Top Frame quits).
    const x = await call("proc_signal", { pid: r.pid, signal, ...(signal === "stop" ? { resume_after: 300 } : {}) });
    toast(ok(x) ? (signal === "stop" ? `${clean(r.name)} paused for 5 min` : `${clean(r.name)}: ${label.toLowerCase()}`) : errText(x), !ok(x)); pollProcs();
  }, `mini${danger ? " danger" : ""}`), { title });
  const reniceControl = (r) => {
    const w = el("span", "proc-nice"), n = el("input"); n.type = "number"; n.min = 0; n.max = 20; n.step = 1; n.value = 10;
    n.title = "Lower this process's priority: 0 normal, 20 lowest. Raising priority needs an administrator, so it is not offered."; n.setAttribute("aria-label", `Priority for ${r.name}`);
    const b = btn("Set priority", async () => {
      const v = Number(n.value);
      if (n.value.trim() === "" || !Number.isInteger(v) || v < 0 || v > 20) { toast("Enter a priority from 0 to 20 (higher is lower priority)", true); return; }
      const x = await call("proc_renice", { pid: r.pid, nice: v }); toast(done(x) ? `${clean(r.name)} priority ${v}` : errText(x), !done(x));
    }, "mini"); w.append(n, b); return w;
  };

  let procSnapshot = null, procRequest = null;
  async function pollProcs() {
    if (window.__hidden || procRequest) return; // do not accumulate expensive overlapping samples
    procRequest = call("procs");
    try {
      const p = await procRequest;
      if (!ok(p)) return;
      procSnapshot = p;
      if (!window.__hidden && tab === "proc") { renderProcs(p); renderPaused(await call("proc_resumes")); }
    } finally { procRequest = null; }
  }

  // Processes paused from here, with the time left before each one resumes.
  function renderPaused(list) {
    if (!Array.isArray(list)) return;
    let box = $("#proc-paused");
    if (!box) { box = el("div", "list"); box.id = "proc-paused"; $("#p-proc").prepend(box); }
    hide(box, !list.length);
    swap(box, list.map((p) => p.pid).join(), () => list.map((p) => {
      const li = liRow(`Paused · pid ${p.pid}`, "");
      li.append(btn("Resume", async () => { const x = await call("proc_signal", { pid: p.pid, signal: "cont" }); toast(ok(x) ? "Resumed" : errText(x), !ok(x)); pollProcs(); }, "mini"));
      return li;
    }));
    list.forEach((p, i) => set(box.children[i]?.children[1], `resumes in ${Math.floor(p.secs / 60)}:${String(p.secs % 60).padStart(2, "0")}`));
  }

  function procRow(r) {
    const li = liRow(clean(r.name), ""), val = li.lastChild, q = quitBtn(r); li.title = "pid " + r.pid; li.tabIndex = 0; li.classList.add("proc-row");
    const more = btn("", () => { const open = li.classList.toggle("open"); more.setAttribute("aria-expanded", open); }, "mini qb more", "more"); more.setAttribute("aria-label", `More actions for ${clean(r.name)}`); more.setAttribute("aria-expanded", "false"); more.title = "Pause, resume, terminate or deprioritize";
    li.insertBefore(wrapEl("qbs", q, more), val); li.append(wrapEl("pill proc-actions", signalBtn(r, "stop", "Pause"), signalBtn(r, "cont", "Resume"), signalBtn(r, "term", "Terminate", true, "Asks the process to end (SIGTERM)"), signalBtn(r, "kill", "Force quit", true, "Ends it at once (SIGKILL). Unsaved work is lost"), reniceControl(r)));
    li.sync = (text) => { set(val, text); q.sync(); };
    return li;
  }
  /** Puts `rows` into `list` in that order. Nothing moves while the pointer is held on the list, and the focused
   *  row stays where it is: moving a node drops its focus, so the others go around it. */
  function arrange(list, rows) {
    const old = [...list.children];
    if (held(list) || (rows.length === old.length && rows.every((n, i) => old[i] === n))) return;
    const was = old.findIndex((n) => n.contains(document.activeElement)), at = rows.indexOf(old[was]);
    old.forEach((n) => rows.includes(n) || n.remove());
    if (at >= 0) { old[was].before(...rows.slice(0, at)); old[was].after(...rows.slice(at + 1)); return; }
    list.append(...rows);
    if (was >= 0) rows[Math.min(was, rows.length - 1)]?.focus({ preventScroll: true });
  }

  function renderProcs(p) {
    const host = $("#p-proc");
    if (p.error) { if (!tools.procErr) { tools.procErr = el("div", "msg err"); host.prepend(tools.procErr); } set(tools.procErr, p.error); }
    else if (tools.procErr) { tools.procErr.remove(); tools.procErr = null; }
    // One row per process, kept while it stays in the ranking: a click, an open "More" panel, the hover and
    // the focus survive every new sample, and only the values and the order change.
    // The cards are there from the first click; their rows follow with the first sample.
    const mk = (title, ico, rows, f, empty = "Nothing to show") => {
      let c = procCards[title];
      if (!c) { c = procCards[title] = card(title, ico); c.rows = new Map(); c.list = el("div", "list"); c.none = el("div", "sub"); c.append(c.list, c.none); }
      c.rows = new Map(rows.map((r) => { const key = r.pid + ":" + r.name, li = c.rows.get(key) || procRow(r); li.sync(f(r)); return [key, li]; }));
      arrange(c.list, [...c.rows.values()]);
      hide(c.list, !c.list.children.length); hide(c.none, !c.list.hidden); set(c.none, procSnapshot ? empty : "Measuring…");
      return c;
    };
    let live = $("#proc-live");
    if (!live) {
      live = el("div"); live.id = "proc-live"; live.style.display = "contents"; host.prepend(live);
      const f = el("input"); f.type = "search"; f.className = "find proc-find"; f.placeholder = "Filter by name"; f.setAttribute("aria-label", "Filter processes by name");
      f.addEventListener("input", () => { clearTimeout(f.t); f.t = setTimeout(() => { if (procSnapshot) renderProcs(procSnapshot); }, 150); });
      tools.procQ = f; host.prepend(f);
    }
    const q = tools.procQ.value.trim().toLowerCase(), only = (rows) => (q ? rows.filter((r) => clean(r.name).toLowerCase().includes(q)) : rows);
    const cards = [
      mk("Top CPU", "cpu", only(p.cpu), (r) => r.cpu.toFixed(1) + "%"),
      mk("Top memory", "mem", only(p.mem), (r) => size(r.mem)),
      mk("Top disk activity", "disk", only(p.disk.filter((r) => r.io > 0)), (r) => rate(r.io) + "/s", "No active disk I/O right now."),
    ];
    if (cards.some((c, i) => live.children[i] !== c) || live.children.length !== cards.length) live.replaceChildren(...cards);
    if (!procsMoreBuilt) {
      procsMoreBuilt = true;
      const c = macOnly(card("Network and energy", "activity")); c.append(el("div", "sub", "These need a short measurement (about 2 seconds)."));
      const out = el("div", "list"), row = el("div", "pill");
      // A failed probe shows its error; the empty-state line is for a probe that worked and found nothing.
      const probe = (label, cmd, empty, rowOf) => btn(label, async (b) => {
        b.disabled = true; out.replaceChildren(liRow("Measuring for about 2 seconds…", "")); const r = await call(cmd); b.disabled = false;
        out.replaceChildren(...(!ok(r) ? [el("div", "msg err", errText(r))] : r.length ? r.map(rowOf) : [liRow(empty, "")]));
      });
      row.append(
        probe("Top network", "top_net", "Nothing is using the network", (x) => liRow(clean(x.name), rate(x.bps) + "/s")),
        probe("Top energy", "top_energy", "Nothing drew measurable power in the 2-second sample", (x) => liRow(clean(x.name), `${x.power.toFixed(1)} Energy Impact`)),
      );
      c.append(row, out, el("div", "sub", "Energy Impact is Activity Monitor's score for how much power an app uses. Higher values drain the battery faster.")); host.append(c);
      const am = macOnly(el("div", "pill")); am.style.margin = "4px 2px 0";
      am.append(btn("Open Activity Monitor", () => call("open_activity_monitor").then(failToast), "", "activity"));
      host.append(am);
    }
  }

  // ---- Tools tab (built once)
  function buildTools() {
    const p = $("#p-tools");
    // Cards are cheap to add and hard to find. Five labelled clusters beat a 16-card column.
    const sec = (title, one) => { const s = el("section", "tsec" + (one ? " one" : "")); s.append(el("h2", "", title)); p.append(s); return s; };
    tools.sec = { mode: sec("Mode", true), focus: sec("Focus"), power: sec("Power"), bar: sec("Menu bar and Mac"), plugins: sec("Plugins") };
    const speed = card("Speed test", "gauge"), sRow = el("div", "pill"), sRes = el("div", "speed-res");
    const sOut = el("div", "msg", "Measures download, then upload, with Apple's networkQuality and reports throughput and latency under load. About 30–60 s; fast lines use 1 GB or more.");
    const lat = (v) => (v == null ? "—" : ms(v));
    const mbps = (v) => (Number.isFinite(v) ? `${v.toFixed(0)} Mbit/s` : "—");
    const showSpeed = (r) => {
      const g = r.grade;
      sRes.replaceChildren(...(g ? [chip("Bufferbloat " + g, /^[CDF]/.test(g) ? "bad" : g === "B" ? "warn" : "")] : []), kvEl([
        ["Download", mbps(r.down_mbps)], ["Upload", mbps(r.up_mbps)],
        ["Latency idle", lat(r.rtt_ms)], ["While downloading", lat(r.down_lat_ms)], ["While uploading", lat(r.up_lat_ms)],
        r.wifi_link ? ["Wi-Fi link", `${r.wifi_link.toFixed(0)} Mbit/s · ${r.wifi_rssi} dBm · ${bandText(r.wifi_band)}`] : null,
        ["Connection", `${r.kind || "unknown"}${r.iface ? " (" + r.iface + ")" : ""} · ${Number.isFinite(r.data_mb) ? r.data_mb.toFixed(0) + " MB used" : "data used unknown"}`]]));
    };
    // networkQuality reports no phases while it runs, so the line shows elapsed time only (#64).
    const runSpeed = async (b, force) => {
      b.disabled = true; cancel.hidden = false; sOut.className = "msg"; sRes.replaceChildren(); const t0 = Date.now();
      const tk = setInterval(() => (sOut.textContent = `Measuring… ${Math.round((Date.now() - t0) / 1000)} s`), 500);
      const r = await call("speed_test", force ? { force: true } : null); clearInterval(tk); b.disabled = false; cancel.hidden = true;
      say(sOut, r, ok(r) && (r.verdict || "Done"));
      if (!ok(r) && /metered/i.test(errText(r))) sOut.append(" ", btn("Run anyway", () => runSpeed(b, true), "mini"));
      if (ok(r)) { showSpeed(r); saveSpeed(r); drawWeek(); }
    };
    const run = btn("Run speed test", (b) => runSpeed(b, false), "primary", "play");
    const cancel = btn("Cancel", async () => { const r = await call("speed_test_cancel"); if (!done(r)) toast(errText(r), true); }, "danger"); cancel.hidden = true;
    sRow.append(run, cancel);
    const speedHist = el("div", "list");
    const num = (v) => typeof v === "number" && Number.isFinite(v);
    // Old or hand-edited history must never break the Tools tab (#70, #92): keep only well-formed rows.
    const histGet = () => { try { const rows = JSON.parse(localStorage.getItem("bw-speed") || "[]"); return Array.isArray(rows) ? rows.filter((x) => x && num(x.t) && num(x.d) && (x.u == null || num(x.u))) : []; } catch (_) { return []; } };
    tools.lastSpeed = () => { const r = histGet()[0]; return r ? r.d.toFixed(0) + " Mbit/s" : ""; };
    const saveSpeed = (r) => { if (!num(r.down_mbps)) return; try { localStorage.setItem("bw-speed", JSON.stringify([{ t: Date.now(), d: r.down_mbps, u: num(r.up_mbps) ? r.up_mbps : null, g: r.grade || null }, ...histGet()].slice(0, 8))); } catch (_) { /* private mode */ } };
    let speedAll = false, logged = 0;
    const clearSpeed = async () => {
      if (!(await window.TopFrameDialogs.confirm("Delete every saved speed test result? This cannot be undone.", { title: "Clear speed history?", confirmLabel: "Clear", danger: true }))) return;
      const r = await call("speed_log_clear"); if (!done(r)) { toast(errText(r), true); return; }
      try { localStorage.removeItem("bw-speed"); } catch (_) { /* private mode */ }
      drawWeek();
    };
    const drawSpeed = () => {
      const all = histGet(), h = speedAll ? all : all.slice(0, 5);
      speedHist.replaceChildren(...(all.length ? [el("div", "sub", "Recent results")] : []), ...h.map((x) => liRow(new Date(x.t).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), `↓ ${x.d.toFixed(0)} · ↑ ${num(x.u) ? x.u.toFixed(0) : "—"} Mbit/s${x.g ? " · " + x.g : ""}`)),
        ...(all.length > 5 ? [btn(speedAll ? "Show fewer" : `Show all ${all.length}`, () => { speedAll = !speedAll; drawSpeed(); }, "link")] : []));
      clear.hidden = !all.length && !logged;
    };
    const clear = btn("Clear history", clearSpeed, "mini");
    onSpeedStorage = drawSpeed;
    drawSpeed();
    // The last 7 days of results (manual and scheduled), one bar each, tallest = fastest download.
    const week = el("div", "history-chart"), weekMsg = el("div", "sub"), weekRow = el("div", "speed-week"); weekRow.append(weekMsg, clear);
    const drawWeek = async () => {
      const r = await call("speed_log");
      const rows = ok(r) && Array.isArray(r) ? r.filter((x) => x && num(x.t) && num(x.down)) : [];
      logged = rows.length; drawSpeed();
      barChart(week, rows, (x) => x.down, (x) => `${new Date(x.t * 1000).toLocaleString()}: ↓ ${x.down.toFixed(0)} Mbit/s`);
      const low = Math.min(...rows.map((x) => x.down)).toFixed(0), high = Math.max(...rows.map((x) => x.down)).toFixed(0);
      weekMsg.textContent = rows.length ? `Last 7 days: ${rows.length} result${rows.length === 1 ? "" : "s"}, ↓ ${low === high ? high : `${low}–${high}`} Mbit/s` : "No results yet. Run a test, or schedule one in Settings.";
      hide(weekMsg, !rows.length && histGet().length > 0); // older results are listed above
    };
    hide(week, true);
    speed.append(sRow, sOut, sRes, speedHist, week, weekRow);

    // Charge limit (AlDente): macOS's own limit, so it holds while the Mac sleeps or Top Frame is closed.
    const chg = card("Charge limit", "batt", ""), cRow = el("div", "pill"), cMsg = el("div", "msg");
    const chgNote = "Stops charging at the level you pick. macOS holds it even while the Mac sleeps or Top Frame is closed. 80% suits a Mac that stays plugged in.";
    const drawCharge = (r) => {
      cMsg.className = "msg";
      if (!ok(r)) { say(cMsg, r); return; }
      if (!r.supported) { cMsg.textContent = "This Mac has no charge limit (a Mac laptop with macOS 26.4 or later has one)."; cRow.replaceChildren(); set(chg.cv, ""); return; }
      set(chg.cv, r.limit >= 100 ? "Off" : r.limit + "%"); cMsg.textContent = chgNote;
      const pick = (l) => btn(l >= 100 ? "Off" : l + "%", async (x) => { x.disabled = true; const q = await call("charge_set", { limit: l }); drawCharge(ok(q) ? q : r); if (!ok(q)) say(cMsg, q); }, l === r.limit ? "primary" : "");
      cRow.replaceChildren(...r.limits.map(pick), ...(r.limit < 100 ? [btn("Charge to 100% once", async (x) => { x.disabled = true; const q = await call("charge_full"); x.disabled = false; if (ok(q)) toast("Charging to 100% this time"); else say(cMsg, q); })] : []));
    };
    cMsg.textContent = "Reading the charge limit…";
    chg.append(cRow, cMsg);

    const power = card("Power", "power"), pRow = el("div", "pill");
    pRow.append(macOnly(btn("Sleep display", () => call("power_action", { action: "display" }).then(failToast))), btn("Sleep Mac", async () => { if (!(await window.TopFrameDialogs.confirm(plainText("Sleep the Mac now? Downloads, calls and any running job stop until you wake it."), { title: plainText("Sleep the Mac?"), confirmLabel: "Sleep", danger: true }))) return; failToast(await call("power_action", { action: "sleep" })); }), btn("Lock screen", () => call("power_action", { action: "lock" }).then(failToast)));
    const lpRow = macOnly(el("div", "pill"));
    lpRow.append(el("span", "sub", "Low Power Mode for"), ...[[30, "30 min"], [60, "1 h"], [120, "2 h"]].map(([m, label]) => btn(label, async () => { const r = await call("low_power_timer", { minutes: m }); toast(done(r) ? `Low Power Mode for ${label}` : errText(r), !done(r)); }, "mini")), btn("Cancel timer", async () => { const r = await call("low_power_timer", {}); toast(done(r) ? "Low Power timer cancelled" : errText(r), !done(r)); }, "mini"));
    power.append(pRow, lpRow);

    const tr = card("Traceroute", "globe"), trIn = el("input"), trOut = el("div", "list"), trMsg = el("div", "msg"), trRow = el("div", "pill");
    trIn.type = "text"; trIn.placeholder = "example.com"; trIn.value = "1.1.1.1"; trIn.setAttribute("aria-label", "Traceroute host");
    const trCancel = btn("Cancel", () => call("traceroute_cancel").then(failToast), "danger"); trCancel.hidden = true;
    const trGo = btn("Trace", async (b) => {
      b.disabled = true; trCancel.hidden = false; trMsg.className = "msg"; trMsg.textContent = "Tracing (up to 45 s)…"; trOut.replaceChildren();
      // Hops are read while the run goes on (the backend keeps them as each line arrives).
      // One question at a time, and an answer that lands after the final result does not replace it.
      let finished = false, asking = false;
      const poll = setInterval(async () => { if (asking) return; asking = true; const h = await call("traceroute_hops"); asking = false; if (!finished && ok(h) && Array.isArray(h)) trOut.replaceChildren(...h.map((x) => liRow(`${x.n}  ${x.ip || "*"}`, x.ms == null ? "" : ms(x.ms)))); }, 400);
      const r = await call("traceroute", { host: trIn.value }); finished = true; clearInterval(poll); b.disabled = false; trCancel.hidden = true;
      say(trMsg, r, "");
      if (ok(r) && Array.isArray(r)) trOut.replaceChildren(...r.map((h) => liRow(`${h.n}  ${h.ip || "*"}`, h.ms == null ? "" : ms(h.ms))));
    });
    trIn.addEventListener("keydown", (e) => { if (e.key === "Enter") trGo.click(); });
    trRow.append(trIn, trCancel, trGo);
    tr.append(trRow, trMsg, trOut);

    const nRow = el("div", "pill"), nMsg = el("div", "msg");
    nRow.append(btn("Flush DNS cache", async (b) => { b.disabled = true; nMsg.className = "msg"; nMsg.textContent = "Waiting for authorization…"; const r = await call("dns_flush"); b.disabled = false; say(nMsg, r, "DNS cache flushed"); }), el("span", "sub", "Fixes sites that still load from an old address"));
    $("#dns-card").append(nRow, nMsg);

    const awake = card("Keep awake", "power", ""), aRow = el("div", "pill");
    tools.awakeCv = awake.cv; tools.awakeInfo = el("div", "sub"); tools.awakeAgents = el("div", "list");
    [[25, "25 min"], [50, "50 min"], [90, "90 min"], [120, "2 h"], [240, "4 h"], [0, "Until stopped"]].forEach(([m, l]) => aRow.append(btn(l, async () => { const r = await call("awake_start", { minutes: m }); toast(ok(r) && r ? "Keeping your Mac awake" : ok(r) ? "Could not start" : errText(r, "keep the Mac awake"), !ok(r)); })));
    tools.awakeStop = btn("Stop", () => call("awake_set", { on: false }).then(failToast), "danger");
    // A timed session gets the "Add time" setting's minutes more, without a gap (the backend starts the new process first).
    tools.awakeMore = btn("Add time", async () => { const r = await call("awake_extend"); toast(ok(r) && r ? "Time added to the session" : ok(r) ? "No timed session is running" : errText(r), !(ok(r) && r)); });
    tools.awakeLog = el("div", "list");
    aRow.append(tools.awakeMore, tools.awakeStop);
    const aMin = el("input"), aCustom = el("div", "pill");
    aMin.type = "text"; aMin.placeholder = "Minutes or 6:30 pm"; aMin.style.flex = "1";
    const startCustom = async () => {
      const m = minutesFrom(aMin.value);
      if (m == null) { toast("Type minutes (45), 1h 30m or a time (6:30 pm or 18:30)", true); return; }
      const r = await call("awake_start", { minutes: m }); toast(ok(r) && r ? `Awake for ${dur(m * 60)}` : errText(r, "keep the Mac awake"), !ok(r));
    };
    aMin.addEventListener("keydown", (e) => { if (e.key === "Enter") startCustom(); });
    aCustom.append(aMin, btn("Start", startCustom));
    // With the lid closed: the first switch-on installs a small helper (one password dialog).
    const lidSw = checkbox("sw sm"); lidSw.setAttribute("aria-label", "Also with the lid closed");
    lidSw.addEventListener("change", async () => {
      const on = lidSw.checked;
      if (on && !(await askLidHelper())) { lidSw.checked = false; return; }
      lidSw.disabled = true; if (on) toast("Asking for your password once…");
      const r = await call("awake_lid_set", { on }); lidSw.disabled = false;
      if (ok(r)) { lidSw.checked = r; toast(r ? "Stays awake with the lid closed" : "Sleeps when the lid closes"); } else { lidSw.checked = !on; toast(errText(r), true); }
    });
    tools.visit = () => {
      if (portable()) return;
      call("charge_get").then(drawCharge);
      call("settings_get").then((s) => { if (ok(s) && !lidSw.disabled) lidSw.checked = !!s.awake.lid; });
    };
    const aLid = macOnly(el("div", "row small")); aLid.style.marginTop = "10px"; aLid.append(el("span", "mut", "Also with the lid closed"), lidSw);
    const pbRow = macOnly(el("div", "pill")); pbRow.style.marginTop = "10px";
    tools.powerbankBtn = btn("Power bank mode", async () => {
      const on = !tools.powerbankOn;
      const r = await call("powerbank_set", { on });
      toast(ok(r) ? (on ? "Power bank mode: charging in a bag" : "Power bank mode off") : errText(r), !ok(r));
    });
    pbRow.append(tools.powerbankBtn);
    const pbNote = macOnly(el("div", "sub", "Charge a phone from the Mac in a bag: stays awake with the lid closed, screen off, stops before the battery runs out."));
    awake.append(tools.awakeInfo, tools.awakeAgents, aRow, aCustom, aLid, pbRow, pbNote, el("div", "t", "Recent sessions"), tools.awakeLog);

    const lidC = card("Lid action", "laptop", "");
    tools.lidC = lidC; tools.lidCv = lidC.cv; tools.lidInfo = el("div", "sub"); tools.lidRow = el("div", "pill"); tools.lidMsg = el("div", "msg err");
    lidC.append(tools.lidInfo, tools.lidRow, tools.lidMsg); lidC.hidden = true;

    const timer = card("Timer", "clock"), tRow = el("div", "pill");
    tools.timerVal = timer.cv;
    [5, 10, 25, 45].forEach((m) => tRow.append(btn(m + " min", () => call("timer_start", { secs: m * 60 }).then(failToast))));
    tools.timerMore = btn("+5 min", () => { const left = (lastDash && lastDash.timer && lastDash.timer[0]) || 0; call("timer_start", { secs: left + 300 }).then(failToast); });
    tools.timerStop = btn("Stop", async () => { const r = await call("timer_stop"); if (!done(r)) toast(errText(r), true); }, "danger");
    tRow.append(tools.timerMore, tools.timerStop);
    const tIn = el("input"), tCustom = el("div", "pill"); tIn.type = "text"; tIn.placeholder = "Minutes or 6:30 pm"; tIn.style.flex = "1";
    const startTimer = async () => { const m = minutesFrom(tIn.value); if (m == null) { toast("Type minutes (45), 1h 30m or a time (6:30 pm or 18:30)", true); return; } const r = await call("timer_start", { secs: m * 60 }); toast(ok(r) ? `Timer: ${dur(m * 60)}` : errText(r, "start the timer"), !ok(r)); };
    tIn.addEventListener("keydown", (e) => { if (e.key === "Enter") startTimer(); });
    tCustom.append(tIn, btn("Start", startTimer));
    timer.append(tRow, tCustom, el("div", "sub", "Notifies you when it ends." + (portable() ? "" : " Add the Timer module to the menu bar to watch it count down.")));
    const pomo = (work, rest, rounds) => async () => { const r = await call("pomodoro_start", { work, rest, rounds }); toast(done(r) ? `Pomodoro: ${work} min of focus` : errText(r, "start the Pomodoro"), !done(r)); };
    const pmRow = el("div", "pill"); pmRow.style.marginTop = "10px"; tools.pomoInfo = el("div", "sub");
    pmRow.append(btn("Pomodoro 25 / 5", pomo(25, 5, 4)), btn("50 / 10", pomo(50, 10, 3)));
    timer.append(pmRow, tools.pomoInfo);

    // The Mac toolbox: Finder and system switches that otherwise need Terminal.
    const mac = card("Mac", "wrench"), togs = el("div", "togs"), macMsg = el("div", "msg"), tmLine = el("div", "sub");
    const macBtn = ([id, , , label], t) => {
      const b = btn(label, async (x) => { x.disabled = true; const r = await runMac(id, label); x.disabled = false; say(macMsg, r, ok(r) ? r : ""); if (t) tools.macRefresh(); });
      if (t) b.classList.toggle("on", !!t[id]);
      return b;
    };
    tools.macRefresh = async () => {
      if (portable()) return;
      const [t, b] = await Promise.all([call("sys_toggles"), call("time_machine")]);
      swap(togs, JSON.stringify(ok(t) ? t : {}), () => MAC_ACTIONS.map((a, i) => macBtn(a, i < 3 ? (ok(t) ? t : {}) : null)));
      set(tmLine, !ok(b) ? errText(b) : !b ? "Time Machine: not set up" : b.running ? `Time Machine: backing up${b.phase ? " (" + b.phase + ")" : ""}${b.percent != null ? " · " + Math.round(b.percent) + "%" : ""}` : "Time Machine: idle");
    };
    mac.append(togs, tmLine, macMsg);

    // What starts at login (#508): read-only; changes stay in System Settings.
    const su = card("Starts at login", "wrench"), suList = el("div", "list"), suMsg = el("div", "msg");
    const suRows = (items) => items.map((x) => {
      const li = liRow(`${x.name}${x.own ? " · Top Frame (this app)" : ""}${x.enabled ? "" : " · disabled"}`, [x.kind, x.program || x.path].filter(Boolean).join(" · "));
      if (x.path && x.path.startsWith("/")) li.append(btn("Reveal", async () => failToast(await call("reveal_path", { path: x.path })), "mini"));
      return li;
    });
    const suRow = el("div", "pill");
    suRow.append(
      btn("List launch agents", async (b) => { b.disabled = true; const r = await call("startup_items"); b.disabled = false; const rows = ok(r) && Array.isArray(r) ? r : []; suList.replaceChildren(...suRows(rows)); say(suMsg, r, ok(r) ? `${rows.length} launch agents and daemons` : ""); }),
      btn("List login items", async (b) => { b.disabled = true; const r = await call("login_items"); b.disabled = false; const rows = ok(r) && Array.isArray(r) ? r : []; suList.replaceChildren(...suRows(rows)); say(suMsg, r, ok(r) ? `${rows.length} login items` : ""); }),
      btn("Login Items settings", async () => failToast(await call("open_login_settings"))));
    su.append(suRow, el("div", "sub", "Read-only: nothing is changed here. Login items are read through System Events, so macOS asks once for permission."), suList, suMsg);

    // Now playing: Music or Spotify on a Mac (neither is ever launched), any media player on Linux.
    const np = card("Now playing", "music"), npInfo = el("div", "grow"), npRow = el("div", "np");
    let npApp = "";
    const media = (action) => async () => { if (!npApp) return; const r = await call("media", { app: npApp, action }); if (!done(r)) toast(errText(r, "control playback"), true); setTimeout(tools.npRefresh, 350); };
    npRow.append(npInfo, ...[["⏮", "previous", "Previous track"], ["⏯", "playpause", "Play or pause"], ["⏭", "next", "Next track"]].map(([g, a, name]) => { const b = btn(g, media(a), "mini"); b.setAttribute("aria-label", name); return b; }));
    np.append(npRow); np.hidden = true;
    tools.npRefresh = async () => {
      tools.npAt = Date.now();
      if (portable() && !(lastDash || ctxData)?.platform?.media_controls) return;
      const r = await call("now_playing");
      npApp = ok(r) && r ? r.app : ""; np.hidden = !npApp;
      if (npApp) swap(npInfo, [r.track, r.artist, r.state].join("|"), () => [el("b", "", r.track || "Nothing playing"), el("small", "", [r.artist, r.app, r.state === "paused" ? "paused" : ""].filter(Boolean).join(" · "))]);
    };

    // Network tools: is a port open, what does a name resolve to, wake a Mac or PC on the LAN.
    const nt = card("Network tools", "wrench"), ntMsg = el("div", "msg"), ntOut = el("div", "list");
    const ntHost = el("input"), ntPort = el("input"), wol = el("input");
    ntHost.type = "text"; ntHost.value = pref("nt-host", "example.com"); ntHost.placeholder = "example.com"; ntHost.addEventListener("change", () => setPref("nt-host", ntHost.value.trim())); ntHost.style.flex = "1"; ntHost.setAttribute("aria-label", "Host");
    // The port is remembered like the host; anything that is not a port number falls back to 443.
    const validPort = (v) => { const n = Number(v); return Number.isInteger(n) && n >= 1 && n <= 65535 ? n : null; };
    ntPort.type = "number"; ntPort.min = 1; ntPort.max = 65535; ntPort.value = validPort(pref("nt-port", "")) ?? 443; ntPort.style.cssText = "flex:none;width:84px"; ntPort.setAttribute("aria-label", "Port");
    ntPort.addEventListener("change", () => { const p = validPort(ntPort.value); if (p != null) setPref("nt-port", String(p)); });
    wol.type = "text"; wol.placeholder = "MAC address  aa:bb:cc:dd:ee:ff"; wol.style.flex = "1"; wol.value = pref("wol", ""); wol.setAttribute("aria-label", "MAC address to wake");
    const busy = async (b, text, f) => { b.disabled = true; ntMsg.className = "msg"; ntMsg.textContent = text; try { await f(); } finally { b.disabled = false; } };
    const ntRow2 = el("div", "pill");
    ntRow2.append(
      btn("Check port", (b) => busy(b, "Connecting…", async () => { const host = ntHost.value.trim(), port = Number(ntPort.value); const r = await call("port_check", { host, port }); ntOut.replaceChildren(); say(ntMsg, r, ok(r) ? `Port ${port} is open: connected in ${ms(r)}` : ""); })),
      btn("Look up", (b) => busy(b, "Resolving…", async () => { const r = await call("dns_lookup", { host: ntHost.value.trim() }); say(ntMsg, r, ok(r) ? `${r.ips.length} address${r.ips.length === 1 ? "" : "es"} in ${ms(r.ms)}` : ""); ntOut.replaceChildren(...(ok(r) ? r.ips.map((ip) => liRow(ip, "")) : [])); })));
    const ntRow3 = el("div", "pill");
    ntRow3.append(wol, btn("Wake", (b) => busy(b, "Sending…", async () => { const r = await call("wake_on_lan", { mac: wol.value.trim() }); if (ok(r)) setPref("wol", wol.value.trim()); say(ntMsg, r, ok(r) ? r : ""); })));
    const dnsHost = el("input"); dnsHost.value = "example.com"; dnsHost.placeholder = "Host to benchmark"; dnsHost.setAttribute("aria-label", "DNS benchmark host");
    const dnsRow = el("div", "pill"), dnsOut = el("div", "list");
    dnsRow.append(dnsHost, btn("Benchmark DNS", async (b) => busy(b, "Testing configured resolvers…", async () => {
      const rows = await call("dns_benchmark", { host: dnsHost.value.trim() });
      if (!ok(rows)) { say(ntMsg, rows); return; }
      const sorted = [...(Array.isArray(rows) ? rows : [])].sort((a, b) => (a.median_ms ?? Infinity) - (b.median_ms ?? Infinity));
      dnsOut.replaceChildren(...sorted.map((x, i) => {
        const line = liRow(`${x.resolver || x.key || x.server}${i === 0 ? " · fastest" : ""}`, x.samples ? `${ms(x.median_ms)} median · ${x.samples} of ${x.asked || 3} answered · ${ms(x.min_ms)} to ${ms(x.max_ms)}` : "no answer");
        if (i === 0 && !portable() && x.key && x.key !== "default" && x.key !== "custom" && x.median_ms != null) line.append(btn("Use fastest", async (b) => { b.disabled = true; const r = await call("dns_set", { preset: x.key }); b.disabled = false; say(ntMsg, r, "Fastest resolver selected"); if (done(r)) loadDns(); }, "mini"));
        return line;
      })); say(ntMsg, rows, sorted.length ? `Ranked ${sorted.length} resolvers` : "No resolvers tested");
    })));
    const tlsUrl = el("input"); tlsUrl.type = "url"; tlsUrl.placeholder = "Configured HTTPS ping target"; tlsUrl.setAttribute("aria-label", "Configured HTTPS target");
    const tlsRow = el("div", "pill"); tlsRow.append(tlsUrl, btn("Check TLS expiry", async (b) => busy(b, "Checking certificate…", async () => { const r = await call("tls_expiry", { target: tlsUrl.value.trim() }); say(ntMsg, r, ok(r) ? `${r.host}:${r.port} · expires ${new Date(r.expires_unix * 1000).toLocaleDateString()} · ${r.days_remaining} days${r.issuer ? " · issued by " + r.issuer : ""}${r.name_match ? "" : " · WARNING: the certificate does not cover this host name"}` : ""); })));
    // Read when the Network tab opens, not with the page: neither is on screen before.
    const openNet = tools.netOpen;
    tools.netOpen = () => {
      openNet();
      if (!portable()) drawWeek();
      if (!tlsUrl.value) call("settings_get").then((s) => { if (ok(s) && Array.isArray(s.ping_hosts) && !tlsUrl.value) tlsUrl.value = s.ping_hosts.find((x) => /^https:\/\//i.test(x)) || ""; });
    };
    nt.append(wrapEl("pill", ntHost, ntPort), ntRow2, ntOut, el("div", "sub", "Wake-on-LAN sends a magic packet to every device on this network."), ntRow3,
      el("h3", "tool-subhead", "Resolver ranking"), dnsRow, dnsOut, el("h3", "tool-subhead", "TLS certificate"), tlsRow,
      btn("Show active connections", async (b) => busy(b, "Reading active sockets…", async () => { const r = await call("net_connections"); const rows = ok(r) && Array.isArray(r) ? r : []; const lines = rows.length ? rows.slice(0, 100).map((x) => { const li = liRow(`${x.process} · ${x.pid} · ${x.protocol}`, `${x.local} → ${x.remote}${x.state ? " · " + x.state : ""}`); li.dataset.ip = x.remote.replace(/:\d+$/, "").replace(/^\[(.*)\]$/, "$1"); return li; }) : [liRow(ok(r) ? "No active connections" : errText(r), "")];
        ntOut.replaceChildren(...lines);
        // Names come after the raw addresses (empty unless the lookup setting is on).
        const ips = [...new Set(lines.map((li) => li.dataset.ip).filter(Boolean))];
        const names = ips.length ? await call("net_names", { ips }) : null;
        if (ok(names) && names) lines.forEach((li) => { const n = names[li.dataset.ip]; if (n) li.children[0].append(` · ${n}`); });
      })), ntMsg);

    tools.hide = card("Menu bar icons", "eyeoff"); tools.hideInfo = el("div", "sub");
    const hRow = el("div", "pill");
    const hideMode = async (mode) => { const r = await call("hide_mode", { mode }); if (!ok(r)) toast(errText(r), true); };
    hRow.append(btn("Hide", () => hideMode("hidden")), btn("Reveal", () => hideMode("revealed")), btn("Reveal all", () => hideMode("all")));
    // Find a menu bar icon (⌥⌘K): type, then Return or a click opens its real menu, hidden or not. What you open often comes first.
    const hFind = el("input"), hList = el("div", "list applist");
    hFind.type = "search"; hFind.placeholder = "Find a menu bar icon  ⌥⌘K"; hFind.className = "find";
    let appsCache = null, appsAt = 0, hideCfg = null, appFolders = [];
    let hSel = -1; // the result the arrow keys point at; -1 = none, so Return takes the first
    const hRows = () => $$(".approw", hList);
    const moveHi = (i) => { const rows = hRows(); hSel = rows.length ? Math.min(rows.length - 1, Math.max(0, i)) : -1; rows.forEach((r, k) => r.classList.toggle("hi", k === hSel)); rows[hSel]?.scrollIntoView?.({ block: "nearest" }); };
    const drawApps = () => {
      if (!appsCache) return;
      const q = hFind.value.trim().toLowerCase();
      const folder = q.startsWith("folder:") ? appFolders.find((f) => f.name.toLowerCase() === q.slice(7)) : null;
      const scopes = new Map(appFolders.flatMap((f) => f.apps.map((id) => [id, f.name])));
      const byId = new Map(appsCache.map((a) => [a.id, a]));
      const names = hideCfg?.icon_names || {}, uses = iconUses(), can = canOpenIcons();
      const system = can ? SYS.map(([n, name]) => ({ id: "sys:" + n, name, sys: n, alias: SYS_ALIAS[n] })) : [];
      const all = [...appsCache, ...system], keysOf = (a) => [a.id.startsWith("sys:") ? "" : a.id, a.name, a.alias, names[a.id], scopes.get(a.id)];
      const secOf = (a) => (!hideCfg ? "hidden" : a.sys == null ? SECTION_OF(hideCfg, a.id) : hideCfg.system_items.includes(a.sys) ? "visible" : (hideCfg.system_always_hidden || []).includes(a.sys) ? "always" : "hidden");
      // Your own short name first, then a name that starts with the text, then what you open most.
      const rank = (a) => (q && names[a.id]?.toLowerCase() === q ? 0 : q && a.name.toLowerCase().startsWith(q) ? 1 : 2);
      const rows = folder ? folder.apps.map((id) => byId.get(id) || { id, name: id.split(".").pop() }) :
        all.filter((a) => (q ? keysOf(a).some((key) => key?.toLowerCase().includes(q)) : a.sys == null || uses[a.id] || secOf(a) !== "visible"))
          .sort((a, b) => rank(a) - rank(b) || (uses[b.id] || 0) - (uses[a.id] || 0)).slice(0, q ? 40 : 10);
      swap(hList, JSON.stringify(rows.map((a) => [a.id, a.name, secOf(a), scopes.get(a.id), names[a.id], can])), () => [...rows.map((a) => {
        const sec = secOf(a), r = el("button", "li approw");
        const inFolder = scopes.get(a.id), title = el("span", "grow", a.name);
        if (names[a.id]) title.append(el("small", "", " " + names[a.id]));
        r.append(a.sys == null ? appIcon(a) : tpl(`<span class="sysico">${icon(SYS_ICON[a.sys])}</span>`), title, el("span", "tag " + sec, inFolder || SECTION_NAME[sec]));
        r.title = can ? "Opens its menu. Right-click for the app" : "Opens the app";
        const open = async (own) => {
          const x = await call(...(own ? ["icon_open", { id: a.id }] : ["launch_app", { id: a.id }]));
          if (!ok(x)) { toast(errText(x), true); return; }
          countIconUse(a.id);
          if (own && !["Opened", "Closed", "Clicked"].includes(x)) toast(x); else closeWindow();
        };
        r.addEventListener("click", () => open(can));
        if (a.sys == null) r.addEventListener("contextmenu", (e) => { e.preventDefault(); open(false); });
        return r;
      }), ...(rows.length ? [] : [el("div", "sub", "No icon matches.")])]);
      hSel = Math.min(hSel, hRows().length - 1); hRows().forEach((r, k) => r.classList.toggle("hi", k === hSel));
    };
    hFind.addEventListener("input", () => { hSel = -1; drawApps(); });
    hFind.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); if (hRows().length) moveHi(hSel < 0 ? (e.key === "ArrowDown" ? 0 : hRows().length - 1) : hSel + (e.key === "ArrowDown" ? 1 : -1)); }
      else if (e.key === "Enter") { const pick = hRows()[hSel] || hRows()[0]; if (pick) pick.click(); }
      else if (e.key === "Escape" && hFind.value) { e.preventDefault(); e.stopPropagation(); hFind.value = ""; hSel = -1; drawApps(); }
    });
    tools.hideFind = hFind;
    tools.loadApps = async () => {
      // Re-read every few seconds: apps launched or quit since the last look must show up.
      if (appsCache && Date.now() - appsAt < 5000) return;
      appsAt = Date.now();
      const [a, s, h] = await Promise.all([call("running_apps_light"), call("settings_get"), call("hide_status")]);
      hideSupported = ok(h) && !!h.supported;
      if (ok(a)) appsCache = a.filter((x) => x.id !== "com.apple.systemuiserver");
      if (ok(s)) { hideCfg = s.hide; appFolders = s.layouts?.folders || []; }
      drawApps();
      if (appsCache) loadIcons(appsCache.map((x) => x.id));
    };
    tools.hide.append(tools.hideInfo, hRow, hFind, hList);

    const more = card("Top Frame", "info"), mMsg = el("div", "msg"), mRow = el("div", "pill");
    mRow.append(
      diagBtn(mMsg),
      updateBtn(mMsg),
    );
    more.append(mRow, mMsg);
    const quick = card("Quick actions", "wrench"), qMsg = el("div", "msg"), qRow = el("div", "pill");
    qRow.append(
      btn("Copy system spec", async () => say(qMsg, await call("copy_spec"), "System spec copied")),
      ...[btn("Screenshot", async () => { const r = await call("screenshot"); say(qMsg, r, r); }),
        btn("Reset Quick Look", async () => say(qMsg, await call("quicklook_reset"), "Quick Look cache cleared")),
        btn("Bluetooth on", async () => say(qMsg, await call("bluetooth_set", { on: true }), "Bluetooth is on")),
        btn("Bluetooth off", async () => say(qMsg, await call("bluetooth_set", { on: false }), "Bluetooth is off"))].map(macOnly)
    );
    quick.append(qRow, qMsg);
    // Everyday controls here; the network tools sit with the rest of the network on its tab.
    tools.sec.focus.append(awake, timer, np);
    tools.sec.power.append(chg, lidC, power);
    tools.sec.bar.append(tools.hide, mac, su, quick, more);
    // F10 clipboard history + F11 scratchpad: their own small cluster at the end of the Tools tab.
    const notesSec = sec("Notes & clipboard", true);
    tools.clipboard = buildClipboardCard(); tools.scratchpad = buildScratchpadCard();
    notesSec.append(tools.clipboard, tools.scratchpad);
    tools.refreshNotes = () => { tools.clipboard?.refresh?.(); tools.scratchpad?.refresh?.(); };
    // 5.0 system insight pack: one card of its own, hidden until the master switch is on (dash.insights).
    const insightSec = tools.insightSec = sec("System insights", true); insightSec.hidden = true;
    tools.insights = buildInsightsCard(); tools.insights.hidden = true;
    insightSec.append(tools.insights);
    tools.sec.agents = sec("AI agents"); // last: most people never fill it, and it hides while it is empty
    // The tab is several screens long: a row that stays at the top jumps to its parts.
    const jump = el("nav", "tjump"); jump.setAttribute("aria-label", "Parts of the Tools tab"); p.prepend(jump);
    const parts = [["Focus", tools.sec.focus], ["Power", tools.sec.power], [portable() ? "Computer" : "Mac", tools.sec.bar], ["Plugins", tools.sec.plugins], ["Notes", notesSec], ["Insights", insightSec], ["Agents", tools.sec.agents]].map(([label, s]) => {
      const h = s.firstChild, b = btn(label, () => { s.scrollIntoView({ block: "start" }); h.focus({ preventScroll: true }); }, "mini");
      h.tabIndex = -1; jump.append(b); return [b, s];
    });
    const shown = (c) => !c.hidden && !(portable() && c.dataset.mac);
    /** A part with nothing in it has no heading and no button. Plugins hides its own part. */
    tools.drawJump = () => parts.forEach(([b, s]) => { const any = $$(":scope > .card", s).some(shown); if (s !== tools.sec.plugins) hide(s, !any); hide(b, s.hidden || !any); });
    buildToolsPlugins();
    $("#p-net").append(speed, tr, nt);
  }

  function buildMode() {
    const p = $("#p-tools"), c = card("Mode", "sliders");
    const sel = el("select"), msg = el("div", "sub");
    // What each mode does, in a line (docs/MODES.md has the whole table).
    const DOES = { "": "A mode changes the menu bar, the alerts and how often Top Frame measures, all at once. Normal puts everything back.",
      gaming: "Measures less, keeps the display on and lets only battery and temperature alerts through.",
      work: "Clock, timer, ping, CPU, memory and battery in the menu bar. Alerts as usual.",
      meeting: "Mutes alerts, keeps the display on and measures less.",
      "battery-saver": "Measures as little as possible and pauses keep awake.",
      cooldown: "Measures as little as possible, pauses keep awake and lets only battery and temperature alerts through." };
    [["", "Normal"], ["gaming", "Gaming"], ["work", "Work"], ["meeting", "Meeting"], ["battery-saver", "Battery Saver"], ["cooldown", "Cooldown"]].forEach(([v, label]) => { const o = el("option", "", label); o.value = v; sel.append(o); });
    sel.setAttribute("aria-label", "Runtime mode");
    sel.addEventListener("change", async () => { sel.disabled = true; const r = await call("mode", sel.value ? { name: sel.value } : { name: "off" }); sel.disabled = false; if (!ok(r)) { toast(errText(r), true); return; } drawMode(r); });
    const undo = btn("Undo automatic switch", async () => { const r = await call("mode", { name: "undo" }); if (ok(r)) drawMode(r); else toast(errText(r), true); }); undo.hidden = true;
    const drawMode = (r) => { if (!ok(r)) return; undo.hidden = !r.automatic; const active = (r.requested || "").replace(/_/g, "-"); sel.value = active; msg.textContent = plainText(DOES[active] || "") + (r.pending ? " Switching in a moment." : ""); };
    msg.textContent = plainText(DOES[""]);
    c.append(wrapEl("pill", sel, undo), msg);
    (tools.sec?.mode || p).append(c); tools.mode = { sel, msg, draw: drawMode };
  }
  async function loadMode() { if (!tools.mode) return; const r = await call("mode"); if (ok(r)) tools.mode.draw(r); }

  function buildAgentAudit() {
    const p = $("#p-tools"), agents = card("Agent sessions", "cpu"), audit = card("Tool calls by agents", "activity");
    const agentList = el("div", "list"), auditList = el("div", "list");
    agents.append(el("div", "sub", "When coding agents ran, with their CPU and GPU peaks"), agentList); audit.append(el("div", "sub", "What agents asked Top Frame over its local MCP server"), auditList); (tools.sec?.agents || p).append(agents, audit);
    agents.hidden = audit.hidden = true; // each shows once it has something to tell
    tools.agentCards = { agentList, auditList, agents, audit };
  }
  async function loadAgentAudit() {
    if (!tools.agentCards) return;
    const [sessions, log] = await Promise.all([call("agent_sessions"), call("mcp_audit")]);
    const rows = ok(sessions) ? [...(sessions.active || []), ...(sessions.recent || [])].slice(0, 12) : [];
    tools.agentCards.agentList.replaceChildren(...(rows.length ? rows.map((s) => { const duration = s.duration_secs == null ? "active" : dur(s.duration_secs); const peaks = `CPU ${pct(s.peak_cpu_pct)} · GPU ${pct(s.peak_system_gpu_pct)}`; const flags = s.thermal_throttling_observed ? " · thermal throttling" : ""; return liRow(`${s.name}${s.working ? " · working" : ""}${flags}`, `${duration} · ${peaks}`); }) : [liRow(ok(sessions) ? "No recent agent sessions" : errText(sessions), "")]));
    const calls = ok(log) && Array.isArray(log) ? log.slice(-12).reverse() : [];
    tools.agentCards.auditList.replaceChildren(...(calls.length ? calls.map((x) => liRow(new Date(x.ts * 1000).toLocaleTimeString() + " · " + x.tool, x.success ? "OK" : "Failed")) : [liRow(ok(log) ? "No tool calls recorded" : errText(log), "")]));
    hide(tools.agentCards.agents, ok(sessions) && !rows.length); hide(tools.agentCards.audit, ok(log) && !calls.length); tools.drawJump?.();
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
  /** One bar per row, the tallest = the largest. A single row has nothing to be compared with, so it gets no chart. */
  function barChart(chart, rows, value, title) {
    // At most 120 bars, spread over the whole history: a day of power readings is thousands of rows.
    const n = Math.min(120, rows.length), shown = Array.from({ length: n }, (_, i) => rows[n < 2 ? 0 : Math.round(i * (rows.length - 1) / (n - 1))]);
    const max = Math.max(1, ...shown.map(value));
    chart.hidden = n < 2;
    chart.replaceChildren(...shown.map((x) => { const b = el("i", "history-mark"); b.style.setProperty("--v", Math.max(4, 100 * value(x) / max) + "%"); b.title = title(x); return b; }));
  }
  function historyChart(c, rows, field, unit) {
    const chart = $(".history-chart", c); if (!chart) return;
    const values = (rows || []).filter((x) => Number.isFinite(x[field])), num = (v) => String(+v.toFixed(1));
    barChart(chart, values, (x) => x[field], (x) => `${x.date || new Date(x.ts * 1000).toLocaleTimeString()} · ${num(x[field])}${unit}`);
    c.querySelectorAll(".history-detail").forEach((n) => n.remove());
    if (!values.length) { chart.after(el("div", "sub history-detail", "No history yet")); return; }
    const last = at(values, -1), detail = el("div", "sub history-detail"); detail.textContent = `${last.date ? niceDay(last.date) : "Latest"} · ${num(last[field])}${unit}${last.cycles != null ? ` · ${last.cycles} cycles` : ""}${last.written_delta != null ? ` · ${size(last.written_delta)} written` : ""}`;
    chart.after(detail);
  }
  /** NVMe health the disk history stores (spare, critical warning, media errors), from the latest row that has them. */
  function nvmeDetail(c, rows) {
    const last = at((rows || []).filter((r) => r.spare_pct != null || r.critical_warning != null || r.media_errors != null), -1), detail = $(".history-detail", c);
    if (!last || !detail) return;
    const fields = [last.spare_pct != null && `spare ${last.spare_pct}%`, last.critical_warning != null && `critical warning ${last.critical_warning}`, last.media_errors != null && `media errors ${last.media_errors}`].filter(Boolean);
    if (fields.length) detail.textContent += ` · ${fields.join(" · ")}`;
  }
  /** What an empty history page says: nothing recorded yet, or that recording is off. */
  function noHistory() {
    if (tools.dvr && !dvrRows.length) set(tools.dvr.summary, S?.dvr_enabled || S?.timeline_enabled ? "No history recorded yet." : "Recording is off. Switch it on above to look back at the last 24 hours.");
  }
  async function loadDvr(force = false) {
    if (!tools.dvr || (dvrRows.length && !force && historyLoaded)) return;
    const [r, battery, disk] = await Promise.all([call("dvr", { minutes: 1440 }), call("battery_history"), call("disk_history")]); if (!ok(r)) { set(tools.dvr.summary, errText(r)); return; }
    dvrRows = Array.isArray(r) ? r : r.records || []; dvrIndex = Math.max(0, dvrRows.length - 1);
    tools.dvr.range.max = Math.max(0, dvrRows.length - 1); tools.dvr.range.value = dvrIndex;
    const n = Math.min(96, dvrRows.length), marks = Array.from({ length: n }, (_, j) => { const i = n < 2 ? 0 : Math.round(j * (dvrRows.length - 1) / (n - 1)), x = dvrRows[i], b = el("button", "dvr-mark"); b.type = "button"; b.title = `${new Date(x.ts * 1000).toLocaleTimeString()} · CPU ${Math.round(x.cpu)}%${x.marks?.length ? " · " + x.marks.join(", ") : ""}`; b.setAttribute("aria-label", b.title); b.style.setProperty("--v", Math.max(5, Math.min(100, x.cpu || 0)) + "%"); b.classList.toggle("marked", !!x.marks?.length); b.addEventListener("click", () => { dvrIndex = i; tools.dvr.range.value = i; tools.dvr.drawDvrPoint(); }); return b; });
    tools.dvr.track.replaceChildren(...marks);
    tools.dvr.track.hidden = tools.dvr.range.hidden = dvrRows.length < 2; // nothing to look back through yet
    tools.dvr.exportBtn.disabled = !dvrRows.length;
    if (dvrRows.length) tools.dvr.drawDvrPoint(); else noHistory();
    historyChart(tools.dvr.batteryCard, ok(battery) ? battery : [], "health", "%"); historyChart(tools.dvr.diskCard, ok(disk) ? disk : [], "wear_used_pct", "%"); nvmeDetail(tools.dvr.diskCard, ok(disk) ? disk : []); historyChart(tools.dvr.powerCard, dvrRows, "system_watts", " W"); historyLoaded = true;
  }

  // F10: clipboard history (opt-in). Off: the master switch and one honest line.
  function buildClipboardCard() {
    const c = card("Clipboard history", "archive"), ctl = el("div"), listHost = el("div", "list"), msg = el("div", "msg");
    c.append(ctl, listHost, msg);
    let state = { enabled: false, remember: 100, clearOnQuit: true }, full = [], list = [], q = "", qT = null;
    // Reload from the saved settings after a change: the UI's state names (enabled) differ from the
    // setting keys (clipboard_enabled), so merging the fields into state left the switch dead.
    const patch = async (fields) => {
      const s = await call("settings_get"); if (!ok(s)) return say(msg, s);
      const r = await call("settings_set", { settings: { ...s, ...fields } });
      if (!ok(r)) return say(msg, r);
      await c.refresh();
    };
    // Pin and Copy take an index into the full history, so the search filter runs here over the
    // complete list: a narrowed list's positions are not the store's indices.
    const setAll = (all) => {
      const needle = q.toLowerCase();
      list = needle ? all.filter((x) => String(x.text || "").toLowerCase().includes(needle)) : all;
    };
    const drawList = () => {
      set(c.cv, state.enabled ? (full.length ? String(full.length) : "0") : "Off");
      if (!state.enabled) { listHost.replaceChildren(el("div", "sub", "Off. Turn it on above, then copy something.")); return; }
      listHost.replaceChildren(...(list.length ? list.map((x) => {
        const li = el("div", "li"), txt = String(x.text || "").replace(/\s+/g, " ");
        li.append(el("span", "", txt.slice(0, 80) || "(empty)"), el("span", "mut small", (x.pinned ? "pinned · " : "") + agoText(x.at)));
        // The copy time goes with the place: something copied since then has moved the list on.
        const index = full.indexOf(x), act = (cmd, args, said) => async () => {
          const r = await call(cmd, { index, at: x.at, ...args });
          if (!ok(r) || !Array.isArray(r)) { say(msg, r); refresh(); return; }
          say(msg, null, ""); full = r; setAll(full); drawList(); if (said) toast(said);
        };
        li.append(btn(x.pinned ? "Unpin" : "Pin", act("clipboard_pin", { pinned: !x.pinned }), "mini"), btn("Copy", act("clipboard_copy", {}, "Copied"), "mini"));
        return li;
      }) : [el("div", "sub", q ? "Nothing matches that search." : "Nothing copied yet. Copy something and it shows here.")]));
    };
    const refresh = async () => {
      if (!state.enabled) return;
      const r = await call("clipboard_list");
      if (!ok(r)) { say(msg, r); return; }
      full = Array.isArray(r) ? r : []; setAll(full); drawList();
    };
    const controls = () => {
      c.hidden = false;
      const sw = checkbox("sw", state.enabled); sw.setAttribute("aria-label", "Keep clipboard history");
      sw.addEventListener("change", () => patch({ clipboard_enabled: sw.checked }));
      const rows = [row("Keep clipboard history", "Keeps the last " + state.remember + " things you copy. Passwords and other concealed items are never stored. Off by default.", sw)];
      if (state.enabled) {
        const cq = checkbox("sw", state.clearOnQuit); cq.setAttribute("aria-label", "Forget the clipboard history when Top Frame quits");
        cq.addEventListener("change", () => patch({ clipboard_clear_on_quit: cq.checked }));
        const num = el("input"); num.type = "number"; num.min = 1; num.max = 1000; num.value = state.remember; num.style.width = "5em"; num.setAttribute("aria-label", "Recent entries to keep");
        num.addEventListener("change", () => patch({ clipboard_remember_n: Math.round(Math.min(1000, Math.max(1, Number(num.value) || 100))) }));
        const find = el("input"); find.type = "search"; find.className = "find"; find.placeholder = "Search the clipboard"; find.value = q; find.setAttribute("aria-label", "Search the clipboard history");
        find.addEventListener("input", () => { q = find.value.trim(); clearTimeout(qT); qT = setTimeout(refresh, 250); });
        rows.push(row("Forget when Top Frame quits", "Clears the whole history on quit", cq), row("Recent entries to keep", null, num),
          wrapEl("pill", find, btn("Clear all", async () => { const r = await call("clipboard_clear"); if (ok(r)) { full = Array.isArray(r) ? r : []; setAll(full); drawList(); toast("Clipboard history cleared"); } else say(msg, r); }, "danger mini")));
      }
      ctl.replaceChildren(...rows);
    };
    c.refresh = () => call("settings_get").then((s) => {
      if (!ok(s)) return;
      state = { enabled: !!s.clipboard_enabled, remember: s.clipboard_remember_n || 100, clearOnQuit: s.clipboard_clear_on_quit !== false };
      controls(); drawList(); if (state.enabled) refresh();
    });
    controls(); drawList();
    return c;
  }
  // F11: the scratchpad. One note, saved on this Mac, 400 ms after typing stops; a failed save keeps the text.
  function buildScratchpadCard() {
    const c = card("Scratchpad", "keyboard"), ta = el("textarea"), msg = el("div", "msg");
    ta.rows = 5; ta.placeholder = "A quick note"; ta.setAttribute("aria-label", "Scratchpad");
    let t = null, dirty = false, saving = Promise.resolve();
    ta.readOnly = true; // until the saved note was read: typing before that would replace it
    // One save at a time, always of the newest text: two in flight could land in the wrong order.
    const saveNote = () => (saving = saving.then(async () => {
      if (!dirty) return;
      const text = ta.value; msg.className = "msg"; msg.textContent = "Saving…";
      const r = await call("scratchpad_set", { text });
      if (done(r) && ta.value === text) dirty = false;
      say(msg, r, "Saved" + (r && r.bytes != null ? ` · ${r.bytes} bytes` : ""));
    }));
    ta.addEventListener("input", () => { dirty = true; clearTimeout(t); t = setTimeout(saveNote, 400); });
    ta.addEventListener("change", () => { clearTimeout(t); saveNote(); });
    addEventListener("pagehide", () => { if (dirty) call("scratchpad_set", { text: ta.value }); });
    c.refresh = async () => {
      if (dirty) { saveNote(); return; } // a save that failed is tried again
      if (document.activeElement === ta && !ta.readOnly) return;
      const r = await call("scratchpad_get");
      if (typeof r !== "string") { say(msg, done(r) ? { __error: "Could not read the note" } : r); return; } // still read-only: the next visit tries again
      if (msg.classList.contains("err")) say(msg, null, "");
      ta.readOnly = false; if (!dirty && ta.value !== r) ta.value = r;
    };
    c.append(el("div", "sub", "A plain text note, saved on this Mac. It stays out of the clipboard."), ta, msg);
    return c;
  }

  // 5.0 system insight pack (F22 disk forecast, F23 SMART, F24 thermal history, F25 memory leaks,
  // F27 crash digest, F29 listening ports). One RPC, fetched while the card is shown and the pack
  // is on (dash.insights); when it is off the card is hidden and nothing is called.
  function buildInsightsCard() {
    const c = card("System insights", "activity"), msg = el("div", "msg"), body = el("div");
    c.append(msg, body);
    let at = 0, data = null;
    const draw = () => {
      if (!data) { body.replaceChildren(); return; }
      const r = data, out = [];
      set(c.cv, r.smart ? r.smart.verdict : "—");
      out.push(el("div", "sub", "Disk fill forecast"));
      const df = r.disk_forecast;
      if (df) {
        out.push(kvEl([["Free", `${size(df.free)} of ${size(df.total)}${df.used_pct != null ? " (" + Math.round(df.used_pct) + "% used)" : ""}`],
          ["Trend", df.days_left != null ? `${size(df.per_day)}/day · full in ${Math.round(df.days_left)} days (${niceDay(df.full_by)})` : (df.note || "not shrinking")]]));
      } else out.push(el("div", "sub", "—"));
      out.push(el("div", "sub", "Disk health (SMART)"));
      if (r.smart) {
        const sm = r.smart, rows = [["Verdict", sm.verdict + (sm.status ? " · " + sm.status : "")]];
        if (sm.temperature_c != null) rows.push(["Temperature", sm.temperature_c + " °C"]);
        if (sm.life_used_pct != null) rows.push(["Rated life used", sm.life_used_pct + "%"]);
        if (sm.power_on_hours != null) rows.push(["Power-on hours", String(sm.power_on_hours)]);
        if (sm.media_errors != null) rows.push(["Media errors", String(sm.media_errors)]);
        out.push(kvEl(rows));
        (sm.reasons || []).forEach((t) => out.push(el("div", "msg err", t)));
      } else out.push(el("div", "sub", "—"));
      out.push(el("div", "sub", "Thermal history"));
      const th = r.thermal;
      if (th && !th.off) out.push(kvEl([["Now", th.state_name], ["For", dur(th.since_s || 0)], ["Slow in the last hour", (th.throttled_secs_1h || 0) > 0 ? dur(th.throttled_secs_1h) : "not at all"]]));
      else out.push(el("div", "sub", "—"));
      out.push(el("div", "sub", "Memory growth"));
      const leaks = r.memory_leaks || [];
      out.push(leaks.length ? listEl(leaks.map((x) => [`${x.name} (${x.pid})`, `${Number(x.slope_mb_min).toFixed(1)} MB/min for ${Math.round(x.minutes)} min · ${Math.round(x.rss_mb)} MB now`])) : el("div", "sub", "Nothing is growing right now"));
      out.push(el("div", "sub", "Crash digest"));
      const cd = r.crash_digest;
      if (cd) {
        if ((cd.groups || []).length) out.push(listEl(cd.groups.map((g) => [g.app, `${g.count} crash${g.count === 1 ? "" : "es"} · last ${niceDay(String(g.last || "").slice(0, 10))}`])));
        if (cd.note) out.push(el("div", "sub", cd.note));
        else if (!(cd.groups || []).length) out.push(el("div", "sub", "No crashes in the scanned reports."));
      } else out.push(el("div", "sub", "—"));
      out.push(el("div", "sub", "Listening ports"));
      const pt = r.ports;
      if (pt) {
        if (pt.unavailable) out.push(el("div", "msg err", pt.unavailable));
        const ls = pt.listening || [];
        if (ls.length) out.push(listEl(ls.slice(0, 20).map((p) => [`${p.proto} ${p.port} · ${p.command || "?"} (${p.pid})`, p.addr || ""])));
        else if (!pt.unavailable) out.push(el("div", "sub", "No listening TCP ports were seen."));
        const ev = (pt.events || []).slice(0, 8);
        if (ev.length) out.push(el("div", "sub", "Recent changes"), listEl(ev.map((e) => [`${e.opened ? "Opened" : "Closed"} ${e.port} · ${e.command || "?"}`, agoText(e.ts)])));
      } else out.push(el("div", "sub", "—"));
      if ((r.notes || []).length) out.push(el("div", "sub", (r.notes || []).join(" · ")));
      body.replaceChildren(...out);
    };
    const load = async (force) => {
      if (!force && Date.now() - at < 30000) return;
      at = Date.now();
      const r = await call("system_insights");
      if (!ok(r)) { at = 0; say(msg, r); return; }
      msg.className = "msg"; msg.textContent = "";
      data = r; draw();
    };
    // Called on each tick while the Tools tab is open, so nothing is read for a card nobody sees.
    c.refresh = (on) => { hide(c, !on); if (on) load(false); };
    return c;
  }

  async function loadPlugins() { if (!tools.plugin || tools.plugin.loaded) return; tools.plugin.loaded = true; if (window.TopFramePlugins?.render) await window.TopFramePlugins.render(tools.plugin, call, tools.pluginRest); else tools.plugin.textContent = "Plugin interface unavailable."; }
  function buildPlugins(host) { const p = host || $("#p-plugins"); if (!p) return; p.replaceChildren(); tools.plugin = el("div", "plugin-panel"); tools.plugin.loaded = false; p.append(tools.plugin); }

  // ---- plugins on the dashboard (optional, off by default; switched in Settings › Plugins)
  // The list is small and rarely changes: cache it briefly so the 1 s dashboard tick never spams the
  // backend. `bust` forces a re-read after a run or a settings change.
  const plugins = { at: 0, list: null };
  async function pluginList(bust) {
    if (!bust && Date.now() - plugins.at < 8000) return plugins.list || [];
    plugins.at = Date.now(); // a slow or failed read also waits 8 s, so an error never refetches and redraws every tick
    const r = await call("plugin_list");
    if (ok(r) && Array.isArray(r)) plugins.list = r;
    return plugins.list || [];
  }
  // One row per enabled plugin: its name and one-line description, then the buttons a row click could
  // offer — Open, Guide, and (in the Tools tab) Run now. Skipped entirely when nothing is enabled.
  function pluginRow(p, msg) {
    const r = el("div", "li plugin-srow"), info = el("div", "plugin-srow-info");
    info.append(el("b", "", p.name || p.id));
    if (p.description) info.append(el("small", "", p.description));
    // A dashboard plugin's last output: its rows show right on the card (the same preview the
    // Settings plugin list gives), capped so one chatty plugin cannot push the buttons away.
    if (["dashboard", "both"].includes(p.render) && Array.isArray(p.items) && p.items.length) {
      const outEl = el("div", "plugin-output");
      p.items.slice(0, 8).forEach((line) => outEl.append(line.separator ? el("hr") : el("div", line.options?.color === "red" ? "is-bad" : "", line.title || "")));
      if (p.items.length > 8) outEl.append(el("div", "", "…"));
      info.append(outEl);
    }
    const acts = el("div", "pill");
    if (msg) acts.append(btn("Run now", async (b) => { b.disabled = true; msg.className = "msg"; msg.textContent = `Running ${p.name || p.id}…`; const x = await call("plugin_run", { id: p.id }); b.disabled = false; pluginList(true).then(() => drawPluginSurfaces()); if (!ok(x)) { msg.className = "msg err"; msg.textContent = errText(x); } else { msg.className = "msg"; msg.textContent = (x.output || "Ran with no output").slice(0, 2000); } }));
    if (window.TopFramePlugins?.hasOpen?.(p)) acts.append(btn("Open", async (b) => { b.disabled = true; const x = await call("plugin_open", { id: p.id }); b.disabled = false; if (!done(x)) toast(errText(x), true); }));
    if (window.TopFramePlugins?.hasGuide?.(p)) acts.append(btn("Guide", () => call("open_url", { url: p.guide }).then(failToast)));
    r.append(info, acts); return r;
  }
  async function drawPluginSurfaces() {
    const list = await pluginList(), enabled = list.filter((p) => p.enabled), key = JSON.stringify(enabled), count = enabled.length ? String(enabled.length) : "None";
    const rows = (msg) => () => (enabled.length ? enabled.map((p) => pluginRow(p, msg)) : [el("div", "sub", "No plugins enabled. Use Manage plugins to install or enable one.")]);
    // Overview card, then the Tools tab section.
    if (ov.plugins && !ov.plugins.hidden) { set(ov.plugins.cv, count); swap(ov.plugins.listEl, key, rows()); }
    if (tools.pluginSurf) { set(tools.pluginSurf.card.cv, count); swap(tools.pluginSurf.list, key, rows(tools.pluginSurf.msg)); }
  }
  const managePluginsPill = () => { const row = el("div", "pill"); row.append(btn("Manage plugins", () => call("open_settings", { section: "plugins" }))); return row; };
  /** The optional Overview card: built with the other cards, shown only when the preference is on. */
  function overviewPluginsCard() {
    const c = bodyCard("Plugins", "plug", "");
    c.dataset.m = "plugins"; c.dataset.orderId = "plugins"; c.tabIndex = 0; c.setAttribute("aria-labelledby", c._ctId);
    const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", c)?.append(grip);
    c.listEl = el("div", "list"); c.msgEl = el("div", "msg");
    c.body.append(el("div", "sub", "Optional: the plugins you enabled, on the dashboard."), c.listEl, managePluginsPill(), c.msgEl);
    c.hidden = true;
    return c;
  }
  /** The optional Tools-tab section: built with the other tools, shown only when the preference is on. */
  function buildToolsPlugins() {
    if (!tools.sec) return;
    const c = card("Plugins", "plug"), list = el("div", "list"), msg = el("div", "msg");
    c.append(el("div", "sub", "Optional: the plugins you enabled, next to the other tools."), list, managePluginsPill(), msg);
    tools.sec.plugins.append(c); tools.sec.plugins.hidden = true;
    tools.pluginSurf = { card: c, list, msg };
  }
  // A surface is drawn only while it is visible. The two switches are settings (plugins_ov /
  // plugins_tools), refreshed with the rest of the settings each tick: this window has its own copy
  // of web storage, so a preference written in the settings window would never arrive here.
  function syncPluginSurfaces() {
    const ovOn = pluginsOv, toolsOn = pluginsTools;
    if (ov.plugins) { const want = ovOn && pref("view", "detailed") !== "simple"; if (ov.plugins.hidden !== !want) { ov.plugins.hidden = !want; if (want) drawPluginSurfaces(); } else if (want && Date.now() - plugins.at > 8000) drawPluginSurfaces(); }
    if (tools.sec?.plugins) { if (tools.sec.plugins.hidden !== !toolsOn) { tools.sec.plugins.hidden = !toolsOn; if (toolsOn) drawPluginSurfaces(); } else if (toolsOn && Date.now() - plugins.at > 8000) drawPluginSurfaces(); }
  }

  // ------------------------------------------------------------ menu bar apps (shared by the dashboard and settings)
  // Unsorted apps follow `show_new`: visible unless you chose the Dimble way (hide everything not kept visible).
  const SECTION_OF = (H, id) => (H.visible.includes(id) ? "visible" : H.always_hidden.includes(id) ? "always" : (H.hidden || []).includes(id) ? "hidden" : H.show_new === false ? "hidden" : "visible");
  const SECTION_NAME = { visible: "Visible", hidden: "Hidden", always: "Always hidden" };
  function moveApp(H, id, to) {
    H.visible = H.visible.filter((x) => x !== id); H.always_hidden = H.always_hidden.filter((x) => x !== id); H.hidden = (H.hidden || []).filter((x) => x !== id);
    ({ visible: H.visible, hidden: H.hidden, always: H.always_hidden })[to].push(id);
  }
  // Icons come on their own, after the lists they belong to: macOS can take seconds to draw them, and a
  // window that waited for that stayed empty. Until then (and for an app without one) a list shows no picture.
  const appInfo = new Map(); // bundle id → { name, icon }, empty for an app that is not installed
  const NO_ICON = "data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAACADs="; // an image without a source gets a frame drawn around it
  const setIcon = (i) => { const src = appInfo.get(i.dataset.app)?.icon; i.src = src || NO_ICON; i.classList.toggle("none", !src); };
  const appIcon = (a) => { const i = el("img", "appico"); i.alt = ""; i.dataset.app = a.id; setIcon(i); return i; };
  /** Fetches the icons not asked for yet and puts them where they are missing. Answers whether there were any. */
  const loadIcons = async (ids) => {
    const want = ids.filter((id) => !appInfo.has(id)); if (!want.length) return false;
    const r = await call("app_icons", { ids: want }); if (!ok(r)) return false;
    want.forEach((id) => appInfo.set(id, r[id] || {}));
    $$("img.appico.none").forEach(setIcon);
    return true;
  };

  // ------------------------------------------------------------ lid action (shared by the dashboard and settings)
  /** The first lid-closed switch-on installs a root helper: explain it before macOS asks for a password. Shown only until it is installed (#522). */
  async function askLidHelper() {
    const st = await call("lid_status");
    if (!ok(st) || st.helper) return true;
    return window.TopFrameDialogs.confirm("Top Frame installs a small helper that sets lid-closed sleep with pmset, so the lid action needs no password after this. macOS asks for your password once. You can remove the helper any time in Power & lid.", { title: "Install the lid helper?", confirmLabel: "Continue" });
  }
  function lidText(v) {
    if (!v.supported) return "This Mac has no lid.";
    if (v.pending_left != null) return `Lid closed: ${v.action} in ${v.pending_left} s. Open the lid to cancel.`;
    const daily = (v.auto_at ? ` It arms itself every day at ${v.auto_at}.` : "") + (v.auto_off_at ? ` It disarms itself every day at ${v.auto_off_at}.` : "");
    if (!v.armed) return "Off. Closing the lid sleeps the Mac as usual." + ` Arm it and closing the lid will ${v.action} instead.` + (v.auto_arm ? " It arms itself again when Top Frame starts." : " Turn on \u201cArm again every time Top Frame starts\u201d to keep it on after a restart.") + daily;
    return `Armed${v.armed_left != null ? ` for ${dur(v.armed_left)} more` : ""}: closing the lid will ${v.action}.` + (v.skip_next ? " The next close is skipped." : "") + (v.auto_arm ? " Arms itself every time Top Frame starts." : "") + daily;
  }
  function lidButtons(v, act) {
    if (!v.supported) return [];
    // The first arm without the helper asks for the password, so it gets the same one-time explanation (#522).
    const arm = async (minutes) => { if (!v.helper && !(await askLidHelper())) return; return act("lid_arm", { minutes }); };
    const out = v.armed
      ? [btn("Disarm", () => act("lid_disarm"), "danger"), btn(v.skip_next ? "Don't skip" : "Skip next close", () => act("lid_skip", { on: !v.skip_next }))]
      : [btn("Arm", () => arm(0)), ...[[60, "1 h"], [240, "4 h"], [480, "8 h"]].map(([m, l]) => btn(l, () => arm(m)))];
    if (v.pending_left != null) out.unshift(btn("Cancel countdown", () => act("lid_cancel"), "danger"));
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
    const p = d.ping || { targets: [], captive: {} }, best = bestTarget(p.targets), first = best && best.last != null ? best : null, state = (p.captive || {}).state, s = d.snap;
    let cls = "off", txt = "No data", st0 = "Network details (2)";
    if (d.paused) { cls = "off"; txt = "Paused"; }
    else if (state === "offline" || (best && !first && best.samples > 0)) { cls = "bad"; txt = "Offline"; }
    else if (state === "portal") { cls = "warn"; txt = "Sign-in needed"; }
    else if (first) { const warn = d.loss_warn_pct ?? 3, bad = d.loss_bad_pct ?? 10; cls = first.loss >= bad ? "bad" : first.loss >= warn ? "warn" : ""; txt = ms(first.last); st0 = `Ping to ${first.host} · ${first.loss.toFixed(first.loss > 0 && first.loss < 1 ? 1 : 0)}% loss`; }
    const st = $("#status"), sc = "status " + cls; if (st.className !== sc) st.className = sc;
    set($("#status-txt"), txt); if (st.title !== st0) st.title = st0;
    set($("#sub"), d.paused ? "Monitoring paused" : `${s.host || "This Mac"}`);
    // A missing CPU temperature is explained on hover, not left as a bare dash.
    const tempSlot = ov.cpu?.r?.temp?.parentElement; if (tempSlot) tempSlot.title = s.cpu_temp != null ? "" : portable() ? "Not available: this computer reports no CPU temperature" : "Not available on this Mac: macOS reports no CPU temperature";
    // Settings that were reset on load (#B9): say so once, with a Dismiss that clears the notice.
    const bn = $("#badnote");
    if (bn && bn.dataset.txt !== (d.settings_bad || "")) {
      const bad = d.settings_bad || ""; bn.dataset.txt = bad; bn.hidden = !bad; bn.replaceChildren();
      if (bad) bn.append(el("span", "grow", bad), btn("Dismiss", async () => { const r = await call("settings_clear_bad"); if (done(r)) bn.hidden = true; else toast(errText(r), true); }));
    }
    const pb = $("#b-pause"); const want = d.paused ? "play" : "pause"; if (pb.dataset.s !== want) { pb.dataset.s = want; pb.innerHTML = icon(want) + (d.paused ? "Resume" : "Pause"); }
    if (tab === "tools") renderTools(d); // the Tools tab refreshes when it is opened (selectTab renders again)
    if (tab === "ov") updateOverview(d);
    if (tab === "net") renderNet(d);
    ov.popDraw?.();
    if (pendingFocus) { const f = pendingFocus; pendingFocus = null; focusModule(f); }
  }
  // A portable build says what it cannot do yet, once, at the top of the dashboard. On macOS this
  // never renders: `platform.native` is true and no card is added.
  let hintsDone = false;
  function platformNote(plat) {
    if (!!plat && !plat.native && !hintsDone) {
      hintsDone = true;
      document.documentElement.classList.add("portable");
      document.documentElement.classList.toggle("app-traffic", plat.app_traffic === true);
      plainTree(document.body);
      $$("#tabs kbd").forEach((k) => (k.textContent = keyHint(k.textContent)));
      $$("[title*='⌘']").forEach((n) => (n.title = keyHint(n.title)));
    }
    const host = $("#p-ov"); if (!host) return;
    const existing = $("#platform-note");
    if (!plat || plat.native) { existing?.remove(); return; }
    const flags = { "system stats": plat.system_stats, sensors: plat.sensors, battery: plat.battery, "Wi-Fi": plat.wifi, "hide icons": plat.icon_hiding, "keep awake": plat.keep_awake, "call and audio triggers": plat.call_audio_triggers, "the full-screen trigger": plat.fullscreen_trigger !== false, "charge limit": plat.charge_limit, "lid action": plat.lid_action, "Bluetooth devices": plat.bluetooth !== false, "per-app network traffic": !!plat.app_traffic, "media controls": !!plat.media_controls };
    const missing = [...Object.keys(flags).filter((k) => !flags[k]), "plugins"];
    if (tools.sec) set(tools.sec.bar.firstChild, "This computer");
    const tray = plat.tray_hosting === false ? "No tray icon: this desktop has no tray host. On GNOME, install the AppIndicator and KStatusNotifierItem Support extension, then log in again." : "";
    const text = [missing.length ? "Not available yet: " + missing.join(", ") + "." : "", tray].filter(Boolean).join(" ");
    // Reading it once is enough: it comes back only when it has something else to say.
    if (pref("platform-note", "") === text) { existing?.remove(); return; }
    const card = existing || (() => {
      const c = tpl(`<div class="card pnote" id="platform-note"><div class="ch"><div class="ib">${icon("info")}</div><b class="grow">Portable build</b></div><div class="sub"></div><div class="msg"></div></div>`);
      $(".ch", c).append(btn("Got it", () => { setPref("platform-note", $(".msg", c).textContent); c.remove(); }, "mini"));
      host.prepend(c);
      return c;
    })();
    const where = plat.os === "windows" ? "on Windows" : plat.os === "linux" ? "on Linux" : "on this platform";
    set($(".sub", card), `Top Frame ${where} shares the dashboard, settings, history, alerts and CLI. The parts that need macOS are left out.`);
    set($(".msg", card), text);
  }

  function renderTools(d) {
    syncPluginSurfaces(); tools.drawJump?.();
    if (tools.awakeInfo) {
      const [n, total] = d.awake_stats || [0, 0];
      tools.awakeStop.hidden = !d.awake;
      tools.awakeMore.hidden = !(d.awake && d.awake_left > 0);
      set(tools.awakeCv, d.awake ? (d.awake_left != null ? dur(d.awake_left) + " left" : "On") : "Off");
      const ag = d.agents || [], agKey = JSON.stringify(ag);
      swap(tools.awakeAgents, agKey, () => ag.map((x) => liRow(x.name, x.working ? "working" : "idle")));
      // The newest 20 finished sessions, from the local keep-awake log.
      const log = (d.awake_log || []).filter((x) => x.secs >= 60), logKey = JSON.stringify(log);
      swap(tools.awakeLog, logKey, () => (log.length ? log.map((x) => liRow(`${new Date(x.start * 1000).toLocaleString([], { dateStyle: "short", timeStyle: "short" })} · ${dur(x.secs)}`, `${x.reason} · ${x.ended}`)) : [el("div", "sub", "No finished sessions yet")]));
      set(tools.awakeInfo, (d.awake ? (d.awake_trigger ? (d.awake_why ? d.awake_why + ": keeping the Mac awake. " : "Started by a trigger. ") : d.awake_left != null ? "Stays awake until the time is up. " : "Stays awake until you stop it. ") : "Keeps the Mac from sleeping. Pick how long. ") + (n ? `${n} session${n > 1 ? "s" : ""}, ${dur(total)} awake since launch.` : ""));
      if (tools.powerbankBtn) {
        const on = !!d.powerbank;
        tools.powerbankOn = on;
        set($("span", tools.powerbankBtn), on ? "Power bank mode: on" : "Power bank mode");
        tools.powerbankBtn.classList.toggle("on", on);
      }
    }
    if (tools.lidInfo && d.lid) {
      const v = d.lid;
      tools.lidC.hidden = !v.supported;
      set(tools.lidCv, v.pending_left != null ? v.pending_left + " s" : v.armed ? (v.armed_left != null ? dur(v.armed_left) + " left" : "Armed") : "Off");
      set(tools.lidInfo, lidText(v));
      swap(tools.lidRow, lidKey(v), () => lidButtons(v, async (cmd, args) => { const r = await call(cmd, args); tools.lidMsg.textContent = done(r) ? "" : errText(r); }));
    }
    if (tools.timerVal) {
      set(tools.timerVal, d.timer ? mmss(d.timer[0]) : "");
      hide(tools.timerMore, !d.timer || !!d.pomodoro); // a plain timer would replace the round
      hide(tools.timerStop, !d.timer);
    }
    if (tools.pomoInfo) { const m = d.pomodoro; set(tools.pomoInfo, m ? `Pomodoro: round ${m.round} of ${m.rounds}, ${m.on_break ? "break" : "focus"}. Stop ends it.` : "Pomodoro: focus and break rounds, with a notification at each switch."); }
    if (tools.npRefresh && Date.now() - (tools.npAt || 0) > 10000) tools.npRefresh();
    if (tools.hideInfo) set(tools.hideInfo, d.hide === "hidden" ? "Icons are hidden." : d.hide === "revealed" ? "Hidden icons are revealed." : "All icons are shown.");
    if (tools.insights) { tools.insightSec.hidden = d.insights !== true; tools.insights.refresh(d.insights === true); } // no heading over nothing
  }

  // ------------------------------------------------------------ settings
  const MODS = [["cpu", "CPU"], ["mem", "Memory"], ["gpu", "GPU"], ["disk", "Disk"], ["net", "Network speed"], ["batt", "Battery"], ["ping", "Ping"], ["temp", "CPU temperature"], ["wifi", "Wi-Fi signal"], ["clock", "Clock"], ["timer", "Timer"], ["awake", "Keep awake (click toggles)"], ["power", "Power draw (W)"], ["fan", "Fan speed"], ["date", "Date"], ["today", "Data used today"], ["load", "Load average"], ["privacy", "Camera and mic in use"], ["vpn", "VPN status and exit location"], ["meeting", "Next meeting (needs Calendars access)"], ["reminders", "Reminders due (needs Reminders access)"], ["focus", "Focus status (needs Full Disk Access)"], ["btbatt", "Bluetooth batteries"], ["audio", "Audio output"], ["weather", "Weather (set a location below)"], ["timemachine", "Time Machine"], ["countdown", "Countdown"], ["hotspot", "Phone hotspot (data, speed, time)"]];
  const appNames = {};
  const EXTRA_NAMES = { airdrop: "AirDrop", lock: "Lock screen", media: "Playback", shortcuts: "Shortcuts menu", users: "Accounts", siri: "Siri", quicknote: "Quick Note", notifications: "Notification Center" };
  const isExtra = (id) => id in EXTRA_NAMES || /^(app|sc|sep):/.test(id);
  const modName = (id) => (MODS.find((m) => m[0] === id) || [])[1] || EXTRA_NAMES[id]
    || (id.startsWith("app:") ? "Open " + (appNames[id.slice(4)] || id.slice(4)) : id.startsWith("sc:") ? "Shortcut: " + id.slice(3) : id.startsWith("sep:") ? "Separator" : id);
  const STYLES = [["auto", "Default"], ["text", "Number only"], ["gauge", "Number + bar"], ["ring", "Number + ring"], ["pie", "Number + pie"], ["bars", "History bars"], ["line", "History line"], ["status", "Status dot (latency and loss)"]];
  // What each module can draw; modules missing here have one fixed look.
  const ONE = ["auto", "text", "gauge", "ring", "pie"], ALL = [...ONE, "bars", "line"];
  const STYLE_OPTS = { cpu: ALL, mem: ALL, gpu: ALL, ping: [...ALL, "status"], net: ["auto", "text", "bars", "line"], batt: ["auto", "text", "ring", "pie"], disk: ONE, temp: ONE, power: ONE, fan: ONE, timer: ONE, load: ONE, vpn: ["auto", "text"] };
  /** Items that can leave the menu bar while idle: id, label, macOS only. */
  const ONLY_ACTIVE = [["focus", "Focus", true], ["timemachine", "Time Machine", true], ["timer", "Timer"], ["awake", "Keep awake"], ["vpn", "VPN"]];
  /** Where Windows and Linux show what is picked for the menu bar: they have one tray icon. */
  const trayNote = () => ctxData.platform?.os === "windows"
    ? "Windows shows these readings when you point at the tray icon."
    : "These readings stand beside the tray icon on desktops that show a label there, such as GNOME with the AppIndicator extension.";
  const MENU_NAMES = [["stats", "Stats rows"], ["sparkline", "Ping graph and loss"], ["copy", "Copy stats"], ["numbers", "Numbers only"], ["hide", "Hide icons"], ["awake", "Keep awake"], ["powerbank", "Power bank mode"], ["lid", "Lid action"], ["schedule", "Scheduled power"], ["timer", "Timer"], ["pause", "Pause monitoring"]];
  /** Entries of that menu that only a Mac has (`in_menu` in app.rs). */
  const MAC_MENU = ["numbers", "hide", "powerbank", "lid", "schedule"];
  const SYS = [[2, "Clock"], [8, "Control Center"], [6, "Wi-Fi"], [1, "Bluetooth"], [0, "Battery"], [5, "Sound"], [3, "Displays"], [4, "Keyboard"], [7, "Screen Mirroring"]];
  /** Other names people type for macOS's own icons. */
  const SYS_ALIAS = { 2: "time date notification center", 8: "cc", 6: "wlan wifi network", 1: "bt", 0: "power batt", 5: "volume audio", 3: "screen brightness", 4: "input source language", 7: "airplay" };
  /** Clicks on real icons need the menu bar of macOS 27. */
  let hideSupported = false;
  const canOpenIcons = () => hideSupported;
  /** How often each icon was opened from the finder, on this Mac only. */
  const iconUses = () => { try { const u = JSON.parse(pref("icon-uses", "{}")); return u && typeof u === "object" ? u : {}; } catch { return {}; } };
  function countIconUse(id) {
    const u = iconUses(); u[id] = (Number(u[id]) || 0) + 1;
    // Halved now and then, so an icon you used a lot last year does not stay on top.
    const top = Math.max(...Object.values(u)); if (top > 50) for (const k in u) { u[k] = Math.floor(u[k] / 2); if (!u[k]) delete u[k]; }
    setPref("icon-uses", JSON.stringify(u));
  }
  const SYS_ICON = { 2: "clock", 8: "sliders", 6: "wifi", 1: "bt", 0: "batt", 5: "music", 3: "sun", 4: "keyboard", 7: "laptop" };
  const SPEEDS = [[1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"]];
  // [id, title, icon, tile colour, lead]
  // Grouped in the sidebar under the heading in NAV_GROUP (none for the everyday ones at the top).
  const SECTIONS = [
    ["general", "General", "sliders", "Startup, updates, timers, screenshots and monitoring."],
    ["appearance", "Appearance", "palette", "Themes, accent colour, text size and density."],
    ["dashboard", "Dashboard", "gauge", "Simple numbers or detailed cards, and what each one shows."],
    ["menubar", "Menu bar", "menubar", "What shows in the menu bar and how it looks."],
    ["hide", "Hide icons", "eyeoff", "Tuck other apps' menu bar icons away until you need them."],
    ["keys", "Shortcuts", "keyboard", "Keyboard shortcuts that work in any app."],
    ["battery", "Battery", "batt", "Charge, health, what charging gently saved, the time spent on AC, and the charge limit."],
    ["awake", "Keep awake", "power", "Keep the Mac from sleeping, for a while or while something runs."],
    ["powerbank", "Power bank", "batt", "Charge a phone from the Mac in a bag without heating it up."],
    ["lid", "Lid action", "laptop", "Power off or restart when you close the lid. Off until you arm it."],
    ["schedule", "Scheduled power", "clock", "Power off or restart at a set time. A missed time is skipped, never run late."],
    ["ping", "Network", "activity", "Ping hosts, packet loss, DNS and data usage."],
    ["alerts", "Alerts", "bell", "Notifications when something needs your attention. Off by default."],
    ["dvr", "System history", "activity", "The last 24 hours of CPU, memory, battery and disk, with an incident report you can export."],
    ["plugins", "Plugins", "plug", "Small add-ons that run on this Mac. One uses the network only if you allow it."],
    ["thanks", "Thanks", "heart", "Top Frame is free because of the people and projects below."],
    ["about", "About", "info", "Version, updates, backup and scripting."],
  ];
  /** Not in the sidebar: it opens at the first launch and from the command palette. */
  const WELCOME = ["welcome", "Welcome to Top Frame", "", "A few choices to start with. Everything can be changed later."];
  const NAV_GROUP = { battery: "Power", ping: "Monitoring", plugins: "More" };
  /** Sections most people never open: listed only with "Show advanced settings" (search still finds them). */
  const NAV_ADV = new Set(["powerbank", "lid", "schedule"]);
  /** Marks a group or row as advanced: shown only with "Show advanced settings". */
  const adv = (n) => { n.classList.add("adv"); return n; };
  let S = null, DEFAULTS = null, saveTimer = null, ctxData = {};

  // The menu bar, the CLI, the dashboard and the app itself change settings too, while this page holds its own
  // copy (its controls keep references into it). So before a save, and when the window comes back to the front,
  // the page takes over what changed elsewhere, except where it was changed here as well.
  let base = null, seen = null; // the copy as it was loaded or last sent, and what the app answered to that
  const plain = (v) => !!v && typeof v === "object" && !Array.isArray(v);
  const own = (o, k) => (plain(o) && hasOwn(o, k) ? o[k] : undefined);
  const put = (o, k, v) => Object.defineProperty(o, k, { value: v, enumerable: true, configurable: true, writable: true }); // a snapshot may be named "__proto__"
  const same = (a, b) => a === b || (!!a && !!b && typeof a === "object" && typeof b === "object" && Array.isArray(a) === Array.isArray(b)
    && Object.keys(a).length === Object.keys(b).length && Object.keys(a).every((k) => hasOwn(b, k) && same(a[k], b[k])));
  function adopt(mine, base, seen, fresh) { // true when something was taken over
    let took = false;
    for (const k of new Set([...Object.keys(mine), ...Object.keys(fresh)])) {
      const m = own(mine, k), now = own(fresh, k);
      if (same(now, own(seen, k))) continue; // not changed elsewhere
      if (plain(m) && plain(now)) {
        for (const o of [base, seen]) if (!plain(own(o, k))) put(o, k, {});
        took = adopt(m, base[k], seen[k], now) || took; continue;
      }
      if (!same(m, own(base, k))) continue; // changed here too
      took = true;
      if (now === undefined) { delete mine[k]; delete base[k]; delete seen[k]; continue; }
      put(base, k, clone(now)); put(seen, k, clone(now));
      if (!Array.isArray(m) || !Array.isArray(now)) { put(mine, k, clone(now)); continue; }
      const left = [...m], keep = (x) => { const i = left.findIndex((y) => same(x, y)); return i < 0 ? clone(x) : left.splice(i, 1)[0]; };
      m.splice(0, m.length, ...now.map(keep));
    }
    return took;
  }
  let stale = false; // something was taken over, and the open section still shows the old value
  function catchUp() {
    if (!stale || held(root) || $(".theme-dlg") || document.activeElement?.matches("input, select, textarea")) return;
    stale = false; redrawSettings();
  }
  /** Takes over what changed elsewhere, unless a save is on its way (that does it too). */
  async function pull() {
    if (!S || saveTimer || saving) return;
    const fresh = await call("settings_get");
    if (!ok(fresh) || saveTimer || saving) return;
    if (adopt(S, base, seen, fresh)) stale = true;
    catchUp();
  }
  let saving = null;
  let afterSave = () => {}; // set by a section that shows what a change led to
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
    if (ok(fresh) && adopt(S, base, seen, fresh)) stale = true;
    // Controls retain references into S. Capture what is actually sent so edits made while the
    // request is in flight are not mistaken for already-saved live settings.
    const sent = clone(S);
    const r = await call("settings_set", { settings: sent });
    if (ok(r)) { base = sent; seen = r; afterSave(); }
    flash(ok(r) ? "Saved" : "Could not save: " + errText(r));
    // The toast fades; a failure stays on screen with a Retry until a save goes through.
    if (ok(r)) saveStatus.replaceChildren();
    else saveStatus.replaceChildren(el("span", "", "Not saved: " + errText(r)), btn("Retry", () => saveNow(), "mini"));
    catchUp();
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
  // A field that still has the focus has not reported its text yet: leaving it does.
  window.__flushAndClose = () => { document.activeElement?.blur(); return flushSave().finally(closeWindow); };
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
    const isChangedSetting = control?._settingPath && (() => { const d = control._settingPath.reduce((v, k) => v?.[k], DEFAULTS); const current = control._settingPath.reduce((v, k) => v?.[k], S); return d !== undefined && !same(d, current); })();
    const isChangedPref = control?._prefKey && pref(control._prefKey, control._prefDefault) !== control._prefDefault;
    r.append(t); if (control) { r.append(control); labelRow(control, name.id, subEl && subEl.id); }
    if (isChangedSetting || isChangedPref) {
      r.classList.add("modified"); name.after("\u2002", el("span", "modified-mark", "Modified")); // beside the title: under the description it made the row taller
      const reset = btn("Reset", () => resetRow(control), "mini"); reset.setAttribute("aria-label", "Reset to its default value"); reset.title = `Reset ${title} to its default`; r.append(reset);
    }
    return r;
  }
  // Puts one row back to its default and redraws the section. The settings save is the same one a control edit makes.
  function resetRow(control) {
    if (control._settingPath) {
      const path = control._settingPath, fallback = path.reduce((v, k) => v?.[k], DEFAULTS);
      if (fallback === undefined) return;
      path.slice(0, -1).reduce((v, k) => v[k], S)[at(path, -1)] = JSON.parse(JSON.stringify(fallback));
      save();
    } else if (control._prefKey) {
      setPref(control._prefKey, control._prefDefault); applyTheme(); applyMotion();
    }
    redrawSettings();
  }
  let openSection = () => {}; // set by buildSettings: opens a section by id
  let redrawSettings = () => {}; // set by buildSettings: redraws the open section or the search results
  function toggle(get, setv) { const i = checkbox("sw", get()); i.addEventListener("change", () => { setv(i.checked); save(); }); return i; }
  function select(opts, get, setv) {
    const s = el("select"), cur = String(get());
    // A stored value that is not one of the steps (an import, an edited file) is still shown, not left blank.
    if (!opts.some(([v]) => String(v) === cur)) { opts = [...opts, [typeof opts[0][0] === "number" ? Number(cur) : cur, cur]]; if (typeof opts[0][0] === "number") opts.sort((a, b) => a[0] - b[0]); }
    opts.forEach(([v, l]) => { const o = el("option", "", l); o.value = v; s.append(o); });
    s.value = cur; // The option's own value, not its text in the page: a number or a yes/no sent as text is refused with the whole save.
    s.addEventListener("change", () => { setv(opts.find(([v]) => String(v) === s.value)[0]); save(); }); return s;
  }
  function number(get, setv, min, max, suffix, floor = 0) {
    const w = el("span", "numwrap"), i = el("input"); i.type = "number"; i.min = min; i.max = max; i.value = get() ?? 0;
    // Clamped and whole: the tray stores these as unsigned integers and refuses anything else. A nonzero value under `floor` is raised to it, as the tray does.
    i.addEventListener("change", () => { let v = Math.round(Math.min(max, Math.max(min, Number(i.value) || 0))); if (v && v < floor) v = floor; i.value = v; setv(v); save(); }); w.append(i); if (suffix) w.append(el("span", "mut small", suffix)); return w;
  }
  // Bind a control to obj[key]: the setting key names are the ones the tray process stores.
  const onoff = (o, k) => { const c = toggle(() => o[k], (v) => (o[k] = v)); c._settingPath = settingPath(o, k); return c; };
  const choose = (opts, o, k, d) => { const c = select(opts, () => (d === undefined ? o[k] : o[k] || d), (v) => (o[k] = v)); c._settingPath = settingPath(o, k); return c; };
  const prefSelect = (opts, k, d) => { const c = select(opts, () => pref(k, d), (v) => setPref(k, v)); c._prefKey = k; c._prefDefault = d; return c; }; // view preferences live in web storage
  const amount = (o, k, min, max, suffix, floor) => { const c = number(() => o[k], (v) => (o[k] = v), min, max, suffix, floor); c._settingPath = settingPath(o, k); return c; };
  /** A limit that is stored as 0 while it is off: a switch, and the number only while it is on. */
  function limitRow(title, sub, o, k, max, suffix, fallback, floor = 1) {
    const w = el("span", "limit"), on = checkbox("sw", o[k] > 0), num = number(() => o[k], (v) => (o[k] = v), 1, max, suffix, floor), i = $("input", num);
    let last = o[k] || DEFAULTS?.alerts?.[k] || fallback;
    i.setAttribute("aria-label", title + " limit"); num.hidden = !on.checked;
    on.addEventListener("change", () => {
      if (on.checked) { o[k] = last; i.value = last; } else { last = o[k] || last; o[k] = 0; }
      num.hidden = !on.checked; save();
    });
    w.append(num, on); w._settingPath = settingPath(o, k);
    return row(title, sub, w);
  }
  /** `setv` returning false refuses the text: the saved value comes back and nothing is saved. */
  function text(get, setv, ph) { const i = el("input"); i.type = "text"; i.value = get(); i.placeholder = ph || ""; i.addEventListener("change", () => { if (setv(i.value) === false) i.value = get(); else save(); }); return i; }
  const group = (title, ...rows) => { const c = el("section", "group"); if (title) c.append(el("h2", "", title)); c.append(...rows.filter((x) => x != null)); return c; };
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
    const tiles = el("div", "set col"); tiles.append(el("div", "t", "Numbers in the simple view"), prefChips("tiles", TILE_DEFAULT, TILES.filter(readable), false));
    const cards = el("div", "set col"); cards.append(el("div", "t", "Cards in the detailed view"), prefChips("cards", CARDS_OFF, CARDS.filter(readable), true));
    return [
      group("View",
        row("Dashboard style", "Simple shows numbers with small graphs. Also on the Overview tab", viewSel),
        row("Tile size", "Compact fits three tiles per row", prefSelect([["", "Large"], ["compact", "Compact"]], "tilesize", "")),
        // Only the list of the style in use: the other one changes nothing until you switch.
        ...onlyWith(viewSel, () => pref("view", "detailed") === "simple", tiles), ...onlyWith(viewSel, () => pref("view", "detailed") !== "simple", cards),
        note("Click a tile to see its details. What this Mac does not have (no GPU, no battery…) stays hidden either way.")),
      group("Units",
        row("Temperature", null, prefSelect([["c", "Celsius"], ["f", "Fahrenheit"]], "temp", "c")),
        row("Network speeds", null, prefSelect([["bytes", "Bytes (MB/s)"], ["bits", "Bits (Mbit/s)"]], "units", "bytes"))),
      group("Motion", (() => { const w = el("div", "set col"); w.append(el("div", "t", "Animation"), optionCards([["off", "Instant", "m-off"], ["snappy", "Snappy", "m-snappy"], ["expressive", "Expressive", "m-expr"]], () => pref("animation", "snappy"), (v) => { setPref("animation", v); applyMotion(); flash("Saved"); })); return w; })()),
      adv(group("Memory",
        row("Keep the dashboard ready after closing", "Opens instantly within this time, then frees its memory. Off also stops it from loading while the pointer rests on its icon", select([[0, "Off"], [5, "5 s"], [15, "15 s"], [30, "30 s"], [60, "1 min"]], () => S.ui_keep_s ?? 5, (v) => (S.ui_keep_s = v))))),
      (() => {
        const I = S.insights, box = el("div");
        const drawI = () => {
          const sw = onoff(I, "enabled"); sw.addEventListener("change", () => drawI());
          const rows = [row("System insights", "Disk forecast and health (SMART), heat, memory growth, crashes and open ports", sw)];
          if (I.enabled) rows.push(
            ...["disk_forecast|Disk fill forecast|How fast the boot volume fills, and the date it would be full", "smart|Disk health (SMART)|The disk's own health verdict, in plain words", "thermal_history|Thermal history|Has the Mac been slowing itself down, and for how long", "memory_leaks|Memory growth|Which apps are growing, and how fast, in MB/min", "crash_digest|Crash digest|What has been crashing lately (DiagnosticReports)", "ports|Listening ports|Which TCP ports are listening, and what opened or closed"].map((s) => { const [k, t, sub] = s.split("|"); return row(t, sub, onoff(I, k)); }),
            adv(row("Forecast window", "Days of disk history to average", amount(I, "forecast_days", 7, 365, "days"))),
            adv(row("Crash window", "Days of crash reports to scan", amount(I, "crash_days", 1, 90, "days"))),
            adv(row("Watch apps above", "Only processes using at least this much memory are watched for growth", amount(I, "leak_floor_mb", 50, 64000, "MB"))));
          box.replaceChildren(...rows);
        };
        drawI();
        return fold(group("System insights", box), false, "Disk space forecast, heat, growing memory, crashes and open ports");
      })(),
    ];
  }

  // Gap between menu bar icons (NSStatusItemSpacing). Picking one applies it at once: it writes
  // the setting and restarts the system's menu bar items, so the change shows straight away.
  const GAPS = [[4, "Tight"], [8, "Compact"], [12, "Roomy"], [null, "macOS default"]];
  function spacingRow() {
    const range = el("input"); range.type = "range"; range.min = 1; range.max = 28; range.setAttribute("aria-label", "Icon spacing in pixels");
    const prev = tpl(`<div class="mbprev" aria-hidden="true">${["activity", "bt", "wifi", "batt"].map(icon).join("")}<b>9:41</b></div>`);
    const seg = el("div", "vseg"); seg.setAttribute("role", "radiogroup"); seg.setAttribute("aria-label", "Icon spacing");
    let cur = null;
    // macOS draws its default at about 16 pt; the preview shows that.
    const show = (v) => { cur = v; range.value = v ?? 16; range.setAttribute("aria-valuetext", v == null ? "macOS default" : v + " pixels"); prev.style.setProperty("--g", v ?? 16); $$("button", seg).forEach((b) => { const on = b.value === String(v); b.classList.toggle("on", on); b.setAttribute("aria-checked", on); }); };
    const draw = () => {
      const opts = GAPS.some(([v]) => v === cur) ? GAPS : [...GAPS.slice(0, -1), [cur, cur + " px"], at(GAPS, -1)].sort((a, b) => (a[0] ?? 99) - (b[0] ?? 99));
      seg.replaceChildren(...opts.map(([v, label]) => {
        const b = el("button", "", label); b.value = String(v); b.setAttribute("role", "radio");
        b.addEventListener("click", () => apply(v));
        return b;
      }));
      show(cur);
    };
    const apply = async (v) => {
      if (v === cur || seg.classList.contains("busy")) return;
      const was = cur; show(v); seg.classList.add("busy"); range.disabled = true;
      const r = await call("icon_spacing_set", { px: v });
      const r2 = ok(r) ? await call("menubar_restart") : r;
      seg.classList.remove("busy"); range.disabled = false;
      if (ok(r2)) { flash(v == null ? "Back to macOS's spacing" : `Icons ${v} px apart`); draw(); } else { show(was); flash(errText(r2)); }
    };
    // The preview follows the slider; the menu bar changes once it is let go.
    range.addEventListener("input", () => prev.style.setProperty("--g", range.value));
    range.addEventListener("change", () => apply(Number(range.value)));
    draw();
    call("icon_spacing_get").then((v) => { if (ok(v)) { cur = v; draw(); } });
    const r = el("div", "set col");
    const t = el("div", "t", "Icon spacing"); t.append(el("small", "", "Room between all menu bar icons. Other apps follow when they restart."));
    r.append(t, wrapEl("spc", seg, prev), range);
    return r;
  }

  /** A group that shows only its title until it is opened. Search results show it in full. `open`: how it starts out.
   *  `hint`: what is inside, in a few words under the title while it is closed. */
  const openFolds = new Map();
  function fold(g, open = false, hint = "") {
    const h = $("h2", g), title = h.textContent, b = tpl(`<button type="button" class="fold-b"><span></span><i aria-hidden="true">›</i></button>`);
    const set = (on) => { g.classList.toggle("open", on); b.setAttribute("aria-expanded", String(on)); openFolds.set(title, on); };
    $("span", b).textContent = title; h.replaceChildren(b);
    if (hint) { const s = el("small", "", hint); s.id = "fold-" + title.replace(/\W+/g, "-"); s.setAttribute("aria-hidden", "true"); b.setAttribute("aria-describedby", s.id); $("span", b).append(s); } // the title stays the button's name
    g.classList.add("fold"); g._unfold = (on = true) => set(on);
    b.addEventListener("click", () => set(!g.classList.contains("open")));
    set(openFolds.has(title) ? openFolds.get(title) : open);
    return g;
  }
  /** Rows that only matter while `on()` is true, such as the hours of a schedule. Search results still show them.
   *  `control`: the setting they hang on. */
  function onlyWith(control, on, ...rows) {
    const set = () => rows.forEach((r) => r?.classList.toggle("idle", !on()));
    control.addEventListener("change", set); set();
    return rows;
  }
  /** Where a reading sits among the ones to add; one that is not listed goes to the last row. */
  const MOD_KINDS = [["This Mac", ["gpu", "disk", "batt", "cpu", "mem", "temp", "power", "fan", "load"]], ["Network", ["net", "ping", "wifi", "today", "vpn", "hotspot"]],
    ["Your day", ["clock", "date", "meeting", "reminders", "timer", "countdown", "weather"]], ["More", []]];

  /** A see-through colour over the menu bar (`settings.tint`, drawn by color.rs). */
  function tintGroup() {
    const T = S.tint;
    const colour = (k, label) => {
      const i = el("input"); i.type = "color"; i.value = T[k]; i._settingPath = settingPath(T, k); i.setAttribute("aria-label", label);
      i.addEventListener("change", () => { T[k] = i.value; save(); });
      return i;
    };
    const style = choose([["off", "Off"], ["solid", "One colour"], ["gradient", "Two colours"]], T, "style");
    const coloured = onlyWith(style, () => T.style !== "off",
      row("Colour", null, colour("color", "Menu bar colour")),
      row("Line underneath", "A solid line along the bottom of the menu bar", onoff(T, "line")));
    const second = onlyWith(style, () => T.style === "gradient", row("Second colour", "The first runs into this one, from left to right", colour("color2", "Second menu bar colour")));
    return group("Colour",
      row("Menu bar colour", "Drawn over the menu bar, and see-through. Clicks go through it", style),
      coloured[0], ...second, coloured[1],
      row("Strength", "How solid the colour is", choose([[10, "Faint"], [15, "Light"], [25, "Medium"], [40, "Strong"], [60, "Very strong"]], T, "opacity")),
      row("Turn red on trouble", "While the internet is down, or the battery is low and unplugged", onoff(T, "trouble")));
  }

  function menuBarGroups() {
    const wrap = el("div", "mods2"), addWrap = el("div", "addmods");
    const add = (id) => { if (!S.bar.includes(id)) { S.bar = [...S.bar, id]; save(); redraw(); setup[id]?._unfold(); } };
    const setup = {}; // readings with options further down: the group that holds them
    let drawPri = () => {}, refreshFit = () => {};
    const redraw = () => {
      rebuild(wrap, () => !S.bar.length ? [el("div", "sub", "Nothing yet. Add a reading below.")] : S.bar.map((id) => {
        const name = modName(id), r = el("div", "modrow"), extra = isExtra(id);
        const rm = btn("Remove", () => { S.bar = S.bar.filter((m) => m !== id); save(); redraw(); }, "mini"); rm.setAttribute("aria-label", plainText("Remove " + name + " from the menu bar"));
        const opts = STYLE_OPTS[id], styles = STYLES.filter(([v]) => opts && opts.includes(v));
        const sel = extra || !opts ? el("span") : select(styles, () => (styles.some(([v]) => v === S.widgets[id]) ? S.widgets[id] : "auto"), (v) => { if (v === "auto") delete S.widgets[id]; else S.widgets[id] = v; });
        if (sel.tagName === "SELECT") { sel.setAttribute("aria-label", name + " style"); macOnly(sel); } // the picture is drawn on macOS only
        if (S.bar_text_only && opts) sel.disabled = true;
        const up = btn("↑", () => { const i = S.bar.indexOf(id); if (i > 0) { [S.bar[i - 1], S.bar[i]] = [S.bar[i], S.bar[i - 1]]; save(); redraw(); } }, "mini"); up.setAttribute("aria-label", "Move " + name + " up");
        const dn = btn("↓", () => { const i = S.bar.indexOf(id); if (i >= 0 && i < S.bar.length - 1) { [S.bar[i + 1], S.bar[i]] = [S.bar[i], S.bar[i + 1]]; save(); redraw(); } }, "mini"); dn.setAttribute("aria-label", "Move " + name + " down");
        // F13: an SF Symbol name or one emoji replaces the module's drawn face (drawn in Rust).
        let iconIn = null;
        if (!extra) {
          iconIn = el("input", "iconin" + ((S.bar_icons || {})[id] ? "" : " adv")); iconIn.type = "text"; iconIn.value = (S.bar_icons || {})[id] || ""; iconIn.placeholder = "Icon"; iconIn.title = "SF Symbol name (like bolt.fill) or one emoji";
          iconIn.setAttribute("aria-label", name + " icon");
          macOnly(iconIn);
          iconIn.addEventListener("change", () => {
            S.bar_icons = S.bar_icons || {};
            const v = iconIn.value.trim();
            // Mirrors settings::valid_icon: an SF Symbol name (ASCII letters, digits and . - _, two
            // to 64 characters) or one glyph, which for an emoji can be several code points. Anything
            // else would be dropped on the next load.
            const glyphs = window.Intl?.Segmenter ? [...new Intl.Segmenter().segment(v)] : [...v];
            const good = !v || /^[A-Za-z0-9._-]{2,64}$/.test(v) || (glyphs.length === 1 && !/^[\x20-\x7e]{2,}$/.test(v));
            if (!good) { iconIn.value = S.bar_icons[id] || ""; flash("Use an SF Symbol like bolt.fill, or one emoji"); return; }
            if (v) S.bar_icons[id] = v; else delete S.bar_icons[id];
            save();
          });
        }
        // The arrows stay enabled at both ends: a disabled one would drop the keyboard focus on arrival.
        r.append(el("span", "grow", name), ...(iconIn ? [iconIn] : []), sel, wrapEl("updown", up, dn, rm)); return r;
      }));
      const placed = MOD_KINDS.flatMap(([, ids]) => ids);
      rebuild(addWrap, () => MOD_KINDS.map(([kind, ids], k) => {
        const all = k === MOD_KINDS.length - 1 ? MODS.map(([id]) => id).filter((id) => !placed.includes(id)) : ids, rest = all.filter((id) => !S.bar.includes(id) && readable([id]));
        const line = el("div", "addrow"), chips = el("div", "mods"); line.hidden = !rest.length;
        chips.append(...rest.map((id) => { const b = el("button", "addchip", "+ " + modName(id).replace(/ \(.*\)$/, "")); b.type = "button"; b.title = modName(id); b.setAttribute("aria-label", "Add " + modName(id)); b.addEventListener("click", () => add(id)); return b; }));
        line.append(el("span", "mut small", kind), chips); return line;
      }));
      drawPri();
      refreshFit();
    };
    redraw();
    const sel = choose([["items", "Separate items"], ["single", "One combined item"]], S, "bar_mode", "items");
    const modsRow = el("div", "set col"); modsRow.append(wrap);
    const addMods = el("div", "set col"); addMods.append(el("div", "t", "Add to your menu bar"), addWrap);
    const appSel = el("select"), scIn = el("input");
    scIn.type = "text"; scIn.placeholder = "Shortcut name";
    call("running_apps_light").then((a) => { if (!ok(a)) return; a.forEach((x) => (appNames[x.id] = x.name)); redraw(); appSel.replaceChildren(el("option", "", "Pick an app…"), ...a.filter((x) => x.id !== "com.apple.systemuiserver").map((x) => { const o = el("option", "", x.name); o.value = x.id; return o; })); });
    appSel.addEventListener("change", () => { if (appSel.value) add("app:" + appSel.value); appSel.selectedIndex = 0; });
    const extrasRows = [
      row("App launcher", "Opens the app. Also helps when an app's own icon cannot be hidden", appSel),
      row("Shortcut button", "Runs a Shortcut from the Shortcuts app", wrapEl("pill", scIn, btn("Add", () => { const n = scIn.value.trim(); if (n) { add("sc:" + n); scIn.value = ""; } }))),
      row("Separator", "A thin divider; ⌘-drag it anywhere", btn("Add", () => { let n = 1; while (S.bar.includes("sep:" + n)) n++; add("sep:" + n); })),
      row("AirDrop · Lock screen", null, wrapEl("pill", btn("Add AirDrop", () => add("airdrop")), btn("Add Lock", () => add("lock")))),
      row("Playback", "Previous, play or pause, and next. With Accessibility allowed it works with every player, else with Music and Spotify", btn("Add", () => add("media"))),
      row("Shortcuts menu", "All your Shortcuts by folder, one click to run", btn("Add", () => add("shortcuts"))),
      row("Accounts", "Switches to another account on this Mac, or locks the screen", btn("Add", () => add("users"))),
      row("Siri · Quick Note · Notification Center", null, wrapEl("pill", btn("Add Siri", () => add("siri")), btn("Add Quick Note", () => add("quicknote")), btn("Add Notification Center", () => add("notifications")))),
    ];
    // F12: the countdown list editor. Rows with a blank label or a bad date are dropped by the backend.
    const cdEditor = () => {
      const list = el("div", "mods2");
      let focusLast = false;
      const draw = () => {
        S.countdowns = Array.isArray(S.countdowns) ? S.countdowns : [];
        const rows = S.countdowns.map((c, i) => {
          const r = el("div", "modrow"), label = el("input"), date = el("input");
          label.type = "text"; label.maxLength = 24; label.value = c.label || ""; label.placeholder = "Label"; label.setAttribute("aria-label", "Countdown label");
          label.addEventListener("change", () => { c.label = label.value.trim(); save(); });
          date.type = "date"; date.value = c.date || ""; date.setAttribute("aria-label", "Countdown date");
          date.addEventListener("change", () => { c.date = date.value; save(); });
          r.append(label, date, btn("Remove", () => { S.countdowns.splice(i, 1); save(); draw(); }, "mini"));
          return r;
        });
        const addBtn = btn("Add countdown", () => {
          if (S.countdowns.length >= 20) { flash("Up to 20 countdowns are supported."); return; }
          S.countdowns = [...S.countdowns, { label: "", date: "" }]; focusLast = true; draw();
        });
        addBtn.disabled = S.countdowns.length >= 20;
        list.replaceChildren(...rows, wrapEl("pill", addBtn));
        if (focusLast && rows.length) { focusLast = false; rows[rows.length - 1].querySelector("input")?.focus(); }
      };
      draw();
      return list;
    };
    // F14: priority order (highest first = created first = rightmost = trimmed last by macOS).
    const priWrap = el("div", "mods2");
    const priOrder = () => { const base = S.bar.filter((id) => !isExtra(id)), pr = (S.bar_priority || []).filter((id) => base.includes(id)); return [...pr, ...base.filter((id) => !pr.includes(id))]; };
    drawPri = () => {
      const list = priOrder();
      rebuild(priWrap, () => (list.length ? list.map((id, i) => {
        const r = el("div", "modrow"), name = modName(id);
        const up = btn("↑", () => { const l = priOrder(); [l[i - 1], l[i]] = [l[i], l[i - 1]]; S.bar_priority = l; save(); drawPri(); }, "mini"), dn = btn("↓", () => { const l = priOrder(); [l[i + 1], l[i]] = [l[i], l[i + 1]]; S.bar_priority = l; save(); drawPri(); }, "mini");
        up.disabled = i === 0; dn.disabled = i === list.length - 1;
        up.setAttribute("aria-label", "Give " + name + " higher priority"); dn.setAttribute("aria-label", "Give " + name + " lower priority");
        r.append(el("span", "grow", name), el("span", "mut small", i === 0 ? "kept longest" : i === list.length - 1 ? "dropped first" : ""), wrapEl("updown", up, dn)); return r;
      }) : [el("div", "sub", "No fixed modules in the bar yet.")]));
    };
    drawPri();
    // #B13: live bar_fit estimate and the modules macOS left off the bar right now.
    const fitLine = el("div", "sub"), fitWarn = el("div", "msg err"); fitLine.hidden = fitWarn.hidden = true;
    let fitTimer = 0;
    refreshFit = () => {
      clearTimeout(fitTimer);
      fitTimer = setTimeout(async () => {
        if (!fitLine.isConnected) return;
        const f = await call("bar_fit");
        if (!fitLine.isConnected) return;
        if (!ok(f) || !f) { fitLine.hidden = fitWarn.hidden = true; return; }
        const off = Array.isArray(f.unplaced) && !portable() ? f.unplaced : []; // one tray icon always has its place
        fitWarn.hidden = !off.length;
        if (off.length) fitWarn.textContent = `No room right now for ${off.map(modName).join(", ")}. Remove something, or choose what stays under “When the bar runs out of room”.`;
        if (off.length) {
          fitLine.className = "msg err";
          fitLine.textContent = `Left off the bar right now by macOS: ${off.map(modName).join(", ")}.`;
          fitLine.hidden = false;
        } else if (f.screen_width > 0 && Array.isArray(f.items)) {
          fitLine.className = "sub";
          const est = `Estimated width: ~${Math.round(f.total_width || 0)} of ${Math.round(f.usable_width || 0)} px usable (assumes ~35% reserved for app menus and system icons, so this warns early).`;
          fitLine.textContent = f.estimated_dropped > 0
            ? `${est} About ${f.estimated_dropped} item${f.estimated_dropped === 1 ? "" : "s"} may be trimmed.`
            : `${est} All ${f.items.length} item${f.items.length === 1 ? "" : "s"} should fit.`;
          fitLine.hidden = false;
        } else {
          fitLine.hidden = true;
        }
      }, 150);
    };
    refreshFit();
    return [
      group("In your menu bar", modsRow, fitWarn, addMods, macOnly(adv(note("Type an SF Symbols name (like bolt.fill) or one emoji in an Icon box to replace that reading's look. Leave it empty for the normal face.")))),
      group("Look",
        portable() ? note(trayNote()) : null,
        portable() ? row("Tray icon", "The logo, or a live percentage that turns red when it needs attention", choose([["", "Logo"], ["cpu", "CPU load"], ["mem", "Memory in use"], ["batt", "Battery level"]], S, "tray_number", "")) : null,
        macOnly(row("Numbers only", "Just the percentages and values: no graphs, bars or rings", toggle(() => S.bar_text_only, (v) => { S.bar_text_only = v; redraw(); }))),
        row("Show labels", "A small CPU / MEM label above each value", onoff(S, "bar_labels")),
        row("12-hour clock", "For the Clock module", onoff(S, "clock_12h")),
        adv(row("Loss beside the ping", "Packet loss after the latency, shown only when it is above zero", onoff(S, "ping_loss_in_bar"))),
        macOnly(adv(row("Power gauge full scale", "The wattage that fills the power gauge", amount(S, "power_full_w", 50, 1000, " W")))),
        macOnly(adv(row("Temperature gauge full scale", "The temperature that fills the gauge", amount(S, "temp_full_c", 50, 150, " °C")))),
        macOnly(adv(row("Separator strength", "How dark the separators are", amount(S, "sep_opacity", 10, 100, "%")))),
        macOnly(row("Layout", "One item per module, or everything in one item", sel)),
        macOnly(spacingRow()),
        row("Update every", "Longer intervals use less energy", choose(SPEEDS, S, "bar_interval_s")),
        adv(row("On battery, update every", "Saves battery while unplugged", choose([[0, "Same as above"], [10, "10 s"], [30, "30 s"], [60, "1 min"]], S, "battery_interval_s", 0)))),
      macOnly(tintGroup()),
      setup.countdown = fold(group("Countdowns", cdEditor(), note("The bar shows the nearest one as 12d, or today on the day. Past countdowns drop off the bar."))),
      macOnly(fold(group("When the bar runs out of room",
        row("Keep my priority modules", "When the bar is full, the lowest-ranked modules are hidden first", onoff(S, "bar_overflow")),
        fitLine,
        priWrap,
        note("macOS decides what fits; the width estimate above assumes app menus and system items take 35% of the screen. Ranked highest = created rightmost, which is the end macOS trims last.")))),
      setup.weather = setup.timemachine = fold(group(portable() ? "Weather" : "Weather & Time Machine",
        row("Weather location", "A city, or lat,lon (52.52,13.41). Empty makes no request", (() => {
          // Mirrors weather::valid_location: empty, or valid lat,lon, or a name of letters, digits
          // and , . - ' ’ (at most 64). A value the tray would silently clear is refused here,
          // with the last good one put back and a line saying why.
          const locOk = (v) => {
            if (v === "") return true;
            if (v.length > 64) return false;
            const m = /^\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*$/.exec(v);
            if (m) { const lat = Number(m[1]), lon = Number(m[2]); return lat >= -90 && lat <= 90 && lon >= -180 && lon <= 180; }
            return /^[\p{L}\p{N} .,'’-]+$/u.test(v);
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
        row("Air quality (U.S. AQI)", "Shown with the weather. Makes a second Open-Meteo request", onoff(S.weather, "air_quality")),
        row("Refresh air quality every", null, amount(S.weather, "air_refresh_min", 5, 120, "min")),
        macOnly(row("Time Machine: warn when older than", "Hours since the last backup; 0 never warns", amount(S.timemachine, "stale_hours", 0, 8760, "h"))))),
      setup.btbatt = setup.audio = macOnly(fold(group("Bluetooth & audio",
        row("Bluetooth batteries: show device", "A device name. Empty shows the one with the lowest battery", text(() => S.bt_device || "", (v) => (S.bt_device = v.trim()), "Magic Keyboard")),
        row("Read Bluetooth every", null, amount(S, "bt_interval_s", 15, 3600, "s")),
        row("Read the audio output every", null, amount(S, "audio_interval_s", 1, 3600, "s"))))),
      fold(group("Battery insights",
        macOnly(row("Power log", "Shows sleep and wake reasons. Each reading takes about 15 seconds of CPU, at most every 5 minutes", onoff(S.battery, "power_log"))),
        row("End of life at", "% battery health that counts as worn out for the aging forecast (50\u201395)", amount(S.battery, "eol_pct", 50, 95, "%")),
        row("Charge graph window", "Minutes of battery history shown on the charge-rate graph (60\u20131440)", amount(S.battery, "graph_minutes", 60, 1440, "min")))),
      fold(group("Show only while active", (() => {
        const box = el("div", "mods"), w = el("div", "set col");
        ONLY_ACTIVE.forEach(([id, label, mac]) => { const c = checkLabel(label, (S.bar_only_active || []).includes(id), (on) => { S.bar_only_active = (S.bar_only_active || []).filter((x) => x !== id); if (on) S.bar_only_active.push(id); save(); }); box.append(mac ? macOnly(c) : c); });
        const t = el("div", "t", "These leave the menu bar while nothing is going on"); t.append(el("small", "", "For the ones in your menu bar"));
        w.append(t, box); return w;
      })())),
      fold(group("Right-click menu", (() => { // the same on each of your items, separators too
        const box = el("div", "mods2"), w = el("div", "set col");
        const order = () => { const o = S.menu_order || []; return [...o, ...MENU_NAMES.map(([id]) => id).filter((id) => !o.includes(id))].filter((id) => !portable() || !MAC_MENU.includes(id)); };
        const draw = () => rebuild(box, () => order().map((id, i, all) => {
          const label = MENU_NAMES.find((m) => m[0] === id)[1], on = !(S.menu_hide || []).includes(id), r = el("div", "modrow" + (on ? "" : " off")), cb = checkbox("", on);
          cb.setAttribute("aria-label", label);
          cb.addEventListener("change", () => { S.menu_hide = (S.menu_hide || []).filter((x) => x !== id); if (!cb.checked) S.menu_hide.push(id); save(); draw(); });
          const swapWith = (j) => { const o = [...all]; [o[i], o[j]] = [o[j], o[i]]; S.menu_order = [...o, ...(S.menu_order || []).filter((x) => !o.includes(x))]; save(); draw(); };
          const up = btn("↑", () => swapWith(i - 1), "mini"), dn = btn("↓", () => swapWith(i + 1), "mini");
          up.setAttribute("aria-label", `Move ${label} up`); dn.setAttribute("aria-label", `Move ${label} down`);
          up.disabled = i === 0; dn.disabled = i === all.length - 1;
          r.append(cb, el("span", "grow", label), wrapEl("updown", up, dn)); return r;
        }));
        draw();
        const reset = btn("Default order", () => { S.menu_order = []; save(); draw(); }, "mini");
        w.append(el("div", "t", "Tick what the menu shows, and set the order"), box, reset); return w;
      })())),
      macOnly(adv(group("Extras", ...extrasRows, note("Each gets its own item in the menu bar. Remove takes one away again, at the top of this page.")))),
      macOnly(group("Troubleshooting", row("Items not showing?", "Allow Top Frame in System Settings › Menu Bar (macOS 26 and later), or show fewer modules.", btn("Open Menu Bar settings", () => call("open_menubar_settings").then(failToast))))),
    ];
  }

  // "to" may be 24 (midnight at the end of the day); the backend accepts 0-23 for "from" and 0-24 for "to" (#89).
  const hourSel = (o, k, end) => choose(Array.from({ length: end ? 25 : 24 }, (_, h) => [h, h === 24 ? "24:00" : String(h).padStart(2, "0") + ":00"]), o, k);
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
    const clear = btn("Clear", async () => { failToast(await call("alert_history_clear")); draw(); });
    draw();
    return group("Recent alerts", note("The last 50 notices, newest first. Kept in memory only: they are gone when Top Frame quits."), list, wrapEl("pill", clear));
  }
  /** An IPv4 or IPv6 address, the only thing the custom resolver can be. */
  function isIp(v) {
    try { return v.includes(":") ? !!new URL(`http://[${v}]`) : /^[\d.]+$/.test(v) && new URL(`http://${v}`).hostname === v; } catch (_) { return false; }
  }
  function dnsCustom() {
    const m = el("div", "msg");
    const i = text(() => S.dns_custom, (v) => {
      v = v.trim(); const bad = !!v && !isIp(v);
      m.className = bad ? "msg err" : "msg"; m.textContent = bad ? "Not saved: enter an IP address, such as 192.168.1.1." : "";
      if (bad) return false;
      S.dns_custom = v;
    }, "192.168.1.1");
    i.setAttribute("aria-label", "Custom resolver");
    return wrapEl("field-col", i, m);
  }
  // The optional webhook (alerts.webhook_url): each shown notice is POSTed as JSON. Saved before the test runs.
  function webhookRow(A) {
    const hookNote = el("div", "msg");
    const hookIn = text(() => A.webhook_url || "", (v) => {
      v = v.trim();
      // The app drops an address it cannot use (`valid_webhook`), so say so instead of "Saved".
      const bad = !!v && !(/^https:\/\/[\x21-\x7e]+$/.test(v) && v.length <= 2048);
      hookNote.className = bad ? "msg err" : "msg"; hookNote.textContent = bad ? "Not saved: the address must start with https:// and have no spaces." : "";
      if (bad) return false;
      A.webhook_url = v;
    }, "https://example.com/hook");
    hookIn.setAttribute("aria-label", "Webhook address");
    const test = btn("Send test", async () => {
      await saveNow();
      say(hookNote, await call("alert_webhook_test"), "Sent. Check the receiving end.");
    });
    return row("Alerts only, simple format", "Sends each notice as JSON (title, text, time) to one https:// address. Empty = off.", wrapEl("field-col", wrapEl("pill", hookIn, test), hookNote));
  }
  function alertsGroups() {
    const A = S.alerts, limit = (title, sub, key, suffix, max, fallback, floor) => limitRow(title, sub, A, key, max, suffix, fallback, floor);
    const master = onoff(A, "enabled"), off = note("Alerts are off. Automation rules and webhooks further down work on their own.");
    const kinds = [
      fold(group("Alerts about this Mac",
        limit("CPU above", "Sustained, not a spike", "cpu_pct", "%", 100, 90), row("CPU: for at least", "How long it has to stay above that", amount(A, "cpu_secs", 5, 3600, "s")),
        limit("CPU temperature above", null, "temp_c", "°C", 120, 95, 40),
        row("Memory pressure critical", "The Mac is short of memory", onoff(A, "mem_critical")),
        limit("Disk free below", null, "disk_free_pct", "%", 90, 10),
        row("Thermal throttling", "macOS slows the Mac down to cool it", onoff(A, "thermal")),
        limit("Fan stopped while hot", "A fan reads 0 rpm while the CPU is at least this hot", "fan_stall_c", "°C", 120, 90, 50),
        limit("Swap used above", "Memory moved to the disk", "swap_gb", "GB", 512, 8),
        limit("Remind me to restart after", "Days since the last restart, once a day", "restart_days", "days", 365, 14),
        row("Take a break", "After this long at the Mac; five minutes away resets it", choose([[0, "Off"], [20, "20 min"], [30, "30 min"], [45, "45 min"], [60, "1 h"], [90, "90 min"], [120, "2 h"]], A, "break_min"))), A.enabled),
      fold(group("Alerts about the battery", limit("Battery below", "Only while on battery", "battery_low", "%", 90, 20), row("Battery full", "When it reaches 100% on the charger", onoff(A, "battery_full")), limit("Charged to", "On the charger, for example 80 with a charge limit", "battery_charged", "%", 100, 80), limit("Suggest a stretch on battery", "After this many days at 95% or more on the charger", "battery_high_days", "days", 60, 7),
        row("Charger too weak", "When the battery drains for five minutes while plugged in", onoff(A, "charger_short")),
        row("Bluetooth battery low", "A connected accessory is low", onoff(A, "bluetooth_low")), row("Bluetooth battery below", "Warns once per drop", amount(A, "bluetooth_low_pct", 5, 50, "%"))), A.enabled),
      fold(group("Alerts about the network", row("Network outage", "Every host stopped answering, and when it is back", onoff(A, "outage")), row("Captive portal", "A Wi-Fi network wants you to log in", onoff(A, "captive")),
        limit("Average ping above", "A slow connection", "ping_ms", "ms", 5000, 200), limit("Packet loss above", "Answers that never arrive", "loss_pct", "%", 100, 20),
        limit("Data used today above", "Download and upload together, once a day", "data_gb", "GB", 10000, 10),
        row("Wi-Fi network changed", null, onoff(A, "wifi_change")), row("VPN connected or disconnected", null, onoff(A, "vpn"))), A.enabled),
    ];
    off.hidden = A.enabled;
    master.addEventListener("change", () => { off.hidden = master.checked; kinds.forEach((g) => g._unfold(master.checked)); });
    return [
      group("Notifications", row("Enable alerts", "A notification when something below happens", master), off,
        row("Quiet hours", "From the first hour to the second. The same hour twice = off", wrapEl("pill", hourSel(A, "quiet_from"), el("span", "mut small", "to"), hourSel(A, "quiet_to", true))),
        row("Quiet time between repeats", "Before the same alert may show again", amount(A, "cooldown_min", 1, 1440, "min"))),
      ...kinds,
      fold(alertHistoryGroup()),
      fold(group("Weekly summary", note("One notice a week: network uptime, outages with the longest, and battery health over the last seven days. Needs alerts to be on."),
        row("Send a weekly summary", null, onoff(A, "weekly_summary")),
        row("Day", null, choose([[0, "Monday"], [1, "Tuesday"], [2, "Wednesday"], [3, "Thursday"], [4, "Friday"], [5, "Saturday"], [6, "Sunday"]], A, "weekly_day")),
        row("Time", "Sent on the first look after this time, even if the Mac was asleep", hourSel(A, "weekly_hour")))),
      fold(group("Repeat time per alert", note("Minutes before the same alert may show again. 0 = use the quiet time above."),
        ...[["cpu", "High CPU load"], ["mem", "Memory pressure"], ["disk", "Disk almost full"], ["batt_low", "Battery low"], ["batt_full", "Battery full"], ["temp", "Mac running hot"], ["ping", "Slow network"], ["loss", "Packet loss"], ["outage", "Network down"], ["outage_end", "Network back"], ["captive", "Captive portal"], ["swap", "Heavy swapping"], ["charged", "Battery charged"], ["wifi", "Wi-Fi changed"], ["vpn", "VPN changed"], ["thermal", "Thermal throttling"], ["bluetooth_low", "Bluetooth battery"], ["data", "Data limit"]].map(([k, title]) => row(title, null, amount(A.rule_cooldown, k, 0, 1440, "min"))))),
      fold(group("Automatic modes", note("Automatic switches are reversible and off until enabled."), row("Meeting mode", "Switch when camera or microphone is active" + (ok(ctxData.hide) && ctxData.hide?.supported ? ". Hides the other apps' menu bar icons meanwhile" : ""), onoff(S.mode_auto, "meeting")), row("Battery Saver", "Switch when unplugged", onoff(S.mode_auto, "battery")), row("Thermal Cooldown", "Switch at serious or critical thermal pressure", onoff(S.mode_auto, "thermal")), modeRules())),
      fold(group("Notices per mode", note("Which kinds of notice still show in each mode. Held notices follow the same rule. Work shows everything."), ...modeAlertRows(A))),
      fold(rulesGroup()),
      fold(webhooksGroup(webhookRow(A))),
    ];
  }

  /** Modes that switch on by conditions of your own (when.rs). */
  function modeRules() {
    const list = (S.mode_when ||= []), native = ctxData.platform?.native !== false, box = el("div", "set col"), title = el("div", "t", "Your own rules"), rows = el("div", "when-modes");
    title.append(el("small", "", "The first rule that fits wins. Cooldown and Meeting above come first, Battery Saver above comes last. The mode ends a few seconds after its rule does"));
    const draw = () => rebuild(rows, () => window.TopFrameWhen.rules(list, { key: "mode", options: ALERT_MODES, label: "Mode", save, change: () => { save(); draw(); },
      // Apps and the camera are read on a Mac only.
      apps: ctxData.running || [], without: native ? [] : ["app", "front", "fullscreen", "call"] }));
    draw(); box.append(title, rows); return box;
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

    const METRIC = { cpu: ["CPU use", "%"], gpu: ["GPU use", "%"], mem: ["memory use", "%"], swap: ["swap in use", " GB"], temp: ["CPU temperature", " °C"], disk: ["free disk space", "%"], battery: ["battery level", "%"], ping: ["ping", " ms"], loss: ["packet loss", "%"], down: ["download speed", " MB/s"], up: ["upload speed", " MB/s"], plan: ["data plan used", "%"] };
    const CMP = { ">": "is above", "<": "is below", ">=": "is at least", "<=": "is at most" };
    const ACTION = { notify: ["notify me"], command: ["run a command", "Shell command"], charge_limit: ["set the charge limit"], dns: ["switch DNS"], mode: ["switch the mode"] };
    let choices = {}; // action -> [value, name], from the tray
    const argName = (r) => (choices[r.action] || []).find(([v]) => v === r.arg)?.[1] || r.arg;
    const inWords = (r) => `${(METRIC[r.metric] || [r.metric])[0]} ${CMP[r.cmp] || r.cmp} ${r.value}${(METRIC[r.metric] || [])[1] || ""}`;

    // One row per rule: name + condition, an on/off switch, and a delete button.
    const ruleRow = (r) => {
      const label = r.name || inWords(r).replace(/^./, (c) => c.toUpperCase());
      const desc = `When ${inWords(r)}${r.hold_s ? ` for ${r.hold_s} s` : ""}: ${(ACTION[r.action] || [r.action])[0]}${r.arg ? ` (${argName(r)})` : ""}${condDesc(r)}` +
        (r.action === "command" && !r.allow_command ? " · blocked: this rule may not run commands" : "");
      const on = checkbox("sw", r.enabled);
      on.setAttribute("aria-label", "Rule enabled");
      on.addEventListener("change", async () => {
        const q = await call("rules_toggle", { id: r.id, enabled: on.checked });
        if (!ok(q) || q.found === false) { on.checked = !on.checked; return say(rulesMsg, ok(q) ? { __error: "That rule no longer exists." } : q); }
        void drawRules();
      });
      const del = btn("Delete", async (b) => {
        b.disabled = true; const q = await call("rules_delete", { id: r.id }); b.disabled = false;
        if (ok(q) && q.removed !== false) { rulesMsg.className = "msg"; rulesMsg.textContent = ""; toast("Rule deleted"); void drawRules(); } else say(rulesMsg, ok(q) ? { __error: "That rule no longer exists." } : q);
      });
      return row(label, desc, wrapEl("pill", on, del));
    };

    // The add form: metric / cmp / value / hold / action / arg, plus the per-rule command opt-in.
    const newRule = () => {
      const metric = el("select"), cmp = el("select"), action = el("select");
      metric.replaceChildren(...Object.keys(METRIC).map((m) => new Option(METRIC[m][0] + " (" + METRIC[m][1].trim() + ")", m)));
      cmp.replaceChildren(...[">", "<", ">=", "<="].map((c) => new Option(CMP[c], c)));
      action.replaceChildren(...Object.keys(ACTION).map((a) => new Option(ACTION[a][0], a)));
      metric.setAttribute("aria-label", "Rule metric"); cmp.setAttribute("aria-label", "Comparison"); action.setAttribute("aria-label", "Rule action");
      const value = el("input"); value.type = "number"; value.step = "any"; value.value = "90"; value.style.width = "6em"; value.setAttribute("aria-label", "Rule value");
      // A sensible start for each reading, until a number is typed.
      let typed = false; value.addEventListener("input", () => { typed = true; });
      metric.addEventListener("change", () => { if (typed) return; const low = { disk: 10, battery: 20 }[metric.value]; value.value = low || { swap: 4, ping: 200, loss: 5, down: 10, up: 10, plan: 80 }[metric.value] || 90; cmp.value = low ? "<" : ">"; });
      const hold = el("input"); hold.type = "number"; hold.value = "60"; hold.style.width = "6em"; hold.setAttribute("aria-label", "Seconds the condition must hold");
      const name = el("input"); name.placeholder = "Name (optional)"; name.setAttribute("aria-label", "Rule name");
      const arg = el("input"); arg.setAttribute("aria-label", "Rule argument");
      const pick = el("select"); pick.setAttribute("aria-label", "Rule choice");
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
        if (value.value.trim() === "" || hold.value.trim() === "") { say(rulesMsg, { __error: "Enter a number for the value and a hold time in seconds." }); return; }
        const valueNum = Number(value.value), holdNum = Number(hold.value);
        if (!Number.isFinite(valueNum) || !Number.isFinite(holdNum) || holdNum < 0) { say(rulesMsg, { __error: "The value and hold time must be numbers (hold 0 or more)." }); return; }
        b.disabled = true;
        const q = await call("rules_add", { rule: {
          name: name.value, metric: metric.value, cmp: cmp.value,
          value: valueNum, hold_s: holdNum,
          action: action.value, arg: pick.hidden ? arg.value : pick.value, allow_command: allow.checked,
          days: [...pickedDays].sort(), from_min: minsOf(from.value), to_min: minsOf(to.value),
          on_ac: power.value === "ac" ? true : power.value === "battery" ? false : null,
          ssid: ssid.value.trim(),
          external_display: disp.value === "ext" ? true : disp.value === "builtin" ? false : null,
        } });
        b.disabled = false;
        if (ok(q)) { rulesMsg.className = "msg"; rulesMsg.textContent = ""; toast("Rule added"); void drawRules(); } else say(rulesMsg, q);
      });
      const allowLabel = el("label", "chk");
      allowLabel.append(allow, document.createTextNode(" Allow command"));
      // Only an action that needs more asks for it.
      const drawArg = () => { const ph = ACTION[action.value][1], list = choices[action.value]; pick.hidden = !list; pick.replaceChildren(...(list || []).map(([v, name]) => new Option(name, v))); arg.hidden = !ph; arg.placeholder = ph || ""; if (!ph) arg.value = ""; allowLabel.hidden = action.value !== "command"; if (allowLabel.hidden) allow.checked = false; };
      action.addEventListener("change", () => { arg.value = ""; drawArg(); }); drawArg();
      const only = el("details", "rule-only"); only.append(el("summary", "", "Only on some days, times or places…"),
        wrapEl("pill", daysBox), wrapEl("pill", el("span", "mut small", "from"), from, el("span", "mut small", "to"), to), wrapEl("pill", power, ssid, disp));
      const word = (t) => el("span", "mut small", t), head = el("div", "t", "New rule");
      return wrapEl("set col rule-new", head,
        wrapEl("pill", word("When"), metric, cmp, value),
        wrapEl("pill", word("for"), hold, word("seconds:"), action, pick, arg, allowLabel),
        only, wrapEl("pill", name, add));
    };

    const checkNow = btn("Check now", async (b) => {
      b.disabled = true; const q = await call("rules_dry_run"); b.disabled = false;
      if (!ok(q)) return say(rulesMsg, q);
      say(rulesMsg, q, (q.would_fire || []).length
        ? "Would fire now: " + q.would_fire.map((f) => f.name + " → " + f.action + (f.allowed ? "" : " (blocked)")).join(", ")
        : "No rule would fire right now.");
    });

    // F36 templates: tested starter rules from the tray; adding one makes an ordinary editable rule.
    let templates = [];
    const tplSel = el("select"); tplSel.setAttribute("aria-label", "Rule template");
    const addTpl = btn("Add template", async (b) => {
      if (tplSel.value === "") { say(rulesMsg, { __error: "Choose a template first." }); return; }
      const t = templates[Number(tplSel.value)];
      if (!t) { say(rulesMsg, { __error: "Choose a template first." }); return; }
      b.disabled = true;
      const q = await call("rules_add", { rule: { ...t, id: "", name: t.name, enabled: true, allow_command: false } });
      b.disabled = false;
      if (ok(q)) { rulesMsg.className = "msg"; rulesMsg.textContent = ""; toast("Template added"); tplSel.value = ""; void drawRules(); } else say(rulesMsg, q);
    });

    const drawRules = async () => {
      const q = await call("rules");
      if (!ok(q)) return say(rulesMsg, q);
      templates = q.templates || []; choices = q.choices || {};
      tplSel.replaceChildren(new Option("Choose a template…", ""), ...templates.map((t, i) => new Option(t.name, String(i))));
      ruleList.replaceChildren(...(q.rules || []).map(ruleRow));
      if (!(q.rules || []).length) ruleList.textContent = "No rules yet.";
    };

    drawRules();
    return group("Automation rules",
      row("Allow commands", "Lets a rule you allow run a shell command or Shortcut. Blocked rules still notify", onoff(S, "rules_allow_commands")),
      ruleList, row("Templates", "Start from a ready-made rule", wrapEl("pill", tplSel, addTpl)), newRule(),
      row("Test", "Show what would fire against the latest sample — nothing is run", checkNow), rulesMsg,
      note("A rule fires once each time its condition starts to hold. Ping and packet loss are those of your best host. The data plan is the one under Network. Days and times use this Mac's clock."));
  }

  // Outgoing webhooks (F39). The list lives in S.webhooks and is saved with the rest of the settings;
  // the tray drops a row without a valid http(s) URL, so a blank row is only kept in the page until
  // it gets one. No hook, nothing leaves the Mac.
  function webhooksGroup(alertsHook) {
    if (!Array.isArray(S.webhooks)) S.webhooks = [];
    const list = el("div"), msg = el("div", "msg");
    const EVENTS = [["alert", "Alert"], ["rule", "Rule"], ["battery_low", "Battery low"], ["mode", "Mode"]];
    // Mirrors webhook::valid_url exactly: http(s) with a host, at most 2048 visible ASCII characters
    // and none of " \ < > `. Teams and Power Automate addresses need the rest. A URL the page
    // accepted and the tray then dropped would vanish on the next settings reload.
    const urlOk = (u) => u.length <= 2048 && /^https?:\/\/[^\/]/i.test(u) && /^[\x21-\x7e]+$/.test(u) && !/["\\<>`]/.test(u);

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
            msg.textContent = next ? "The URL must start with http:// or https://, be at most 2048 characters, and cannot contain spaces, accents or \" \\ < > `" : "A webhook needs a URL.";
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
        return wrapEl("",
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
      list, add, msg, alertsHook);
  }

  /** What the data plan counts. A select, because the off state needs a name too. */
  const planScope = () => {
    const c = select([["all", "All networks"], ["metered", "Hotspots and metered Wi-Fi"]], () => (S.data_plan.only_metered ? "metered" : "all"), (v) => (S.data_plan.only_metered = v === "metered"));
    c._settingPath = settingPath(S.data_plan, "only_metered"); return c;
  };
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
      const norm = (s) => s.replace(/^https?:\/\//, "").split("/")[0];
      const matches = (t, k) => k === t || norm(k) === norm(t);
      const dropped = typed.slice(0, 4).filter((t) => !kept.some((k) => matches(t, k)));
      const parts = [];
      if (dropped.length) parts.push(`Not kept: ${dropped.join(", ")}.`);
      if (typed.length > 4) parts.push("Only the first four are kept.");
      hostsNote.className = "msg" + (parts.length ? " err" : "");
      hostsNote.textContent = parts.join(" ");
    });
    const hostsCtl = el("div", "field-col"); hostsCtl.append(hostsIn, hostsNote);
    const plan = amount(S.data_plan, "gb", 0, 100000, "GB");
    return [
      group("Connection check",
        note("Top Frame asks these addresses again and again how fast they answer. Ping, packet loss and outages come from that."),
        row("Hosts", "Up to four, comma separated: a host, tcp:host:443 where ping is blocked, or an https:// address.", hostsCtl),
        row("Ping every", null, choose(SPEEDS, S, "ping_interval_s")),
        row("Slower probes on battery", "Half as often on battery and in Low Power Mode", onoff(S, "slow_probes_on_battery")),
        row("Warn above", "Marks the menu bar item as slow", amount(S, "ping_warn_ms", 10, 5000, "ms")),
        adv(row("Loss window", "Probes used for loss, average and jitter", amount(S, "loss_window", 10, 500)))),
      adv(group("Packet loss",
        row("Measurement", "Passive uses the regular probes. Active sends short bursts.", choose([["passive", "Passive"], ["active", "Active bursts"]], S, "loss_mode")),
        row("Burst every", "Active mode only", amount(S, "active_interval_s", 5, 600, "s")),
        row("Burst size", "Active mode only", amount(S, "active_burst", 2, 20, "probes")))),
      group("Online lookups",
        note("Each line names who is asked. Switch off what you do not want to send."),
        row("Detect captive portals", "Notices a Wi-Fi network that wants you to log in. Asks captive.apple.com once a minute", onoff(S, "captive_check")),
        macOnly(adv(row("Revert DNS on captive portals", "Restores your DNS afterwards. Asks for your password each time.", onoff(S, "dns_auto_revert")))),
        row("Probe DNS resolvers", "How fast your DNS servers answer, next to 1.1.1.1, 8.8.8.8 and 9.9.9.9", onoff(S, "dns_probe")),
        row("VPN exit location", "Asks ipinfo.io for the city every 15 minutes, while a VPN is on and shown", onoff(S, "vpn_geo")),
        row("Show public IP", "Asks api.ipify.org every 10 minutes (off by default)", onoff(S, "public_ip")),
        row("Name remote addresses", "Asks your DNS server for the names, so it sees which addresses your apps use", onoff(S, "ptr_lookups"))),
      group("Data use",
        trafficOnly(row("Data usage per app", "Read every 5 s while traffic flows. Very short connections count as Other", onoff(S, "net_apps"))),
        trafficOnly(row("Per-app bandwidth history", "Keeps 7 days, one sample a minute while the Network tab is open", onoff(S, "net_apps_history"))),
        row("Metered Wi-Fi", "Network names, comma separated. On these, monitoring slows down, and updates and scheduled speed tests wait", text(() => (S.metered_wifi || []).join(", "), (v) => (S.metered_wifi = v.split(",").map((x) => x.trim()).filter(Boolean)), "iPhone, Hotel Wi-Fi"))),
      group("Data plan",
        row("Data per month", "0 = no plan. Shown under Network › Data usage, with a notice at 80% and at the limit if alerts are on", plan),
        ...onlyWith(plan, () => S.data_plan.gb > 0,
          row("Starts on day", "Of the month. In a shorter month, its last day", amount(S.data_plan, "reset_day", 1, 31)),
          row("Count", null, planScope()),
          note("Counts what this Mac moves while Top Frame runs. What your phone uses itself is not in it, so your provider can count more."))),
      fold(group("Speed test and DNS test",
        row("Plan speed", "Download and upload in Mbit/s, to compare tests with. 0 = not set", (() => { const w = el("span"); w.append(amount(S, "plan_down_mbps", 0, 100000, "down"), " ", amount(S, "plan_up_mbps", 0, 100000, "up")); return w; })()),
        row("Custom resolver", "Your own DNS server, ranked in the benchmark. Use fastest never applies it. Empty = none", dnsCustom())),
      !!(S.plan_down_mbps || S.plan_up_mbps || S.dns_custom), "The speed you pay for, and a DNS server of your own"),
      fold(group("Status dot",
        row("Status dot: loss warning", "The ring of the Status style turns amber above this", amount(S, "loss_warn_pct", 1, 100, "%")),
        row("Status dot: loss alarm", "…and red above this", amount(S, "loss_bad_pct", 1, 100, "%"))),
      false, "When its ring turns amber or red"),
    ];
  }

  /** Opens macOS's panel for the switches of single menu bar icons, and calls `then` with the hide status once it is allowed. */
  async function askAccess(then) {
    const r = await call("hide_access");
    if (!ok(r)) { flash(errText(r)); return; }
    flash("Click Allow in the window that opened");
    for (let i = 0; i < 180; i++) {
      await new Promise((next) => setTimeout(next, 1000));
      const s = await call("hide_status");
      if (ok(s) && s.denied && !s.switch_access) { then(s); return; }
      if (ok(s) && s.switch_access) { then(s); flash("Allowed"); setTimeout(async () => { const s = await call("hide_status"); if (ok(s)) then(s); }, 1500); return; }
    }
  }
  const accessBtn = (label, then, cls) => btn(label, () => { askAccess(then); }, cls);

  /** A switch for something that clicks for you: macOS is asked for Accessibility when it goes on. */
  function axSwitch(o, k) {
    const c = onoff(o, k);
    c.addEventListener("change", () => { if (o[k]) call("accessibility", { ask: true }); });
    return c;
  }

  /** The real icons in the order they have on the menu bar, with buttons that move them. */
  function orderGroup() {
    const box = el("div", "mods2");
    const read = async () => {
      const r = await call("icon_list");
      if (!ok(r)) {
        const a = await call("accessibility");
        box.replaceChildren(wrapEl("perm-hint", note(errText(r)), ...(ok(a) && !a.allowed ? [btn("Allow Accessibility", async () => { const x = await call("accessibility", { ask: true }); if (ok(x) && x.allowed) read(); else flash("Switch on Top Frame in the window that opened, then come back"); }, "primary")] : [])));
        return;
      }
      const icons = r.icons.filter((i) => i.id !== "sys:2"); // the clock always stays at the right end
      rebuild(box, () => icons.map((it, i) => {
        const line = el("div", "modrow"), name = it.name || it.id, sys = /^sys:(\d)$/.exec(it.id);
        const go = async (other, after) => {
          $$("button", box).forEach((b) => (b.disabled = true));
          const x = await call("icon_move", { id: it.id, next_to: other.id, after });
          flash(ok(x) ? x : errText(x)); read();
        };
        const left = btn("←", () => go(icons[i - 1], false), "mini"), right = btn("→", () => go(icons[i + 1], true), "mini");
        left.setAttribute("aria-label", `Move ${name} left`); right.setAttribute("aria-label", `Move ${name} right`);
        left.disabled = i === 0; right.disabled = i === icons.length - 1;
        line.append(sys ? tpl(`<span class="sysico">${icon(SYS_ICON[sys[1]])}</span>`) : appIcon((ctxData.apps || []).find((a) => a.id === it.id) || it), el("span", "grow", name), wrapEl("updown", left, right));
        return line;
      }));
      if (!icons.length) box.replaceChildren(el("div", "sub", "No icons found."));
    };
    const w = el("div", "set col"), t = el("div", "t", "Left to right, as on the menu bar");
    t.append(el("small", "", "macOS lets an icon move only by dragging it with ⌘ held. Top Frame does that for you, so the pointer is busy for a second. Reveal hidden icons first to move them too."));
    w.append(t, box, btn("Show my icons", read, "mini"));
    return group("Order", w);
  }

  /** Records a key combination on a button. `done` gets it, or "" for none. */
  function recordKeys(b, draw, done) {
    const stop = () => { document.removeEventListener("keydown", onKey, true); stopRecording = null; b.classList.remove("rec"); draw(); };
    const onKey = (e) => {
      if (e.key === "Tab") { stop(); return; }
      e.preventDefault(); e.stopPropagation();
      if (e.key === "Escape") { stop(); return; }
      if (e.key === "Backspace" || e.key === "Delete") { done(""); stop(); return; }
      if (!bindable(e.code)) return;
      const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Cmd"].filter(Boolean);
      if (!mods.length) { b.textContent = "Add ⌘, ⌥ or ⌃"; return; }
      done([...mods, e.code].join("+")); stop();
    };
    b.addEventListener("click", () => { if (b.classList.contains("rec")) { stop(); return; } stopRecording?.(); stopRecording = stop; b.focus(); b.classList.add("rec"); b.textContent = "Type the keys, Esc to cancel"; document.addEventListener("keydown", onKey, true); });
    b.addEventListener("blur", () => { if (b.classList.contains("rec")) stop(); });
  }

  /** Short names for the finder, and a shortcut of its own for an icon. */
  function iconGroup(H, apps) {
    H.icon_names ||= {}; H.icon_keys ||= {};
    const box = el("div", "mods2"), pick = el("select"), added = new Set();
    pick.setAttribute("aria-label", "Icon to name");
    const known = [...SYS.map(([n, name]) => ({ id: "sys:" + n, name })), ...apps];
    const nameOf = (id) => known.find((a) => a.id === id)?.name || id;
    const used = (keys, id) => [...ctxData.hotkeys.filter((h) => hotkeyNow(h) === keys).map((h) => h.what), ...Object.keys(H.icon_keys).filter((k) => k !== id && H.icon_keys[k] === keys).map(nameOf)][0];
    const draw = () => {
      const ids = [...new Set([...Object.keys(H.icon_names), ...Object.keys(H.icon_keys), ...added])];
      rebuild(box, () => ids.map((id) => {
        const line = el("div", "modrow"), short = el("input", "shortname"), key = el("button", "keyrec"), name = nameOf(id);
        short.type = "text"; short.maxLength = 40; short.placeholder = "Short name"; short.value = H.icon_names[id] || ""; short.setAttribute("aria-label", `Short name for ${name}`);
        short.addEventListener("change", () => { const v = short.value.trim(); if (v) H.icon_names[id] = v; else delete H.icon_names[id]; added.add(id); save(); });
        const label = () => { key.textContent = accelText(H.icon_keys[id] || ""); key.setAttribute("aria-label", `Shortcut that opens ${name}: ${key.textContent}`); };
        recordKeys(key, label, (keys) => {
          added.add(id);
          const other = keys && used(keys, id);
          if (other) { flash(`${accelText(keys)} is already used by ${other}`); return; }
          if (keys) { H.icon_keys[id] = keys; call("accessibility", { ask: true }); } else delete H.icon_keys[id];
          save();
        });
        label();
        const gone = btn("×", () => { delete H.icon_names[id]; delete H.icon_keys[id]; added.delete(id); save(); draw(); }, "mini"); gone.setAttribute("aria-label", `Remove the name and shortcut of ${name}`);
        line.append(el("span", "grow", name), short, key, gone); return line;
      }));
      pick.replaceChildren(el("option", "", "Add an icon…"), ...known.filter((a) => !ids.includes(a.id)).map((a) => { const o = el("option", "", a.name); o.value = a.id; return o; }));
    };
    pick.addEventListener("change", () => { if (pick.value) { added.add(pick.value); draw(); } });
    draw();
    const w = el("div", "set col"), t = el("div", "t", "Names and shortcuts");
    t.append(el("small", "", "The finder (⌥⌘K) knows an icon by its short name too. A shortcut opens the icon's menu, hidden or not"));
    w.append(t, box, pick);
    return group("Single icons", w);
  }

  /** Conditions that bring any hidden icon back: on battery, on another Wi-Fi, while an app runs… */
  function whenGroup(H, apps) {
    H.icon_when ||= {};
    const box = el("div", "mods2"), pick = el("select"), known = [...SYS.map(([n, name]) => ({ id: "sys:" + n, name })), ...apps];
    pick.setAttribute("aria-label", "Icon that comes back");
    const nameOf = (id) => known.find((a) => a.id === id)?.name || id;
    const isHidden = (id) => { const n = id.startsWith("sys:") ? Number(id.slice(4)) : null; return n == null ? SECTION_OF(H, id) !== "visible" : !H.system_items.includes(n); };
    const draw = () => {
      const ids = Object.keys(H.icon_when);
      rebuild(box, () => ids.map((id) => {
        const name = nameOf(id), line = el("div", "layout-rule"), head = el("div", "pill"), sum = el("small", "grow mut"), when = H.icon_when[id];
        const words = () => { const t = window.TopFrameWhen.text(when, apps); sum.textContent = !t ? "Pick at least one condition" : isHidden(id) ? `Comes back while: ${t}` : "In Visible, so it never hides"; };
        const gone = btn("×", () => { delete H.icon_when[id]; save(); draw(); }, "mini"); gone.setAttribute("aria-label", `Remove the conditions of ${name}`);
        head.append(el("b", "", name), sum, gone); words();
        line.append(head, window.TopFrameWhen.editor(when, { apps, what: name, change: () => { words(); save(); } }));
        return line;
      }));
      pick.replaceChildren(el("option", "", "Add an icon…"), ...known.filter((a) => !ids.includes(a.id)).map((a) => new Option(a.name, a.id)));
    };
    pick.addEventListener("change", () => { if (pick.value && known.some((a) => a.id === pick.value)) { H.icon_when[pick.value] = {}; draw(); } });
    draw();
    const w = el("div", "set col"), t = el("div", "t", "Show an icon when…");
    t.append(el("small", "", "Any hidden icon can come back on your conditions, such as the VPN app away from your home Wi-Fi. All conditions of an icon have to be true"));
    w.append(t, box, pick);
    return group("Your own conditions", w);
  }

  function hideGroups() {
    const { hide, apps } = ctxData, H = S.hide;
    let redrawLanes = () => {};
    // Folders are drawn only in the macOS menu bar; elsewhere the editor would save folders nothing shows.
    const folderEditor = ctxData.platform?.native === false ? null : window.TopFrameLayouts?.editor(S, apps || [], save, () => redrawLanes(), (id) => appInfo.get(id)?.name || id.split(".").pop(), call);
    if (!ok(hide)) return [group(null, note("Could not read the hide status.")), ...(folderEditor ? [group("Folders & layouts", folderEditor)] : [])];
    if (!hide.supported) return [group("Not available", row("Needs macOS 27 or later", "Older versions of macOS have no way to hide the icon of one app.", null)), ...(folderEditor ? [group("Folders & layouts", folderEditor)] : [])];
    // What macOS makes of the settings: whether it refuses to hide, and which icons it takes away on top.
    const trouble = el("div", "also"), goneToo = el("div", "also"), denied = el("div", "also"), access = el("span", "chip"), allow = accessBtn("Allow", (s) => drawState(s), "mini"), im = el("div", "also");
    const move = () => { flash("Moving Top Frame, it opens again in a moment"); call("move_to_applications").then(failToast); };
    const drawState = (status) => {
      Object.assign(hide, status);
      trouble.replaceChildren(...(!hide.problem ? [] : hide.misplaced ? [wrapEl("perm-hint", note(hide.problem + ".", true), btn("Move to Applications", move, "primary"))] : hide.switch_access !== false ? [note(hide.problem, true)] : [wrapEl("perm-hint", note(hide.problem, true), accessBtn("Allow", drawState, "primary"))]));
      access.className = "chip" + (hide.switch_access ? "" : " warn"); access.textContent = hide.switch_access ? "Allowed" : "Not allowed"; allow.hidden = !!hide.switch_access;
      const names = (hide.gone_too || []).join(", ");
      denied.replaceChildren(...(hide.denied && !hide.switch_access ? [wrapEl("perm-hint", note("macOS did not allow it. Leave the folder in that window as it is and click Allow again, or switch on Full Disk Access for Top Frame, which works as well.", true), btn("Open Full Disk Access", () => call("open_privacy_pane", { pane: "disk" }).then(failToast)))] : []));
      goneToo.replaceChildren(...(hide.asks ? [wrapEl("perm-hint", note(`Your apps are not hidden yet: without your OK, macOS would also hide ${names}. Click Allow here, and again in the window that opens. Then only the icons you pick go.`), accessBtn("Allow", drawState, "primary"))]
        : names ? [note(`Hidden by macOS as well now: ${names}.` + (H.system_items.length < SYS.length ? " That happens while a system item is hidden." : ""))] : []));
      drawMouse();
    };
    let asked = false, offered = false;
    afterSave = () => setTimeout(async () => {
      if (!goneToo.isConnected) return;
      const s = await call("hide_status"); if (!ok(s)) return;
      drawState(s);
      if (s.misplaced && !offered) { offered = true; if (await window.TopFrameDialogs.confirm("Top Frame runs from outside the Applications folder. From there, macOS hides CPU, RAM and its other icons together with the clock. Top Frame can move itself there now and open again. The old copy goes to the Trash.", { title: "Move Top Frame to Applications?", confirmLabel: "Move and reopen" })) move(); return; }
      // A pick that waits for this is no surprise to anyone who sees the question right away.
      if (s.asks && !asked) { asked = true; if (await window.TopFrameDialogs.confirm("macOS keeps the switches for single menu bar icons to itself until you allow it once. In the window that opens, click Allow. Nothing else is read or changed.", { title: "Hide only the icons you pick?", confirmLabel: "Continue" })) askAccess(drawState); }
    }, 1000);
    const showNew = onoff(H, "show_new"), hideOn = onoff(H, "enabled");
    const hideEditors = [];
    // Hover, click-away and the clicks need a global mouse monitor, which macOS only delivers with Input
    // Monitoring; without it they silently do nothing, so say so (#114). Only once hiding is on and one of them is.
    const MOUSE = ["hover", "middle_click", "click_away", "empty_click", "empty_right_click", "empty_double"];
    const drawMouse = () => im.replaceChildren(...(hide.input_monitoring !== false || !H.enabled || !MOUSE.some((k) => H[k]) ? [] : [wrapEl("perm-hint",
      note("Hover, middle click and hiding again on a click elsewhere do nothing yet: macOS has to let Top Frame notice the mouse in the menu bar. The chevron works without it."),
      btn("Allow Input Monitoring", async () => {
        const r = await call("request_input_monitoring");
        if (!done(r)) return flash(errText(r));
        if (r && r.input_monitoring) drawState({ input_monitoring: true });
        flash(r && r.input_monitoring ? "Input Monitoring allowed" : "Turn on Top Frame in System Settings › Privacy & Security › Input Monitoring");
      }, "primary"))]));
    const mouse = (k) => { const c = onoff(H, k); c.addEventListener("change", drawMouse); return c; };
    const syncEditors = () => {
      hideEditors.forEach((g) => { g.hidden = !H.enabled; });
      if (H.enabled) redrawLanes();
      drawMouse();
    };
    showNew.addEventListener("change", () => redrawLanes());
    hideOn.addEventListener("change", syncEditors);
    drawState({});
    // Where hidden icons show up is the first thing to choose, so it sits at the top, not among the reveal settings.
    const chevron = onoff(H, "chevron"), chevronSide = choose([[false, "Left end"], [true, "Right end"]], H, "chevron_right");
    const revealAs = choose([["bar", "Brings the icons back"], ["panel", "Shows them in a bar below"], ["list", "Lists them in a menu"]], H, "reveal_as", "bar");
    [chevron, chevronSide].forEach((c) => c.addEventListener("change", () => redrawLanes()));
    const CLICK_SAYS = {
      bar: "The chevron can instead show hidden icons in a small bar below the menu bar, which stays as it is",
      panel: "Click the chevron in the menu bar: a small bar under it shows the hidden icons, and a click there opens that icon's menu",
      list: "Click the chevron in the menu bar: a menu lists the hidden icons",
    };
    const chevronClick = row("Chevron click", CLICK_SAYS[H.reveal_as] || CLICK_SAYS.bar, revealAs);
    // Without Accessibility a pick in the bar or the list only brings the icon back for a while, so say so while setting it up.
    const axHint = el("div");
    let axTimer = null;
    const drawAx = async () => {
      const a = H.reveal_as !== "bar" ? await call("accessibility") : null;
      const needed = H.reveal_as !== "bar" && ok(a) && a && !a.allowed;
      if (!needed) { clearInterval(axTimer); axTimer = null; axHint.replaceChildren(); return; }
      if (!axHint.firstChild) axHint.replaceChildren(wrapEl("perm-hint", note("Until Top Frame has Accessibility, picking an icon there only brings it back to the menu bar for a few seconds."), btn("Allow Accessibility", async () => {
        const x = await call("accessibility", { ask: true });
        if (ok(x) && x.allowed) drawAx(); else flash("Switch on Top Frame in the window that opened, then come back");
      }, "primary")));
      // Allowed in System Settings, the hint leaves by itself.
      if (!axTimer) axTimer = setInterval(() => { if (axHint.isConnected) drawAx(); else { clearInterval(axTimer); axTimer = null; } }, 2000);
    };
    revealAs.addEventListener("change", () => { set($(".t small", chevronClick), CLICK_SAYS[H.reveal_as] || CLICK_SAYS.bar); drawAx(); });
    drawAx();
    const out = [], back = group("Bringing icons back",
      row("Chevron in the menu bar", "Click reveals or hides, double-click reveals everything, ⌥-click only what is Always hidden", chevron),
      adv(row("Chevron style", null, choose([["chevron", "Chevrons"], ["wide", "Wide chevron"], ["arrow", "Arrow"], ["dots", "Dots"], ["twodots", "Two dots"], ["dot", "Dot"], ["smalldot", "Small dot"], ["eye", "Eye"], ["line", "Line"], ["circle", "Circle"], ["grid", "Grid"], ["panel", "Panel"]], H, "chevron_style"))),
      adv(row("Chevron position", "Among Top Frame's own items", chevronSide)),
      im,
      row("Reveal on hover", "Rest the pointer in the right part of the menu bar", mouse("hover")),
      adv(row("Hover delay", null, choose([...new Set([100, 200, 300, 500, 800, 1200, 2000, H.hover_delay_ms])].sort((a, b) => a - b).map((v) => [v, v < 1000 ? v + " ms" : v / 1000 + " s"]), H, "hover_delay_ms"))),
      adv(row("Hover width", "How much of the menu bar's right side reveals on hover", choose([...new Set([25, 45, 65, H.hover_width])].sort((a, b) => a - b).map((v) => [v, v + "%"]), H, "hover_width"))),
      row("Middle click in the menu bar", "Reveals or hides, wherever you click in the bar", mouse("middle_click")),
      adv(row("Middle click reveals everything", "Always hidden apps too", onoff(H, "middle_click_all"))),
      adv(row("Click empty menu bar space", "Reveals or hides. Clicks that open a menu or hit an icon are ignored", mouse("empty_click"))),
      adv(row("Right click empty menu bar space", "Reveals or hides too, the same as a left click there", mouse("empty_right_click"))),
      adv(row("Double-click empty menu bar space", "Reveals everything, Always hidden apps too", mouse("empty_double"))),
      row("Hide again after", "After Reveal. Reveal all stays until you hide again", choose([[0, "Never"], [1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"], [60, "1 min"]], H, "auto_rehide_s")),
      row("Hide again when I click elsewhere", "Clicks inside menus and other apps' menu bar windows don't count", mouse("click_away")),
      note("Keyboard shortcuts for revealing, hiding and finding an app are under Shortcuts."));
    if (apps) {
      // Layout editor: drag app chips between the three sections (or use the arrow on a chip, or ← → on a focused chip).
      const LANES = [["visible", "Visible", "Always there when you need them", "eye"], ["hidden", "Hidden", "Out of the way, back with a hover or a click", "eyeoff"], ["always", "Always hidden", "Only when you reveal everything", "eyeoff"]];
      const lanes = el("div", "lanes");
      // Sorted apps that are not running stay in the editor (dimmed), so a quit app can still be moved or forgotten.
      const laneApps = () => { const on = new Set(apps.map((a) => a.id)); return [...apps, ...[...new Set([...H.visible, ...(H.hidden || []), ...H.always_hidden])].filter((id) => !on.has(id)).map((id) => ({ id, name: appInfo.get(id)?.name || id.split(".").pop(), off: true }))]; };
      const looseApps = () => {
        const inFolders = new Set((S.layouts?.folders || []).flatMap((f) => f.apps));
        return laneApps().filter((a) => !inFolders.has(a.id));
      };
      const forget = (id) => { H.visible = H.visible.filter((x) => x !== id); H.always_hidden = H.always_hidden.filter((x) => x !== id); H.hidden = (H.hidden || []).filter((x) => x !== id); save(); draw(); };
      // With many menu bar apps the lanes get long: a filter narrows every lane at once.
      const find = el("input", "lane-find"); find.type = "search"; find.placeholder = "Filter apps"; find.setAttribute("aria-label", "Filter apps");
      find.addEventListener("input", () => draw());
      find.addEventListener("keydown", (e) => {
        if (e.key !== "Escape" || !find.value) return;
        e.preventDefault(); e.stopPropagation();
        find.value = ""; draw();
      });
      // A live picture of the menu bar: the chevron and the Visible apps, as they will sit next to the clock.
      const preview = el("div", "mblive"); preview.setAttribute("aria-hidden", "true");
      const previewSwitch = checkbox("sw", pref("hide-preview", "on") !== "off");
      previewSwitch._prefKey = "hide-preview"; previewSwitch._prefDefault = "on";
      const drawPreview = () => {
        preview.hidden = !previewSwitch.checked;
        if (preview.hidden) return;
        const vis = looseApps().filter((a) => !a.off && SECTION_OF(H, a.id) === "visible").slice(0, 9);
        const clock = el("span", "mbclock", new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }));
        const icons = wrapEl("mbicons", ...vis.map((a) => { const i = appIcon(a); i.title = a.name; return i; }));
        const marker = H.chevron ? [el("span", "mbchev", "›")] : [];
        preview.replaceChildren(el("b", "", "Top Frame"), el("span", "grow"), ...(H.chevron_right ? [icons, ...marker] : [...marker, icons]), clock);
      };
      previewSwitch.addEventListener("change", () => {
        setPref("hide-preview", previewSwitch.checked ? "on" : "off");
        drawPreview();
      });
      const why = el("div");
      const drawWhy = () => {
        why.replaceChildren(...(H.show_new !== false ? [] : [wrapEl("perm-hint", note("Every app that is not in Visible is hidden, not only the ones you pick."),
          btn("Hide only my picks", () => { H.show_new = showNew.checked = true; save(); draw(); }, "primary"))]));
      };
      const draw = () => { if (!H.enabled) return; drawPreview(); drawWhy(); rebuild(lanes, () => LANES.map(([id, title, sub, ico], li) => {
        const lane = el("div", "lane"), box = el("div", "lane-box"), hd = tpl(`<div class="lane-hd">${icon(ico)}<b></b><small></small></div>`);
        $("b", hd).textContent = title; $("small", hd).textContent = sub; lane.append(hd, box);
        const move = (app, to) => { if (H.enabled) { moveApp(H, app, to); save(); draw(); } };
        const q = find.value.trim().toLowerCase();
        looseApps().filter((a) => SECTION_OF(H, a.id) === id && (!q || a.name.toLowerCase().includes(q) || a.id.toLowerCase().includes(q))).forEach((a) => {
          const chip = el("div", a.off ? "achip off" : "achip"); chip.tabIndex = 0; chip.title = (a.off ? `${a.id} (not running)` : a.name) + " · drag, or ← → to move";
          chip.setAttribute("aria-label", `${a.name}, ${title}`); chip.dataset.focus = a.id; // follows the app to its new lane
          const next = btn("›", () => move(a.id, LANES[(li + 1) % 3][0]), "mini amove"); next.title = "Move to " + LANES[(li + 1) % 3][1]; next.setAttribute("aria-label", next.title); next.dataset.focus = a.id + " ›";
          const tile = el("span", "atile"); // the letter shows only while there is no icon
          if (a.id === "com.apple.systemuiserver") tile.append(tpl(`<span class="sysico">${icon("sliders")}</span>`)); else tile.append(appIcon(a), el("em", "", (a.name || "?").trim().charAt(0).toUpperCase()));
          chip.append(tile, el("span", "aname", a.name), next);
          if (a.off) { const x = btn("×", () => forget(a.id), "mini aforget"); x.title = "Forget " + a.id; x.setAttribute("aria-label", x.title); chip.append(x); }
          window.TopFrameDrag.source(chip, { app: a.id, from: id }, {
            ghost: "achip", picture: () => tile,
            start: () => lanes.classList.add("dragging"),
            end: () => { lanes.classList.remove("dragging"); if (late) { late = false; setTimeout(draw); } },
          });
          chip.addEventListener("keydown", (e) => { if (e.key === "ArrowRight" || e.key === "ArrowLeft") { e.preventDefault(); move(a.id, LANES[(li + (e.key === "ArrowRight" ? 1 : 2)) % 3][0]); } });
          box.append(chip);
        });
        if (!box.children.length) { box.classList.add("none"); box.append(el("span", "lane-empty", q ? "No match" : "Drag apps here")); }
        // Only an app that can move here lights the section up: not one that is already in it, and not a folder.
        window.TopFrameDrag.target(lane, (d) => !!d.app && d.from !== id && typeof d.from === "string", (d) => move(d.app, id));
        return lane;
      })); };
      redrawLanes = draw;
      // An app that is not running has its name only now. A drag in progress is not redrawn under the pointer.
      let late = false;
      loadIcons([...new Set([...laneApps().map((a) => a.id), ...(S.layouts?.folders || []).flatMap((f) => f.apps)])]).then((news) => {
        if (!news) return;
        if (window.TopFrameDrag.active()) late = true; else draw();
        folderEditor?.refresh?.();
      });
      const r1 = el("div", "set col"); r1.append(preview, why, el("div", "t", "Drag apps between the sections, or click › on an app" + ((S.layouts?.folders || []).length ? ". Apps in a folder are further down" : "")), find, lanes);
      hideEditors.push(group("Apps", row("Menu bar preview", null, previewSwitch), r1));
    }
    // System items (#657): the clock, Control Center and macOS's other items get the same three
    // sections as apps, one row each like System Settings › Menu Bar. Shown even when the app list
    // could not be read.
    H.system_always_hidden ||= [];
    const sysAt = (id) => (H.system_items.includes(id) ? "visible" : H.system_always_hidden.includes(id) ? "always" : "hidden");
    hideEditors.push(group("System items", note("While one of these is hidden, macOS also hides Focus, AirDrop and apps that run from outside the Applications folder. Always hidden items only come back with Reveal all."), ...SYS.map(([id, label]) => {
      const r = row(label, null, select([["visible", "Visible"], ["hidden", "Hidden"], ["always", "Always hidden"]], () => sysAt(id), (to) => {
        H.system_items = H.system_items.filter((x) => x !== id); H.system_always_hidden = H.system_always_hidden.filter((x) => x !== id);
        if (to === "visible") H.system_items.push(id); else if (to === "always") H.system_always_hidden.push(id);
      }));
      r.classList.add("sysrow"); r.prepend(tpl(`<span class="sysico">${icon(SYS_ICON[id])}</span>`));
      return r;
    })));
    syncEditors();
    out.push(...hideEditors);
    H.when_battery ||= ""; H.when_wifi ||= ""; H.show_on ||= []; H.live_activities ??= true;
    out.push(back);
    // The rest is for later: one line each, open where something is set.
    out.push(fold(group("When it matters", note("A hidden icon comes back by itself while it has something to say, and hides again after."),
      row("Battery", null, choose([["", "Stays hidden"], ["battery", "On battery power"], ["below20", "Below 20 %"], ["below30", "Below 30 %"], ["below40", "Below 40 %"], ["charging", "While charging"], ["charging_or_low", "Charging, or below 20 %"]], H, "when_battery")),
      row("Wi-Fi", null, choose([["", "Stays hidden"], ["off_network", "When the network is gone"], ["off_network_or_hotspot", "Network gone, or on a phone's hotspot"]], H, "when_wifi")),
      row("Live Activities", "macOS cannot show them while one of its own items is hidden. On: those items come back for as long as an activity runs", onoff(H, "live_activities"))), !!(H.when_battery || H.when_wifi), "Show the battery when it is low, or Wi-Fi when it is gone"));
    out.push(fold(whenGroup(H, apps || []), !!Object.keys(H.icon_when || {}).length, "Show any hidden icon while something you choose is true"));
    out.push(fold(orderGroup(), false, "Move icons left or right"));
    out.push(fold(iconGroup(H, apps || []), !!(Object.keys(H.icon_names || {}).length || Object.keys(H.icon_keys || {}).length), "A short name or a keyboard shortcut for one icon"));
    if (folderEditor) out.push(fold(group("Folders & layouts", folderEditor), !!((S.layouts?.folders || []).length || Object.keys(S.layouts?.snapshots || {}).length), "Put apps in a folder, or save the menu bar for work and travel"));
    // Per-display bar (#265): AppKit has no per-screen status item, so Top Frame shows the item
    // list of the display hosting the menu bar. Everything here is the global `bar` unless a
    // display is named below.
    const MINIMAL_BAR = ["cpu", "mem"]; // what "minimal" means; the global bar is the rest
    const dispRows = el("div"), dispHide = el("div");
    out.push(fold(group("Hiding per display", dispHide, note("The display your pointer is on decides for all of them, because macOS shows the same icons on each.")), !!H.show_on.length, "Show every icon on a large display"));
    const displays = group("Bar per display",
      dispRows,
      note("macOS shows one menu bar item across displays, so Top Frame follows the display you are on. A display left off follows the full bar."));
    (async () => {
      const r = await call("displays");
      if (!ok(r)) { say(dispRows, r); say(dispHide, r); return; }
      dispHide.replaceChildren(...r.map((d) => row(d.name + (d.active ? " (this one)" : ""), null, select([["", "Hides icons"], ["show", "Shows every icon"]], () => (H.show_on.includes(d.name) ? "show" : ""), (to) => {
        H.show_on = H.show_on.filter((x) => x !== d.name); if (to) H.show_on.push(d.name);
      }))));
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
    out.push(fold(displays, !!Object.keys(S.bar_displays || {}).length, "Fewer of Top Frame's own readings on one display"));
    out.push(fold(group("More about hiding",
      row("Keep other apps visible", "Off: every app that is not in Visible hides, new ones too", showNew),
      row("Hide only what I pick", "Lets Top Frame use macOS's own switch for each app. One click in the window that opens", wrapEl("pill", access, allow)),
      row("Clicks on the clock", "While other macOS items are hidden, the clock ignores clicks. On: Top Frame passes them on, so Notification Center opens. Needs Accessibility and Input Monitoring", axSwitch(H, "clock_click"))),
    H.show_new === false || !!H.clock_click, "New apps, macOS's permission, clicks on the clock"));
    // The switch and the quick actions come first: they are what you open this page for most often.
    const now = el("div", "pill");
    [["hidden", "Hide now"], ["revealed", "Reveal"], ["all", "Reveal all"]].forEach(([m, label]) => now.append(btn(label, async () => {
      await flushSave();
      const picked = (H.hidden || []).length + H.always_hidden.length + (S.layouts?.folders || []).flatMap((f) => f.apps).length;
      const r = await call("hide_mode", { mode: m });
      if (ok(r)) {
        drawState(r);
        await pull(); // the first hide switches hiding on
        hideOn.checked = H.enabled;
        syncEditors(); // also when the checkbox still holds focus and pull defers the redraw
        afterSave();
      }
      flash(!ok(r) ? errText(r) : r.problem ? "Did not work as it should" : m === "hidden" && !picked && H.show_new !== false && H.system_items.length === SYS.length ? "Nothing is picked to hide yet" : "Done");
    })));
    out.unshift(group(null,
      row("Hide menu bar icons", "Choose which apps and system items to hide. Quitting Top Frame brings every icon back", hideOn),
      row("Right now", "Reveal leaves out what is Always hidden", now), ...onlyWith(chevron, () => H.chevron, chevronClick, axHint), trouble, denied, goneToo,
      note("Experimental: a hidden app can show for a moment when it starts, and a macOS update can break hiding.")));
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
    // Triggers without a reader on this computer are left out, not offered as working.
    const plat = ctxData?.platform || {};
    const avRow = (title, sub, key, reader) => (plat[reader] === false ? null : row(title, sub, onoff(S.awake, key)));
    const A = S.awake, list = (get, setv, ph) => text(() => (get() || []).join(", "), (v) => setv(v.split(",")), ph);
    const num = (title, sub, key, max, suffix) => row(title, sub, amount(A, key, 0, max, suffix));
    const SLEEPS = [...(portable() ? [] : [["display", "Sleep the display"]]), ["sleep", "Sleep the Mac"]]; // `el` says "computer" off macOS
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
    // Start and stop from here too: this is where people look for it first.
    const state = el("small", "", " "), power = btn("Keep awake", async () => {
      power.disabled = true; const on = !power._on, r = await call("awake_set", { on }); power.disabled = false;
      flash(!ok(r) ? errText(r) : on ? "Staying awake" : "Sleep allowed"); drawNow(await call("dash"));
    });
    const drawNow = (d) => {
      if (!ok(d)) return;
      power._on = !!d.awake; set(power, d.awake ? "Stop" : "Keep awake"); power.classList.toggle("primary", !d.awake);
      set(state, plainText(!d.awake ? "The Mac sleeps as usual" : [d.awake_trigger && d.awake_why ? d.awake_why : "The Mac stays awake", d.awake_left != null ? dur(d.awake_left) + " left" : ""].filter(Boolean).join(" · ")));
    };
    const now = row("Right now", null, power); $(".t", now).append(state);
    const tick = setInterval(async () => { if (!now.isConnected) return clearInterval(tick); drawNow(await call("dash")); }, 2000);
    call("dash").then(drawNow);
    const schedule = onoff(A, "schedule"), agents = onoff(A, "agents");
    return [
      group(null, now),
      group("Sessions",
        row("Keep the display on", "Off lets the screen sleep while the Mac stays awake", onoff(A, "display")),
        macOnly(row("Also with the lid closed", "For sessions you start. Asks for your password once, to install the power helper. Normal sleep returns when the session ends", lidToggle(false))),
        row("Default session length", "Used by the menu switch, topframe awake and the launch option", choose([[0, "Until stopped"], [30, "30 min"], [60, "1 h"], [120, "2 h"], [240, "4 h"], [480, "8 h"]], A, "default_minutes", 0)),
        num("Add time adds", "What the Add time button gives a running timed session", "extend_minutes", 480, "min"),
        row("When a timed session ends", null, choose([["none", "Do nothing"], ...SLEEPS], A, "end_action", "none")),
        row("Start a session when Top Frame starts", null, onoff(A, "start_at_launch")),
        row("Notify when a session starts or ends", null, onoff(A, "notify")),
        num("End on low battery", "On battery at or below this level. 0 = never", "low_battery", 90, "%"),
        adv(row("End when the CPU is hotter than", "Protects a closed Mac in a bag. 0 = never, else 50-110", amount(A, "max_temp_c", 0, 110, "°C", 50)))),
      group("Stay awake by itself",
        note("Any of these starts a session, which ends when none is true. Stopping it by hand pauses them until they clear."),
        row("On the power adapter", null, onoff(A, "on_power")),
        row("While an external display is connected", null, onoff(A, "external_display")),
        avRow("During calls", plat.os === "linux" ? "While the microphone is in use. Bluetooth headsets are not seen" : "While the camera or the microphone is in use", "calls", "call_audio_triggers"),
        avRow("While audio plays", plat.os === "linux" ? "Music, videos, calls: anything playing sound. Bluetooth headphones are not seen" : "Music, videos, calls: anything playing sound", "audio", "call_audio_triggers"),
        avRow("Full screen app", "Such as a presentation or a film. Screen sharing is not detected", "fullscreen", "fullscreen_trigger"),
        row("While these apps run", "Process names, comma separated", list(() => A.apps, (v) => (A.apps = v), portable() ? "blender, steam" : "Xcode, Zoom")),
        row("On a schedule", "On set days and hours; a window past midnight works", schedule),
        ...onlyWith(schedule, () => A.schedule, scheduleRow(A))),
      fold(group("More reasons to stay awake",
        row("While the timer runs", null, onoff(A, "timer")),
        macOnly(row("While a Time Machine backup runs", "Keeps the Mac awake until the backup finishes", onoff(A, "backup"))),
        ctxData?.platform?.wifi === false ? null : row("On these Wi-Fi networks", portable() ? "Names, comma separated" : "Names, comma separated. macOS asks for Location Services once; your location is never read", list(() => A.wifi, (v) => (A.wifi = v), "Home, Office")),
        ctxData?.platform?.bluetooth === false ? null : row("While a Bluetooth device is connected", "Ends a minute after the last one disconnects", btDevicePicker(A)),
        adv(num("Battery at or above", "0 = off", "battery_above", 100, "%")),
        adv(num("CPU at or above", "0 = off", "cpu_above", 100, "%")),
        adv(num("While the network moves faster than", "Held for a minute after it slows. The screen may sleep. 0 = off", "net_kbps", 1000000, "KB/s"))),
      !!(A.timer || A.backup || (A.wifi || []).length || (A.bluetooth_devices || []).length || A.battery_above || A.cpu_above || A.net_kbps),
      portable() ? "The timer, a Wi-Fi network, a Bluetooth device" : "The timer, a backup, a Wi-Fi network, a Bluetooth device"),
      group("AI agents",
        note("Keeps the Mac awake while a coding agent in a terminal works (Claude Code, OpenCode, Kilo Code, Codex, Gemini CLI, Aider…) and lets it sleep once it is done. The screen may sleep meanwhile." + (ctxData?.platform?.os === "windows" ? " Windows does not report terminal output, so here only the CPU counts." : "")),
        row("While an AI agent works", null, agents),
        ...onlyWith(agents, () => A.agents, row("Done after it is quiet for", "Quiet means no terminal output (the spinner) and less than 2% CPU, from the agent and what it started", choose([[1, "1 min"], [2, "2 min"], [5, "5 min"], [10, "10 min"], [30, "30 min"]], A, "agent_idle_min", 2)),
        row("When the agents are done", "Only when nothing else keeps the Mac awake", choose([["none", "Notify only"], ...SLEEPS], A, "agent_end_action", "none")),
        macOnly(row("Keep agents working with the lid closed", "Uses the power helper, which asks for your password once. Normal sleep returns when the agents are done.", lidToggle(true))),
        adv(row("Agent commands", "Process names, upper and lower case matter", list(() => A.agent_names, (v) => (A.agent_names = v), "claude, opencode, kilo"))))),
      adv(group("Shortcuts", note(`${accelText((S.hotkeys || {}).awake ?? "Alt+Cmd+KeyA")} starts or stops a session · Menu bar: Keep awake for…, or add the Keep awake module (a cup you click) · Terminal: topframe awake 30 · URL: topframe://awake?minutes=30`))),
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
    log.classList.add("log");
    let key = "", hKey = null;
    const draw = (v) => {
      say(info, v, ok(v) && lidText(v));
      if (!ok(v)) return;
      if (hKey !== v.helper) {
        hKey = v.helper;
        hMsg.textContent = v.helper ? "The power helper is installed, so arming needs no password. Installing it does not arm the lid action." : "The first time you arm, macOS asks for your password once, to install the power helper.";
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
        row("When the lid closes", "Hard modes lose unsaved work: apps cannot ask to save it.", choose(LID_ACTIONS, L, "action")),
        row("Delay", "The lid must stay shut this long.", amount(L, "delay_s", 0, 60, "s")),
        row("Opening the lid cancels", "Off: the countdown keeps running. Cancel it from the menu or the Lid page.", onoff(L, "cancel_on_open")),
        ...(() => { const notifyRow = row("Notify when the countdown starts", null, onoff(L, "notify")), soundRow = row("…with a sound", null, onoff(L, "sound")); gateRows([soundRow])(!!L.notify); notifyRow.querySelector("input").addEventListener("change", (e) => gateRows([soundRow])(e.target.checked)); return [notifyRow, soundRow]; })(),
        row("Dry run", "Log what would happen instead of doing it. Use it to test.", onoff(L, "dry_run"))),
      group("Only when",
        row("Power source", null, choose([["any", "Always"], ["battery", "On battery only"], ["ac", "On the power adapter only"]], L, "when")),
        row("Ignore with an external display", "Closing the lid at a desk then keeps the Mac running", onoff(L, "ignore_external")),
        row("Arm again every time Top Frame starts", "Off: you arm it yourself each time. Needs the power helper.", onoff(L, "arm_at_launch"))),
      group("Every day",
        ...(() => {
          const tm = (k) => {
            const i = el("input"); i.type = "time"; i.value = hhmm(L[k] ?? 0); i._settingPath = settingPath(L, k);
            i.addEventListener("change", () => { const [h, m] = i.value.split(":").map(Number); if (i.value && Number.isFinite(h)) { L[k] = h * 60 + (m || 0); save(); } });
            return i;
          };
          const armOn = row("Arm every day", "Off by default. Arms itself at the time below, after which closing the lid runs the action. Needs the power helper.", onoff(L, "arm_at_time"));
          const armAt = row("Arm at", "Local time. A time the Mac slept through is skipped, never armed late.", tm("arm_time"));
          const offOn = row("Disarm every day", "Optional. For example in the morning, so closing the lid sleeps the Mac during the day.", onoff(L, "disarm_at_time"));
          const offAt = row("Disarm at", "Local time. A time the Mac slept through disarms as soon as it wakes that day.", tm("disarm_time"));
          gateRows([armAt])(!!L.arm_at_time); gateRows([offAt])(!!L.disarm_at_time);
          armOn.querySelector("input").addEventListener("change", (e) => gateRows([armAt])(e.target.checked));
          offOn.querySelector("input").addEventListener("change", (e) => gateRows([offAt])(e.target.checked));
          return [armOn, armAt, offOn, offAt];
        })()),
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
    log.classList.add("log");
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
    const repeatRows = () => {
      const keys = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"], names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"], box = el("div", "mods");
      const picked = () => { const days = (C.repeat || "").split(","); return keys.filter((k) => days.includes(k)); }, named = () => (picked().length ? "days" : C.repeat);
      const sel = select([...SCHEDULE_REPEAT, ["days", "The days ticked below"]], named, (v) => { if (v === "days") { sel.value = named(); return; } C.repeat = v; draw(); });
      sel._settingPath = settingPath(C, "repeat");
      const draw = () => box.replaceChildren(...keys.map((k, i) => checkLabel(names[i], picked().includes(k), (on) => {
        const list = keys.filter((d) => (d === k ? on : picked().includes(d)));
        C.repeat = list.length ? list.join(",") : "daily"; sel.value = named(); save();
      })));
      draw();
      return [row("Repeat", "\u201cOnce\u201d waits for the next time, then it switches itself off.", sel), row("Specific days", "None ticked: the repeat above", box)];
    };
    const controls = () => [
      group("Schedule",
        row("Run on a clock", "Off by default. Runs strictly at the scheduled time.", onoff(C, "enabled")),
        row("Time", "Local time, in the format your Mac uses.", at),
        row("Action", "Through the same power helper as the lid action", choose(SCHEDULE_ACTIONS, C, "action")),
        ...repeatRows()),
      group("Warning",
        row("Countdown before the action", "0–300 s, with Cancel in the menu. The action still happens at the set time", amount(C, "warn_s", 0, 300, "s")),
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
    ta.rows = 3; ta.placeholder = "Paste exported settings here to import them";
    bar2.append(
      btn("Export", async () => { await flushSave(); const r = await call("settings_export"); if (ok(r)) ta.value = r; say(msg, r, ok(r) && (await copyText(r)) ? "Copied to the clipboard" : "Select and copy the text"); }),
      btn("Save to Downloads", async () => {
        await flushSave(); const r = await call("settings_export"); if (!ok(r)) return say(msg, r);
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
        const changed = [...keys].filter((k) => !same(current[k], target(k))).length;
        if (!(await window.TopFrameDialogs.confirm(`Replace every setting? ${changed} of ${keys.size} keys differ from the current settings. The current settings are backed up first.`, { title: "Import settings?", confirmLabel: "Import", danger: true }))) return;
        await flushSave(); // a change still waiting to be saved would land on top of the import
        const r = await call("settings_import", { json: ta.value });
        if (!ok(r)) return say(msg, r);
        // Keys that were not valid fall back to their defaults; say which ones before the page reloads.
        const kept = r.backup ? ` Previous settings kept as ${r.backup}.` : "";
        say(msg, r, r.reset?.length ? `Imported. Not taken, reset to defaults: ${r.reset.join(", ")}.${kept}` : `Imported.${kept} Reloading…`);
        setTimeout(() => location.reload(), r.reset?.length ? 4000 : 1500);
      }),
      btn("Reset to defaults", async () => {
        if (!(await window.TopFrameDialogs.confirm("Reset every Top Frame setting to its default? The current settings are copied to the settings backups first.", { title: "Reset settings?", confirmLabel: "Reset", danger: true }))) return;
        await flushSave();
        const r = await call("settings_reset");
        if (!ok(r)) return say(msg, r);
        say(msg, r, r.backup ? `Reset. The previous settings were saved to ${r.backup}.` : "Reset. There was no saved settings file to copy.");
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
      if (!rows.length) { backups.replaceChildren(el("p", "muted", "No automatic backups yet.")); return; }
      backups.replaceChildren(...rows.map((b) => {
        const row = el("div", "set"), when = `${b.date || b.name} · ${(b.bytes / 1024).toFixed(1)} KB`;
        row.append(el("div", "t", when), btn("Restore", async () => {
          if (!(await window.TopFrameDialogs.confirm(`Restore the settings saved ${b.date || b.name}? The current settings are backed up first.`, { title: "Restore backup?", confirmLabel: "Restore" }))) return;
          await flushSave();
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
  const openUrl = (url) => call("open_url", { url }).then(failToast);
  const linkBtn = (label, url) => btn(label, () => openUrl(url), "mini");
  function thanksGroups() {
    const hero = el("div", "thanks-hero");
    hero.append(tpl(`<div class="thanks-heart" aria-hidden="true">${icon("heart")}</div>`), el("b", "", "Thank you for using Top Frame"),
      el("p", "", "No account, no telemetry, no subscription. It stays that way because people build, test, report and share it."));
    const acts = el("div", "pill");
    acts.append(btn("Star on GitHub", () => openUrl(REPO), "primary"), linkBtn("Report a bug", REPO + "/issues/new?template=bug_report.yml"), linkBtn("Suggest a feature", REPO + "/issues/new?template=feature_request.yml"),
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
      btn("GitHub", () => openUrl(REPO)),
      btn("Top Frame 2 preview", () => openUrl("https://top-frame.github.io/top-frame/top-frame-2/")),
    );
    const cli = el("pre", "cli", portable() ? "topframe open · settings · pause · resume · awake 30 · timer 25 · mode work · stats · status" : "topframe toggle · reveal-all · hide · open · awake · timer 25 · schedule 23:30 reboot · search slack · status\nopen topframe://toggle    open topframe://timer?minutes=25");
    const about = group("Top Frame " + (ctxData.version || ""), row("One tiny menu bar app", (portable() ? "Watch your network, monitor your computer." : "Hide icons, watch your network, monitor your Mac.") + " GPL-3.0-or-later · © 2026 OLLAMA123 and Sollama123.", null), (() => { const w = el("div", "set col"); w.append(bar2, msg); return w; })());
    const ex = el("div", "pill"), exMsg = el("div", "msg"), exW = el("div", "set col");
    ex.append(btn("Data usage (CSV)", async () => say(exMsg, await exportUsage(), "Saved to Downloads")), btn("Snapshot (JSON)", async () => say(exMsg, await exportSnapshot(), "Saved to Downloads")));
    exW.append(ex, exMsg);
    // #B5: which power-helper backend this copy uses, and whether it is installed yet.
    const ph = ctxData.helper, phGroup = macOnly(group("Power helper",
      row("What it is for", "A small background tool for the few things macOS wants your password for, such as staying awake with the lid closed", null),
      note(ph ? (ph.installed ? (ph.current ? "Installed and up to date." : "An older helper is installed; it is replaced the next time a privileged action needs a newer one.") : "Not installed yet. It is installed the first time a feature that needs it runs.") : "Could not tell whether it is installed.")));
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
    return [about, whatsNew, phGroup, group("Export", row("Your data", "Daily download and upload as a spreadsheet, or everything the dashboard shows right now", null), exW), ...backupGroups(), adv(group("Scripting", row(portable() ? "Command line" : "Command line and URLs", portable() ? "For your own scripts and keyboard shortcuts." : "Bind them to Shortcuts, Raycast or BetterTouchTool.", null), (() => { const w = el("div", "set col"); w.append(cli); return w; })()))];
  }

  /** First launch: the few choices worth making now, working at once, and where the rest is. */
  function welcomeGroups() {
    const chips = el("div", "mods"), hasBattery = !!lastDash?.snap?.battery;
    [["cpu", "CPU"], ["mem", "Memory"], ["ping", "Ping"], ["net", "Network speed"], ...(hasBattery ? [["batt", "Battery"]] : []), ["disk", "Disk"], ["clock", "Clock"]].forEach(([id, label]) =>
      chips.append(checkLabel(label, S.bar.includes(id), (on) => { S.bar = on ? [...S.bar.filter((m) => m !== id), id] : S.bar.filter((m) => m !== id); save(); })));
    chips.setAttribute("role", "group"); chips.setAttribute("aria-label", "Show in the menu bar");
    const bar = el("div", "set col"), barText = el("div", "t", "Show in the menu bar");
    barText.append(el("small", "", "Three is a good start. The order, the look and more readings are in " + (portable() ? "Tray." : "Menu bar."))); bar.append(barText, chips);
    const go = (id) => btn("Open", () => openSection(id), "mini");
    const more = (title, sub, id) => { const g = go(id); g.setAttribute("aria-label", "Open " + title); return row(title, sub, g); };
    const wifiMsg = el("div", "msg");
    const wifi = btn("Allow", async () => { const r = await call("wifi_name_access"); wifiMsg.textContent = r === "asked" ? "Answer the macOS permission prompt." : r === "settings" ? "Turn on Top Frame in Location Services." : ok(r) ? "Wi-Fi name access is ready." : errText(r); }, "mini");
    const done = el("div", "pill welcome-done");
    done.append(btn("Done", async () => { await saveNow(); if (!saveStatus.childElementCount) closeWindow(); }, "primary"), el("span", "sub", "This page is also under “Show the welcome guide” in the dashboard's search."));
    return [
      group("Set up", bar, loginRow()),
      group("How to use it",
        // A Linux tray reports no clicks: its menu is what opens.
        ctxData.platform?.os === "linux" ? row("Click the tray icon", "Then pick Open Dashboard from its menu.", null)
          : row(portable() ? "Click the tray icon" : "Click a reading", "Opens the dashboard. Right-click opens the menu.", null),
        macOnly(row("Nothing in the menu bar?", "macOS may ask you to allow Top Frame first.", btn("Open Menu Bar settings", () => call("open_menubar_settings").then(failToast), "mini")))),
      done,
      group("When you want more",
        ...(ok(ctxData.hide) && ctxData.hide.supported ? [macOnly(more("Hide icons", "Tuck other apps' menu bar icons away, or show them in a small bar below. Experimental.", "hide"))] : []),
        more("Keep awake", "Keep the Mac from sleeping, for a while or while something runs.", "awake"),
        ...(hasBattery ? [macOnly(more("Battery", "Health, and a charge limit where macOS has one.", "battery"))] : []),
        more("Appearance", "40 themes, accent colour and text size.", "appearance"),
        macOnly(row("Wi-Fi name", "Optional. macOS only shows it to apps with Location Services access.", wifi)), macOnly(wifiMsg)),
    ];
  }
  function loginRow() {
    // A failed status check is "unknown" with its reason, not a quiet Off.
    const login = checkbox("sw", ctxData.auto === true);
    login.addEventListener("change", async () => { const r = await call("autostart_set", { on: login.checked }); if (r && r.__error) { login.checked = !login.checked; flash("Could not change login item"); } else { ctxData.auto = login.checked; flash("Saved"); } });
    return row("Launch at login", ok(ctxData.auto) ? null : `Unknown: ${ctxData.auto.__error}`, login);
  }

  // The permissions Top Frame can use, each with its state and the System Settings pane that changes it.
  function permissionsGroup() {
    const paint = (chip, granted, text) => { chip.className = "chip" + (granted ? "" : " warn"); chip.textContent = text; };
    const im = ok(ctxData.hide) ? ctxData.hide.input_monitoring === true : null;
    const imChip = el("span", "chip"); paint(imChip, im === true, im == null ? "Unknown" : im ? "Granted" : "Not granted");
    const disk = ok(ctxData.hide) ? ctxData.hide.disk_access : null, diskChip = el("span", "chip");
    paint(diskChip, disk === true, disk == null ? "Unknown" : disk ? "Granted" : "Not granted");
    const one = ok(ctxData.hide) ? ctxData.hide.switch_access : null, oneChip = el("span", "chip");
    paint(oneChip, one === true, one == null ? "Unknown" : one ? "Granted" : "Not granted");
    const oneBtn = accessBtn("Allow", () => { paint(oneChip, true, "Granted"); oneBtn.hidden = true; }, "mini"); oneBtn.hidden = one === true;
    const locChip = el("span", "chip warn", "Checking…");
    const locText = { allowed: ["Granted", true], ask: ["Not asked yet", false], denied: ["Not granted", false], off: ["Location Services off", false] };
    call("location_status").then((s) => { const [text, granted] = locText[s] || ["Unknown", false]; paint(locChip, granted, text); });
    const g = group("Permissions",
      row("Input Monitoring", "Hover, middle click and click-away in the menu bar", wrapEl("pill", imChip, btn("Open System Settings", () => call("open_privacy_pane", { pane: "input" }).then(failToast), "mini"))),
      row("Location Services", "Only for the Wi-Fi network name. Top Frame never reads where you are", wrapEl("pill", locChip, btn("Open System Settings", () => call("open_privacy_pane", { pane: "location" }).then(failToast), "mini"))),
      ...(ok(ctxData.hide) && ctxData.hide.supported ? [row("Menu bar switches", "Hiding only the icons you pick", wrapEl("pill", oneChip, oneBtn))] : []),
      row("Full Disk Access", "The Focus reading", wrapEl("pill", diskChip, btn("Open System Settings", () => call("open_privacy_pane", { pane: "disk" }).then(failToast), "mini"))),
      note("All of these are optional."));
    g.id = "permissions";
    return g;
  }

  function generalGroups() {
    const out = [];
    if (ctxData.badNote) {
      // #B9: the same notice the dashboard shows, at the top of General. Saving settings clears it.
      const b = el("div", "msg err"), db = btn("Dismiss", async () => { const r = await call("settings_clear_bad"); if (done(r)) { ctxData.badNote = null; b.remove(); } else toast(errText(r), true); });
      b.append(el("span", "grow", ctxData.badNote), db);
      out.push(b);
    }
    out.push(
      group("Startup",
        loginRow(),
        macOnly(adv(row("Show in the Dock", "Top Frame is a menu bar app and hides its Dock icon by default", onoff(S, "dock_icon")))),
        macOnly(row("Install updates automatically", "Looks every 6 hours, installs while you are not using Top Frame and restarts it. Each download is checked first", onoff(S, "update_check"))),
        adv(row("Beta updates", "Also offer pre-releases.", onoff(S, "update_beta")))),
      group("Timer, screenshots and speed test",
        row("Play a sound when the timer ends", "Also at each Pomodoro switch.", onoff(S, "timer_sound")),
        macOnly(row("Also copy screenshots to the clipboard", "Screenshots are always saved to Downloads and shown in Finder", onoff(S, "screenshot_clipboard"))),
        macOnly(row("Run a speed test on a schedule", "Results show in the Tools tab. Skipped on metered Wi-Fi and in power bank mode", (() => {
        const c = select([[0, "Off"], [1, "Every hour"], [2, "Every 2 hours"], [4, "Every 4 hours"], [6, "Every 6 hours"], [12, "Every 12 hours"], [24, "Once a day"]], () => S.speed_every_h ?? 0, (v) => (S.speed_every_h = v));
        c._settingPath = settingPath(S, "speed_every_h");
        return c;
      })()))),
      group("Monitoring",
        // By hand it has no end: the time of an earlier "pause for…" goes.
        row("Pause monitoring", "Stops sampling entirely", (() => { const c = onoff(S, "paused"); c.addEventListener("change", () => { S.paused_until = 0; }); return c; })()),
        adv(row("Clocks", "Time zones, e.g. Europe/Berlin. The first one is the Clock module", text(() => S.clocks.join(", "), (v) => (S.clocks = v.split(",")), "America/New_York, Asia/Tokyo")))),
      macOnly(profilesGroup()),
      macOnly(permissionsGroup()),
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
    const cap = (n) => n[0].toUpperCase() + n.slice(1);
    const summary = (o) => {
      const failed = (o && o.failed) || [];
      if (!o || !o.profile) return failed.length ? "Some settings could not be changed" : "Back to how it was";
      const label = o.profile[0].toUpperCase() + o.profile.slice(1);
      return failed.length ? label + " on: " + failed.join(", ") + " could not be changed" : label + " profile on";
    };
    const draw = (st) => {
      if (!ok(st)) { say(msg, st); pills.replaceChildren(); return; }
      pills.replaceChildren(...(st.available || []).map((name) => {
        const b = btn(cap(name), async (el2) => {
          el2.disabled = true; const r = await call("profile_set", { name }); el2.disabled = false;
          if (ok(r)) { draw(r.status); toast(summary(r.outcome)); } else say(msg, r);
        });
        if (name === st.active) b.classList.add("primary");
        b.setAttribute("aria-pressed", String(name === st.active));
        return b;
      }), btn("Restore", async (el2) => {
        el2.disabled = true; const r = await call("profile_restore"); el2.disabled = false;
        if (ok(r)) { draw(r.status); toast(summary(r.outcome)); } else say(msg, r);
      }, "mini"));
      msg.className = "msg";
      const held = (st.applied || []).length;
      // What a button does is said before it is pressed.
      if (st.active) msg.textContent = `${cap(st.active)} is on: ${HELP[st.active]}.` + (held ? ` Restore puts ${held === 1 ? "that setting" : `those ${held} settings`} back.` : "");
      else msg.replaceChildren(...(st.available || []).filter((n) => HELP[n]).map((n) => el("div", "", `${cap(n)}: ${HELP[n]}.`)));
    };
    call("profiles").then(draw);
    return group("Focus & energy profiles", pills, msg,
      row("Follow the power adapter", "Performance on the adapter, Battery on battery. Never asks for a password", onoff(P, "auto")),
      note("Pausing Spotlight and Time Machine, or putting them back, asks for your password. Automatic switching never does that."));
  }

  const ACCENTS = ["#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#ff453a", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff"];
  function appearanceGroups() {
    // Like prefSelect, but applies at once (and skips the settings save: these live in web storage).
    const look = (opts, k, d) => { const s = el("select"); opts.forEach(([v, l]) => { const o = el("option", "", l); o.value = v; s.append(o); }); s.value = pref(k, d); s._prefKey = k; s._prefDefault = d; s.addEventListener("change", () => { setPref(k, s.value); applyTheme(); flash("Saved"); }); return s; };
    const gal = el("div", "themes"), moreBox = el("div", "themes themes-more");
    let themeDlg = null;
    // One theme card. `redraw` repaints the grid and, while it is open, the More themes sheet.
    const themeCard = (t) => {
      const b = tpl(`<button class="theme-card"><div class="sw4"><i></i><i></i></div><span></span><small></small></button>`);
      const sw = $(".sw4", b); [sw, ...sw.children].forEach((n, k) => (n.style.background = t.c[k]));
      $("span", b).textContent = t.name; $("small", b).textContent = t.scheme === "auto" ? "Light and dark" : t.scheme === "dark" ? "Dark" : "Light";
      const on = t.id === pref("theme", "system");
      b.classList.toggle("on", on); b.setAttribute("aria-pressed", on);
      b.dataset.theme = t.id;
      b.addEventListener("click", () => {
        // A theme picked in the sheet also appears in the grid. Restore focus in the same list.
        const list = document.activeElement === b ? b.parentElement : null;
        pickTheme(t.id); applyTheme(); redraw();
        if (list) $(".theme-card.on", list)?.focus({ preventScroll: true });
        flash("Theme: " + t.name);
      });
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
        // Listen on the document in capture so Escape works even if a pointer click left focus outside.
      }
      drawMore(); themeDlg.hidden = false;
      document.body.append(themeDlg); document.addEventListener("keydown", onEsc, true);
      const f = $("button.theme-card", moreBox) || $("button", themeDlg);
      if (f) { try { f.focus({ preventScroll: true }); } catch (_) { /* gone */ } }
    }
    const onEsc = (e) => {
      if (e.key === "Tab") { // Tab stays inside the sheet while it is open.
        const f = $$("button", themeDlg); if (!f.length) return;
        const i = f.indexOf(document.activeElement);
        e.preventDefault(); f[e.shiftKey ? (i <= 0 ? f.length : i) - 1 : (i + 1) % f.length].focus(); return;
      }
      if (e.key !== "Escape") return; e.preventDefault(); e.stopPropagation(); closeMore();
    };
    const closeMore = () => { if (!themeDlg || themeDlg.hidden) return; themeDlg.hidden = true; themeDlg.remove(); document.removeEventListener("keydown", onEsc, true); try { moreBtn.focus({ preventScroll: true }); } catch (_) { /* gone */ } };
    const galRow = el("div", "set col"); galRow.append(el("div", "t", "Theme"), gal, wrapEl("pill", moreBtn));
    const pick = el("input"), sw = el("div", "swatches");
    pick.type = "color"; pick.title = "Any colour"; pick.setAttribute("aria-label", "Pick any accent colour");
    // "Any colour" starts at the accent in use, not at black.
    const accentHex = () => { const n = el("i"); n.style.color = "var(--accent)"; document.body.append(n); const c = getComputedStyle(n).color.match(/\d+/g) || []; n.remove(); return "#" + c.slice(0, 3).map((n) => Number(n).toString(16).padStart(2, "0")).join(""); };
    const drawSw = () => {
      const a = pref("accent", ""); pick.value = a || accentHex();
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
    ta.setAttribute("aria-label", "Custom theme colours");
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
    gallery.append(el("div", "sub", "More themes from the Top Frame gallery. They are downloaded only when you ask."));
    const mode = look([["auto", "Follow the Mac"], ["light", "Light"], ["dark", "Dark"], ["schedule", "On a schedule"]], "appearance", "auto");
    const festive = (k, on, off) => { const i = checkbox("sw", pref(k, "") === "on"); i.addEventListener("change", () => { setPref(k, i.checked ? "on" : ""); applyTheme(); flash(i.checked ? on : off); }); return i; };
    return [
      group("Look",
        row("Appearance", "For the themes System, Graphite and High Contrast. Other themes are always light or always dark", mode),
        ...onlyWith(mode, () => pref("appearance", "auto") === "schedule", row("Schedule", "Dark from the first time until the second", (() => {
          const mk = (k, d, label) => { const i = el("input"); i.type = "time"; i.value = pref(k, d); i.setAttribute("aria-label", label); i._prefKey = k; i._prefDefault = d; i.addEventListener("change", () => { if (!i.value) { i.value = pref(k, d); return; } setPref(k, i.value); applyTheme(); flash("Saved"); }); return i; };
          return wrapEl("pill", mk("schedule-dark", "20:00", "Dark from"), el("span", "mut small", "dark until"), mk("schedule-light", "07:00", "Light from"));
        })())),
        (() => { const w = el("div", "set col"); w.append(el("div", "t", "Accent colour"), sw); return w; })(),
        row("Text size", null, look([["90", "Smaller"], ["100", "Default"], ["110", "Larger"], ["125", "125%"], ["150", "150%"], ["200", "200%"]], "textsize", "100")),
        row("Density", "Compact fits more cards on screen", look([["", "Comfortable"], ["compact", "Compact"]], "density", ""))),
      group("Theme", galRow, note("Themes colour the dashboard and this window." + (portable() ? "" : " The menu bar keeps macOS's own look.")),
        row("Theme during a Focus", "The window uses this theme while a Focus is on", look([["", "No change"], ...THEMES.map((t) => [t.id, t.name])], "focus-theme", ""))),
      fold(group("Theme gallery", galleryHead, gallery), false, "Download more themes"),
      fold(group("Snow and lights",
        row("Snow", "Flakes drifting down the window", festive("snow", "Snow on", "Snow off")),
        row("Christmas lights", "Twinkling bulbs across the top of the window", festive("lights", "Lights on", "Lights off"))),
      pref("snow", "") === "on" || pref("lights", "") === "on", "For the winter"),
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
  /** Ends the shortcut recording that is under way, if any. */
  let stopRecording = null;
  function keyGroups() {
    S.hotkeys = S.hotkeys || {};
    const recs = []; // every row's redraw, so one change updates the warnings everywhere
    const redrawKeys = () => { const clashes = hotkeyClashes(ctxData.hotkeys.map((h) => ({ id: h.id, keys: hotkeyNow(h) }))); recs.forEach((r) => r(clashes)); };
    const rows = ctxData.hotkeys.map((h) => {
      const b = el("button", "keyrec"), cur = () => hotkeyNow(h);
      const reset = btn("Default", () => { delete S.hotkeys[h.id]; conflict.replaceChildren(); save(); redrawKeys(); }, "mini");
      const conflict = el("div", "msg err"), dupes = el("div", "msg err");
      // The button shows only the keys, so its name carries the action too.
      const draw = (clashes) => {
        b.textContent = accelText(cur()); b.setAttribute("aria-label", `${h.what} shortcut: ${b.textContent}`); b.classList.remove("rec");
        const also = ctxData.hotkeys.filter((o) => clashes ? clashes[h.id]?.includes(o.id) : false).map((o) => o.what);
        dupes.textContent = also.length ? `Also used by ${also.join(", ")}. Only one of them works.` : "";
        reset.style.visibility = cur() === h.default ? "hidden" : ""; // only where there is something to undo
      };
      recs.push(draw);
      const stop = () => { document.removeEventListener("keydown", onKey, true); stopRecording = null; redrawKeys(); };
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
        if (!mods.length) { b.textContent = portable() ? "Add Ctrl, Alt or Win" : "Add ⌘, ⌥ or ⌃"; return; }
        const keys = [...mods, e.code].join("+");
        conflict.replaceChildren();
        const owner = ctxData.hotkeys.find((o) => o.id !== h.id && hotkeyNow(o) === keys);
        stop();
        if (owner) { offer(keys, owner); return; }
        S.hotkeys[h.id] = keys; save(); redrawKeys();
      };
      b.addEventListener("click", () => { if (b.classList.contains("rec")) { stop(); return; } stopRecording?.(); stopRecording = stop; b.focus(); b.classList.add("rec"); b.textContent = "Type the keys, Esc to cancel"; b.setAttribute("aria-label", `Recording shortcut for ${h.what}. Press keys, or Escape to cancel.`); document.addEventListener("keydown", onKey, true); });
      b.addEventListener("blur", () => { if (b.classList.contains("rec")) stop(); });
      draw(null);
      const ctl = el("div", "field-col");
      ctl.append(wrapEl("pill", b, reset), conflict, dupes);
      return row(h.what, null, ctl);
    });
    redrawKeys();
    const keys = el("div", "keys"), w = el("div", "set col");
    SHORTCUTS.forEach(([k, t, scope]) => keys.append(el("kbd", "", keyHint(k)), el("span", "", scope ? `${t} (${scope})` : t)));
    w.append(keys);
    return [
      group("Anywhere on the Mac", note("Click a shortcut, then press the new keys. Delete switches it off, Esc cancels. If another app already uses a combination, Top Frame skips it."), ...rows),
      group("In the dashboard", w),
    ];
  }

  function powerbankGroups() {
    const PB = S.powerbank || {};
    const pbToggle = () => {
      const i = checkbox("sw", false);
      i.addEventListener("change", async () => {
        const on = i.checked; i.disabled = true;
        const r = await call("powerbank_set", { on }); i.disabled = false;
        if (ok(r)) { i.checked = r; flash(on ? "Power bank mode: charging in a bag" : "Power bank mode off"); } else { i.checked = !on; flash(errText(r)); }
      });
      call("powerbank_get").then((r) => { if (ok(r)) i.checked = !!r; });
      return i;
    };
    const mode = pbToggle();
    const kids = [
      row("Stop at this battery level", "0 = never. The Mac then sleeps normally again.", amount(PB, "min_battery", 0, 90, "%")),
      row("CPU temperature limit", "Stops power bank mode at this heat: a closed bag has no airflow. 0 = never.", amount(PB, "max_temp_c", 0, 110, "°C", 50)),
      row("Let the screen sleep", "The Mac stays awake. The bag is dark anyway.", onoff(PB, "screen_off")),
      row("Quiet while charging", "No pings, icon scans or process scans. Reads only the battery and CPU.", onoff(PB, "slow_updates")),
      row("Low Power Mode while charging", "Needs the power helper. Turned back off when the mode stops.", onoff(PB, "low_power")),
      row("Notify when it starts or stops", null, onoff(PB, "notify")),
    ];
    return [
      group("Power bank mode",
        note("Carry the Mac in a bag and charge a phone from it. Top Frame keeps it awake with the lid closed, lets the screen sleep and turns on macOS Low Power Mode. It also stops its own network probes, icon scans and process scans, and reads only the battery and CPU temperature, so it adds as little heat as it can. It stops before the battery is drained or the Mac gets too hot. The dashboard's Keep awake card and “topframe powerbank on” in Terminal switch it too."),
        row("Power bank mode", "Turn it on now. Top Frame's windows close while it starts.", mode),
        ...kids),
    ];
  }

  const BUILDERS = { general: generalGroups, appearance: appearanceGroups, keys: keyGroups, dashboard: dashboardGroups, menubar: menuBarGroups, ping: pingGroups, alerts: alertsGroups, awake: awakeGroups, powerbank: powerbankGroups, lid: lidGroups, schedule: scheduleGroups, hide: hideGroups, dvr: dvrGroups, plugins: pluginGroups, battery: batteryGroups, thanks: thanksGroups, about: aboutGroups, welcome: welcomeGroups };

  const SECTION_FIELDS = {
    general: ["paused", "dock_icon", "update_check", "update_beta", "timer_sound", "clocks", "profiles", "paused_until", "screenshot_clipboard", "speed_every_h"], plugins: ["plugins_ov", "plugins_tools"], dashboard: ["ui_keep_s", "insights"], dvr: ["dvr_enabled", "timeline_enabled", "dvr_keep_days", "agent_history", "leak_hours"],
    menubar: ["bar", "bar_mode", "tray_number", "bar_labels", "bar_interval_s", "battery_interval_s", "widgets", "bar_text_only", "menu_hide", "sep_opacity", "clock_12h", "bar_templates", "bar_thresholds", "bar_icons", "bar_overflow", "bar_priority", "bar_only_active", "menu_order", "countdowns", "weather", "timemachine", "bt_device", "bt_interval_s", "audio_interval_s", "battery", "ping_loss_in_bar", "power_full_w", "temp_full_c", "tint"],
    alerts: ["alerts", "mode_auto", "mode_when", "rules_allow_commands", "webhooks"], ping: ["ping_hosts", "ping_interval_s", "ping_warn_ms", "loss_warn_pct", "loss_bad_pct", "loss_window", "loss_mode", "active_interval_s", "active_burst", "dns_probe", "captive_check", "public_ip", "vpn_geo", "dns_auto_revert", "net_apps", "net_apps_history", "dns_custom", "plan_down_mbps", "plan_up_mbps", "ptr_lookups", "slow_probes_on_battery", "metered_wifi", "data_plan"],
    awake: ["awake"], powerbank: ["powerbank"], hide: ["hide", "layouts", "bar_displays"], lid: ["lid"], schedule: ["schedule"], battery: ["charge_smart", "charge_full_by", "charge_hot_pause"], keys: ["hotkeys"], appearance: [] , about: [], thanks: []
  };
  const sectionPrefKeys = { dashboard: ["view", "tilesize", "tiles", "cards", "card-order", "tile-order", "units", "temp", "animation"], appearance: ["theme", "appearance", "accent", "textsize", "density", "customtheme", "lights", "snow", "schedule-dark", "schedule-light", "focus-theme"], hide: ["hide-preview"] };
  function resetSection(id, refresh) {
    if (!DEFAULTS) return;
    (SECTION_FIELDS[id] || []).forEach((key) => { if (key in DEFAULTS) S[key] = JSON.parse(JSON.stringify(DEFAULTS[key])); });
    const defaults = { view: "detailed", tilesize: "", tiles: TILE_DEFAULT, cards: CARDS_OFF, "card-order": "", "tile-order": "", units: "bytes", temp: "c", theme: "system", appearance: "auto", accent: "", textsize: "100", density: "", customtheme: "", animation: "snappy", lights: "", snow: "", "schedule-dark": "20:00", "schedule-light": "07:00", "focus-theme": "", "hide-preview": "on" };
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
    const short = el("div", "banner"); short.hidden = true;
    const panel = el("div", "battb"); panel.append(pctEl, bar, state, flow, short, nudge);
    const charge = group("Charge", panel);
    const healthRows = el("div", "kv"), healthNote = el("div", "sub"); healthNote.style.marginTop = "10px";
    const lifeFill = el("i"), lifeBar = el("div", "battbar small"); lifeBar.append(lifeFill);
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
        if (done(r)) toast("Battery totals reset"); else say(batMsg, r);
      }, "danger"),
    );
    const health = group("Health", healthRows, healthNote, batActs, batMsg);
    // Full-charge capacity over months (#266): the daily `health` the history file keeps, drawn by the History chart.
    const trend = group("Health over time", el("div", "sub", "Full-charge capacity against design, one point a day"), el("div", "history-chart"));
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
      if (!l || !l.supported) return "This battery spends a lot of time nearly full on the adapter. Unplug once it is full, and don't park it at 100%: if it will sit plugged in, let it fall to about 50-60% first. Top Frame cannot discharge the battery itself, so this is a habit, not a button.";
      if (l.limit >= 100) return "This Mac can hold a charge limit, and it is off: set 80% under Charge limit above. A limit is the simplest way to keep the battery from sitting at full, and a stretch on battery helps too.";
      return `A charge limit is already set to ${l.limit}%: keep it there. Nothing helps a battery that stays plugged in more (80% suits most).`;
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
    limNote.style.marginTop = "10px";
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
    const limit = macOnly(group("Charge limit", limRow, limMsg, limNote));

    // Smart charging: sit at the limit above and add ONE top-up so the pack is full by a set
    // time. macOS only accepts 80/85/90/95/100, so 80% is the floor: top Frame can add a top-up
    // or hold at 80-100, never hold the pack below 80%. That is macOS's own limit, not a bug.
    const smartMsg = el("div", "msg"), smartPill = el("div", "pill");
    const byIn = el("input"); byIn.type = "time"; byIn.value = hhmm(S.charge_full_by ?? 420);
    byIn._settingPath = settingPath(S, "charge_full_by");
    byIn.addEventListener("change", () => { const [h, m] = byIn.value.split(":").map(Number); if (byIn.value && Number.isFinite(h)) { S.charge_full_by = h * 60 + (m || 0); save(); } });
    const smartOn = onoff(S, "charge_smart"), presetRow = row("Presets", null, smartPill); presetRow.hidden = true; // until there are some
    const smart = macOnly(group("Smart charging",
      row("Hold, then top up by a time", "Holds the limit above, reaches 100% by the time you set, then goes back to the limit", smartOn),
      ...onlyWith(smartOn, () => S.charge_smart, row("Full by", "The top-up starts about 45 minutes before this", byIn)),
      row("Don't charge a hot battery", "Pauses the top-up above 35 \u00b0C and resumes once it cools", onoff(S, "charge_hot_pause")),
      presetRow,
      smartMsg,
      note("macOS accepts no limit below 80%.")));
    const drawSmart = (st) => {
      if (!ok(st)) { say(smartMsg, st); swap(smartPill, "", () => []); return; }
      smartMsg.className = "msg";
      const presets = st.presets || []; presetRow.hidden = !presets.length;
      swap(smartPill, JSON.stringify(presets), () => presets.map(([id, label]) => btn(label, async (b) => {
        b.disabled = true; const q = await call("charge_preset", { preset: id }); b.disabled = false;
        if (!ok(q)) { say(smartMsg, q); return; }
        toast(label); await pull(); redrawSettings(); // the preset changed the settings above and the limit
      })));
      const what = { off: "Off: holding at the limit only", holding: "Holding at the limit", topping: "Topping up to 100%", paused: "Paused: the battery is hot" }[st.state] || "";
      const line = [what, st.next ? "next top-up " + st.next : "", st.temp != null ? "battery " + tmp(st.temp) : ""].filter(Boolean).join(" \u00b7 ");
      smartMsg.textContent = line && line + ".";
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
      toast(ok(w) ? "Saved to Downloads" : errText(w), !ok(w));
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
    const calibration = macOnly(group("Calibration", calRows, calMsg,
      row("I calibrated today", "Log a full cycle by hand, dated today", calStamp),
      row("Remind me every", "0 = off. For gauge accuracy only, not battery health", amount(S.alerts, "battery_calibration_days", 0, 365, "days")),
      row("Charge limit in the way?", "Calibrating needs one full charge. macOS puts the limit back after", calLift),
      row("Export the log", "Beside battery history, as JSON or CSV", calExports),
      el("div", "sub", "Optional: a full cycle — run down to the floor, then one uninterrupted charge to 100% — keeps the fuel gauge accurate. It does not change battery health.")));
    async function loadCal() {
      const r = await call("calibration");
      if (!ok(r)) { say(calMsg, r); return; }
      calRows.replaceChildren(...kvEl([
        ["Last calibrated", r.last ? niceDay(r.last.date) + (r.last.manual ? " (by hand)" : "") : "never"],
        ["Reminder", r.days > 0 ? (r.due ? "due now" : "not due") : "off"],
        ["Logged cycles", String(r.entries.length)],
      ]).childNodes);
      // Offer the lift only when macOS actually holds a limit below 100%.
      const c = await call("charge_get");
      calLift.hidden = !(ok(c) && c.supported && c.limit < 100);
    }
    loadCal();

    // Drawn every 2 s: only the lists whose values changed are rebuilt.
    const kvs = (node, rows, ...more) => swap(node, JSON.stringify([rows, more.length]), () => [...kvEl(rows).childNodes, ...more]);
    const draw = (d) => {
      const b = d && d.snap && d.snap.battery;
      const c = d && d.snap && d.snap.cycles;
      if (!b) {
        pctEl.textContent = "—"; set(state, "No battery on this Mac."); fill.style.width = "0%";
        [flow, healthRows, saveRows, acRows].forEach((n) => kvs(n, [])); healthNote.textContent = saveNote.textContent = acNote.textContent = "";
        nudge.hidden = true; lastB = lastC = null; drawAdvice();
        return;
      }
      const band = (lo, hi) => (lo != null && hi != null ? `${cyc(lo)} to ${cyc(hi)}` : null);
      pctEl.textContent = pct(b.percent);
      fill.style.width = Math.max(0, Math.min(100, b.percent)) + "%";
      bar.classList.toggle("low", !b.on_ac && !b.charging && b.percent <= (d.battery_low_pct ?? 20));
      state.textContent = b.full ? "Charged" : b.charging ? (b.minutes != null ? "Charging · " + hm(b.minutes) + " to full" : "Charging")
        : b.plugged && !b.on_ac ? "Plugged in · holding the limit" : b.plugged ? "Plugged in" : b.minutes != null ? "On battery · " + hm(b.minutes) + " left" : "On battery";
      // Only a value whose own input fell back is an estimate. On macOS 27 the pack reports no
      // design voltage, which is why the cycle counts (which are exact) used to read "(estimated)".
      const estCyc = c && c.cycles_source === "fallback" ? " (estimated)" : "";
      const measured = c && c.energy_measured;
      const designWh = b.design_mah && b.design_mv ? (b.design_mah / 1000) * (b.design_mv / 1000) : null;
      const sysW = d.snap.sensors && d.snap.sensors.system_w;
      const packT = d.snap.temps.find((t) => t.label.toLowerCase().includes("battery"));
      // macOS reports minutes to full or empty; the rate that implies answers what those minutes
      // do not: how long a top-up or a stretch to 80% actually takes.
      const rateRaw = b.minutes ? (b.charging ? 100 - b.percent : b.percent) / (b.minutes / 60) : null;
      const rateH = rateRaw != null && Number.isFinite(rateRaw) && rateRaw > 0 ? rateRaw : null;
      const deficit = d.snap.charger_deficit;
      kvs(flow, [
        b.adapter_watts ? ["Adapter", b.adapter_watts + " W"] : null,
        sysW != null ? ["System power", sysW.toFixed(1) + " W"] : null,
        b.adapter_watts && sysW != null ? ["Charger headroom", (b.adapter_watts - sysW).toFixed(1) + " W"] : null,
        b.watts != null && (b.charging || b.watts > 0.05) ? [b.charging ? "Battery charging at" : "Battery draw", b.watts.toFixed(1) + " W"] : null,
        rateH != null ? [b.charging ? "Charge rate" : "Drain rate", rateH.toFixed(1) + " %/h"] : null,
        rateH != null && b.charging ? ["20% → 80% at this rate", hm(Math.round((60 / rateH) * 60))] : null,
        rateH != null && !b.charging ? ["Empty in (est.)", hm(Math.round((b.percent / rateH) * 60))] : null,
        b.charging && designWh ? ["To full (est.)", (((100 - b.percent) / 100) * designWh).toFixed(1) + " Wh"] : null,
        b.temp_c != null ? ["Battery temperature", tmp(b.temp_c)] : packT ? ["Battery temperature", tmp(packT.c)] : null,
      ]);
      hide(short, !deficit); if (deficit) set(short, `Charger rated ${deficit[0]} W, Mac drawing ${deficit[1].toFixed(0)} W, so the battery is draining.`);
      const life = !!c && c.used_pct != null;
      if (life) lifeFill.style.width = Math.max(0, Math.min(100, c.used_pct)) + "%";
      kvs(healthRows, [
        b.health != null ? ["Health", pct(b.health)] : null,
        b.health != null ? ["Condition", b.health >= 80 ? "Normal" : "Service recommended"] : null,
        c && c.actual_cycles ? ["Cycles", `${c.actual_cycles} used of ${Number(c.design_cycles).toLocaleString()}${estCyc}`]
          : b.cycles != null ? ["Cycles", b.cycles + (b.design_cycles ? " of " + b.design_cycles : "")] : null,
        c && c.used_pct != null ? ["Rated life used", `${c.used_pct.toFixed(1)}%${estCyc}`] : null,
        c && c.design_cycles && c.actual_cycles ? ["Cycles left", `${Math.max(0, c.design_cycles - c.actual_cycles)} of ${Number(c.design_cycles).toLocaleString()}${estCyc}`] : null,
        b.design_mah ? ["Design capacity", b.design_mah.toLocaleString() + " mAh"] : null,
        b.design_mv ? ["Rated voltage", (b.design_mv / 1000).toFixed(1) + " V"] : null,
        c && c.design_voltage_v ? ["Voltage used", `${c.design_voltage_v.toFixed(1)} V (${c.voltage_source === "pack" ? "from the battery" : "nominal"})`] : null,
      ], ...(life ? [lifeBar] : []));
      healthNote.textContent = b.health != null
        ? "Health is what the battery holds now against what it was built for. " + (portable() ? "" : "Apple calls 80% or more normal. macOS smooths its own Maximum Capacity, so that can read higher. ") + "The bar shows the charge cycles used of those it is rated for."
        : "This battery does not report a capacity, so health cannot be read here.";

      kvs(saveRows, [
        measured ? ["Saved on AC (est.)", band(c.saved_low, c.saved_high) + " cycles"] : null,
        measured ? ["Wear avoided", band(c.avoided_low, c.avoided_high) + " cycles"] : null,
        c && !measured ? ["Cycles avoided", "not measured on this platform"] : null,
        c ? ["Calendar wear", band(c.calendar_low, c.calendar_high) + " cycles at high charge"] : null,
        measured ? ["Today (est.)", `${cyc(c.today_saved)} cycles`] : null,
        measured ? ["At this rate", `≈${cyc(c.per_30d, 0)} net cycles saved per 30 days`] : null,
      ]);
      saveNote.textContent = c
        ? "Estimated from this Mac's counters since " + niceDay(c.since) + ". The band is the spread the model supports, and the figure is net: sitting at a high charge costs calendar wear, so a negative saving is a real result, not a bug."
        : "No history yet: these need a few hours of samples on this Mac.";

      kvs(acRows, [
        c ? ["On AC", `${c.ac_hours.toFixed(1)} h`] : null,
        // The let-it-drain nudge (#279): advice only, and only once the pack has sat near full for days.
        c ? ["Daily average on AC", `${c.ac_hours_per_day.toFixed(1)} h`] : null,
        c ? ["Average AC power", `${c.avg_ac_w.toFixed(1)} W`] : null,
        c ? ["Energy on AC", `${c.energy_wh.toFixed(1)} Wh`] : null,
        c ? ["Tracked", `${Math.round(c.tracked_days)} days, since ${niceDay(c.since)}`] : null,
        c ? ["Samples", `${Number(c.samples).toLocaleString()} (${c.reset_gaps} counter reset${c.reset_gaps === 1 ? "" : "s"})`] : null,
      ]);
      acNote.textContent = c
        ? "Measured while Top Frame was running, so time with the app closed is not counted. The average uses only days with samples."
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
    const energy = group("Battery use by app", energyRows, energyMsg, energyNote);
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
      energyNote.textContent = plainText((r.estimate_note
        ? r.estimate_note[0].toUpperCase() + r.estimate_note.slice(1) + ". Taken while the dashboard is open or the Mac is on battery, so a game or video encoder can rank too low."
        : "Estimated from each app's CPU share, while the dashboard is open or the Mac is on battery. GPU and disk work is not counted, so a game or video encoder can rank too low.")
        + (r.gpu_pct != null && r.gpu_pct >= 40 ? ` GPU was at ${Math.round(r.gpu_pct)}% — GPU work is not attributed to apps, so a GPU-heavy app may sit lower than it deserves.` : ""));
    };
    const energyTimer = setInterval(async () => {
      if (!energy.isConnected) return clearInterval(energyTimer);
      drawEnergy(await call("energy"));
    }, 5000);
    call("energy").then(drawEnergy);
    // What you can change comes right after the charge; the long tables are one line each until opened.
    return [charge, limit, adviceGroup, smart, health, energy,
      fold(trend, false, "How much it held, day by day"),
      fold(savings, false, "Charge cycles spared by staying on the adapter"),
      fold(ac, false, "Hours, power and energy on the adapter"),
      fold(calibration, Number(S.alerts?.battery_calibration_days) > 0, "One full cycle now and then keeps the percentage accurate")];
  }

  // System history and Plugins used to be dashboard tabs; they live here now.
  function recordingGroup() {
    const used = el("div", "sub", "Reading disk use…");
    const keepDays = Math.min(30, Math.max(1, Number(S.dvr_keep_days) || 2));
    call("dvr_usage").then((n) => { used.textContent = ok(n) ? `Recordings are using ${size(n)} on disk.` : ""; });
    const sw = (key) => { const c = onoff(S, key); c.addEventListener("change", noHistory); return c; };
    return group("Recording",
      row("Record local system history", "Stores a sample every 10 seconds on this Mac", sw("dvr_enabled")),
      row("Timeline replay", `Look back at any moment of the last ${keepDays} day${keepDays === 1 ? "" : "s"} on the dashboard`, sw("timeline_enabled")),
      row("Keep recordings for", "Days, today included. Older recordings are deleted once a day", amount(S, "dvr_keep_days", 1, 30, "days")), used,
      row("Track agent sessions", "When AI coding agents ran, with the CPU and GPU peaks. Stays on this Mac", onoff(S, "agent_history")),
      row("Memory leak window", "Tells you when an app's memory only grows for this many hours. 0 = off, at most 24", amount(S, "leak_hours", 0, 24, "h")));
  }
  function dvrGroups() {
    const host = el("div", "dvr-host");
    buildDvr(host); loadDvr(true);
    return [recordingGroup(), host];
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
    const iconOf = (e) => (hasOwn(ICON, e.icon) ? e.icon : "plug");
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
      if (window.TopFramePlugins && tools.plugin) { tools.plugin.loaded = false; loadPlugins(); }
      msg.className = "msg"; msg.textContent = `${r.name || nameOf(entry)} ${r.enabled ? "installed again. It is still on." : "installed, switched off. Enable it under Your plugins, above."}`;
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
      side.append(el("small", "sub", installed.has(entry.id) ? "Installed · enable it under Your plugins, or remove it here." : "Copies it to this Mac. Nothing runs until you enable it."));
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
    const head = el("div", "set col"); head.append(search);
    return group("Plugin store", head, rows, msg,
      note("Every plugin here is verified by Top Frame and runs in a sandbox. Click one to see what it does and what it asks for. The stars say how little it needs setting up."));
  }

  function pluginGroups() {
    // What you have, then the store, then the rest.
    const host = el("div", "dvr-host"), rest = el("div", "dvr-host");
    tools.pluginRest = rest; buildPlugins(host); loadPlugins();
    return [host, pluginStoreGroup(), rest];
  }

  async function buildSettings() {
    document.body.classList.add("solid", "settings-body");
    S = await call("settings_get");
    if (!ok(S)) { root.textContent = "Could not load settings: " + errText(S); return; }
    seen = clone(S);
    applyInstalledTheme(S.theme_install);
    S.clocks = S.clocks || []; S.widgets = S.widgets || {}; S.mode_auto = S.mode_auto || { meeting: false, battery: false, thermal: false }; S.layouts = S.layouts || { folders: [], snapshots: {}, internal: "", external: "" };
    S.weather = S.weather || { location: "", unit: "C", refresh_min: 15, air_quality: false, air_refresh_min: 30 };
    S.timemachine = S.timemachine || { stale_hours: 24 };
    S.data_plan = S.data_plan || { gb: 0, reset_day: 1, only_metered: false };
    S.battery = S.battery || { power_log: false, eol_pct: 80, graph_minutes: 720 };
    S.countdowns = Array.isArray(S.countdowns) ? S.countdowns : []; S.bar_icons = S.bar_icons || {}; S.bar_priority = Array.isArray(S.bar_priority) ? S.bar_priority : [];
    S.insights = S.insights || { enabled: false, disk_forecast: true, smart: true, thermal_history: true, memory_leaks: true, crash_digest: true, ports: true, forecast_days: 30, crash_days: 7, leak_floor_mb: 200 };
    base = clone(S);
    addEventListener("focus", pull);
    const [defs, auto, hide, dash, hotkeys, appsR] = await Promise.all([call("settings_defaults"), call("autostart_get"), call("hide_status"), call("dash"), call("hotkeys_default"), call("running_apps_light")]);
    DEFAULTS = ok(defs) ? defs : null;
    const apps = ok(hide) && hide.supported && ok(appsR) ? appsR : null;
    ctxData = { auto, hide, apps, running: ok(appsR) ? appsR : null, hotkeys: ok(hotkeys) ? hotkeys : [], version: ok(dash) ? dash.version : "", badNote: ok(dash) && dash.settings_bad ? dash.settings_bad : null, helper: ok(dash) ? dash.power_helper : null, platform: ok(dash) ? dash.platform : null };
    // Focus theme rule applies here too: the whole window follows the same rule as the dashboard.
    lastDash = ok(dash) ? dash : null;
    applyTheme();
    setInterval(async () => {
      if (pref("focus-theme", "")) { const d = await call("dash"); if (ok(d)) lastDash = d; }
      applyTheme();
    }, 20000);
    // Windows and Linux: sections and rows that need macOS are left out.
    document.documentElement.classList.toggle("portable", ctxData.platform?.native === false);
    document.documentElement.classList.toggle("app-traffic", ctxData.platform?.app_traffic === true);
    ctxData.hotkeys = usableKeys(ctxData.hotkeys);
    const sections = SECTIONS.filter(([id]) => !portable() || !["hide", "lid", "schedule", "plugins", "powerbank"].includes(id));

    const shell = tpl(`<div class="shell"><button class="btn skip">Skip to the settings</button><nav class="side" aria-label="Settings sections"><div class="brand">${brandLogo}<div><b>Top Frame</b><span data-r="ver"></span></div></div><div data-r="nav" style="display:contents"></div></nav><div class="content" role="main" data-r="content"></div></div>`);
    const r = refs(shell); set(r.ver, ctxData.version ? "Version " + ctxData.version : "");
    // The sidebar is some twenty Tab stops: the first one jumps past it, to the heading of the section that is open.
    $(".skip", shell).addEventListener("click", () => { const h = $("h1", r.content); h.tabIndex = -1; h.focus(); });
    // The wash shows which section is open; aria-current says it. While a search is on, no section is.
    const mark = (id) => $$(".nav", shell).forEach((n) => { const on = n.dataset.id === id; n.classList.toggle("on", on); if (on) n.setAttribute("aria-current", "page"); else n.removeAttribute("aria-current"); });
    let cur = "";
    const show = (id) => {
      stopRecording?.(); // WebKit does not focus a clicked button, so leaving the section may bring no blur
      syncUnits();
      clearTimeout(search.t); // a search still waiting for the typing to stop must not redraw the section picked since
      const [, title, , lead] = id === "welcome" ? WELCOME : SECTIONS.find((s) => s[0] === id), old = r.content;
      const groups = BUILDERS[id]();
      // Another section is another page, so the one you leave can fade over it. A setting changed in place redraws its own.
      if (cur && id !== cur) { r.content = el("div", old.className); r.content.setAttribute("role", "main"); old.removeAttribute("role"); old.before(r.content); dissolve(old, () => old.remove()); }
      cur = id;
      mark(id);
      r.content.classList.remove("q");
      const heading = wrapEl("settings-heading", el("h1", "", title), btn("Reset section", () => resetSection(id, () => show(id)), "mini"));
      if (!SECTION_FIELDS[id]?.length && !sectionPrefKeys[id]) $(".btn", heading)?.remove(); // nothing to reset
      r.content.replaceChildren(heading, el("p", "lead", lead), ...groups);
      const changed = !!$$(".modified", r.content).length;
      const nav = $(`.nav[data-id=${id}]`, shell); if (nav) { nav.classList.toggle("changed", changed); nav.title = changed ? "Has settings changed from defaults" : plainText(title); }
      r.content.scrollTop = 0;
      if (id !== "welcome") try { sessionStorage.setItem("bw-section", id); } catch (_) { /* private mode */ }
    };
    sections.forEach(([id, title, ico]) => {
      if (NAV_GROUP[id]) r.nav.append(el("div", NAV_ADV.has(id) ? "nav-h adv" : "nav-h", NAV_GROUP[id]));
      if (id === "thanks") r.nav.append(el("hr", "nav-sep"));
      const n = tpl(`<button class="nav" data-id="${id}"><div class="ib">${icon(ico)}</div><span></span></button>`); $("span", n).textContent = plainText(title); n.addEventListener("click", () => { find.value = ""; index = null; show(id); applyAdv(); }); if (NAV_ADV.has(id)) n.classList.add("adv"); r.nav.append(n);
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
    const openFromSearch = (id) => { find.value = ""; index = null; show(id); applyAdv(); };
    const search = () => {
      const q = find.value.trim();
      if (!q) { index = null; show(cur); applyAdv(); return; }
      mark("");
      if (!index) index = sections.map(([id, title]) => [id, title, id === "dvr" ? [recordingGroup()] : LIVE_SECTIONS.has(id) ? null : BUILDERS[id]()]);
      // Sections about the query first, then those with a setting named like it, then the ones that only mention it.
      const matches = (hit, topics) => index.map(([id, title, built]) => {
        const about = topics && topicHit(topics, id, title);
        let named = false;
        const groups = (built || []).filter((g) => {
          const head = $("h2", g), whole = !!head && hit(head.textContent);
          let any = whole;
          $$(".set", g).forEach((rw) => {
            const m = !(portable() && rw.closest("[data-mac]")) && !(!appTraffic() && rw.closest("[data-traffic]")) && (whole || hit((head ? head.textContent + " " : "") + spacedText(rw)));
            rw.hidden = !m; any = any || m;
            if (m && hit($(".t > span", rw)?.textContent || "")) named = true;
          });
          return any;
        });
        return about || groups.length ? { id, title, about, groups, rank: about ? 0 : named ? 1 : 2 } : null;
      }).filter(Boolean).sort((x, y) => x.rank - y.rank);
      const words = queryWords(q), raw = q.toLowerCase();
      let hits = words.length ? matches((t) => wordsHit(words, t), words) : [];
      if (!hits.length) hits = matches((t) => t.toLowerCase().includes(raw)); // the middle of a word, or a symbol
      const parts = [el("h1", "", "Search"), el("p", "lead", "Settings matching “" + q + "”")];
      hits.forEach(({ id, title, about, groups }) => {
        const h = el("button", "search-sec", title + " ›"); h.addEventListener("click", () => openFromSearch(id));
        parts.push(h);
        if (about) parts.push(el("p", "search-lead", SECTIONS.find((x) => x[0] === id)[3]));
        parts.push(...groups);
      });
      announce(hits.length ? `${hits.length} ${hits.length === 1 ? "section matches" : "sections match"}` : "Nothing matches");
      if (!hits.length) {
        const none = el("div", "empty"), tips = el("div", "pill");
        tips.append(...["Launch at login", "Dark mode", "Prevent sleep", "Notifications"].map((t) => btn(t, () => { find.value = t; search(); find.focus(); }, "mini")));
        none.append(el("b", "", "Nothing matches"), el("div", "", "Try fewer words, or one of these:"), tips);
        parts.push(none);
      }
      r.content.classList.add("adv-on", "q");
      r.content.replaceChildren(...parts); r.content.scrollTop = 0;
    };
    find.addEventListener("input", () => { clearTimeout(search.t); search.t = setTimeout(search, 120); });
    redrawSettings = () => {
      const c = r.content, y = c.scrollTop, h = c.scrollHeight, hold = el("div");
      if (find.value.trim()) { index = null; search(); } else show(cur);
      // The page stays where it is: lists that load on their own are back a moment later, and until then the height is held.
      hold.style.height = Math.max(0, h - c.scrollHeight) + "px"; c.append(hold);
      c.style.overflowAnchor = "none"; c.scrollTop = y;
      setTimeout(() => { hold.remove(); c.style.overflowAnchor = ""; }, 500);
    };
    document.addEventListener("keydown", (e) => { if (cmdKey(e) && e.key.toLowerCase() === "f") { e.preventDefault(); find.focus(); find.select(); } });
    const saved = el("div", "saved"); saved.id = "saved"; saved.setAttribute("role", "status"); saved.setAttribute("aria-live", "polite");
    saveStatus.setAttribute("role", "alert");
    // Without these two, every toast() in this window went nowhere.
    const toasts = [["toast", "status"], ["toast-alert", "alert"]].map(([id, role]) => { const n = el("div", "toast"); n.id = id; n.setAttribute("role", role); return n; });
    root.replaceChildren(shell, saved, saveStatus, ...toasts);
    openSection = (id) => { show(id); applyAdv(); };
    let start = "general"; try { start = window.__WELCOME ? "welcome" : window.__FOCUS || sessionStorage.getItem("bw-section") || "general"; } catch (_) { /* ignore */ }
    const page = (id) => (id === "welcome" || sections.some((s) => s[0] === id) ? id : id === "backup" ? "about" : "general");
    show(page(start));
    // Started ahead of the click: it says which section, and then the window shows.
    window.__reopen = (id) => { if (id) openSection(page(id)); showWindow(); };
  }

  // ------------------------------------------------------------ boot
  // World clocks live in the settings, which another window can change: re-read them every 5 s, and keep
  // the last good list when a read fails instead of blanking the card (#109, #122).
  let clocksCache = null, clocksAt = 0, clocksLast = [], pendingFocus = null;
  let pluginsOv = false, pluginsTools = false; // Settings › Plugins switches, read from settings_get each tick
  // The window stays hidden until its page is built (no white flash). WebKit runs no animation frames and
  // paints nothing in a hidden window, so there is no frame to wait for: once the layout is ready, it shows.
  const showWindow = () => { void root.offsetHeight; native("popover_ready"); };
  const shown = () => {
    if (shown.done) return; shown.done = true;
    showWindow();
    // The Network tab's rows are built after the first paint, not on its first click. quiet: no request is sent.
    setTimeout(() => { if (lastDash && tab !== "net") renderNet(lastDash, true); }, 400);
  };
  let renderFrame = 0, pendingDash = null;
  // The 1 s tick waits for a dissolve to finish and for a pause in scrolling, so its layout and paint never
  // take the time a scroll frame needs. Steady scrolling holds it for 1.5 s at most.
  let scrolledAt = -1e9;
  addEventListener("scroll", () => (scrolledAt = performance.now()), { capture: true, passive: true });
  const scheduleRender = (d) => {
    pendingDash = d; if (renderFrame) return;
    const asked = performance.now();
    const go = () => {
      const now = performance.now();
      if ((endFade || now - scrolledAt < 120) && now - asked < 1500) { setTimeout(go, 50); return; }
      renderFrame = 0;
      const next = pendingDash; pendingDash = null; if (next) render(next);
    };
    renderFrame = requestAnimationFrame(go);
  };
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
    // Before the window shows, fill the page right away: a hidden window runs no animation frames, so a
    // scheduled render would only land after the window was on screen, and the content would jump in.
    if (shown.done) scheduleRender(d); else { pendingDash = null; render(d); }
    shown();
  }
  // A dashboard kept ready after closing comes back: fresh data first, then the window shows.
  window.__reopen = async (f) => {
    [...sheets].reverse().forEach((close) => close(false)); // a sheet left open when it was closed
    Object.assign(peaks, { since: Date.now(), cpu: 0, mem: 0, down: 0, up: 0, temp: 0 });
    window.__hidden = false; shown.done = false; clocksCache = null; // world clocks may have changed meanwhile
    if (f) { focusModule.done = true; pendingFocus = f; } // applied after the fresh render, not under the old one (#121)
    await tickOnce(); // straight away, even if an older tick is still waiting for its answer
    tools.loadApps?.(); // the menu bar app list may have changed while the dashboard was away
  };
  console.assert((() => {
    const base = { snap: { cpu: 10, mem_used: 1, mem_total: 8, disk_used: 10, disk_total: 100, mem_pressure: 1, uptime: 60, bluetooth: [] }, ping: { targets: [] } };
    const fine = healthCheck(base), hot = healthCheck({ ...base, snap: { ...base.snap, cpu: 95, disk_used: 97 } });
    return fine.score === 100 && !fine.items.length && hot.items.length === 2 && hot.items[0].lv === "bad" && hot.score === 50;
  })(), "healthCheck");
  applyTheme(); applyMotion();
  if (VIEW === "settings") {
    // The settings window also stays hidden until its section is built (no blank window, nothing jumps in).
    buildSettings().finally(showWindow);
  }
  else { buildPopover(); tick(); setInterval(tick, 1000); }
})();
