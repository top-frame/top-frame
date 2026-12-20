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
  const wrapEl = (cls, ...kids) => { const d = el("div", cls); d.append(...kids); return d; };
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
    { id: "blueprint", name: "Blueprint", scheme: "dark", c: ["#102a43", "#1e4b73", "#53b1fd", "#8bd450", "#c792ea", "#ff9e64"] }];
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
  let themeKey = "";
  /** Applies the theme prefs; cheap when nothing changed, so every tick can call it (the settings window may change them). */
  function applyTheme() {
    // A theme can disappear between versions (or a custom id can be mistyped). Fall back to System
    // instead of leaving the gallery with no selection and the palette with no checkmark.
    let id = pref("theme", "system");
    if (!THEMES.some((t) => t.id === id)) { id = "system"; setPref("theme", id); }
    syncLights(pref("lights", "") === "on");
    const mode = pref("appearance", "auto"), acc = pref("accent", ""), zoom = pref("textsize", "100"), dense = pref("density", "") === "compact", custom = pref("customtheme", "");
    const key = [id, mode, acc, zoom, dense, custom].join("|");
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
  function applyMotion() { document.documentElement.dataset.motion = pref("animation", "snappy"); }
  // Another window changed a preference: apply it here too, now (#120).
  addEventListener("storage", (e) => {
    if (!e.key || /^bw-(theme|appearance|accent|textsize|density|customtheme|lights)$/.test(e.key)) applyTheme();
    if (!e.key || e.key === "bw-animation") applyMotion();
    if (!e.key || /^bw-(view|cards|tiles|tile-order|tilesize|units|temp|sensors)$/.test(e.key)) { syncUnits(); sensorsOpen = pref("sensors", "grouped") === "all"; if (typeof lastDash !== "undefined" && lastDash) scheduleRender(lastDash); }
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
    gift: '<rect x="3" y="8.5" width="18" height="12.5" rx="2"/><path d="M2.5 8.5h19v3.6h-19zM12 8.5v12.5M12 8.5S10.7 3.5 8.2 3.5a2.3 2.3 0 0 0 0 5M12 8.5s1.3-5 3.8-5a2.3 2.3 0 0 1 0 5"/>',
  };
  const sprite = document.createElementNS(NS, "svg"); sprite.setAttribute("class", "icon-sprite"); sprite.setAttribute("aria-hidden", "true");
  sprite.innerHTML = `<defs>${Object.entries(ICON).map(([name, paths]) => `<symbol id="tf-icon-${name}" viewBox="0 0 24 24">${paths}</symbol>`).join("")}</defs>`; document.body.prepend(sprite);
  const icon = (name) => `<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><use href="#tf-icon-${name}"></use></svg>`;
  const badge = (name, a, b) => `<div class="ib" style="--a:var(${a});--b:var(${b})">${icon(name)}</div>`;

  // ------------------------------------------------------------ small components
  let gid = 0;
  function ringEl(a, b) {
    const id = "rg" + ++gid, C = 2 * Math.PI * 38;
    const e = tpl(`<div class="ring"><svg viewBox="0 0 92 92"><defs><linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="var(${a})"/><stop offset="1" stop-color="var(${b})"/></linearGradient></defs><circle class="trk" cx="46" cy="46" r="38"/><circle class="prg" cx="46" cy="46" r="38" stroke="url(#${id})" stroke-dasharray="${C}" stroke-dashoffset="${C}" transform="rotate(-90 46 46)"/></svg><div class="mid"><b data-r="v"></b><small data-r="s"></small></div></div>`);
    const r = refs(e), prg = $(".prg", e);
    e.set = (frac, big, unit, small) => {
      css(prg, "strokeDashoffset", C * (1 - Math.min(1, Math.max(0, frac || 0))));
      bigUnit(r.v, big, unit);
      set(r.s, small || "");
    };
    return e;
  }
  /** Activity rings: CPU, memory, disk and battery (or GPU) as concentric rings, like Apple Watch. */
  const RINGS = [
    ["cpu", "CPU", "--cpu-a", "--cpu-b", (s) => s.cpu],
    ["mem", "Memory", "--mem-a", "--mem-b", (s) => (100 * s.mem_used) / Math.max(1, s.mem_total)],
    ["disk", "Disk", "--disk-a", "--disk-b", (s) => (100 * s.disk_used) / Math.max(1, s.disk_total)],
    ["batt", "Battery", "--batt-a", "--batt-b", (s) => (s.battery ? s.battery.percent : s.gpu)],
  ];
  function ringsCard() {
    const R = [52, 40, 28, 16], C = R.map((r) => 2 * Math.PI * r);
    const defs = RINGS.map(([k, , a, b]) => `<linearGradient id="ar-${k}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="var(${b})"/><stop offset="1" stop-color="var(${a})"/></linearGradient>`).join("");
    const arcs = RINGS.map(([k, , a], i) => `<circle class="art" cx="60" cy="60" r="${R[i]}" style="stroke:var(${a})"/><circle class="arp" data-k="${k}" cx="60" cy="60" r="${R[i]}" style="--C:${C[i].toFixed(1)}" stroke="url(#ar-${k})" stroke-dasharray="${C[i].toFixed(1)}" stroke-dashoffset="${C[i].toFixed(1)}" transform="rotate(-90 60 60)"/>`).join("");
    const rows = RINGS.map(([k, label, a]) => `<div class="arow" style="--c:var(${a})"><i></i><span data-l="${k}">${label}</span><b data-v="${k}">—</b></div>`).join("");
    const c = nameCard(tpl(`<section class="card rings-card"><div class="ch">${badge("activity", "--ping-a", "--ping-b")}<div class="ct">At a glance</div><div class="grow"></div><span class="chip" data-r="verdict">—</span></div>
      <div class="rings"><svg viewBox="0 0 120 120"><defs>${defs}</defs>${arcs}</svg><div class="alist">${rows}</div></div></section>`));
    const r = refs(c);
    const arcEls = RINGS.map(([k]) => $(`.arp[data-k=${k}]`, c));
    const valEls = RINGS.map(([k]) => $(`[data-v=${k}]`, c));
    const battLbl = $("[data-l=batt]", c);
    // Pointing at a ring or its row lights up the pair and dims the rest.
    const rowEls = $$(".arow", c);
    const light = (i) => { c.classList.toggle("hl-on", i >= 0); arcEls.forEach((a, k) => a.classList.toggle("hl", k === i)); rowEls.forEach((w, k) => w.classList.toggle("hl", k === i)); };
    [...arcEls, ...rowEls].forEach((n, k) => { n.addEventListener("pointerenter", () => light(k % RINGS.length)); n.addEventListener("pointerleave", () => light(-1)); });
    c.update = (d) => {
      const s = d.snap, busy = [];
      RINGS.forEach(([k, label, , , f], i) => {
        const v = f(s), has = v != null, frac = has ? Math.min(1, Math.max(0, v / 100)) : 0;
        css(arcEls[i], "strokeDashoffset", (C[i] * (1 - frac)).toFixed(1));
        if (k === "batt") set(battLbl, s.battery ? "Battery" : "GPU");
        roll(valEls[i], has ? pct(v) : "—");
        if (has && k !== "batt" && v >= 90) busy.push(label + " high");
      });
      if (s.battery && !s.battery.on_ac && !s.battery.charging && s.battery.percent <= (d.battery_low_pct ?? 20)) busy.push("Battery low");
      if (memLevel(s.mem_pressure) === "bad") busy.push("Memory critical");
      const t = d.paused ? ["Paused", "warn"] : busy.length ? [busy.join(" · "), "bad"] : memLevel(s.mem_pressure) === "warn" ? ["Memory tight", "warn"] : ["All good", ""];
      set(r.verdict, t[0]); r.verdict.className = "chip " + t[1];
    };
    return c;
  }
  const xCache = new Map();
  /** The x coordinates of an n-sample sparkline as strings, formatted once per length. */
  const xStrings = (n, W) => { if (!xCache.has(n)) xCache.set(n, Array.from({ length: n }, (_, i) => (W - (n - 1 - i) * (W / (HIST - 1))).toFixed(1))); return xCache.get(n); };
  function sparkEl(color) {
    const id = "sg" + ++gid;
    const w = el("div", "sparkwrap"); w.style.setProperty("--c", color);
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("class", "spark"); svg.setAttribute("viewBox", "0 0 180 40"); svg.setAttribute("preserveAspectRatio", "none");
    svg.innerHTML = `<defs><linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="currentColor" stop-opacity=".34"/><stop offset="1" stop-color="currentColor" stop-opacity="0"/></linearGradient></defs><path class="area" fill="url(#${id})"/><path class="line"/><path class="marks"/>`;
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
      const r = w.getBoundingClientRect(), x = (e.clientX - r.left) / Math.max(1, r.width);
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
  const card = (title, ico, a, b, right) => {
    const c = tpl(`<section class="card" style="--a:var(${a});--b:var(${b});--c:var(${a})"><div class="ch">${badge(ico, a, b)}<div class="ct"></div><div class="grow"></div><div class="cv" data-r="cv"></div></div></section>`);
    $(".ct", c).textContent = title; nameCard(c); const r = refs(c); if (right != null) r.cv.textContent = right; c.cv = r.cv;
    // Cards that only exist on macOS: hidden on a portable build (see `.portable [data-mac]`).
    if (["Charge limit", "Lid action", "Mac", "Now playing", "Starts at login"].includes(title)) c.dataset.mac = "1";
    return c;
  };
  /** A card that starts hidden with one empty div as its body (filled by swap()). */
  const bodyCard = (...a) => { const c = card(...a); c.hidden = true; c.body = el("div"); c.append(c.body); return c; };
  const bar = (frac, a, b) => { const x = el("div", "bar"), i = el("i"); i.style.width = Math.min(100, Math.max(0, frac * 100)) + "%"; if (a) i.style.setProperty("--a", `var(${a})`); if (b) i.style.setProperty("--b", `var(${b})`); x.append(i); return x; };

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
  const CARDS = [["rings", "Activity rings"], ["cpu", "CPU"], ["mem", "Memory"], ["net", "Network"], ["wifi", "Wi-Fi"], ["disk", "Disk"], ["batt", "Battery"], ["gpu", "GPU"], ["temp", "Sensors"], ["power", "Power & fans"], ["bt", "Bluetooth"], ["clock", "Clocks"], ["vpn", "VPN"]];

  // ------------------------------------------------------------ popover
  let tab = "ov", procTimer = null, netInit = false, lastDash = null, smart = null, sensorsOpen = pref("sensors", "grouped") === "all", procsMoreBuilt = false;
  const tools = {}, ov = {};
  const TABS = ["ov", "net", "proc", "tools"];
  const volEls = new Map();

  const brandLogo = `<picture class="brand-logo"><source media="(prefers-color-scheme: dark)" srcset="logo-dark.png"><img src="logo.png" alt=""></picture>`;

  function buildPopover() {
    document.body.classList.remove("solid");
    document.documentElement.dataset.m = window.__MATERIAL || ""; // native backdrop: glass | frosted | solid
    root.innerHTML = `<div class="app">
      <header class="hd">${brandLogo}<div class="ttl"><b>Top Frame</b><span id="sub">Starting…</span></div><button class="status off" id="status" title="Network details (2)"><i></i><span id="status-txt">…</span></button><button class="pinb" id="b-pin" title="Keep the dashboard open (⌘P)" aria-label="Keep the dashboard open" aria-pressed="false">${icon("pin")}</button><button class="pinb" id="b-cmd" title="Commands (⌘K)" aria-label="Commands">${icon("search")}</button></header>
      <nav class="seg" id="tabs" role="tablist" aria-label="Dashboard"><i class="thumb" aria-hidden="true"></i>
        <button id="tab-ov" role="tab" data-t="ov" class="on" aria-controls="p-ov" aria-selected="true" tabindex="0">${icon("gauge")}Overview</button>
        <button id="tab-net" role="tab" data-t="net" aria-controls="p-net" aria-selected="false" tabindex="-1">${icon("globe")}Network</button>
        <button id="tab-proc" role="tab" data-t="proc" aria-controls="p-proc" aria-selected="false" tabindex="-1">${icon("list")}Processes</button>
        <button id="tab-tools" role="tab" data-t="tools" aria-controls="p-tools" aria-selected="false" tabindex="-1">${icon("sliders")}Tools</button></nav>
      <main><section id="p-ov" role="tabpanel" aria-labelledby="tab-ov" class="pane on"></section><section id="p-net" role="tabpanel" aria-labelledby="tab-net" class="pane"></section><section id="p-proc" role="tabpanel" aria-labelledby="tab-proc" class="pane"></section><section id="p-tools" role="tabpanel" aria-labelledby="tab-tools" class="pane"></section></main>
      <footer class="ft"><button class="btn" id="b-set">${icon("gear")}Settings</button><button class="btn" id="b-pause"></button><span class="sp"></span><button class="btn" id="b-quit">${icon("power")}Quit</button></footer><div class="toast" id="toast" role="status" aria-live="polite"></div><div class="toast" id="toast-alert" role="alert"></div></div>`;
    $("#tabs").style.setProperty("--tabs", TABS.length);
    $$("#tabs button").forEach((b) => b.addEventListener("click", () => selectTab(b.dataset.t)));
    $("#b-set").addEventListener("click", () => call("open_settings"));
    $("#status").addEventListener("click", () => selectTab("net"));
    // Pinned: stays open when you click elsewhere (it still closes with Esc or ⌘W).
    const pin = (on) => { const b = $("#b-pin"); b.classList.toggle("on", on); b.setAttribute("aria-pressed", on); try { window.__TAURI__.core.invoke("set_pinned", { on }).catch(() => {}); } catch (_) { /* mock */ } };
    $("#b-pin").addEventListener("click", () => pin(!$("#b-pin").classList.contains("on")));
    $("#b-quit").addEventListener("click", () => call("quit"));
    $("#b-cmd").addEventListener("click", (e) => palette(e.currentTarget)); // Safari does not focus a clicked button
    $$(".pane").forEach((p) => p.addEventListener("scroll", () => { if (p.classList.contains("on")) syncChrome(p); }, { passive: true }));
    $("#b-pause").addEventListener("click", async () => { const s = await call("settings_get"); if (!ok(s)) return toast(errText(s), true); const r = await call("settings_set", { settings: { ...s, paused: !s.paused } }); if (!ok(r)) toast(errText(r)); });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" || (e.metaKey && e.key.toLowerCase() === "w")) closeWindow();
      if (document.querySelector('[aria-modal="true"]')) return; // an open dialog or sheet owns the keys
      if ((e.metaKey && e.key >= "1" && e.key <= "4") || (!e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey && /^[1-4]$/.test(e.key) && !/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || ""))) { e.preventDefault(); selectTab(TABS[+e.key - 1]); }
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
      if (e.key === "?" && !/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement || {}).tagName || "")) { e.preventDefault(); cheats(); }
      // Roving tab stop: arrows, Home and End move focus (and selection) between the tabs.
      const onTab = document.activeElement && document.activeElement.closest("#tabs button[data-t]");
      if (onTab && ["ArrowRight", "ArrowLeft", "Home", "End"].includes(e.key)) {
        e.preventDefault();
        const at = TABS.indexOf(onTab.dataset.t);
        const i = e.key === "Home" ? 0 : e.key === "End" ? TABS.length - 1 : (at + (e.key === "ArrowRight" ? 1 : TABS.length - 1)) % TABS.length;
        selectTab(TABS[i]); $(`#tabs button[data-t=${TABS[i]}]`).focus();
      }
    });
    buildOverview(); buildNetwork(); buildTools(); buildMode(); buildAgentAudit();
    selectTab(window.__TAB && TABS.includes(window.__TAB) ? window.__TAB : "ov", true);
  }

  // ------------------------------------------------------------ command palette (⌘K)
  /** [icon, colour, label, hint, action]: everything the dashboard can do, one search away. */
  const COMMANDS = (keys = {}) => {
    const kb = (id) => (keys[id] ? accelText(keys[id]) : "");
    const d = lastDash || {}, did = (t) => (r) => toast(r && r.__error ? r.__error : t); // unit commands answer null on success
    const sec = (id, label, ico, c) => [ico, c, "Settings › " + label, "", () => call("open_settings", { section: id })];
    return [
      ["gauge", "--cpu-a", "Overview", "⌘1", () => selectTab("ov"), "cpu memory battery bluetooth sensors fans gpu disk"],
      ["gear", "--misc-a", "Settings", "⌘,", () => call("open_settings"), "preferences options"],
      ["globe", "--net-a", "Network", "⌘2", () => selectTab("net")],
      ["list", "--mem-a", "Processes", "⌘3", () => selectTab("proc")],
      ["sliders", "--disk-a", "Tools", "⌘4", () => selectTab("tools")],
      sec("dvr", "System history", "activity", "--net-a"),
      sec("plugins", "Plugins", "plug", "--misc-a"),
      [d.paused ? "play" : "pause", "--misc-a", d.paused ? "Resume monitoring" : "Pause monitoring", kb("pause"), () => $("#b-pause").click()],
      ["power", "--temp-b", d.awake ? "Stop keeping awake" : "Keep the Mac awake", kb("awake"), async () => did(d.awake ? "Sleep allowed" : "Staying awake")(await call("awake_set", { on: !d.awake }))],
      ["clock", "--temp-a", "Timer: 5 minutes", "", async () => did("Timer started")(await call("timer_start", { secs: 300 }))],
      ["clock", "--temp-a", "Timer: 25 minutes (focus)", "", async () => did("Timer started")(await call("timer_start", { secs: 1500 }))],
      ...(d.timer ? [["clock", "--temp-a", "Stop the timer", "", async () => did("Timer stopped")(await call("timer_stop"))]] : []),
      ["eyeoff", "--gpu-b", "Hide menu bar icons", kb("toggle"), async () => did("Icons hidden")(await call("hide_mode", { mode: "hidden" }))],
      ["eyeoff", "--gpu-b", "Reveal hidden icons", "", async () => did("Icons revealed")(await call("hide_mode", { mode: "revealed" }))],
      ["eyeoff", "--gpu-b", "Show every icon", kb("reveal_all"), async () => did("All icons shown")(await call("hide_mode", { mode: "all" }))],
      ["activity", "--ping-a", "Run a speed test", "", () => { selectTab("net"); setTimeout(() => $$("#p-net button").find((b) => /run speed test/i.test(b.textContent))?.click(), 80); }],
      ["globe", "--net-b", "Flush the DNS cache", "", async () => did("DNS cache flushed")(await call("dns_flush"))],
      ["globe", "--net-b", "Copy IP address", "", async () => { const nx = await call("net_extra"); const ip = primaryIp(d.snap, ok(nx) ? nx.iface : ""); toast(ip && (await copyText(ip)) ? `Copied ${ip}` : "No network address", !ip); }, "ip address local lan copy"],
      ["archive", "--misc-a", "Copy stats as text", "", async () => toast(lastDash && (await copyText(tileText(lastDash))) ? "Copied" : "Could not copy")],
      ["list", "--mem-a", "Open Activity Monitor", "", () => call("open_activity_monitor")],
      ["pin", "--wifi-a", "Pin the dashboard open", "⌘P", () => $("#b-pin").click()],
      ["gauge", "--cpu-b", pref("view", "detailed") === "simple" ? "Show detailed cards" : "Show simple numbers", "", () => { setPref("view", pref("view", "detailed") === "simple" ? "detailed" : "simple"); selectTab("ov"); }],
      ["clock", "--temp-a", d.pomodoro ? "Stop the pomodoro" : "Pomodoro: 25 min focus, 5 min break", "", async () => did(d.pomodoro ? "Pomodoro stopped" : "Pomodoro started")(await (d.pomodoro ? call("timer_stop") : call("pomodoro_start", { work: 25, rest: 5, rounds: 4 }))), "focus tomato work"],
      ...MAC_ACTIONS.map(([id, label, kw]) => ["wrench", "--misc-b", label, "", () => runMac(id, label), kw]),
      ["music", "--gpu-a", "Play or pause music", "", () => mediaCmd("playpause"), "spotify song track"],
      ["music", "--gpu-a", "Next track", "", () => mediaCmd("next"), "spotify music song skip"],
      ["music", "--gpu-a", "Previous track", "", () => mediaCmd("previous"), "spotify music song back"],
      ["archive", "--misc-a", "Export data usage (CSV)", "", async () => { const r = await exportUsage(); toast(ok(r) ? "Saved to Downloads" : errText(r, "export the file"), !ok(r)); }, "download history spreadsheet"],
      ["archive", "--misc-a", "Export a snapshot (JSON)", "", async () => { const r = await exportSnapshot(); toast(ok(r) ? "Saved to Downloads" : errText(r, "export the file"), !ok(r)); }, "download"],
      ["keyboard", "--misc-a", "Keyboard shortcuts", "?", () => cheats(), "help keys hotkeys cheat sheet"],
      ...(THEMES.map((t) => ["palette", "--gpu-b", "Theme: " + t.name, pref("theme", "system") === t.id ? "✓" : "", () => { setPref("theme", t.id); if (t.id === "string-lights") setPref("lights", "on"); applyTheme(); toast("Theme: " + t.name); }, "appearance colour color look"])),
        ["gift", "--temp-a", pref("lights", "") === "on" ? "Christmas lights: on" : "Christmas lights: off", "", () => { const on = pref("lights", "") !== "on"; setPref("lights", on ? "on" : ""); applyTheme(); toast(on ? "Christmas lights on" : "Christmas lights off"); }, "twinkle festive holiday xmas string lights"],
      ["info", "--misc-a", "Show the welcome guide", "", () => call("open_welcome"), "welcome guide intro setup first run help"],
      sec("appearance", "Appearance", "palette", "--gpu-b"), sec("keys", "Shortcuts", "keyboard", "--misc-a"),
      sec("general", "General", "sliders", "--misc-a"), sec("dashboard", "Dashboard", "gauge", "--net-a"), sec("menubar", "Menu bar", "menubar", "--cpu-a"),
      sec("awake", "Keep awake", "power", "--temp-b"), sec("battery", "Battery", "batt", "--batt-a"), sec("hide", "Hide icons", "eyeoff", "--gpu-b"), sec("alerts", "Alerts", "bell", "--temp-a"),
      sec("ping", "Network", "activity", "--ping-a"), sec("lid", "Lid action", "laptop", "--gpu-a"), sec("about", "About", "info", "--misc-a"),
      ["power", "--temp-a", "Quit Top Frame", "", () => call("quit")],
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
    const box = tpl(`<div class="cmdk" role="dialog" aria-modal="true" aria-label="Commands"><div class="cmdk-p"><div class="cmdk-q">${icon("search")}<input type="text" role="combobox" aria-expanded="true" aria-controls="cmdk-list" aria-autocomplete="list" placeholder="Search commands" aria-label="Search commands" spellcheck="false"><kbd>esc</kbd></div><div class="cmdk-l" id="cmdk-list" role="listbox" aria-label="Matching commands"></div><div id="cmdk-count" role="status" aria-live="polite" style="position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)"></div></div></div>`);
    // Most used first; a search also matches keywords and aliases, and use breaks ties.
    const freq = cmdFreq(); const portable = document.documentElement.classList.contains("portable");
    let all = COMMANDS(keys).filter((c) => !portable || !MAC_ACTIONS.some(([, label]) => label === c[2]) && !/^(Hide menu bar|Reveal hidden|Show every icon|Settings › Lid action)/.test(c[2])).map((c, i) => [c, i]).sort((a, b) => (freq[b[0][2]] || 0) - (freq[a[0][2]] || 0) || a[1] - b[1]).map(([c]) => c);
    const q = $("input", box), list = $(".cmdk-l", box);
    let shown = all, sel = 0;
    const score = (t, c) => {
      const hay = c[2] + " " + (c[5] || ""), alt = ALIAS[t];
      // A known alias first, then the label, then keywords; null: no match.
      const s = [[fuzzy(t, c[2]), 0], [fuzzy(t, hay), 30], [alt ? fuzzy(alt, hay) : -1, -100]].filter(([v]) => v >= 0).map(([v, n]) => v + n);
      return s.length ? Math.min(...s) - Math.min(6, freq[c[2]] || 0) : null;
    };
    // A typed number or clock time (12, 18:30) offers a timer of that length first; values the parser rejects add nothing.
    const count = $("#cmdk-count", box); let countT;
    const draw = () => {
      const t = q.value.trim().toLowerCase(), m = t ? minutesFrom(t) : null;
      shown = t ? all.map((c) => [score(t, c), c]).filter(([s]) => s !== null).sort((a, b) => a[0] - b[0]).map(([, c]) => c) : all;
      if (m != null) shown = [["clock", "--temp-a", `Timer: ${m} minutes`, "", async () => { const r = await call("timer_start", { secs: m * 60 }); toast(ok(r) ? `Timer: ${dur(m * 60)}` : errText(r, "start the timer"), !ok(r)); }], ...shown];
      // Spoken after typing pauses, so each keystroke does not announce.
      clearTimeout(countT); countT = setTimeout(() => { count.textContent = shown.length ? `${shown.length} command${shown.length === 1 ? "" : "s"}` : "No matching commands"; }, 300);
      sel = Math.min(sel, Math.max(0, shown.length - 1));
      list.replaceChildren(...(shown.length ? shown.map(([ico, c, label, hint], i) => {
        const b = tpl(`<button class="cmdk-i${i === sel ? " on" : ""}" role="option" id="cmdk-o${i}" aria-selected="${i === sel}"><span class="ib" style="--a:var(${c})">${icon(ico)}</span><span class="grow"></span>${hint ? `<kbd>${hint}</kbd>` : ""}</button>`);
        $(".grow", b).textContent = label; b.addEventListener("click", () => run(i)); b.addEventListener("pointermove", () => { if (sel !== i) { sel = i; mark(); } });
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
    const run = (i) => { const c = shown[i]; if (!c) return; close(false); focusLauncher(); cmdUsed(c[2]); c[4](); };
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
        return ["menubar", "--cpu-a", title, folder ? "Folder" : SECTION_NAME[sec],
          async () => { const r = await call("launch_app", { id }); if (!ok(r)) toast(errText(r, "open the app"), true); },
          id + " menu bar app " + (folder || SECTION_NAME[sec])];
      });
      const groups = folders.map((folder) => ["menubar", "--cpu-a", folder.name, "Folder",
        async () => { const r = await call("folder", { action: "open " + folder.name }); if (!ok(r)) toast(errText(r, "open the folder"), true); },
        "menu bar folder " + folder.apps.map((id) => known.get(id) || id).join(" ")]);
      all = [...all, ...groups, ...apps];
      if (q.value) draw();
    });
  }

  /** Shortcuts for the ? cheat sheet and Settings › Shortcuts: one table, so the two lists cannot drift. [keys, label, scope?]. */
  const SHORTCUTS = [["⌘1 – ⌘4", "Dashboard tabs"], ["⌘K", "Command palette"], ["⌘P", "Keep the dashboard open"], ["⌘⇧C", "Copy the snapshot as JSON"], ["⌘,", "Settings"], ["?", "This list"],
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
    if (t === "tools" && tools.loadApps) { tools.loadApps(); tools.macRefresh(); tools.npRefresh(); loadMode(); loadAgentAudit(); }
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
    syncChrome($("#p-" + t), true);
    if (lastDash) render(lastDash);
  }

  // Scrolling down folds the header's subtitle and tucks the dock away, so the cards get the room;
  // scrolling up, reaching the end or tabbing into the dock brings it back.
  function syncChrome(p, reset) {
    const app = $(".app"); if (!app || !p) return;
    const y = p.scrollTop, end = y + p.clientHeight >= p.scrollHeight - 6, last = reset ? y : p._y ?? 0;
    app.classList.toggle("scrolled", y > 8);
    if (reset || end || y < 60) app.classList.remove("dock-away");
    else if (Math.abs(y - last) > 6) app.classList.toggle("dock-away", y > last);
    if (reset || Math.abs(y - last) > 6) p._y = y;
  }

  // Numbers roll in from the direction they moved. Compositor-only, and skipped for reduced motion.
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  function roll(node, text) {
    const old = node.textContent;
    if (old === text) return;
    node.textContent = text;
    if (calm.matches || !old || old === "—" || !node.animate) return;
    const dir = parseFloat(text) < parseFloat(old) ? -1 : 1;
    node.animate([{ transform: `translateY(${dir * 32}%)`, opacity: 0.25 }, { transform: "none", opacity: 1 }], { duration: 300, easing: "cubic-bezier(.2, .8, .2, 1)" });
  }

  // ---- Overview (built once, updated in place so rings and bars animate)
  function buildOverview() {
    const p = $("#p-ov");

    ov.cpu = tpl(`<section class="card" style="--a:var(--cpu-a);--b:var(--cpu-b);--c:var(--cpu-a)"><div class="ch">${badge("cpu", "--cpu-a", "--cpu-b")}<div class="ct">CPU</div><div class="grow"></div><div class="cv mut" data-r="cores">—</div></div>
      <div class="hero"><div data-r="ring"></div><div><div class="sub" data-r="split">—</div><div data-r="sw"></div>
        <div class="stats3"><div><small>Load</small><b data-r="load">—</b></div><div><small>Temp</small><b data-r="temp">—</b></div><div><small>Uptime</small><b data-r="up">—</b></div></div></div></div>
      <div class="coreswrap" data-r="coreswrap"></div></section>`);
    ov.cpu.r = refs(ov.cpu); ov.cpu.ring = ringEl("--cpu-a", "--cpu-b"); ov.cpu.r.ring.replaceWith(ov.cpu.ring);
    ov.cpu.spark = sparkEl("var(--cpu-a)"); ov.cpu.r.sw.replaceWith(ov.cpu.spark);

    ov.mem = tpl(`<section class="card" style="--a:var(--mem-a);--b:var(--mem-b);--c:var(--mem-a)"><div class="ch">${badge("mem", "--mem-a", "--mem-b")}<div class="ct">Memory</div><div class="grow"></div><div class="cv mut" data-r="tot">—</div></div>
      <div class="hero"><div data-r="ring"></div><div><div class="sub" data-r="line">—</div><div class="stack" data-r="stack"></div><div class="legend" data-r="legend"></div></div></div>
      <div class="row small" style="margin-top:9px"><span class="mut" data-r="swap">—</span><span data-r="chip"></span></div><div data-r="sw" style="margin-top:6px"></div></section>`);
    ov.mem.r = refs(ov.mem); ov.mem.ring = ringEl("--mem-a", "--mem-b"); ov.mem.r.ring.replaceWith(ov.mem.ring);
    ov.mem.spark = sparkEl("var(--mem-a)"); ov.mem.r.sw.replaceWith(ov.mem.spark);

    ov.net = tpl(`<section class="card" style="--a:var(--net-a);--b:var(--net-b);--c:var(--net-a)"><div class="ch">${badge("net", "--net-a", "--net-b")}<div class="ct">Network</div><div class="grow"></div><div class="cv mut small" data-r="if">—</div></div>
      <div class="pair"><div><div class="lbl">↓ Download</div><div class="big" data-r="down">—</div><div data-r="sd"></div></div><div style="--c:var(--up-a)"><div class="lbl">↑ Upload</div><div class="big" data-r="up">—</div><div data-r="su"></div></div></div>
      <div data-r="kv"></div></section>`);
    ov.net.r = refs(ov.net); ov.net.sd = sparkEl("var(--net-a)"); ov.net.su = sparkEl("var(--up-a)");
    ov.net.r.sd.replaceWith(ov.net.sd); ov.net.r.su.replaceWith(ov.net.su);

    // VPN rides next to the network card: the state, the tunnel and the exit location.
    ov.vpn = bodyCard("VPN", "globe", "--ping-a", "--misc-b", "");
    ov.vpn.dataset.m = "vpn"; ov.vpn.dataset.orderId = "vpn"; ov.vpn.tabIndex = 0;
    { const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", ov.vpn)?.append(grip); }

    ov.wifi = card("Wi-Fi", "wifi", "--wifi-a", "--wifi-b", ""); ov.wifi.hidden = true;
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
      const wOff = el("div", "pill"), wLeft = el("div", "sub"); let wTick = null;
      const offFor = (m) => async () => {
        const r = await call("wifi_power", { on: false, minutes: m });
        if (!done(r)) { toast(errText(r)); return; }
        sw.checked = false; clearInterval(wTick);
        const until = Date.now() + m * 60000;
        const show = () => { const s = Math.max(0, Math.round((until - Date.now()) / 1000)); wLeft.textContent = s ? `Back on in ${Math.ceil(s / 60)} min` : "Switching back on…"; if (!s) clearInterval(wTick); };
        wTick = setInterval(show, 1000); show(); toast(`Wi-Fi off for ${m} min`);
      };
      sw.addEventListener("change", () => { if (sw.checked) { clearInterval(wTick); wLeft.textContent = ""; } });
      wOff.append(el("span", "sub", "Off for"), btn("30 min", offFor(30), "mini"), btn("1 h", offFor(60), "mini"), wLeft);
      w.append(wOff, scanPanel());
    }
    ov.disk = card("Disk", "disk", "--disk-a", "--disk-b", ""); ov.disk.vols = el("div"); ov.disk.extra = el("div"); ov.disk.append(ov.disk.vols, ov.disk.extra);
    ov.batt = bodyCard("Battery", "batt", "--batt-a", "--batt-b", "");
    ov.gpu = card("GPU", "gpu", "--gpu-a", "--gpu-b", ""); ov.gpu.hidden = true; ov.gpu.spark = sparkEl("var(--gpu-a)"); ov.gpu.extra = el("div"); ov.gpu.append(ov.gpu.spark, ov.gpu.extra);
    ov.sens = bodyCard("Sensors", "temp", "--temp-a", "--temp-b", "");
    ov.pwr = bodyCard("Power & fans", "power", "--batt-a", "--temp-a", "");
    ov.bt = bodyCard("Bluetooth", "bt", "--net-b", "--cpu-b", "");
    ov.clk = bodyCard("Clocks", "clock", "--misc-a", "--misc-b", "");
    ov.rings = ringsCard(); ov.rings.dataset.m = "rings";
    // Menu bar module ids, so a click on a menu bar item can open its card.
    Object.entries({ cpu: ov.cpu, mem: ov.mem, net: ov.net, wifi: ov.wifi, disk: ov.disk, batt: ov.batt, gpu: ov.gpu, temp: ov.sens, "power fan": ov.pwr, bt: ov.bt, clock: ov.clk }).forEach(([k, c]) => { c.dataset.m = k; c.dataset.orderId = k.split(" ")[0]; c.tabIndex = 0; const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", c)?.append(grip); });
    ov.rings.dataset.orderId = "rings"; ov.rings.tabIndex = 0; const ringsGrip = el("span", "drag-grip"); ringsGrip.title = "Drag to reorder"; $(".ch", ov.rings).append(ringsGrip);
    // Simple (just the numbers) or Detailed (cards with graphs); Customize picks the tiles and cards.
    ov.view = el("div", "viewbar");
    const vbtn = (v, label) => { const b = el("button", "", label); b.dataset.v = v; b.addEventListener("click", () => { setPref("view", v); if (lastDash) render(lastDash); }); return b; };
    ov.vseg = wrapEl("vseg", vbtn("simple", "Simple"), vbtn("detailed", "Detailed"));
    const cust = el("button", "link", "Customize"); cust.addEventListener("click", () => call("open_settings", { section: "dashboard" }));
    // Copy the numbers as one line, e.g. for a chat or a bug report.
    const copy = el("button", "link", "Copy"); copy.title = "Copy these numbers as text";
    copy.addEventListener("click", async () => { if (!lastDash) return; toast((await copyText(tileText(lastDash))) ? "Copied" : "Could not copy"); });
    ov.view.append(ov.vseg, el("span", "grow"), copy, cust);
    ov.tiles = el("section", "tiles");
    ov.plugins = overviewPluginsCard();
    p.append(ov.view, ov.tiles, ov.rings, ov.cpu, ov.mem, ov.net, ov.vpn, ov.wifi, ov.disk, ov.batt, ov.gpu, ov.sens, ov.pwr, ov.bt, ov.clk, ov.plugins);
    setupDragOrder(p, ".card[data-order-id]", "card-order");
  }

  function setupDragOrder(container, selector, key) {
    const children = () => $$(selector, container);
    // The new order is already on screen: update swap()'s key too, or the next tick rebuilds every node.
    const saveOrder = () => { const ids = children().map((n) => n.dataset.orderId); setPref(key, ids.join(",")); if (container.dataset.k != null) container.dataset.k = ids.join(); };
    const applySaved = () => { const order = pref(key, "").split(",").filter(Boolean); for (const id of order) { const n = children().find((x) => x.dataset.orderId === id); if (n) container.append(n); } };
    children().forEach((n) => {
      if (n.dataset.orderReady) return; n.dataset.orderReady = "1";
      n.draggable = true; n.dataset.dragId = n.dataset.orderId;
      n.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/plain", n.dataset.orderId); e.dataTransfer.effectAllowed = "move"; n.classList.add("dragging"); });
      n.addEventListener("dragend", () => n.classList.remove("dragging"));
    });
    if (container.dataset.dragOrderReady) return;
    container.dataset.dragOrderReady = "1";
    container.addEventListener("dragover", (e) => { if (e.target.closest(selector)) e.preventDefault(); });
    container.addEventListener("drop", (e) => {
      const target = e.target.closest(selector), id = e.dataTransfer.getData("text/plain"), source = children().find((n) => n.dataset.orderId === id);
      if (!target || !source || target === source) return; e.preventDefault();
      const r = target.getBoundingClientRect(), after = e.clientY > r.top + r.height / 2; container.insertBefore(source, after ? target.nextSibling : target); saveOrder();
    });
    container.addEventListener("keydown", (e) => {
      const n = e.target.closest(selector); if (!n || !["ArrowUp", "ArrowDown"].includes(e.key)) return;
      const a = children(), i = a.indexOf(n), dest = i + (e.key === "ArrowUp" ? -1 : 1), title = n.querySelector(".ct")?.textContent || "Card";
      if (dest < 0 || dest >= a.length) { announce(`${title} is already at the ${dest < 0 ? "top" : "bottom"}`); return; }
      e.preventDefault(); container.insertBefore(n, dest > i ? a[dest].nextSibling : a[dest]); saveOrder(); n.focus();
      announce(`${title} moved to position ${dest + 1} of ${a.length}`);
    });
    applySaved();
  }

  /** Applies the view preference; true for the simple view. Read every tick: the settings window may change it. */
  function applyView() {
    const simple = pref("view", "detailed") === "simple", off = pref("cards", "");
    const p = $("#p-ov"), key = (simple ? "s" : "d") + off;
    if (p.dataset.view !== key) {
      p.dataset.view = key;
      p.classList.toggle("simple", simple);
      $$("button", ov.vseg).forEach((b) => { const on = (b.dataset.v === "simple") === simple; b.classList.toggle("on", on); b.setAttribute("aria-pressed", on); });
      const hidden = off.split(",");
      $$("#p-ov > .card").forEach((c) => c.classList.toggle("off", hidden.includes(c.dataset.m.split(" ")[0])));
    }
    return simple;
  }

  const tileRows = (d) => { const want = pref("tiles", TILE_DEFAULT).split(","), order = pref("tile-order", "").split(","); return TILES.filter(([id]) => want.includes(id)).map(([id, label, f]) => [id, label, f(d.snap, d)]).filter((r) => r[2]).sort((a, b) => { const ai = order.indexOf(a[0]), bi = order.indexOf(b[0]); return (ai < 0 ? 999 : ai) - (bi < 0 ? 999 : bi); }); };
  const tileText = (d) => tileRows(d).map(([, label, [big]]) => `${label} ${big}`).join(" · ");
  // A tile opens the card (or tab) with the details.
  const TILE_CARD = { down: "net", up: "net", load: "cpu", uptime: "cpu", fan: "power", swap: "mem", thermal: "temp", diskio: "disk" };
  function openTile(id) {
    if (id === "ping" || id === "vpn") { selectTab("net"); return; }
    setPref("view", "detailed");
    if (lastDash) render(lastDash);
    focusModule(TILE_CARD[id] || id);
  }

  // The history a tile draws faintly behind its number, and the ring colour it uses: [values, max, colour].
  const TILE_HIST = {
    cpu: (s) => [s.cpu_hist, 100, "--cpu-a"], mem: (s) => [s.mem_hist, 100, "--mem-a"], gpu: (s) => [s.gpu_hist, 100, "--gpu-a"],
    down: (s) => [s.down_hist, 0, "--net-a"], up: (s) => [s.up_hist, 0, "--net-b"],
    ping: (s, d) => { const t = bestTarget(d.ping && d.ping.targets); return t && [t.hist, 0, "--ping-a"]; },
  };
  /** A soft area chart under the tile's text; a lost sample (null) counts as zero. */
  function tileSpark(t, h) {
    const vals = h && Array.isArray(h[0]) ? h[0].slice(-40) : [];
    let svg = t.querySelector(".tile-spark");
    if (vals.length < 2) { if (svg) svg.remove(); return; }
    if (!svg) {
      svg = document.createElementNS(NS, "svg"); svg.setAttribute("class", "tile-spark"); svg.setAttribute("viewBox", "0 0 100 30");
      svg.setAttribute("preserveAspectRatio", "none"); svg.setAttribute("aria-hidden", "true"); svg.innerHTML = "<path/>";
      svg.style.color = `var(${h[2]})`; t.append(svg);
    }
    const max = h[1] || Math.max(1e-9, ...vals.map((v) => v || 0)) * 1.15, n = vals.length;
    const pts = vals.map((v, i) => `${((100 * i) / (n - 1)).toFixed(1)},${(30 - 26 * Math.min(1, (v || 0) / max)).toFixed(1)}`);
    attr(svg.firstChild, "d", `M0,30L${pts.join("L")}L100,30Z`);
  }

  function updateTiles(d) {
    const rows = tileRows(d), before = ov.tiles.dataset.k;
    ov.tiles.classList.toggle("compact", pref("tilesize", "") === "compact");
    swap(ov.tiles, rows.map((r) => r[0]).join() || "-", () => rows.length
      ? rows.map(([id, label]) => {
        const t = tpl(`<button class="tile" draggable="true"><small></small><b></b><span></span><i class="drag-grip" aria-hidden="true"></i></button>`); t.dataset.id = id; t.dataset.orderId = id; t.tabIndex = 0; t.firstChild.textContent = label; t.title = (id === "ping" ? "Open the Network tab" : "Show the details") + " · drag to reorder"; t.addEventListener("click", () => openTile(id)); return t;
      })
      : [el("div", "sub", "No tiles picked. Use Customize to choose them.")]);
    // Only after a rebuild: re-ordering every tick moved focus away and could put a new tile first.
    if (ov.tiles.dataset.k !== before && ov.tiles.firstElementChild?.classList.contains("tile")) setupDragOrder(ov.tiles, ".tile[data-order-id]", "tile-order");
    rows.forEach(([id, , [big, small, lv]]) => {
      const t = ov.tiles.querySelector(`.tile[data-id="${id}"]`); if (!t) return; roll(t.children[1], big); set(t.children[2], small || "");
      t.classList.toggle("warn", lv === "warn"); t.classList.toggle("bad", lv === "bad"); // keeps .flash/.dragging
      tileSpark(t, TILE_HIST[id] && TILE_HIST[id](d.snap, d));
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
    const dest = { ping: "net", timer: "tools" }[m];
    if (dest) { selectTab(dest, true); return; }
    if (tab !== "ov") selectTab("ov", true);
    if (pref("view", "detailed") === "simple") {
      const t = $(`#p-ov .tile[data-id=${m === "net" ? "down" : m}]`);
      if (t) { t.classList.add("flash"); setTimeout(() => t.classList.remove("flash"), 1300); }
      return;
    }
    const c = $(`#p-ov [data-m~=${m}]`);
    if (!c || c.hidden) return;
    c.scrollIntoView({ block: "start" });
    c.classList.add("flash"); setTimeout(() => c.classList.remove("flash"), 1300);
  }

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
    c.ring.set(s.cpu / 100, String(Math.round(s.cpu)), "%", "CPU");
    set(cr.split, `User ${pct(s.cpu_user)} · System ${pct(s.cpu_system)} · Idle ${pct(s.cpu_idle)}`);
    c.spark.set(s.cpu_hist, 100, false, s.cpu_hist_times, "pct");
    const load = "Load average 1 / 5 / 15 min: " + s.load.map((v) => v.toFixed(2)).join(" / ");
    set(cr.load, s.load[0].toFixed(2)); if (cr.load.parentElement.title !== load) cr.load.parentElement.title = load;
    set(cr.temp, s.cpu_temp != null ? tmp(s.cpu_temp) : "—"); set(cr.up, s.uptime ? uptime(s.uptime) : "—");
    set(cr.cores, s.cores.length ? `${s.cores.length} cores` : "");
    if (!s.cores.length) return;
    const groups = s.ecores && s.pcores && s.ecores + s.pcores === s.cores.length ? [["Efficiency", s.cores.slice(0, s.ecores), "e"], ["Performance", s.cores.slice(s.ecores), "p"]] : [["Cores", s.cores, "e"]];
    if (cr.coreswrap.children.length !== groups.length || +cr.coreswrap.dataset.n !== s.cores.length) {
      cr.coreswrap.dataset.n = s.cores.length;
      cr.coreswrap.replaceChildren(...groups.map(([name, cs, k]) => { const g = el("div", "coregroup"); g.style.flex = cs.length + " 1 0"; g.append(el("small", "", `${name} · ${cs.length}`)); const cores = el("div", "cores " + k); cs.forEach(() => cores.append(el("i"))); g.append(cores); return g; }));
      cr.coreEls = $$(".cores i", cr.coreswrap);
    }
    cr.coreEls.forEach((i, k) => css(i, "height", Math.max(3, (s.cores[k] / 100) * 26) + "px"));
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
    mr.stackEls.forEach((i, k) => css(i, "width", (100 * s[ramParts[k][1]]) / Math.max(1, s.mem_total) + "%"));
    mr.legendVals.forEach((v, k) => set(v, gb(s[ramParts[k][1]]) + " "));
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
    const usage = [["Today", `↓ ${size(s.today_down)}   ↑ ${size(s.today_up)}`], ["Since launch", `↓ ${size(s.session_down)}   ↑ ${size(s.session_up)}`], ...lanes];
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
    box.replaceChildren(...(r.folders.length ? r.folders.map((f) => { const row = el("div", "li"); row.append(el("span", "", `${size(f.bytes)}  ${f.path}`), btn("Show in Finder", () => call("reveal_path", { path: f.path }))); return row; }) : [el("div", "sub", "No folders found.")]), ...notes.map((n) => el("div", "sub", n)));
  }
  function updateDisk(s) {
    const disk = ov.disk, vols = s.disks.length ? s.disks : [{ name: "Startup disk", used: s.disk_used, total: s.disk_total }];
    set(disk.cv, pct((100 * s.disk_used) / Math.max(1, s.disk_total)));
    const sig = vols.map((v) => v.mount).join("|");
    if (disk.sig !== sig) { disk.sig = sig; volEls.clear(); disk.vols.replaceChildren(...vols.map((v) => { const w = el("div", "vol"), top = el("div", "top"), b = bar(0, "--disk-a", "--disk-b"); top.append(el("span", "", v.name), el("span", "mut small", "")); w.append(top, b); if (v.mount) { const found = el("div", "sub"), scan = btn("Find large folders", () => findFolders(v, found, scan), ""); w.append(scan, found); } volEls.set(v.mount, { top: top.lastChild, fill: $("i", b) }); return w; })); }
    vols.forEach((v) => { const r = volEls.get(v.mount); if (r) { set(r.top, `${gb(v.used)} of ${gb(v.total)}`); css(r.fill, "width", (100 * v.used) / Math.max(1, v.total) + "%"); } });
    const io = [["Read", rate(s.disk_read) + "/s"], ["Write", rate(s.disk_write) + "/s"], smart ? ["Health (SMART)", smart] : null];
    // All physical disks, shown only when they read differently from the startup volume above.
    if (s.disk_read_all != null && (rate(s.disk_read_all) !== rate(s.disk_read) || rate(s.disk_write_all) !== rate(s.disk_write))) io.splice(2, 0, ["All disks", `R ${rate(s.disk_read_all)}/s · W ${rate(s.disk_write_all)}/s`]);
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
      bar(b.percent / 100, "--batt-a", "--mem-b"),
      kvEl(rows),
      el("div", "sub", "Health, cycles and what charging gently saved are in Settings → Battery."),
    ]);
  }

  function updatePower(x) {
    const w = (v) => (Math.abs(v) < 10 ? v.toFixed(2) : v.toFixed(1)) + " W", mhz = (v) => (v >= 1000 ? (v / 1000).toFixed(2) + " GHz" : v.toFixed(0) + " MHz");
    if (x.system_w != null) set(ov.pwr.cv, x.system_w.toFixed(0) + " W");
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
    ov.vpn.hidden = false;
    set($(".cv", ov.vpn), v ? "On" : "Off");
    swap(ov.vpn.body, JSON.stringify([v, place, ip, mtu, up == null ? null : Math.floor(up / 60)]), () => {
      const rows = [["Status", v ? "Connected" : "Not connected"]];
      if (v) {
        rows.push(["Interface", v[0]], ["Tunnel address", v[1]]);
        if (place) rows.push(["Exit location", place]);
        if (ip) rows.push(["Public IP", ip]);
        if (mtu) rows.push(["MTU", `${mtu} bytes`]);
        if (up != null) rows.push(["Connected for", durLong(up)]);
      }
      const l = listEl(rows);
      if (v && !place) l.append(el("div", "sub", "The exit location follows the public IP; the lookup runs every 15 minutes while a tunnel is up."));
      if (!v) l.append(el("div", "sub", "A VPN shows here while its tunnel carries the default route."));
      return [l];
    });
  }

  function updateOverview(d) {
    if (applyView()) { syncPluginSurfaces(); updateTiles(d); return; } // the simple view skips all the graphs
    syncPluginSurfaces();
    const s = d.snap, on = (c) => !c.classList.contains("off");
    if (on(ov.rings)) ov.rings.update(d);
    if (on(ov.cpu)) updateCpu(s);
    if (on(ov.mem)) updateMem(s);
    if (on(ov.net)) updateNet(s);
    if (on(ov.vpn)) updateVpnCard(d);
    if (on(ov.wifi)) { hide(ov.wifi, !s.wifi); if (s.wifi) updateWifi(s.wifi); }
    if (on(ov.disk)) updateDisk(s);
    if (on(ov.batt)) { hide(ov.batt, !s.battery); if (s.battery) updateBatt(s.battery, s.temps); }
    if (on(ov.gpu)) {
      hide(ov.gpu, s.gpu == null);
      if (s.gpu != null) { set($(".ct", ov.gpu), s.gpu_name || "GPU"); set(ov.gpu.cv, pct(s.gpu)); ov.gpu.spark.set(s.gpu_hist, 100, false, s.gpu_hist_times, "pct"); const gpuRows = [...(s.gpu_temp != null ? [["Temperature", tmp(s.gpu_temp)]] : []), ...((s.gpus || []).length > 1 ? s.gpus.map((g, i) => [g.name || `GPU ${i + 1}`, g.usage == null ? "—" : pct(g.usage)]) : [])];
        swap(ov.gpu.extra, JSON.stringify(gpuRows), () => (gpuRows.length ? [kvEl(gpuRows)] : [])); }
    }
    if (on(ov.sens)) {
      hide(ov.sens, !s.temps.length);
      if (s.temps.length) {
        const rows = [["Thermal state", THERMAL[s.thermal || 0] || "?"], ...(s.cpu_temp_max ? [["Hottest sensor", `${s.cpu_temp_max.label} · ${tmp(s.cpu_temp_max.c)}`]] : []), ...(s.low_power ? [["Low Power Mode", "On"]] : []), ...(sensorsOpen ? s.temps.map((x) => [x.label, tmp(x.c)]) : sensorRows(s.temps))];
        swap(ov.sens.body, sensorsOpen + rows.join(), () => {
          const t = el("button", "link", sensorsOpen ? "Group sensors" : `Show all ${s.temps.length}`); t.addEventListener("click", () => { sensorsOpen = !sensorsOpen; setPref("sensors", sensorsOpen ? "all" : "grouped"); updateOverview(lastDash); });
          return [listEl(rows), t];
        });
      }
    }
    const x = s.sensors, has = x && (x.fans?.length || x.power?.length || x.cpu_mhz?.length || x.voltage?.length || x.current?.length || x.gpu_mhz != null || x.system_w != null);
    if (on(ov.pwr)) { hide(ov.pwr, !has); if (has) updatePower(x); }
    if (on(ov.bt)) {
      hide(ov.bt, !s.bluetooth.length);
      if (s.bluetooth.length) { const rows = s.bluetooth.map((x) => [x.name, x.percent != null ? x.percent + "%" : "—"]); swap(ov.bt.body, rows.join(), () => [listEl(rows)]); }
    }
    if (on(ov.clk)) {
      hide(ov.clk, !(d.clocks && d.clocks.length));
      if (d.clocks && d.clocks.length) { const rows = d.clocks.map((z) => { const t = clockTime(z); return t == null ? [z, "?"] : [z.split("/").pop().replace(/_/g, " "), t]; }); swap(ov.clk.body, rows.join(), () => [listEl(rows)]); }
    }
  }

  /** macOS shares the Wi-Fi name only with apps allowed to use Location Services. */
  const nameWhy = () => { const n = el("span", "sub", "macOS shares the Wi-Fi name only with apps allowed under Location Services. Top Frame never reads your location."); n.id = "wifi-why"; n.style.display = "block"; return n; };
  const nameBtn = (access) => {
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
  function updateWifi(w) {
    const r = ov.wifi.r, conn = w.on && w.rssi !== 0;
    if (!ov.wifi.sw.disabled) ov.wifi.sw.checked = w.on;
    const bars = !conn ? 0 : wifiBars(w.rssi);
    [...r.sig.children].forEach((b, i) => b.classList.toggle("on", i < bars));
    r.sig.classList.toggle("off", !conn);
    const q = !conn ? null : bars >= 4 ? ["Excellent", ""] : bars === 3 ? ["Good", ""] : bars === 2 ? ["Fair", "warn"] : bars === 1 ? ["Weak", "bad"] : ["Poor", "bad"];
    const qk = q ? q[0] : "";
    swap(r.q, qk, () => (q ? [chip(q[0], q[1])] : []));
    swap(r.name, !w.on ? "off" : !conn ? "idle" : w.ssid ? "n:" + w.ssid : "a:" + w.name_access, () => (
      !w.on ? ["Wi-Fi is off"] : !conn ? ["Not connected"] : w.ssid ? [w.ssid] : w.name_access === "allowed" ? ["Connected"] : w.name_access === "restricted" ? [el("span", "mut", "Name hidden by a profile on this Mac")] : [el("span", "mut", "Name hidden "), nameBtn(w.name_access), nameWhy()]));
    set(r.meta, conn ? `${w.rssi} dBm${w.snr ? ` · SNR ${w.snr} dB` : ""} · ${w.band ? bandText(w.band) + " · " : ""}channel ${w.channel}` : w.on ? "Pick a network in Control Center" : "Switch it on to connect");
    swap(r.kv, conn ? [w.tx_rate, w.rssi, w.noise, w.snr].join() : "", () => (conn ? [kvEl([["Link speed", w.tx_rate.toFixed(0) + " Mbit/s"], ["Signal-to-noise", w.snr ? `${w.snr} dB` : "Unknown"], ["Noise", w.noise ? w.noise + " dBm" : "Unknown"]])] : []));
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
    p.append(el("div", "", ""), tpl(`<section class="card" id="dns-card" style="--a:var(--net-a);--b:var(--net-b)"><div class="ch">${badge("globe", "--net-a", "--net-b")}<div class="ct">DNS</div><div class="grow"></div><div class="cv mut small" id="dns-svc"></div></div>
      <div class="sub" id="dns-cur">Using the system default</div>
      <div class="pill"><select id="dns-sel"></select><button class="btn primary" id="dns-go">Apply</button></div>
      <div class="pill"><input type="text" id="dns-custom" placeholder="Custom: 1.1.1.1, 9.9.9.9"><button class="btn" id="dns-go2">Use</button></div>
      <div class="msg" id="dns-msg">Changing DNS asks for your administrator password.</div></section>`));
    p.firstChild.style.display = "contents"; p.firstChild.id = "net-live";
    // Data usage: today live, earlier days from the saved daily totals.
    const du = card("Data usage", "activity", "--net-a", "--net-b", "");
    tools.usage = { cv: du.cv, bars: el("div", "ubars"), kv: el("div"), key: "", apps: el("div", "list"), akey: "" };
    const range = select([["1", "Today"], ["7", "7 days"], ["30", "30 days"]], () => pref("usage-range", "1"), (v) => { setPref("usage-range", v); tools.usage.akey = ""; if (lastDash) drawUsage(lastDash.snap); });
    const head = el("div", "pill"); range.style.flex = "none"; range.style.width = "auto"; head.append(el("div", "sub grow", "Apps"), range); tools.usage.range = range;
    du.append(tools.usage.bars, tools.usage.kv, head, tools.usage.apps); p.append(du);
    $("#dns-go").addEventListener("click", () => applyDns("dns_set", { preset: $("#dns-sel").value }));
    $("#dns-go2").addEventListener("click", () => applyDns("dns_set_custom", { servers: $("#dns-custom").value }));
  }
  let usageDays = [], appDays = [], usageAt = 0, onSpeedStorage = () => {};
  /** Top apps for the chosen range, plus what no app was seen for (short connections). */
  function drawApps(s) {
    const u = tools.usage, n = Number(u.range.value), tot = new Map();
    const add = (list) => (list || []).forEach(([a, dn, up]) => { const t = tot.get(a) || [0, 0]; tot.set(a, [t[0] + dn, t[1] + up]); });
    if (n > 1) appDays.slice(-(n - 1)).forEach(([, list]) => add(list));
    add(s.apps_today);
    const rows = [...tot].sort((a, b) => b[1][0] + b[1][1] - a[1][0] - a[1][1]).slice(0, 8).map(([a, [dn, up]]) => [a, `↓ ${size(dn)} ↑ ${size(up)}`]);
    const [ad, au] = s.apps_total || [0, 0], other = s.today_down + s.today_up - ad - au;
    if (n === 1 && rows.length && other > (s.today_down + s.today_up) * 0.02) rows.push(["Other (short connections)", size(other)]);
    const key = n + JSON.stringify(rows); if (u.akey === key) return; u.akey = key;
    u.apps.replaceChildren(...(rows.length ? rows.map(([a, b]) => liRow(a, b)) : [liRow(lastDash && lastDash.snap && (s.apps_total || [0, 0])[0] === 0 ? "Counting… (Settings › Network turns it on or off)" : "No traffic yet", "")]));
  }
  function drawUsage(s) {
    const u = tools.usage; if (!u) return;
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
    u.bars.replaceChildren(...week.map(([day, dn, up]) => {
      const col = el("div", "ub"), bar = el("i"), lbl = day === "today" ? "Today" : new Date(day + "T12:00").toLocaleDateString(undefined, { weekday: "short" });
      bar.style.height = Math.max(3, (100 * (dn + up)) / max) + "%"; col.title = `${lbl}: ↓ ${size(dn)} ↑ ${size(up)}`;
      col.append(bar, el("span", "", lbl)); return col;
    }));
    // "Last 1 days" is not a range; with only today, the row above already says it.
    const rows = [["Today", `↓ ${size(s.today_down)} ↑ ${size(s.today_up)}`]];
    if (week.length > 1) rows.push([`Last ${week.length} days`, size(sum(week))]);
    if (usageDays.length > week.length) rows.push([`Last ${usageDays.length} days`, size(sum(usageDays))]);
    u.kv.replaceChildren(kvEl(rows));
  }
  // Cards of the Network tab live across ticks: only what changed is touched, so nothing flickers.
  const netCards = new Map(), netParts = {};
  let netHosts = "";
  /** The node for `name`, rebuilt only when `key` changes. */
  const keyed = (name, key, build) => { const k = netParts[name]; if (k && k.key === key) return k.node; const node = build(); netParts[name] = { key, node }; return node; };
  function hostCard(t, i) {
    let c = netCards.get(i);
    if (!c) {
      c = card(t.host, "activity", i ? "--net-a" : "--ping-a", i ? "--net-b" : "--ping-b", ""); c.classList.add("hostc"); c.tabIndex = -1;
      c.q = el("span"); $(".ct", c).after(c.q);
      c.sp = sparkEl(i ? "var(--net-a)" : "var(--ping-a)"); c.kv = el("div"); c.append(c.sp, c.kv);
      netCards.set(i, c);
    }
    set(c.cv, t.last == null ? (t.samples ? "lost" : "…") : ms(t.last));
    c.cv.title = t.last == null && t.fail ? t.fail : "";
    const q = i === 0 ? quality(t) : null, qk = q ? q.join() : "";
    swap(c.q, qk, () => (q ? [chip(q[0], q[1])] : []));
    c.sp.set(t.hist, 0, false, t.hist_times, "ms");
    const any = t.loss < 100, m = (v) => ms(any ? v : null);
    const kv = [["Average", m(t.avg)], ["Min / Max", `${m(t.min)} / ${m(t.max)}`], ["Jitter", m(t.jitter)], ["Packet loss", t.loss.toFixed(1) + "%"], t.via_tcp ? ["Measured by", "TCP 443 (ICMP blocked, e.g. by a VPN)"] : null];
    swap(c.kv, kv.filter(Boolean).map((x) => x[1]).join(), () => [kvEl(kv)]);
    return c;
  }
  let netExtra = null, netExtraAt = 0;
  // Public resolvers Top Frame can switch to in one click (same names as `topframe dns <preset>`).
  const DNS_PRESET_OF = { "1.1.1.1": "cloudflare", "1.0.0.1": "cloudflare", "8.8.8.8": "google", "8.8.4.4": "google", "9.9.9.9": "quad9", "149.112.112.112": "quad9", "94.140.14.14": "adguard", "94.140.15.15": "adguard" };
  function dnsLatencyList(rows) {
    const l = el("div", "list"), best = rows.filter((r) => r.ms != null).reduce((a, r) => (!a || r.ms < a.ms ? r : a), null);
    rows.forEach((r) => {
      const li = liRow(r.server + (r.system ? "  (system)" : "") + (r === best && rows.length > 1 ? " · fastest" : ""), r.ms == null ? "no reply" : ms(r.ms)), preset = !r.system && DNS_PRESET_OF[r.server];
      if (preset && r.ms != null) {
        const b = btn("Use", async () => { b.disabled = true; const x = await call("dns_set", { preset }); b.disabled = false; toast(done(x) ? `DNS: ${preset}` : errText(x), !done(x)); if (done(x)) loadDns(); }, "mini qb");
        b.title = `Use ${preset} for this network (asks for your password)`; b.setAttribute("aria-label", `Use ${r.server} as DNS`);
        li.insertBefore(b, li.lastChild);
      }
      l.append(li);
    });
    return l;
  }
  function renderNet(d) {
    drawUsage(d.snap);
    const p = d.ping, out = [], st = p.captive.state;
    if (st === "portal") {
      out.push(keyed("banner", st + p.captive.url, () => {
        const b = el("div", "banner"); b.append(el("b", "", "Captive portal: sign in to use this network"));
        if (p.captive.url) { const url = p.captive.url; b.append(btn("Open login", () => call("open_url", { url }), "primary")); }
        return b;
      }));
    } else if (st === "offline") out.push(keyed("banner", st, () => { const b = el("div", "banner bad"); b.append(el("b", "", "No connection")); return b; }));
    const hosts = p.targets.map((t) => t.host).join();
    if (hosts !== netHosts) { netHosts = hosts; netCards.clear(); }
    p.targets.forEach((t, i) => out.push(hostCard(t, i)));
    if (!p.targets.length) out.push(keyed("empty", "", () => { const n = tpl('<div class="empty"><b>No hosts are set</b>Add up to four under Hosts in Settings › Network to see their ping, loss and latency here.</div>'); n.append(btn("Open Hosts in Settings", () => call("open_settings", { section: "ping" }), "mini")); return n; }));
    if (p.dns.length) {
      out.push(keyed("dns", JSON.stringify(p.dns), () => { const c = card("DNS latency", "globe", "--net-a", "--net-b"); c.append(dnsLatencyList(p.dns)); return c; }));
    }
    if (d.net_up) {
      // Reliability: share of time up (from the outage log), then the last outages.
      const upTxt = (v) => (v >= 99.995 ? "100" : v.toFixed(v >= 99 ? 2 : 1)) + "%", up = d.net_up.map(upTxt);
      out.push(keyed("out", JSON.stringify([d.outages, up]), () => {
        const c = card("Reliability", "bell", "--bad", "--disk-b", up[0]);
        c.append(kvEl([["Up, last 24 hours", up[0]], ["Up, last 7 days", up[1]]]));
        c.append(btn("Export outages (CSV)", async () => { const r = await call("outages_export"); toast(ok(r) ? "Saved to Downloads" : errText(r)); }));
        const o = d.outages || [];
        c.append(o.length ? wrapEl("", el("div", "sub", "Recent outages"), listEl(o.map((x) => [new Date(x.start * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), x.end ? (x.end === x.start ? "unknown length" : dur(x.end - x.start)) : "ongoing"]))) : el("div", "sub", "No outages logged. Top Frame notes one when every host stops answering."));
        return c;
      }));
    }
    if (Date.now() - netExtraAt > 15000) { netExtraAt = Date.now(); call("net_extra").then((x) => { if (ok(x)) { netExtra = x; defaultIface = x.iface || ""; if (tab === "net" && lastDash) renderNet(lastDash); } }); }
    const nx = netExtra;
    if (nx && (nx.gateway || nx.vpn)) {
      out.push(keyed("route", JSON.stringify([nx.gateway, nx.vpn]), () => {
        const c = card("Router and VPN", "globe", "--ping-a", "--misc-b", nx.vpn ? "VPN on" : "");
        c.append(kvEl([nx.gateway ? ["Router", nx.gateway] : null, ["VPN", nx.vpn ? `${nx.vpn[0]} · ${nx.vpn[1]}` : "Off"]]));
        return c;
      }));
    }
    const ifs = d.snap.ifaces;
    if (ifs.length || p.public_ip) {
      out.push(keyed("addr", JSON.stringify([ifs, p.public_ip]), () => {
        const c = card("Addresses", "net", "--misc-a", "--misc-b"), rows = ifs.map((i) => [i.name, i.ips.join(", ")]);
        if (p.public_ip) rows.unshift(["Public", p.public_ip]);
        const l = listEl(rows);
        $$(".li", l).forEach((r) => { r.classList.add("copy"); r.title = "Click to copy"; r.tabIndex = 0; r.setAttribute("role", "button"); r.addEventListener("click", async () => toast((await copyText(r.lastChild.textContent)) ? "Copied" : "Could not copy")); r.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); r.click(); } }); });
        c.append(l); return c;
      }));
    }
    const live = $("#net-live"), kids = live.children;
    if (out.length !== kids.length || out.some((n, i) => kids[i] !== n)) live.replaceChildren(...out);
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
    $("#dns-sel").replaceChildren(...info.presets.map((x) => { const o = el("option", "", (x === "default" ? "System default" : x) + (x === info.active ? " (active)" : "")); o.value = x; return o; }));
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
  const signalBtn = (r, signal, label, danger = false) => btn(label, async () => {
    if (signal === "kill" && !(await window.TopFrameDialogs.confirm(`Force-kill ${clean(r.name)} (pid ${r.pid})? Unsaved work may be lost.`, { title: "Force-kill process?", confirmLabel: "Force-kill", danger: true }))) return;
    // A dashboard pause comes back on by itself after 5 minutes (or when Top Frame quits).
    const x = await call("proc_signal", { pid: r.pid, signal, ...(signal === "stop" ? { resume_after: 300 } : {}) });
    toast(ok(x) ? (signal === "stop" ? `${clean(r.name)} paused for 5 min` : `${clean(r.name)}: ${label.toLowerCase()}`) : errText(x), !ok(x)); pollProcs();
  }, `mini${danger ? " danger" : ""}`);
  const reniceControl = (r) => {
    const w = el("span", "proc-nice"), n = el("input"); n.type = "number"; n.min = 0; n.max = 20; n.step = 1; n.value = 10;
    n.title = "Lower this process's priority: 0 normal, 20 lowest. Raising priority needs an administrator, so it is not offered."; n.setAttribute("aria-label", `Priority for ${r.name}`);
    const b = btn("Set priority", async () => {
      const v = Number(n.value);
      if (n.value.trim() === "" || !Number.isInteger(v) || v < 0 || v > 20) { toast("Enter a priority from 0 to 20 (higher is lower priority)"); return; }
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
    box.replaceChildren(...list.map((p) => {
      const li = liRow(`Paused · pid ${p.pid}`, `resumes in ${Math.floor(p.secs / 60)}:${String(p.secs % 60).padStart(2, "0")}`);
      li.append(btn("Resume", async () => { const x = await call("proc_signal", { pid: p.pid, signal: "cont" }); toast(ok(x) ? "Resumed" : errText(x)); pollProcs(); }, "mini"));
      return li;
    }));
  }

  function renderProcs(p) {
    const host = $("#p-proc");
    if (p.error) { if (!tools.procErr) { tools.procErr = el("div", "msg err"); host.prepend(tools.procErr); } set(tools.procErr, p.error); }
    else if (tools.procErr) { tools.procErr.remove(); tools.procErr = null; }
    // Cards are rebuilt only when their set of processes changes; otherwise values are updated in place, so a
    // click on Quit is never lost to a rebuild between mouse down and up, and hover state survives.
    const mk = (title, ico, a, b, rows, f) => {
      const key = rows.map((r) => r.pid + clean(r.name)).join("|");
      let c = procCards[title];
      if (c && c.key === key) { rows.forEach((r, i) => { set(c.vals[i], f(r)); c.qbs[i].sync(); }); return c; }
      c = procCards[title] = card(title, ico, a, b); c.key = key; c.vals = []; c.qbs = [];
      if (!rows.length) { c.append(el("div", "sub", "Nothing to show")); return c; }
      const l = el("div", "list");
      rows.forEach((r) => { const li = liRow(clean(r.name), f(r)), q = quitBtn(r); li.title = "pid " + r.pid; li.tabIndex = 0; li.classList.add("proc-row"); c.vals.push(li.children[1]); c.qbs.push(q); const more = btn("", () => { const open = li.classList.toggle("open"); more.setAttribute("aria-expanded", open); }, "mini qb more", "more"); more.setAttribute("aria-label", `More actions for ${clean(r.name)}`); more.setAttribute("aria-expanded", "false"); more.title = "Pause, resume, terminate or deprioritize";
        li.insertBefore(wrapEl("qbs", q, more), li.lastChild); li.append(wrapEl("pill proc-actions", signalBtn(r, "stop", "Pause"), signalBtn(r, "cont", "Resume"), signalBtn(r, "term", "TERM", true), signalBtn(r, "kill", "KILL", true), reniceControl(r))); l.append(li); });
      c.append(l); return c;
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
      mk("Top CPU", "cpu", "--cpu-a", "--cpu-b", only(p.cpu), (r) => r.cpu.toFixed(1) + "%"),
      mk("Top memory", "mem", "--mem-a", "--mem-b", only(p.mem), (r) => size(r.mem)),
      mk("Top disk activity", "disk", "--disk-a", "--disk-b", only(p.disk.filter((r) => r.io > 0)), (r) => rate(r.io) + "/s"),
    ];
    if (cards.some((c, i) => live.children[i] !== c) || live.children.length !== cards.length) live.replaceChildren(...cards);
    if (!procsMoreBuilt) {
      procsMoreBuilt = true;
      const c = card("Network and energy", "activity", "--net-a", "--cpu-b"); c.append(el("div", "sub", "These need a short measurement (about 2 seconds)."));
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
      const am = el("div", "pill"); am.style.margin = "4px 2px 0";
      am.append(btn("Open Activity Monitor", () => call("open_activity_monitor"), "", "activity"));
      host.append(am);
    }
  }

  // ---- Tools tab (built once)
  function buildTools() {
    const p = $("#p-tools");
    // Cards are cheap to add and hard to find. Five labelled clusters beat a 16-card column.
    const sec = (title, one) => { const s = el("section", "tsec" + (one ? " one" : "")); s.append(el("h2", "", title)); p.append(s); return s; };
    tools.sec = { mode: sec("Mode", true), focus: sec("Focus"), power: sec("Power"), bar: sec("Menu bar and Mac"), agents: sec("Agents"), plugins: sec("Plugins") };
    const speed = card("Speed test", "gauge", "--net-a", "--cpu-b"), sRow = el("div", "pill"), sRes = el("div");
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
      if (ok(r)) { showSpeed(r); saveSpeed(r); drawSpeed(); drawWeek(); }
    };
    const run = btn("Run speed test", (b) => runSpeed(b, false), "primary", "play");
    const cancel = btn("Cancel", async () => { const r = await call("speed_test_cancel"); if (!done(r)) toast(errText(r), true); }, "danger"); cancel.hidden = true;
    sRow.append(run, cancel);
    const speedHist = el("div", "list");
    const num = (v) => typeof v === "number" && Number.isFinite(v);
    // Old or hand-edited history must never break the Tools tab (#70, #92): keep only well-formed rows.
    const histGet = () => { try { const rows = JSON.parse(localStorage.getItem("bw-speed") || "[]"); return Array.isArray(rows) ? rows.filter((x) => x && num(x.t) && num(x.d) && (x.u == null || num(x.u))) : []; } catch (_) { return []; } };
    const saveSpeed = (r) => { if (!num(r.down_mbps)) return; try { localStorage.setItem("bw-speed", JSON.stringify([{ t: Date.now(), d: r.down_mbps, u: num(r.up_mbps) ? r.up_mbps : null, g: r.grade || null }, ...histGet()].slice(0, 8))); } catch (_) { /* private mode */ } };
    let speedAll = false;
    const drawSpeed = () => {
      const all = histGet(), h = speedAll ? all : all.slice(0, 5);
      speedHist.replaceChildren(...(all.length ? [el("div", "sub", "Recent results")] : []), ...h.map((x) => liRow(new Date(x.t).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }), `↓ ${x.d.toFixed(0)} · ↑ ${num(x.u) ? x.u.toFixed(0) : "—"} Mbit/s${x.g ? " · " + x.g : ""}`)),
        ...(all.length > 5 ? [btn(speedAll ? "Show fewer" : `Show all ${all.length}`, () => { speedAll = !speedAll; drawSpeed(); }, "link")] : []),
        ...(all.length ? [btn("Clear history", async () => { if (!(await window.TopFrameDialogs.confirm("Delete every saved speed test result? This cannot be undone.", { title: "Clear speed history?", confirmLabel: "Clear", danger: true }))) return; try { localStorage.removeItem("bw-speed"); } catch (_) { /* private mode */ } drawSpeed(); }, "link")] : []));
    };
    onSpeedStorage = drawSpeed;
    drawSpeed();
    // The last 7 days of results (manual and scheduled), one bar each, tallest = fastest download.
    const week = el("div"), weekMsg = el("div", "sub");
    week.style.cssText = "display:flex;align-items:flex-end;gap:3px;height:64px;margin-top:8px";
    const drawWeek = async () => {
      const r = await call("speed_log");
      const rows = ok(r) && Array.isArray(r) ? r.filter((x) => x && num(x.t) && num(x.down)) : [];
      const top = Math.max(1, ...rows.map((x) => x.down));
      week.replaceChildren(...rows.map((x) => {
        const b = el("div");
        b.title = `${new Date(x.t * 1000).toLocaleString()}: ↓ ${x.down.toFixed(0)} Mbit/s`;
        b.style.cssText = `flex:1;min-width:4px;border-radius:2px;background:var(--net-a);height:${Math.max(2, (x.down / top) * 100)}%`;
        return b;
      }));
      weekMsg.textContent = rows.length ? `Last 7 days: ${rows.length} result${rows.length === 1 ? "" : "s"}.` : "Last 7 days: no results yet. Run a test, or schedule one in Settings.";
    };
    drawWeek();
    speed.append(sRow, sOut, sRes, speedHist, week, weekMsg);

    // Charge limit (AlDente): macOS's own limit, so it holds while the Mac sleeps or Top Frame is closed.
    const chg = card("Charge limit", "batt", "--batt-a", "--batt-b", ""), cRow = el("div", "pill"), cMsg = el("div", "msg");
    const chgNote = "Stops charging at the level you pick. macOS holds it even while the Mac sleeps or Top Frame is closed. 80% suits a Mac that stays plugged in.";
    const drawCharge = (r) => {
      cMsg.className = "msg";
      if (!ok(r)) { say(cMsg, r); return; }
      if (!r.supported) { cMsg.textContent = "This Mac has no charge limit (a Mac laptop with macOS 26.4 or later has one)."; cRow.replaceChildren(); set(chg.cv, ""); return; }
      set(chg.cv, r.limit >= 100 ? "Off" : r.limit + "%"); cMsg.textContent = chgNote;
      const pick = (l) => btn(l >= 100 ? "Off" : l + "%", async (x) => { x.disabled = true; const q = await call("charge_set", { limit: l }); drawCharge(ok(q) ? q : r); if (!ok(q)) say(cMsg, q); }, l === r.limit ? "primary" : "");
      cRow.replaceChildren(...r.limits.map(pick), ...(r.limit < 100 ? [btn("Charge to 100% once", async (x) => { x.disabled = true; const q = await call("charge_full"); x.disabled = false; if (ok(q)) toast("Charging to 100% this time"); else say(cMsg, q); })] : []));
    };
    cMsg.textContent = "Reading the charge limit…"; call("charge_get").then(drawCharge);
    chg.append(cRow, cMsg);

    const power = card("Power", "power", "--misc-a", "--misc-b"), pRow = el("div", "pill");
    pRow.append(btn("Sleep display", () => call("power_action", { action: "display" }).then(failToast)), btn("Sleep Mac", async () => { if (!(await window.TopFrameDialogs.confirm("Sleep the Mac now? Downloads, calls and any running job stop until you wake it.", { title: "Sleep the Mac?", confirmLabel: "Sleep", danger: true }))) return; failToast(await call("power_action", { action: "sleep" })); }), btn("Lock screen", () => call("power_action", { action: "lock" }).then(failToast)));
    const lpRow = el("div", "pill");
    lpRow.append(el("span", "sub", "Low Power Mode for"), ...[30, 60, 120].map((m) => btn(`${m} min`, async () => { const r = await call("low_power_timer", { minutes: m }); toast(done(r) ? `Low Power Mode for ${m} min` : errText(r)); }, "mini")), btn("Cancel timer", async () => { const r = await call("low_power_timer", {}); toast(done(r) ? "Low Power timer cancelled" : errText(r)); }, "mini"));
    power.append(pRow, lpRow);

    const tr = card("Traceroute", "globe", "--ping-a", "--ping-b"), trIn = el("input"), trOut = el("div", "list"), trMsg = el("div", "msg"), trRow = el("div", "pill");
    trIn.type = "text"; trIn.placeholder = "example.com"; trIn.value = "1.1.1.1";
    const trCancel = btn("Cancel", () => call("traceroute_cancel").then(failToast), "danger");
    trRow.append(trIn, trCancel, btn("Trace", async (b) => {
      b.disabled = true; trMsg.className = "msg"; trMsg.textContent = "Tracing (up to 45 s)…"; trOut.replaceChildren();
      // Hops are read while the run goes on (the backend keeps them as each line arrives).
      const poll = setInterval(async () => { const h = await call("traceroute_hops"); if (ok(h) && Array.isArray(h)) trOut.replaceChildren(...h.map((x) => liRow(`${x.n}  ${x.ip || "*"}`, x.ms == null ? "" : ms(x.ms)))); }, 400);
      const r = await call("traceroute", { host: trIn.value }); clearInterval(poll); b.disabled = false;
      say(trMsg, r, "");
      if (ok(r)) trOut.replaceChildren(...r.map((h) => liRow(`${h.n}  ${h.ip || "*"}`, h.ms == null ? "" : ms(h.ms))));
    }));
    tr.append(trRow, trMsg, trOut);

    const nRow = el("div", "pill"), nMsg = el("div", "msg");
    nRow.append(btn("Flush DNS cache", async (b) => { b.disabled = true; nMsg.className = "msg"; nMsg.textContent = "Waiting for authorization…"; const r = await call("dns_flush"); b.disabled = false; say(nMsg, r, "DNS cache flushed"); }), el("span", "sub", "Fixes sites that still load from an old address"));
    $("#dns-card").append(nRow, nMsg);

    const awake = card("Keep awake", "power", "--disk-a", "--disk-b", ""), aRow = el("div", "pill");
    tools.awakeCv = awake.cv; tools.awakeInfo = el("div", "sub"); tools.awakeAgents = el("div", "list");
    // A timed session shows what is left as a shrinking ring beside the time.
    tools.awakeRing = tpl(`<svg class="cd-ring" viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="7.5"/><circle class="cd-p" cx="10" cy="10" r="7.5" pathLength="100"/></svg>`);
    tools.awakeRing.style.display = "none"; awake.cv.before(tools.awakeRing);
    [[25, "25 min"], [50, "50 min"], [90, "90 min"], [120, "2 h"], [240, "4 h"], [0, "Until I stop it"]].forEach(([m, l]) => aRow.append(btn(l, async () => { const r = await call("awake_start", { minutes: m }); toast(ok(r) && r ? "Keeping your Mac awake" : ok(r) ? "Could not start" : errText(r, "keep the Mac awake"), !ok(r)); })));
    tools.awakeStop = btn("Stop", () => call("awake_set", { on: false }).then(failToast), "danger");
    // A timed session gets the "Add time" setting's minutes more, without a gap (the backend starts the new process first).
    tools.awakeMore = btn("Add time", async () => { const r = await call("awake_extend"); toast(ok(r) ? "Time added to the session" : errText(r)); });
    tools.awakeLog = el("div", "list");
    aRow.append(tools.awakeMore, tools.awakeStop);
    const aMin = el("input"), aCustom = el("div", "pill");
    aMin.type = "text"; aMin.placeholder = "Minutes, or until 18:30"; aMin.style.flex = "1";
    const startCustom = async () => {
      const m = minutesFrom(aMin.value);
      if (m == null) { toast("Type minutes (45), 1h 30m or a time (18:30)"); return; }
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
    call("settings_get").then((s) => { if (ok(s)) lidSw.checked = !!s.awake.lid; });
    const aLid = el("div", "row small"); aLid.style.marginTop = "10px"; aLid.append(el("span", "mut", "Also with the lid closed"), lidSw);
    const pbRow = el("div", "pill"); pbRow.style.marginTop = "10px";
    tools.powerbankBtn = btn("Power bank mode", async () => {
      const on = !tools.powerbankOn;
      const r = await call("powerbank_set", { on });
      toast(ok(r) ? (on ? "Power bank mode: charging in a bag" : "Power bank mode off") : errText(r), !ok(r));
    });
    pbRow.append(tools.powerbankBtn);
    const pbNote = el("div", "sub", "Charge a phone from the Mac in a bag: stays awake with the lid closed, screen off, stops before the battery runs out.");
    awake.append(tools.awakeInfo, tools.awakeAgents, aRow, aCustom, aLid, pbRow, pbNote, el("div", "t", "Recent sessions"), tools.awakeLog);

    const lidC = card("Lid action", "laptop", "--bad", "--disk-b", "");
    tools.lidC = lidC; tools.lidCv = lidC.cv; tools.lidInfo = el("div", "sub"); tools.lidRow = el("div", "pill"); tools.lidMsg = el("div", "msg err");
    lidC.append(tools.lidInfo, tools.lidRow, tools.lidMsg); lidC.hidden = true;

    const timer = card("Timer", "clock", "--mem-a", "--mem-b"), tRow = el("div", "pill");
    tools.timerVal = timer.cv;
    [5, 10, 25, 45].forEach((m) => tRow.append(btn(m + " min", () => call("timer_start", { secs: m * 60 }).then(failToast))));
    tools.timerMore = btn("+5 min", () => { const left = (lastDash && lastDash.timer && lastDash.timer[0]) || 0; call("timer_start", { secs: left + 300 }).then(failToast); });
    tools.timerStop = btn("Stop", async () => { const r = await call("timer_stop"); if (!done(r)) toast(errText(r), true); }, "danger");
    tRow.append(tools.timerMore, tools.timerStop);
    const tIn = el("input"), tCustom = el("div", "pill"); tIn.type = "text"; tIn.placeholder = "Minutes, or until 18:30"; tIn.style.flex = "1";
    const startTimer = async () => { const m = minutesFrom(tIn.value); if (m == null) { toast("Type minutes (45), 1h 30m or a time (18:30)"); return; } const r = await call("timer_start", { secs: m * 60 }); toast(ok(r) ? `Timer: ${dur(m * 60)}` : errText(r, "start the timer"), !ok(r)); };
    tIn.addEventListener("keydown", (e) => { if (e.key === "Enter") startTimer(); });
    tCustom.append(tIn, btn("Start", startTimer));
    timer.append(tRow, tCustom, el("div", "sub", "Notifies you when it ends. Add the Timer module to the menu bar to watch it count down."));
    const pomo = (work, rest, rounds) => async () => { const r = await call("pomodoro_start", { work, rest, rounds }); toast(done(r) ? `Pomodoro: ${work} min of focus` : errText(r, "start the Pomodoro"), !done(r)); };
    const pmRow = el("div", "pill"); pmRow.style.marginTop = "10px"; tools.pomoInfo = el("div", "sub");
    pmRow.append(btn("Pomodoro 25 / 5", pomo(25, 5, 4)), btn("50 / 10", pomo(50, 10, 3)));
    timer.append(pmRow, tools.pomoInfo);

    // The Mac toolbox: Finder and system switches that otherwise need Terminal.
    const mac = card("Mac", "wrench", "--misc-a", "--misc-b"), togs = el("div", "togs"), macMsg = el("div", "msg"), tmLine = el("div", "sub");
    const macBtn = ([id, , , label], t) => {
      const b = btn(label, async (x) => { x.disabled = true; const r = await runMac(id, label); x.disabled = false; say(macMsg, r, ok(r) ? r : ""); if (t) tools.macRefresh(); });
      if (t) b.classList.toggle("on", !!t[id]);
      return b;
    };
    tools.macRefresh = async () => {
      const [t, b] = await Promise.all([call("sys_toggles"), call("time_machine")]);
      togs.replaceChildren(...MAC_ACTIONS.map((a, i) => macBtn(a, i < 3 ? (ok(t) ? t : {}) : null)));
      set(tmLine, !ok(b) ? errText(b) : !b ? "Time Machine: not set up" : b.running ? `Time Machine: backing up${b.phase ? " (" + b.phase + ")" : ""}${b.percent != null ? " · " + Math.round(b.percent) + "%" : ""}` : "Time Machine: idle");
    };
    mac.append(togs, tmLine, macMsg);

    // What starts at login (#508): read-only; changes stay in System Settings.
    const su = card("Starts at login", "wrench", "--misc-a", "--misc-b"), suList = el("div", "list"), suMsg = el("div", "msg");
    const suRows = (items) => items.map((x) => {
      const li = liRow(`${x.name}${x.own ? " · Top Frame (this app)" : ""}${x.enabled ? "" : " · disabled"}`, [x.kind, x.program || x.path].filter(Boolean).join(" · "));
      if (x.path && x.path.startsWith("/")) li.append(btn("Reveal", async () => { const r = await call("reveal_path", { path: x.path }); if (!ok(r)) toast(errText(r), true); }, "mini"));
      return li;
    });
    const suRow = el("div", "pill");
    suRow.append(
      btn("List launch agents", async (b) => { b.disabled = true; const r = await call("startup_items"); b.disabled = false; const rows = ok(r) && Array.isArray(r) ? r : []; suList.replaceChildren(...suRows(rows)); say(suMsg, r, ok(r) ? `${rows.length} launch agents and daemons` : ""); }),
      btn("List login items", async (b) => { b.disabled = true; const r = await call("login_items"); b.disabled = false; const rows = ok(r) && Array.isArray(r) ? r : []; suList.replaceChildren(...suRows(rows)); say(suMsg, r, ok(r) ? `${rows.length} login items` : ""); }),
      btn("Login Items settings", async () => { const r = await call("open_login_settings"); if (!ok(r)) toast(errText(r), true); }));
    su.append(suRow, el("div", "sub", "Read-only: nothing is changed here. Login items are read through System Events, so macOS asks once for permission."), suList, suMsg);

    // Now playing (Music or Spotify, whichever plays; neither is ever launched).
    const np = card("Now playing", "music", "--gpu-a", "--gpu-b"), npInfo = el("div", "grow"), npRow = el("div", "np");
    let npApp = "";
    const media = (action) => async () => { if (!npApp) return; const r = await call("media", { app: npApp, action }); if (!done(r)) toast(errText(r, "control playback"), true); setTimeout(tools.npRefresh, 350); };
    npRow.append(npInfo, ...[["⏮", "previous", "Previous track"], ["⏯", "playpause", "Play or pause"], ["⏭", "next", "Next track"]].map(([g, a, name]) => { const b = btn(g, media(a), "mini"); b.setAttribute("aria-label", name); return b; }));
    np.append(npRow); np.hidden = true;
    tools.npRefresh = async () => {
      tools.npAt = Date.now();
      const r = await call("now_playing");
      npApp = ok(r) && r ? r.app : ""; np.hidden = !npApp;
      if (npApp) swap(npInfo, [r.track, r.artist, r.state].join("|"), () => [el("b", "", r.track || "Nothing playing"), el("small", "", [r.artist, r.app, r.state === "paused" ? "paused" : ""].filter(Boolean).join(" · "))]);
    };

    // Network tools: is a port open, what does a name resolve to, wake a Mac or PC on the LAN.
    const nt = card("Network tools", "wrench", "--ping-a", "--net-b"), ntMsg = el("div", "msg"), ntOut = el("div", "list");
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
      btn("Check port", (b) => busy(b, "Connecting…", async () => { const r = await call("port_check", { host: ntHost.value.trim(), port: Number(ntPort.value) }); ntOut.replaceChildren(); say(ntMsg, r, ok(r) ? `Port ${ntPort.value} is open: connected in ${ms(r)}` : ""); })),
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
        if (i === 0 && x.key && x.key !== "default" && x.key !== "custom" && x.median_ms != null) line.append(btn("Use fastest", async (b) => { b.disabled = true; const r = await call("dns_set", { preset: x.key }); b.disabled = false; say(ntMsg, r, "Fastest resolver selected"); if (done(r)) loadDns(); }, "mini"));
        return line;
      })); say(ntMsg, rows, sorted.length ? `Ranked ${sorted.length} resolvers` : "No resolvers tested");
    })));
    const tlsUrl = el("input"); tlsUrl.type = "url"; tlsUrl.placeholder = "Configured HTTPS ping target"; tlsUrl.setAttribute("aria-label", "Configured HTTPS target");
    const tlsRow = el("div", "pill"); tlsRow.append(tlsUrl, btn("Check TLS expiry", async (b) => busy(b, "Checking certificate…", async () => { const r = await call("tls_expiry", { target: tlsUrl.value.trim() }); say(ntMsg, r, ok(r) ? `${r.host}:${r.port} · expires ${new Date(r.expires_unix * 1000).toLocaleDateString()} · ${r.days_remaining} days${r.issuer ? " · issued by " + r.issuer : ""}${r.name_match ? "" : " · WARNING: the certificate does not cover this host name"}` : ""); })));
    call("settings_get").then((s) => { if (ok(s) && Array.isArray(s.ping_hosts)) tlsUrl.value = s.ping_hosts.find((x) => /^https:\/\//i.test(x)) || ""; });
    nt.append(wrapEl("pill", ntHost, ntPort), ntRow2, ntOut, el("div", "sub", "Wake-on-LAN sends a magic packet to every device on this network."), ntRow3,
      el("h3", "tool-subhead", "Resolver ranking"), dnsRow, dnsOut, el("h3", "tool-subhead", "TLS certificate"), tlsRow,
      btn("Show active connections", async (b) => busy(b, "Reading active sockets…", async () => { const r = await call("net_connections"); const rows = ok(r) && Array.isArray(r) ? r : []; const lines = rows.length ? rows.slice(0, 100).map((x) => { const li = liRow(`${x.process} · ${x.pid} · ${x.protocol}`, `${x.local} → ${x.remote}${x.state ? " · " + x.state : ""}`); li.dataset.ip = x.remote.replace(/:\d+$/, "").replace(/^\[(.*)\]$/, "$1"); return li; }) : [liRow(ok(r) ? "No active connections" : errText(r), "")];
        ntOut.replaceChildren(...lines);
        // Names come after the raw addresses (empty unless the lookup setting is on).
        const ips = [...new Set(lines.map((li) => li.dataset.ip).filter(Boolean))];
        const names = ips.length ? await call("net_names", { ips }) : null;
        if (ok(names) && names) lines.forEach((li) => { const n = names[li.dataset.ip]; if (n) li.children[0].append(` · ${n}`); });
      })), ntMsg);

    tools.hide = card("Menu bar icons", "eyeoff", "--gpu-a", "--gpu-b"); tools.hideInfo = el("div", "sub");
    const hRow = el("div", "pill");
    const hideMode = async (mode) => { const r = await call("hide_mode", { mode }); if (!ok(r)) toast(errText(r), true); };
    hRow.append(btn("Hide", () => hideMode("hidden")), btn("Reveal", () => hideMode("revealed")), btn("Reveal all", () => hideMode("all")));
    // Find a menu bar app (⌥⌘K): type, then Return or a click. A visible app is launched or brought forward; a hidden one reveals its whole section (Always hidden: everything), since there is no per-app reveal yet.
    const hFind = el("input"), hList = el("div", "list applist");
    hFind.type = "search"; hFind.placeholder = "Find a menu bar app  ⌥⌘K"; hFind.className = "find";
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
      const rows = folder ? folder.apps.map((id) => byId.get(id) || { id, name: id.split(".").pop() }) :
        appsCache.filter((a) => !q || [a.id, a.name, scopes.get(a.id)].some((key) => key?.toLowerCase().includes(q))).slice(0, q ? 40 : 8);
      hList.replaceChildren(...rows.map((a) => {
        const sec = hideCfg ? SECTION_OF(hideCfg, a.id) : "hidden", r = el("button", "li approw");
        const inFolder = scopes.get(a.id);
        r.append(appIcon(a), el("span", "grow", a.name), el("span", "tag " + sec, inFolder || SECTION_NAME[sec]));
        if (!inFolder && sec !== "visible") r.title = sec === "always" ? "Reveals everything, Always hidden included" : "Reveals the Hidden section";
        r.addEventListener("click", async () => {
          const x = inFolder || sec === "visible" ? await call("launch_app", { id: a.id }) : await call("hide_mode", { mode: sec === "always" ? "all" : "revealed" });
          if (ok(x)) closeWindow(); else toast(errText(x), true);
        });
        return r;
      }), ...(rows.length ? [] : [el("div", "sub", "No running app matches.")]));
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
      const [a, s] = await Promise.all([call("running_apps"), call("settings_get")]);
      if (ok(a)) appsCache = a.filter((x) => x.id !== "com.apple.systemuiserver");
      if (ok(s)) { hideCfg = s.hide; appFolders = s.layouts?.folders || []; }
      drawApps();
    };
    tools.hide.append(tools.hideInfo, hRow, hFind, hList);

    const more = card("Top Frame", "info", "--misc-a", "--misc-b"), mMsg = el("div", "msg"), mRow = el("div", "pill");
    mRow.append(
      diagBtn(mMsg),
      updateBtn(mMsg),
    );
    more.append(mRow, mMsg);
    const quick = card("Quick actions", "wrench", "--misc-a", "--misc-b"), qMsg = el("div", "msg"), qRow = el("div", "pill");
    qRow.append(
      btn("Copy system spec", async () => say(qMsg, await call("copy_spec"), "System spec copied")),
      btn("Screenshot", async () => { const r = await call("screenshot"); say(qMsg, r, r); }),
      btn("Reset Quick Look", async () => say(qMsg, await call("quicklook_reset"), "Quick Look cache cleared")),
      btn("Bluetooth on", async () => say(qMsg, await call("bluetooth_set", { on: true }), "Bluetooth is on")),
      btn("Bluetooth off", async () => say(qMsg, await call("bluetooth_set", { on: false }), "Bluetooth is off"))
    );
    quick.append(qRow, qMsg);
    // Everyday controls here; the network tools sit with the rest of the network on its tab.
    tools.sec.focus.append(awake, timer, np);
    tools.sec.power.append(chg, lidC, power);
    tools.sec.bar.append(tools.hide, mac, su, quick, more);
    buildToolsPlugins();
    $("#p-net").append(speed, tr, nt);
  }

  function buildMode() {
    const p = $("#p-tools"), c = card("Runtime mode", "sliders", "--misc-a", "--misc-b");
    const sel = el("select"), msg = el("div", "sub", "Normal monitoring");
    [["", "Normal"], ["gaming", "Gaming"], ["work", "Work"], ["meeting", "Meeting"], ["battery-saver", "Battery Saver"], ["cooldown", "Cooldown"]].forEach(([v, label]) => { const o = el("option", "", label); o.value = v; sel.append(o); });
    sel.setAttribute("aria-label", "Runtime mode");
    sel.addEventListener("change", async () => { sel.disabled = true; const r = await call("mode", sel.value ? { name: sel.value } : { name: "off" }); sel.disabled = false; if (!ok(r)) { toast(errText(r), true); return; } drawMode(r); });
    const undo = btn("Undo automatic switch", async () => { const r = await call("mode", { name: "undo" }); if (ok(r)) drawMode(r); else toast(errText(r), true); }); undo.hidden = true;
    const drawMode = (r) => { if (!ok(r)) return; undo.hidden = !r.automatic; const active = r.requested || ""; sel.value = active.replaceAll("_", "-"); msg.textContent = active ? `${r.effective || active} · ${r.cost || "normal"} monitoring${r.pending ? " · change pending" : ""}` : "Normal monitoring"; };
    c.append(wrapEl("pill", sel, undo), msg);
    (tools.sec?.mode || p).append(c); tools.mode = { sel, msg, draw: drawMode };
  }
  async function loadMode() { if (!tools.mode) return; const r = await call("mode"); if (ok(r)) tools.mode.draw(r); }

  function buildAgentAudit() {
    const p = $("#p-tools"), agents = card("Agent sessions", "cpu", "--cpu-a", "--cpu-b"), audit = card("Local MCP activity", "activity", "--net-a", "--net-b");
    const agentList = el("div", "list"), auditList = el("div", "list");
    agents.append(el("div", "sub", "Recent sessions, resource peaks and thermal flags"), agentList); audit.append(el("div", "sub", "Recent local tool calls"), auditList); (tools.sec?.agents || p).append(agents, audit);
    tools.agentCards = { agentList, auditList };
  }
  async function loadAgentAudit() {
    if (!tools.agentCards) return;
    const [sessions, log] = await Promise.all([call("agent_sessions"), call("mcp_audit")]);
    const rows = ok(sessions) ? [...(sessions.active || []), ...(sessions.recent || [])].slice(0, 12) : [];
    tools.agentCards.agentList.replaceChildren(...(rows.length ? rows.map((s) => { const duration = s.duration_secs == null ? "active" : dur(s.duration_secs); const peaks = `CPU ${pct(s.peak_cpu_pct)} · GPU ${pct(s.peak_system_gpu_pct)}`; const flags = s.thermal_throttling_observed ? " · thermal throttling" : ""; return liRow(`${s.name}${s.working ? " · working" : ""}${flags}`, `${duration} · ${peaks}`); }) : [liRow(ok(sessions) ? "No recent agent sessions" : errText(sessions), "")]));
    const calls = ok(log) && Array.isArray(log) ? log.slice(-12).reverse() : [];
    tools.agentCards.auditList.replaceChildren(...(calls.length ? calls.map((x) => liRow(new Date(x.ts * 1000).toLocaleTimeString() + " · " + x.tool, x.success ? "OK" : "Failed")) : [liRow(ok(log) ? "No tool calls recorded" : errText(log), "")]));
  }

  let dvrRows = [], dvrIndex = 0, historyLoaded = false;
  function buildDvr(host) {
    const p = host || $("#p-dvr"); if (!p) return;
    p.replaceChildren();
    const c = card("System history · 24 hours", "activity", "--net-a", "--net-b");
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
    const batteryCard = card("Battery health · months", "batt", "--batt-a", "--mem-b"), diskCard = card("SSD health · days", "disk", "--disk-a", "--disk-b"), powerCard = card("System power · 24 hours", "bolt", "--misc-a", "--misc-b");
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
    if (window.TopFramePlugins?.hasOpen?.(p)) acts.append(btn("Open", async (b) => { b.disabled = true; const x = await call("plugin_open", { id: p.id }); b.disabled = false; if (!ok(x)) toast(errText(x), true); }));
    if (window.TopFramePlugins?.hasGuide?.(p)) acts.append(btn("Guide", () => call("open_url", { url: p.guide })));
    r.append(info, acts); return r;
  }
  async function drawPluginSurfaces() {
    const list = await pluginList(), enabled = list.filter((p) => p.enabled);
    // Overview card
    if (ov.plugins && !ov.plugins.hidden) {
      ov.plugins.cv.textContent = enabled.length ? String(enabled.length) : "None";
      ov.plugins.listEl.replaceChildren(...(enabled.length ? enabled.map((p) => pluginRow(p)) : [el("div", "sub", "No plugins enabled. Use Manage plugins to install or enable one.")]));
    }
    // Tools tab section
    if (tools.pluginSurf) {
      tools.pluginSurf.card.cv.textContent = enabled.length ? String(enabled.length) : "None";
      tools.pluginSurf.list.replaceChildren(...(enabled.length ? enabled.map((p) => pluginRow(p, tools.pluginSurf.msg)) : [el("div", "sub", "No plugins enabled. Use Manage plugins to install or enable one.")]));
    }
  }
  const managePluginsPill = () => { const row = el("div", "pill"); row.append(btn("Manage plugins", () => call("open_settings", { section: "plugins" }))); return row; };
  /** The optional Overview card: built with the other cards, shown only when the preference is on. */
  function overviewPluginsCard() {
    const c = bodyCard("Plugins", "plug", "--temp-a", "--misc-b", "");
    c.dataset.m = "plugins"; c.dataset.orderId = "plugins"; c.tabIndex = 0;
    const grip = el("span", "drag-grip"); grip.title = "Drag to reorder"; grip.setAttribute("aria-hidden", "true"); $(".ch", c)?.append(grip);
    c.listEl = el("div", "list"); c.msgEl = el("div", "msg");
    c.body.append(el("div", "sub", "Optional: the plugins you enabled, on the dashboard."), c.listEl, managePluginsPill(), c.msgEl);
    c.hidden = true;
    return c;
  }
  /** The optional Tools-tab section: built with the other tools, shown only when the preference is on. */
  function buildToolsPlugins() {
    if (!tools.sec) return;
    const c = card("Plugins", "plug", "--temp-a", "--misc-b"), list = el("div", "list"), msg = el("div", "msg");
    c.append(el("div", "sub", "Optional: the plugins you enabled, next to the other tools."), list, managePluginsPill(), msg);
    tools.sec.plugins.append(c); tools.sec.plugins.hidden = true;
    tools.pluginSurf = { card: c, list, msg };
  }
  // A surface is drawn only while it is visible: prefs live in web storage and can change in Settings.
  function syncPluginSurfaces() {
    const ovOn = pref("ov-plugins", "") === "1", toolsOn = pref("tools-plugins", "") === "1";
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
  const appIcon = (a) => { const i = el("img", "appico"); i.alt = ""; if (a.icon) i.src = a.icon; else i.classList.add("none"); return i; };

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
    if (!v.armed) return "Off. Closing the lid sleeps the Mac as usual." + (v.auto_arm ? " It arms itself again when Top Frame starts." : " Off by default, so it stays off after a restart.");
    return `Armed${v.armed_left != null ? ` for ${dur(v.armed_left)} more` : ""}: closing the lid will ${v.action}.` + (v.skip_next ? " The next close is skipped." : "") + (v.auto_arm ? " Arms itself every time Top Frame starts." : "");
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
    platformNote(d.platform);
    const p = d.ping || { targets: [], captive: {} }, best = bestTarget(p.targets), first = best && best.last != null ? best : null, state = (p.captive || {}).state, s = d.snap;
    let cls = "off", txt = "No data", st0 = "Network details (2)";
    if (d.paused) { cls = "off"; txt = "Paused"; }
    else if (state === "offline" || (best && !first && best.samples > 0)) { cls = "bad"; txt = "Offline"; }
    else if (state === "portal") { cls = "warn"; txt = "Sign-in needed"; }
    else if (first) { const warn = d.loss_warn_pct ?? 3, bad = d.loss_bad_pct ?? 10; cls = first.loss >= bad ? "bad" : first.loss >= warn ? "warn" : ""; txt = ms(first.last); st0 = `${first.host} · ${first.loss.toFixed(first.loss > 0 && first.loss < 1 ? 1 : 0)}% loss`; }
    const st = $("#status"), sc = "status " + cls; if (st.className !== sc) st.className = sc;
    set($("#status-txt"), txt); if (st.title !== st0) st.title = st0;
    set($("#sub"), d.paused ? "Monitoring paused" : `${s.host || "This Mac"}${s.uptime ? " · up " + uptime(s.uptime) : ""}`);
    const pb = $("#b-pause"); const want = d.paused ? "play" : "pause"; if (pb.dataset.s !== want) { pb.dataset.s = want; pb.innerHTML = icon(want) + (d.paused ? "Resume" : "Pause"); }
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
    if (tools.awakeInfo) {
      const [n, total] = d.awake_stats || [0, 0];
      tools.awakeStop.hidden = !d.awake;
      tools.awakeMore.hidden = !(d.awake && d.awake_left > 0);
      set(tools.awakeCv, d.awake ? (d.awake_left != null ? dur(d.awake_left) + " left" : "On") : "Off");
      const left = d.awake && d.awake_left > 0 ? d.awake_left : null;
      tools.awakeMax = left != null ? Math.max(tools.awakeMax || 0, left) : 0;
      tools.awakeRing.style.display = left != null ? "" : "none";
      if (left != null) css(tools.awakeRing.lastChild, "strokeDashoffset", (100 * (1 - left / tools.awakeMax)).toFixed(1));
      const ag = d.agents || [], agKey = JSON.stringify(ag);
      swap(tools.awakeAgents, agKey, () => ag.map((x) => liRow(x.name, x.working ? "working" : "idle")));
      // The newest 20 finished sessions, from the local keep-awake log.
      const log = d.awake_log || [], logKey = JSON.stringify(log);
      swap(tools.awakeLog, logKey, () => (log.length ? log.map((x) => liRow(`${new Date(x.start * 1000).toLocaleString([], { dateStyle: "short", timeStyle: "short" })} · ${dur(x.secs)}`, `${x.reason} · ${x.ended}`)) : [liRow("No finished sessions yet", "")]));
      set(tools.awakeInfo, (d.awake ? (d.awake_trigger ? (d.awake_why ? d.awake_why + ": keeping the Mac awake. " : "Started by a trigger. ") : d.awake_left != null ? "Stays awake until the time is up. " : "Stays awake until you stop it. ") : "Keeps the Mac from sleeping. Pick how long. ") + (n ? `${n} session${n > 1 ? "s" : ""}, ${dur(total)} awake since launch.` : ""));
      if (tools.powerbankBtn) {
        const on = !!d.powerbank;
        tools.powerbankOn = on;
        tools.powerbankBtn.textContent = on ? "Power bank mode: on" : "Power bank mode";
        tools.powerbankBtn.classList.toggle("on", on);
      }
    }
    if (tools.lidInfo && d.lid) {
      const v = d.lid;
      tools.lidC.hidden = !v.supported;
      set(tools.lidCv, v.pending_left != null ? v.pending_left + " s" : v.armed ? (v.armed_left != null ? dur(v.armed_left) + " left" : "Armed") : "Off");
      set(tools.lidInfo, lidText(v));
      swap(tools.lidRow, lidKey(v), () => lidButtons(v, async (cmd, args) => { const r = await call(cmd, args); tools.lidMsg.textContent = ok(r) ? "" : errText(r); }));
    }
    if (tools.timerVal) { set(tools.timerVal, d.timer ? mmss(d.timer[0]) : ""); hide(tools.timerMore, !d.timer); hide(tools.timerStop, !d.timer); }
    if (tools.pomoInfo) { const m = d.pomodoro; set(tools.pomoInfo, m ? `Pomodoro: round ${m.round} of ${m.rounds}, ${m.on_break ? "break" : "focus"}. Stop ends it.` : "Pomodoro: focus and break rounds, with a notification at each switch."); }
    if (tools.npRefresh && Date.now() - (tools.npAt || 0) > 5000) tools.npRefresh();
    if (tools.hideInfo) set(tools.hideInfo, d.hide === "hidden" ? "Icons are hidden." : d.hide === "revealed" ? "Hidden icons are revealed." : "All icons are shown.");
  }

  // ------------------------------------------------------------ settings
  const MODS = [["cpu", "CPU"], ["mem", "Memory"], ["gpu", "GPU"], ["disk", "Disk"], ["net", "Network speed"], ["batt", "Battery"], ["ping", "Ping"], ["temp", "CPU temperature"], ["wifi", "Wi-Fi signal"], ["clock", "Clock"], ["timer", "Timer"], ["awake", "Keep awake (click toggles)"], ["power", "Power draw (W)"], ["fan", "Fan speed"], ["date", "Date"], ["today", "Data used today"], ["load", "Load average"], ["privacy", "Camera and mic in use"], ["vpn", "VPN status and exit location"]];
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
  const SPEEDS = [[1, "1 s"], [2, "2 s"], [3, "3 s"], [5, "5 s"], [10, "10 s"], [30, "30 s"]];
  // [id, title, icon, tile colour, lead]
  // Grouped in the sidebar under the heading in NAV_GROUP (none for the everyday ones at the top).
  const SECTIONS = [
    ["general", "General", "sliders", "#8e8e93", "Start-up, updates and units."],
    ["appearance", "Appearance", "palette", "#ff2d55", "Themes, accent colour, text size and density."],
    ["dashboard", "Dashboard", "gauge", "#30b0c7", "Simple numbers or detailed cards, and what each one shows."],
    ["menubar", "Menu bar", "menubar", "#0a84ff", "What shows in the menu bar and how it looks."],
    ["hide", "Hide icons", "eyeoff", "#af52de", "Tuck other apps' menu bar icons away until you need them."],
    ["keys", "Shortcuts", "keyboard", "#64748b", "Keyboard shortcuts that work in any app."],
    ["battery", "Battery", "batt", "#34c759", "Charge, health, what charging gently saved, the time spent on AC, and the charge limit."],
    ["awake", "Keep awake", "power", "#ff9500", "Keep the Mac from sleeping, for a while or while something runs."],
    ["powerbank", "Power bank", "batt", "#ff9f0a", "Charge a phone from the Mac in a bag without heating it up."],
    ["lid", "Lid action", "laptop", "#5856d6", "Power off or restart when you close the lid. Off by default, and off again after a restart unless you ask it to stay armed."],
    ["schedule", "Scheduled power", "clock", "#ff9500", "Power off or restart at a clock time, every day or just once. Off by default; a missed time is skipped, never run late."],
    ["ping", "Network", "activity", "#34c759", "Ping hosts, packet loss, DNS and data usage."],
    ["alerts", "Alerts", "bell", "#ff3b30", "Notifications when something needs your attention. Off by default."],
    ["dvr", "System history", "activity", "#34c759", "The last 24 hours of CPU, memory, battery and disk, with an incident report you can export."],
    ["plugins", "Plugins", "plug", "#af52de", "Local plugin panels. They read the dashboard and never leave the Mac."],
    ["about", "About", "info", "#636366", "Version, updates, backup and scripting."],
  ];
  const NAV_GROUP = { battery: "Power", ping: "Monitoring", plugins: "More" };
  /** Marks a group or row as advanced: shown only with "Show advanced settings". */
  const adv = (n) => { n.classList.add("adv"); return n; };
  let S = null, DEFAULTS = null, saveTimer = null, ctxData = {};

  // Switches the menu bar, the CLI and the dashboard also flip. Unless this page changed one,
  // the live value wins: an older copy here must not switch Pause or Hide back on a save.
  const LIVE = [[(o) => o, "paused"], [(o) => o, "bar_text_only"], [(o) => o.hide, "enabled"], [(o) => o.awake, "lid"], [(o) => o.awake, "agent_lid"], [(o) => o.schedule, "enabled"], [(o) => o.alerts, "weekly_sent"]];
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
  function row(title, sub, control) {
    const r = el("div", "set"), t = el("div", "t", title);
    if (sub) t.append(el("small", "", sub));
    const isChangedSetting = control?._settingPath && (() => { const d = control._settingPath.reduce((v, k) => v?.[k], DEFAULTS); const current = control._settingPath.reduce((v, k) => v?.[k], S); return d !== undefined && JSON.stringify(d) !== JSON.stringify(current); })();
    const isChangedPref = control?._prefKey && pref(control._prefKey, control._prefDefault) !== control._prefDefault;
    r.append(t); if (control) r.append(control);
    if (isChangedSetting || isChangedPref) {
      r.classList.add("modified"); t.append(el("span", "modified-mark", "Modified"));
      const reset = btn("Reset", () => resetRow(control), "mini"); reset.setAttribute("aria-label", `Reset ${title} to its default`); r.append(reset);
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
    i.addEventListener("change", () => { let v = Math.round(Math.min(max, Math.max(min, Number(i.value) || 0))); if (v && v < floor) v = floor; i.value = v; setv(v); save(); }); w.append(i); if (suffix) w.append(el("span", "mut small", " " + suffix)); return w;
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
    const cards = el("div", "set col"); cards.append(el("div", "t", "Cards in the detailed view"), prefChips("cards", "", CARDS, true));
    return [
      group("View",
        row("Dashboard style", "Simple shows only percentages and values, like a status board. Also on the Overview tab", viewSel),
        row("Tile size", "Compact fits three tiles per row", prefSelect([["", "Large"], ["compact", "Compact"]], "tilesize", "")),
        tiles, cards, note("Click a tile to see its details. Cards with no data on this Mac (no GPU, no battery…) stay hidden either way.")),
      group("History", row("Record local system history", "Stores 10-second samples on this Mac. Off by default; uses local disk while enabled.", onoff(S, "dvr_enabled")), row("Track agent sessions", "Local session timeline and resource peaks", onoff(S, "agent_history")), row("Memory leak window", "0 disables trend alerts; 1–24 hours of process history", amount(S, "leak_hours", 0, 24, "h")), row("Keep recordings", "Days kept on this Mac. Each day holds at most 15 MB, so the worst case is 15, 30 or 105 MB for 1, 2 or 7 days", choose([[1, "1 day"], [2, "2 days"], [7, "7 days"]], S, "dvr_days", 2))),
      group("Units",
        row("Temperature", null, prefSelect([["c", "Celsius"], ["f", "Fahrenheit"]], "temp", "c")),
        row("Network speeds", null, prefSelect([["bytes", "Bytes (MB/s)"], ["bits", "Bits (Mbit/s)"]], "units", "bytes"))),
      group("Motion", (() => { const c = prefSelect([["off", "Off"], ["snappy", "Snappy"], ["expressive", "Expressive"]], "animation", "snappy"); c.addEventListener("change", () => applyMotion()); return row("Animation speed", "Reduce motion in the dashboard and settings", c); })()),
      adv(group("Memory",
        row("Keep the dashboard ready after closing", "Reopening within this time is instant; after it, all its memory is freed. Off is lightest", select([[0, "Off"], [5, "5 s"], [15, "15 s"], [30, "30 s"], [60, "1 min"]], () => S.ui_keep_s ?? 5, (v) => (S.ui_keep_s = v))))),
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
        cb.addEventListener("change", () => { S.bar = cb.checked ? [...S.bar, id] : S.bar.filter((m) => m !== id); save(); redraw(); });
        const opts = STYLE_OPTS[id], styles = STYLES.filter(([v]) => opts && opts.includes(v));
        const sel = extra || !opts ? el("span") : select(styles, () => (styles.some(([v]) => v === S.widgets[id]) ? S.widgets[id] : "auto"), (v) => { if (v === "auto") delete S.widgets[id]; else S.widgets[id] = v; });
        if (S.bar_text_only && opts) sel.disabled = true;
        const up = btn("↑", () => { const i = S.bar.indexOf(id); if (i > 0) { [S.bar[i - 1], S.bar[i]] = [S.bar[i], S.bar[i - 1]]; save(); redraw(); } }, "mini"); up.setAttribute("aria-label", "Move up");
        const dn = btn("↓", () => { const i = S.bar.indexOf(id); if (i >= 0 && i < S.bar.length - 1) { [S.bar[i + 1], S.bar[i]] = [S.bar[i], S.bar[i + 1]]; save(); redraw(); } }, "mini"); dn.setAttribute("aria-label", "Move down");
        r.append(cb, el("span", "grow", name), sel, up, dn); up.disabled = dn.disabled = !on; return r;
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
      group("Modules", modsRow),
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
    return row("Webhook", "Also POST each shown notice as JSON (title, text, time) to an https:// address. Empty = off.", wrapEl("field-col", wrapEl("pill", hookIn, test), hookNote));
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
      group("Battery", rule("Battery below", "Only while on battery. 0 = off", "battery_low", "%", 0, 90), row("Battery full", "When it reaches 100% on the charger", onoff(A, "battery_full")), rule("Charged to", "On the charger, e.g. 80 with a charge limit. 0 = off", "battery_charged", "%", 0, 100),
        rule("Suggest a stretch on battery after", "Days on the charger at 95% or more, once per stretch. 0 = off", "drain_days", "days", 0, 30),
        rule("Remind me to calibrate every", "Months after the date logged on the Battery page, once. 0 = off", "calibrate_months", "months", 0, 12),
        row("Charger too weak", "Rated below what the Mac draws for five minutes, so the battery drains while plugged in", onoff(A, "charger_short")),
        row("Bluetooth battery low", "A connected accessory is low", onoff(A, "bluetooth_low")), rule("Bluetooth battery below", "Warns once per drop", "bluetooth_low_pct", "%", 5, 50)),
      group("Network", rule("Average ping above", "0 = off", "ping_ms", "ms", 0, 5000), rule("Packet loss above", "0 = off", "loss_pct", "%", 0, 100),
        row("Network outage", "Every host stopped answering, and when it is back", onoff(A, "outage")), row("Captive portal", null, onoff(A, "captive")),
        rule("Data used today above", "Download and upload together, once a day. 0 = off", "data_gb", "GB", 0, 10000),
        row("Wi-Fi network changed", null, onoff(A, "wifi_change")), row("VPN connected or disconnected", null, onoff(A, "vpn"))),
      group("Automatic modes", note("Automatic switches are reversible and off until enabled."), row("Meeting mode", "Switch when camera or microphone is active", onoff(S.mode_auto, "meeting")), row("Battery Saver", "Switch when unplugged", onoff(S.mode_auto, "battery")), row("Thermal Cooldown", "Switch at serious or critical thermal pressure", onoff(S.mode_auto, "thermal"))),
    ];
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
        row("Data usage per app", "A nettop reading every 5 s while traffic flows, once a minute when idle (about 20 ms of CPU each). Connections that open and close in between count as Other", onoff(S, "net_apps"))),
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
      const LANES = [["visible", "Visible", "Always shown"], ["hidden", "Hidden", "Back on reveal"], ["always", "Always hidden", "Only on reveal all"]];
      const lanes = el("div", "lanes");
      // Sorted apps that are not running stay in the editor (dimmed), so a quit app can still be moved or forgotten.
      const laneApps = () => { const on = new Set(apps.map((a) => a.id)); return [...apps, ...[...new Set([...H.visible, ...(H.hidden || []), ...H.always_hidden])].filter((id) => !on.has(id)).map((id) => ({ id, name: id.split(".").pop(), off: true }))]; };
      const forget = (id) => { H.visible = H.visible.filter((x) => x !== id); H.always_hidden = H.always_hidden.filter((x) => x !== id); H.hidden = (H.hidden || []).filter((x) => x !== id); save(); draw(); };
      // With many menu bar apps the lanes get long: a filter narrows every lane at once.
      const find = el("input", "lane-find"); find.type = "search"; find.placeholder = "Filter apps"; find.setAttribute("aria-label", "Filter apps");
      find.addEventListener("input", () => draw());
      const draw = () => lanes.replaceChildren(...LANES.map(([id, title, sub], li) => {
        const lane = el("div", "lane"); lane.append(el("div", "lane-h", title), el("small", "", sub));
        const move = (app, to) => { moveApp(H, app, to); save(); draw(); };
        const q = find.value.trim().toLowerCase();
        laneApps().filter((a) => !(S.layouts?.folders || []).some((f) => f.apps.includes(a.id)) && SECTION_OF(H, a.id) === id && (!q || a.name.toLowerCase().includes(q) || a.id.toLowerCase().includes(q))).forEach((a) => {
          const chip = el("div", a.off ? "achip off" : "achip"); chip.draggable = true; chip.tabIndex = 0; chip.title = a.off ? `${a.id} (not running)` : a.name;
          const next = btn("›", () => move(a.id, LANES[(li + 1) % 3][0]), "mini"); next.title = "Move to " + LANES[(li + 1) % 3][1]; next.setAttribute("aria-label", next.title);
          chip.append(appIcon(a), el("span", "grow", a.name), next);
          if (a.off) { const x = btn("×", () => forget(a.id), "mini"); x.title = "Forget " + a.id; x.setAttribute("aria-label", x.title); chip.append(x); }
          chip.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/plain", a.id); e.dataTransfer.effectAllowed = "move"; chip.classList.add("drag"); });
          chip.addEventListener("dragend", () => chip.classList.remove("drag"));
          chip.addEventListener("keydown", (e) => { if (e.key === "ArrowRight" || e.key === "ArrowLeft") { e.preventDefault(); move(a.id, LANES[(li + (e.key === "ArrowRight" ? 1 : 2)) % 3][0]); } });
          lane.append(chip);
        });
        lane.addEventListener("dragover", (e) => { e.preventDefault(); lane.classList.add("over"); });
        lane.addEventListener("dragleave", (e) => { if (!lane.contains(e.relatedTarget)) lane.classList.remove("over"); });
        lane.addEventListener("drop", (e) => { e.preventDefault(); lane.classList.remove("over"); const app = e.dataTransfer.getData("text/plain"); if (app && SECTION_OF(H, app) !== id) move(app, id); });
        return lane;
      }));
      redrawLanes = draw;
      draw();
      const r1 = el("div", "set col"); r1.append(el("div", "t", "Drag apps between the sections (folder apps are managed below)"), ...(laneApps().length > 8 ? [find] : []), lanes);
      const sys = el("div", "mods");
      SYS.forEach(([id, label]) => sys.append(checkLabel(label, H.system_items.includes(id), (on) => { H.system_items = H.system_items.filter((x) => x !== id); if (on) H.system_items.push(id); save(); })));
      const r2 = el("div", "set col"); r2.append(el("div", "t", "System items that stay visible"), sys);
      out.push(group("Layout", r1, r2));
    }
    if (folderEditor) out.push(group("Folders & layouts", folderEditor));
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
    const time = (k) => { const i = el("input"); i.type = "time"; i.value = hhmm(A[k] ?? 0); i.addEventListener("change", () => { const [h, m] = i.value.split(":").map(Number); if (Number.isFinite(h)) { A[k] = h * 60 + (m || 0); save(); } }); return i; };
    w.append(el("div", "t", "Schedule"), days, wrapEl("pill", el("span", "mut small", "From"), time("schedule_from"), el("span", "mut small", "to"), time("schedule_to")));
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
    ["Default", "Power off after 1 s, always. Also turns the hook and the lid page off", { action: "poweroff", delay_s: 1, when: "any", ignore_external: false, notify: false, dry_run: false, hook_enabled: false, page_enabled: false, cancel_on_open: true }],
    ["Safe", "Power off after 5 s, with a notification", { action: "poweroff", delay_s: 5, when: "any", ignore_external: false, notify: true }],
    ["Desk", "Power off after 3 s, ignored with an external display", { action: "poweroff", delay_s: 3, when: "any", ignore_external: true }],
    ["Guard", "Hard shut down at once, silently", { action: "hard", delay_s: 0, when: "any", ignore_external: false, notify: false }],
    ["Battery", "Power off after 3 s, only on battery", { action: "poweroff", delay_s: 3, when: "battery", ignore_external: false }],
  ];
  function lidGroups() {
    const L = S.lid, info = el("div", "msg"), ctl = el("div", "pill"), log = el("div", "list"), box = el("div"), helper = el("div", "pill"), hMsg = el("div", "sub");
    let key = "", hKey = null;
    const draw = (v) => {
      say(info, v, ok(v) && lidText(v));
      if (!ok(v)) return;
      if (hKey !== v.helper) {
        hKey = v.helper;
        hMsg.textContent = v.helper ? "Power helper installed: no more passwords. It stays off by default, so turn on Arm again every time Top Frame starts if you want it after a restart." : "The first time you arm, macOS asks for your password once (a small helper). Never again after that.";
        helper.replaceChildren(v.helper ? btn("Remove helper", () => act("lid_helper_remove"), "danger") : btn("Install helper now", () => act("lid_helper_install")));
      }
      if (key !== lidKey(v)) { key = lidKey(v); ctl.replaceChildren(...lidButtons(v, act)); }
      swap(log, v.log.join("\n"), () => v.log.map((l) => { const i = l.indexOf("  "); return liRow(l.slice(i + 2), l.slice(0, i)); }));
    };
    const act = async (cmd, args) => draw(await call(cmd, args));
    const poll = async () => { if (!info.isConnected) return clearInterval(timer); draw(await call("lid_status")); };
    const timer = setInterval(poll, 1000); call("lid_status").then(draw);
    const controls = () => [
      group("Action",
        row("When the lid closes", "Hard modes skip apps' save prompts: unsaved work is lost", choose(LID_ACTIONS, L, "action")),
        row("Delay", "The lid must stay shut this long", amount(L, "delay_s", 0, 60, "s")),
        row("Opening the lid cancels", "Off: the countdown keeps running; cancel it from the menu or the lid page", onoff(L, "cancel_on_open")),
        row("Notify when the countdown starts", null, onoff(L, "notify")),
        row("…with a sound", null, onoff(L, "sound")),
        row("Dry run", "Log what would happen instead of doing it. Use it to test", onoff(L, "dry_run"))),
      group("Only when",
        row("Power source", null, choose([["any", "Always"], ["battery", "On battery only"], ["ac", "On the power adapter only"]], L, "when")),
        row("Ignore with an external display", "Closing the lid at a desk then keeps the Mac running", onoff(L, "ignore_external")),
        row("Arm again every time Top Frame starts", "Off by default: the lid action stays off at launch until you turn this on. The helper arms it without a password", onoff(L, "arm_at_launch"))),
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
        row("Countdown with the page", "5-120 s, instead of the delay", amount(L, "page_secs", 5, 120, "s")))),
      group("Try it",
        (() => {
          const m = el("div", "msg");
          return wrapEl("", wrapEl("pill",
            btn("Preview countdown", async () => say(m, await call("lid_preview"), "Previewing: the menu (and the lid page) count down, then nothing happens.")),
            btn("Test the lid for 30 s", async () => say(m, await call("lid_test", { seconds: 30 }), "For 30 s, close and open the lid: each change is logged below. Nothing runs.")),
            btn("Copy diagnostic report", async () => { const r = await call("lid_report"); const c = ok(r) && (await copyText(r)); say(m, r, c ? "Report copied." : "Could not copy the report."); })), m);
        })()),
      adv(group("Presets", ...LID_PRESETS.map(([name, sub, p]) => row(name, sub, btn("Use", async () => {
        // A preset that acts with no delay or with a hard action asks first: it overwrites the choices already made.
        if (p.delay_s === 0 || p.action.startsWith("hard") || p.action === "nuke") {
          const what = (LID_ACTIONS.find(([v]) => v === p.action) || [])[1] || p.action;
          const when = p.delay_s ? `after ${p.delay_s} s` : "with no delay";
          if (!(await window.TopFrameDialogs.confirm(`The ${name} preset sets the lid action to ${what}, ${when}${p.notify === false ? ", and turns notifications off" : ""}. It replaces the lid settings you have now.`, { title: `Apply ${name}?`, confirmLabel: "Apply", danger: true }))) return;
        }
        Object.assign(L, p); save(); box.replaceChildren(...controls());
      }))))),
    ];
    box.append(...controls());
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
        hMsg.textContent = v.helper ? "Power helper installed: the action needs no password." : "The first time the schedule runs, macOS asks for your password once (a small helper). Never again after that.";
        helper.replaceChildren(v.helper ? btn("Remove helper", () => act("lid_helper_remove"), "danger") : btn("Install helper now", () => act("lid_helper_install")));
      }
      if (key !== skKey(v)) { key = skKey(v); ctl.replaceChildren(...scheduleButtons(v, act)); }
      swap(log, v.log.join("\n"), () => v.log.map((l) => { const i = l.indexOf("  "); return liRow(l.slice(i + 2), l.slice(0, i)); }));
    };
    const act = async (cmd, args) => draw(await call(cmd, args || {}));
    const poll = async () => { if (!info.isConnected) return clearInterval(timer); draw(await call("schedule_status")); };
    const timer = setInterval(poll, 1000); call("schedule_status").then(draw);
    const at = el("input"); at.type = "time"; at.value = hhmm(C.at ?? 0); at._settingPath = settingPath(C, "at");
    at.addEventListener("change", () => { const [h, m] = at.value.split(":").map(Number); if (Number.isFinite(h)) { C.at = h * 60 + (m || 0); save(); } });
    const controls = () => [
      group("Schedule",
        row("Run on a clock", "Off by default. The action happens at the time itself, not at some point after it", onoff(C, "enabled")),
        row("Time", "Local, 24-hour", at),
        row("Action", "Through the same power helper as the lid action", choose(SCHEDULE_ACTIONS, C, "action")),
        row("Repeat", "\u201cOnce\u201d waits for the next time, then switches itself off", choose(SCHEDULE_REPEAT, C, "repeat")),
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
          btn("Copy diagnostic report", async () => { const r = await call("schedule_report"); const c = ok(r) && (await copyText(r)); say(m, r, c ? "Report copied." : "Could not copy the report."); })), m);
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
    return [about, group("Export", row("Your data", "Daily download and upload as a spreadsheet, or everything the dashboard shows right now", null), exW), ...backupGroups(), adv(group("Scripting", row("Command line and URLs", "Bind them to Shortcuts, Raycast or BetterTouchTool.", null), (() => { const w = el("div", "set col"); w.append(cli); return w; })()))];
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
    if (window.__WELCOME) {
      const w = tpl(`<div class="hero-card"><div><h2>Welcome to Top Frame</h2><p>Your Mac, at a glance, in about 21 MB.</p><ol><li>CPU, memory and ping now live in your menu bar, top right.</li><li>Click any of them for the dashboard, right-click for the menu.</li><li>Allow Top Frame under <b>System Settings › Menu Bar</b> if items are hidden.</li></ol><p>Wi-Fi names need optional Location Services access. Experimental icon hiding can be enabled later in Settings › Hide icons.</p><div class="pill" data-r="act"></div><div class="msg" data-r="setup-msg"></div></div></div>`);
      const act = $("[data-r=act]", w);
      const setupMsg = $(`[data-r=setup-msg]`, w);
      act.append(btn("Open Menu Bar settings", () => call("open_menubar_settings")), btn("Optional: allow Wi-Fi name", async () => { const r = await call("wifi_name_access"); setupMsg.textContent = r === "asked" ? "Answer the macOS permission prompt." : r === "settings" ? "Enable Top Frame in Location Services." : ok(r) ? "Wi-Fi name access is ready." : errText(r); }), btn("All permissions", () => $("#permissions")?.scrollIntoView?.({ block: "start" })), btn("Got it", async () => { const r = await call("settings_set", { settings: S }); if (ok(r)) closeWindow(); else flash(errText(r)); }, "primary"));
      out.push(w);
    }
    out.push(
      group("Start-up",
        row("Launch at login", autoKnown ? null : `Unknown: ${ctxData.auto.__error}`, login),
        adv(row("Show in the Dock", "Top Frame is a menu bar app and hides its Dock icon by default", onoff(S, "dock_icon"))),
        row("Install updates automatically", "Checks every 6 hours and installs a new version while Top Frame is idle, then restarts it. Downloads are checked against the release's SHA-256 and signature", onoff(S, "update_check")),
        adv(row("Beta updates", "Also offer pre-releases", onoff(S, "update_beta")))),
      group("Timer", row("Play a sound when the timer ends", "Also at each pomodoro switch", onoff(S, "timer_sound"))),
      group("Screenshots", row("Also copy screenshots to the clipboard", "Screenshots are always saved to Downloads and shown in Finder", onoff(S, "screenshot_clipboard"))),
      group("Speed test", row("Run on a schedule", "Runs the speed test in the background and keeps each result for the Tools tab. Skipped on metered Wi-Fi and in power bank mode", (() => {
        const c = select([[0, "Off"], [1, "Every hour"], [2, "Every 2 hours"], [4, "Every 4 hours"], [6, "Every 6 hours"], [12, "Every 12 hours"], [24, "Once a day"]], () => S.speed_every_h, (v) => (S.speed_every_h = v));
        c._settingPath = settingPath(S, "speed_every_h");
        return c;
      })())),
      group("Monitoring",
        row("Pause monitoring", "Stops sampling entirely", onoff(S, "paused")),
        adv(row("Clocks", "Extra time zones, e.g. Europe/Berlin, Asia/Tokyo. The first one feeds the Clock module.", text(() => S.clocks.join(", "), (v) => (S.clocks = v.split(",")), "America/New_York, Asia/Tokyo")))),
      permissionsGroup(),
    );
    return out;
  }

  const ACCENTS = ["#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#ff453a", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff"];
  function appearanceGroups() {
    // Like prefSelect, but applies at once (and skips the settings save: these live in web storage).
    const look = (opts, k, d) => { const s = el("select"); opts.forEach(([v, l]) => { const o = el("option", "", l); o.value = v; s.append(o); }); s.value = pref(k, d); s._prefKey = k; s._prefDefault = d; s.addEventListener("change", () => { setPref(k, s.value); applyTheme(); flash("Saved"); }); return s; };
    const gal = el("div", "themes");
    const drawGal = () => gal.replaceChildren(...THEMES.map((t) => {
      const b = tpl(`<button class="theme-card"><div class="sw4"><i></i><i></i><i></i></div><div class="dots"><b></b><b></b><b></b></div><span></span><small></small></button>`);
      const [pa, ba, ac, c1, c2, c3] = t.c, sw = $(".sw4", b), i = $$("i", b), d = $$("b", b);
      sw.style.background = pa; i[0].style.background = ba; i[1].style.background = ac; i[2].style.background = c1;
      [c1, c2, c3].forEach((c, k) => (d[k].style.background = c));
      $("span", b).textContent = t.name; $("small", b).textContent = t.scheme === "auto" ? "Light and dark" : t.scheme === "dark" ? "Dark" : "Light";
      b.classList.toggle("on", t.id === pref("theme", "system")); b.setAttribute("aria-pressed", t.id === pref("theme", "system"));
      b.addEventListener("click", () => { setPref("theme", t.id); applyTheme(); drawGal(); flash("Theme: " + t.name); });
      return b;
    }));
    drawGal();
    const galRow = el("div", "set col"); galRow.append(el("div", "t", "Theme"), gal);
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
      group("Theme", galRow, note("Themes colour the dashboard and this window. The menu bar keeps macOS's own look; its colours come from the Status style and the system.")),
      group("Theme gallery", galleryHead, gallery),
      group("Look",
        row("Appearance", "For System, Graphite and High Contrast; the other themes are light or dark by design", look([["auto", "Follow the Mac"], ["light", "Light"], ["dark", "Dark"]], "appearance", "auto")),
        (() => { const w = el("div", "set col"); w.append(el("div", "t", "Accent colour"), sw); return w; })(),
        row("Text size", null, look([["90", "Smaller"], ["100", "Default"], ["110", "Larger"], ["125", "125%"], ["150", "150%"], ["200", "200%"]], "textsize", "100")),
        row("Density", "Compact fits more cards on screen", look([["", "Comfortable"], ["compact", "Compact"]], "density", "")),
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
    return [
      group("Power bank mode",
        note("Carry the Mac in a bag and charge a phone from it: Top Frame keeps it awake with the lid closed, lets the screen sleep and turns on macOS Low Power Mode. It also stops its own network probes, icon scans and process scans and reads only the battery and CPU temperature, so it adds as little heat as it can. It stops before the battery is drained or the Mac gets too hot. The dashboard's Keep awake card and `topframe powerbank on|off` switch it too."),
        row("Power bank mode", "Turn it on now", pbToggle()),
        row("Stop at this battery level", "0 = never; the Mac sleeps normally again", amount(PB, "min_battery", 0, 90, "%")),
        row("Stop if it gets too hot", "CPU temperature; 0 = never. A bag has no airflow", amount(PB, "max_temp_c", 0, 110, "°C", 50)),
        row("Let the screen sleep", "The Mac stays awake; the bag is dark anyway", onoff(PB, "screen_off")),
        row("Quiet while charging", "No pings, icon scans or process scans; reads only the battery and CPU", onoff(PB, "slow_updates")),
        row("Low Power Mode while charging", "Needs the power helper; put back when it stops", onoff(PB, "low_power")),
        row("Notify when it starts or stops", null, onoff(PB, "notify"))),
    ];
  }

  const BUILDERS = { general: generalGroups, appearance: appearanceGroups, keys: keyGroups, dashboard: dashboardGroups, menubar: menuBarGroups, ping: pingGroups, alerts: alertsGroups, awake: awakeGroups, powerbank: powerbankGroups, lid: lidGroups, schedule: scheduleGroups, hide: hideGroups, dvr: dvrGroups, plugins: pluginGroups, battery: batteryGroups, about: aboutGroups };

  const SECTION_FIELDS = {
    general: ["paused", "dock_icon", "update_check", "update_beta", "timer_sound", "clocks"], dashboard: ["dvr_enabled", "agent_history", "leak_hours", "ui_keep_s"],
    menubar: ["bar", "bar_mode", "bar_labels", "bar_interval_s", "battery_interval_s", "widgets", "bar_text_only", "menu_hide", "sep_opacity", "clock_12h", "bar_templates", "bar_thresholds", "ping_loss_in_bar", "power_full_w", "temp_full_c"],
    alerts: ["alerts", "mode_auto"], ping: ["ping_hosts", "ping_interval_s", "ping_warn_ms", "loss_warn_pct", "loss_bad_pct", "loss_window", "loss_mode", "active_interval_s", "active_burst", "dns_probe", "captive_check", "public_ip", "vpn_geo", "dns_auto_revert", "net_apps", "dns_custom", "plan_down_mbps", "plan_up_mbps", "ptr_lookups"],
    awake: ["awake"], powerbank: ["powerbank"], hide: ["hide", "layouts"], lid: ["lid"], schedule: ["schedule"], keys: ["hotkeys"], appearance: [] , about: []
  };
  const sectionPrefKeys = { dashboard: ["view", "tilesize", "tiles", "cards", "card-order", "tile-order", "units", "temp"], appearance: ["theme", "appearance", "accent", "textsize", "density", "customtheme", "animation", "lights", "theme-install"] };
  function resetSection(id, refresh) {
    if (!DEFAULTS) return;
    (SECTION_FIELDS[id] || []).forEach((key) => { if (key in DEFAULTS) S[key] = JSON.parse(JSON.stringify(DEFAULTS[key])); });
    const defaults = { view: "detailed", tilesize: "", tiles: TILE_DEFAULT, cards: "", "card-order": "", "tile-order": "", units: "bytes", temp: "c", theme: "system", appearance: "auto", accent: "", textsize: "100", density: "", customtheme: "", animation: "snappy", lights: "", "theme-install": "" };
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
    const panel = el("div", "battb"); panel.append(pctEl, bar, state, flow);
    // One advice line (#277), from the tracked data; hidden until there is something worth saying.
    const adviceEl = el("div", "sub battadvice"); adviceEl.hidden = true;
    const charge = group("Charge", panel, adviceEl);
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

    // The same charge-limit RPC as the Tools card: macOS holds the limit after Top Frame quits.
    const limRow = el("div", "pill"), limMsg = el("div", "msg");
    const limNote = el("div", "sub", "Stops charging at the level you pick, and macOS keeps it after Top Frame quits. 80% suits a Mac that stays plugged in.");
    const limit = group("Charge limit", limRow, limMsg, limNote);
    // Smart charging (#273): hold 80% for a hot pack, and top up before a set time. Shown only where macOS has a limit.
    const hotRow = row("Hold 80% while the pack is hot", "Above 35 °C on the charger, the limit drops to 80% until the pack cools below 33 °C. Then your limit comes back.", onoff(S, "hot_pack_hold"));
    const fullBy = el("input"); fullBy.type = "time"; fullBy.value = S.full_by || "";
    fullBy.addEventListener("change", () => { S.full_by = fullBy.value; save(); });
    const fullRow = row("Full by", "Charge to 100% once, about two hours before this time, while on the charger. Empty = off.", fullBy);
    const smart = group("Smart charging", hotRow, fullRow, el("div", "sub", "Holds stay between 80% and 100%, because macOS does not allow a lower limit."));
    smart.hidden = true;
    const drawLimit = (r) => {
      smart.hidden = !(ok(r) && r.supported);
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

    // What is using energy: the kernel's per-process billed energy, measured for one second on each press.
    const energyList = el("div", "list"), energyMsg = el("div", "msg"), energyRow = el("div", "pill");
    const drawEnergy = (r) => {
      energyList.replaceChildren(); energyMsg.className = "msg"; energyMsg.textContent = "";
      if (!ok(r)) { say(energyMsg, r); return; }
      const rowsOf = (rows) => (rows.length ? rows.map((x) => liRow(clean(x.name), `${x.share.toFixed(0)}%`)) : [el("div", "sub", "Nothing measurable")]);
      energyList.append(el("div", "sub", "Share of the energy used in the last second"), ...rowsOf(r.top));
      if (r.since_unplugged) {
        const mins = Math.max(1, Math.round((Date.now() / 1000 - r.unplugged_at) / 60));
        energyList.append(el("div", "sub", `Since you unplugged, about ${mins} min ago`), ...rowsOf(r.since_unplugged));
      }
    };
    energyRow.append(btn("Measure", async (b) => { b.disabled = true; energyMsg.className = "msg"; energyMsg.textContent = "Measuring for a second…"; const r = await call("energy_top"); b.disabled = false; drawEnergy(r); }, "", "bolt"));
    const energy = group("Using energy", energyRow, energyMsg, energyList, el("div", "sub", "Energy the kernel bills to each app. Press Measure to look; nothing is measured in the background."));

    // Calibration (#274): a log of the last full cycle and an opt-in reminder (Alerts). Advice only.
    // Also shows the last run Top Frame saw complete on its own (the automatic log, #274).
    const calRows = el("div", "kv"), calMsg = el("div", "msg");
    const drawCal = async () => {
      const day = S.alerts.calibrated_on, log = await call("calibration_log");
      const last = ok(log) && log.length ? log[log.length - 1] : null;
      const date = (ts) => new Date(ts).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
      calRows.replaceChildren(...kvEl([
        ["Last calibrated", day ? date(day + "T12:00") : "Not logged yet"],
        last ? ["Last run Top Frame saw", `${date(last.ts * 1000)}, from ${Math.round(last.start_pct)}% in ${hm(last.minutes)}${last.cycles != null ? ", " + last.cycles + " cycles" : ""}`] : null,
      ]).childNodes);
    };
    const calBtn = btn("I calibrated today", () => { const t = new Date(); S.alerts.calibrated_on = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`; save(); drawCal(); toast("Calibration logged"); });
    const exportCal = btn("Export calibration log", async (b) => { b.disabled = true; const r = await call("calibration_export"); b.disabled = false; if (ok(r)) toast("Calibration log saved to Downloads"); else say(calMsg, r); });
    const calib = group("Calibration", calRows, wrapEl("pill", calBtn, exportCal), calMsg, el("div", "sub", "Optional. A full run down and an uninterrupted charge to 100% keeps the percentage reading honest; it does not improve the battery's health, which macOS looks after itself. With a charge limit on, use Charge to 100% once for the cycle. Top Frame logs a run it sees complete (down to 2% on battery, then to 100% on the charger without a break) and counts the reminder from it. A reminder lives under Alerts."));
    drawCal();

    const draw = (d) => {
      const b = d && d.snap && d.snap.battery;
      const c = d && d.snap && d.snap.cycles;
      adviceEl.hidden = !(c && c.advice); adviceEl.textContent = c && c.advice ? c.advice : "";
      if (!b) {
        pctEl.textContent = "—"; state.textContent = "No battery on this Mac."; fill.style.width = "0%";
        flow.replaceChildren(); healthRows.replaceChildren(); healthNote.textContent = "";
        saveRows.replaceChildren(); acRows.replaceChildren(); saveNote.textContent = ""; acNote.textContent = "";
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
      const rateH = b.minutes ? (b.charging ? 100 - b.percent : b.percent) / (b.minutes / 60) : null;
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
        c && c.parked_hours >= 1 ? ["At 95%+ on AC", (c.parked_hours >= 48 ? `${(c.parked_hours / 24).toFixed(1)} days` : `${Math.round(c.parked_hours)} h`) + " in a row" + (c.parked_hours >= 72 ? " · a stretch on battery helps the pack" : "")] : null,
        c ? ["Daily average on AC", `${c.ac_hours_per_day.toFixed(1)} h`] : null,
        c ? ["Average AC power", `${c.avg_ac_w.toFixed(1)} W`] : null,
        c ? ["Energy on AC", `${c.energy_wh.toFixed(1)} Wh`] : null,
        c ? ["Tracked", `${Math.round(c.tracked_days)} days, since ${c.since}`] : null,
        c ? ["Samples", `${Number(c.samples).toLocaleString()} (${c.reset_gaps} counter reset${c.reset_gaps === 1 ? "" : "s"})`] : null,
      ]).childNodes);
      acNote.textContent = c
        ? "Measured while Top Frame was running, so time with the app closed is not counted; the daily average divides by the days that logged samples. Counters that reset are skipped rather than guessed."
        : "";
    };
    // Live while the page is open, and quiet again once it is gone.
    const timer = setInterval(async () => {
      if (!charge.isConnected) return clearInterval(timer);
      const d = await call("dash"); if (ok(d)) draw(d);
    }, 2000);
    call("dash").then((d) => ok(d) && draw(d));
    return [charge, health, trend, savings, ac, limit, smart, energy, calib];
  }

  // System history and Plugins used to be dashboard tabs; they live here now.
  function dvrGroups() {
    const host = el("div", "dvr-host");
    buildDvr(host); loadDvr(true);
    return [host];
  }
  function pluginGroups() {
    const host = el("div", "dvr-host");
    buildPlugins(host); loadPlugins();
    return [host];
  }

  async function buildSettings() {
    document.body.classList.add("solid", "settings-body");
    S = await call("settings_get");
    if (!ok(S)) { root.textContent = "Could not load settings: " + errText(S); return; }
    applyInstalledTheme(S.theme_install);
    S.clocks = S.clocks || []; S.widgets = S.widgets || {}; S.mode_auto = S.mode_auto || { meeting: false, battery: false, thermal: false }; S.layouts = S.layouts || { folders: [], snapshots: {}, internal: "", external: "" }; base = snapLive(S);
    const [defs, auto, hide, dash, hotkeys] = await Promise.all([call("settings_defaults"), call("autostart_get"), call("hide_status"), call("dash"), call("hotkeys_default")]);
    DEFAULTS = ok(defs) ? defs : null;
    const appsR = ok(hide) && hide.supported ? await call("running_apps") : null, apps = ok(appsR) ? appsR : null;
    ctxData = { auto, hide, apps, hotkeys: ok(hotkeys) ? hotkeys : [], version: ok(dash) ? dash.version : "", platform: ok(dash) ? dash.platform : null };

    const shell = tpl(`<div class="shell"><aside class="side"><div class="brand">${brandLogo}<div><b>Top Frame</b><span data-r="ver"></span></div></div><div data-r="nav" style="display:contents"></div></aside><div class="content" data-r="content"></div></div>`);
    const r = refs(shell); set(r.ver, ctxData.version ? "Version " + ctxData.version : "");
    let cur = "general";
    const show = (id) => {
      cur = id;
      const [, title, , , lead] = SECTIONS.find((s) => s[0] === id);
      $$(".nav", shell).forEach((n) => n.classList.toggle("on", n.dataset.id === id));
      r.content.classList.remove("q"); // cards rise in again (not while typing a search)
      const groups = BUILDERS[id]();
      const heading = wrapEl("settings-heading", el("h1", "", title), btn("Reset section", async () => { if (!(await window.TopFrameDialogs.confirm(`Reset the ${title} settings to their defaults? This cannot be undone.`, { title: `Reset ${title}?`, confirmLabel: "Reset", danger: true }))) return; resetSection(id, () => show(id)); }, "mini"));
      r.content.replaceChildren(heading, el("p", "lead", lead), ...groups);
      const changed = !!$$(".modified", r.content).length;
      const nav = $(`.nav[data-id=${id}]`, shell); if (nav) { nav.classList.toggle("changed", changed); nav.title = changed ? "Has settings changed from defaults" : title; }
      r.content.scrollTop = 0;
      try { sessionStorage.setItem("bw-section", id); } catch (_) { /* private mode */ }
    };
    SECTIONS.forEach(([id, title, ico, color]) => {
      if (NAV_GROUP[id]) r.nav.append(el("div", "nav-h", NAV_GROUP[id]));
      const n = tpl(`<button class="nav" data-id="${id}"><div class="ib sq" style="--t:${color}">${icon(ico)}</div><span></span></button>`); $("span", n).textContent = title; n.addEventListener("click", () => show(id)); r.nav.append(n);
    });
    // Fewer choices by default: the rarely needed ones wait behind one switch.
    const advSw = checkbox("sw sm", pref("adv", "") === "1");
    const applyAdv = () => r.content.classList.toggle("adv-on", advSw.checked);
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
    saveStatus.setAttribute("role", "alert");
    root.replaceChildren(shell, Object.assign(el("div", "saved"), { id: "saved" }), saveStatus);
    let start = "general"; try { start = window.__WELCOME ? "general" : window.__FOCUS || sessionStorage.getItem("bw-section") || "general"; } catch (_) { /* ignore */ }
    show(SECTIONS.some((s) => s[0] === start) ? start : start === "backup" ? "about" : "general");
  }

  // ------------------------------------------------------------ boot
  // World clocks live in the settings, which another window can change: re-read them every 5 s, and keep
  // the last good list when a read fails instead of blanking the card (#109, #122).
  let clocksCache = null, clocksAt = 0, clocksLast = [], pendingFocus = null;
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
    if (ok(s)) clocksLast = Array.isArray(s.clocks) ? s.clocks : []; else if (clocksCache === pending) clocksCache = null;
    d.clocks = clocksLast;
    if (smart == null) { smart = ""; call("smart").then((r) => { if (ok(r) && r) smart = r; }); }
    if (window.__FOCUS && !focusModule.done) { focusModule.done = true; pendingFocus = window.__FOCUS; }
    scheduleRender(d);
    shown();
  }
  // A dashboard kept ready after closing comes back: fresh data first, then the window shows.
  window.__reopen = async (f) => {
    window.__hidden = false; shown.done = false; clocksCache = null; // world clocks may have changed meanwhile
    if (f) { focusModule.done = true; pendingFocus = f; } // applied after the fresh render, not under the old one (#121)
    await tickOnce(); // straight away, even if an older tick is still waiting for its answer
    tools.loadApps?.(); // the menu bar app list may have changed while the dashboard was away
    const a = $(".app"); if (a) { a.style.animation = "none"; void a.offsetWidth; a.style.animation = ""; } // materialise again
  };
  applyTheme(); applyMotion();
  if (VIEW === "settings") buildSettings();
  else { buildPopover(); tick(); setInterval(tick, 1000); }
})();
