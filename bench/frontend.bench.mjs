/**
 * Boot and steady-state frontend benchmark for the Top Frame dashboard.
 *
 * Loads the real ui/index.html + mock.js backend into jsdom and measures:
 *   - eval -> first render (boot, includes buildPopover + the first dash round-trip)
 *   - per-tick scheduled-render time (the 1 s tick's render path)
 *   - per-tick IPC (dash + settings_get) time
 *
 * Not a layout/paint profile: jsdom has no rasterizer. Use it to compare the JS cost of the
 * render path before/after a change, not to judge the feel of the app.
 *
 * Usage: node bench/frontend.bench.mjs [ticks] ["simple"]
 *   ticks  seconds of steady-state to record (default 10; the app ticks at 1 s)
 *   simple  optional: run the Simple view (the updateTiles path) instead of the detailed Overview
 */
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";

const TICKS = Math.max(3, Math.floor(Number(process.argv[2] || 10)));
// Optional second arg: "simple" runs the Simple view (which is the updateTiles/render-loop path this pass optimizes).
const SIMPLE = process.argv[3] === "simple";
const uiUrl = new URL("../ui/", import.meta.url);
const read = (f) => readFileSync(new URL(f, uiUrl), "utf8");
const html = read("index.html").replace(/<script[^>]*><\/script>/g, "");

const dom = new JSDOM(html, {
  url: "http://127.0.0.1/index.html#mock",
  runScripts: "dangerously",
  pretendToBeVisual: true,
});
const { window } = dom;
// jsdom lacks a few browser globals that app/mock code touches.
window.structuredClone = globalThis.structuredClone;
window.TextEncoder = globalThis.TextEncoder;
window.TextDecoder = globalThis.TextDecoder;

// jsdom lacks a handful of browser APIs the app calls (motion, focus, hit-testing).
window.matchMedia = window.matchMedia || ((q) => ({ matches: false, media: q, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, onchange: null }));
window.Element.prototype.scrollIntoView = window.Element.prototype.scrollIntoView || function () {};
if (SIMPLE) window.localStorage.setItem("bw-view", "simple");

// Time every scheduled render (scheduleRender -> requestAnimationFrame -> render).
const renders = []; // { t, ms } — timestamp of when it ran, and how long it took
const origRAF = window.requestAnimationFrame.bind(window);
window.requestAnimationFrame = (cb) => origRAF((t) => { const t0 = performance.now(); cb(t); renders.push({ t: t0, ms: performance.now() - t0 }); });

// Time IPC round trips per command (the mock answers synchronously: this measures wiring, not the real backend).
const ipc = new Map();
for (const f of ["mock.js", "dialogs.js", "plugins.js", "layouts.js"]) window.eval(read(f));
const origInvoke = window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke = async (name, a) => {
  const cmd = (a && a.cmd) || name;
  const t0 = performance.now();
  const r = await origInvoke(name, a);
  const arr = ipc.get(cmd) || []; arr.push(performance.now() - t0); ipc.set(cmd, arr);
  return r;
};

const t0 = performance.now();
window.eval(read("app.js"));
const t2 = performance.now();

// Boot: first render lands when the header shows data again ("Starting…" until then).
const bootDeadline = performance.now() + 15000;
while (performance.now() < bootDeadline) {
  const sub = window.document.getElementById("sub");
  if (sub && sub.textContent.trim() !== "Starting…") break;
  await new Promise((r) => setTimeout(r, 2));
}
const bootMs = performance.now() - t0;
// Smoke check: the dashboard actually rendered (this is what makes the bench a de-facto test).
// Default (detailed) view: the Overview cards are built; the health card is always on.
const overlay = window.document.getElementById("p-ov");
const sub = window.document.getElementById("sub")?.textContent?.trim();
if (SIMPLE) {
  const tiles = window.document.querySelectorAll("#p-ov .tile").length;
  if (!tiles) { console.error("FAIL: no tiles rendered after boot (simple view)"); process.exit(1); }
  console.log(`  smoke: ${tiles} tiles, header "${sub}"`);
} else {
  const health = window.document.querySelector("#p-ov .card.health-card");
  if (!health || health.classList.contains("off")) { console.error("FAIL: health card not rendered after boot"); process.exit(1); }
  if (!overlay || !overlay.children.length) { console.error("FAIL: Overview pane is empty"); process.exit(1); }
  if (!sub || sub === "Starting…") { console.error("FAIL: header did not resolve"); process.exit(1); }
  console.log(`  smoke: overview has ${overlay.children.length} children, header "${sub}"`);
}
console.log(`  app.js eval+boot-DOM: ${(t2 - t0).toFixed(1)} ms`);

const steadyStart = performance.now();
const steadyStartRenders = renders.length;
const dashStart = (ipc.get("dash") || []).length;

// Steady state: let the 1 s tick run for ~TICKS ticks (the app ticks at 1 s).
await new Promise((r) => setTimeout(r, TICKS * 1050));

const steady = renders.slice(steadyStartRenders).filter((x) => x.t >= steadyStart);
const pct = (xs, p) => xs.length ? [...xs].sort((a, b) => a - b)[Math.floor((xs.length - 1) * p)] : NaN;
const mean = (xs) => xs.reduce((a, b) => a + b, 0) / (xs.length || 1);
const summary = (xs, label) => {
  const m = mean(xs), med = pct(xs, 0.5), p95 = pct(xs, 0.95);
  console.log(`${label}: n=${xs.length}  mean=${m.toFixed(2)} ms  p50=${med.toFixed(2)}  p95=${p95.toFixed(2)}`);
};
console.log(`boot: ${bootMs.toFixed(1)} ms eval -> first render`);
summary(steady.map((x) => x.ms), "steady-state scheduled render");
const dashTimes = (ipc.get("dash") || []).slice(dashStart);
summary(dashTimes, "dash IPC per tick");
const settingsTimes = ipc.get("settings_get") || [];
console.log(`settings_get: n=${settingsTimes.length} (every ~5 ticks)`);
console.log(`renders recorded in window: ${steady.length} (expected ~${TICKS}; lower = rAF-deferred renders held by scroll/fade guard)`);
window.close();
process.exit(0);
