// Headless UI smoke test: loads the real dashboard (ui/app.js + mock.js) in jsdom with the #mock
// backend and exercises features that node --check cannot: runtime ReferenceErrors, DOM building,
// tab switching, command palette, and the settings window. No browser needed.
"use strict";
let JSDOM;
try { ({ JSDOM } = require("jsdom")); }
catch (_) { console.log("skip: jsdom is not installed (npm ci brings it in)"); process.exit(0); }
const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "..");
const UI = path.join(ROOT, "ui");
const read = (f) => fs.readFileSync(path.join(UI, f), "utf8");
const ORDER = ["mock.js", "dialogs.js", "plugins.js", "layouts.js", "app.js"];

let pass = 0, fail = 0;
const errors = [];
const ok = (name, cond, extra = "") => {
  if (cond) { pass++; console.log(`  ok  ${name}`); }
  else { fail++; console.log(`FAIL  ${name}${extra ? " — " + extra : ""}`); }
};

async function loadUI(hash) {
  const errs = [];
  const dom = new JSDOM(read("index.html"), {
    url: "http://localhost/" + hash,
    runScripts: "outside-only",
    pretendToBeVisual: true,
  });
  const { window } = dom;
  window.addEventListener("error", (e) => errs.push("window.error: " + (e.error && e.error.stack || e.message)));
  window.addEventListener("unhandledrejection", (e) => errs.push("unhandledrejection: " + (e.reason && e.reason.stack || e.reason)));
  const origErr = window.console.error;
  window.console.error = (...a) => { errs.push("console.error: " + a.join(" ")); origErr.apply(window.console, a); };
  window.matchMedia = (q) => ({ matches: false, media: q, addListener() {}, removeListener() {}, addEventListener() {}, removeEventListener() {}, dispatchEvent() { return false; } });
  if (!window.structuredClone) window.structuredClone = (o) => JSON.parse(JSON.stringify(o));
  // jsdom does not implement Element.animate (WebKit does). Polyfill it so dissolve() and other
  // animations complete, which the tab/section switching depends on.
  if (!window.Element.prototype.animate) {
    window.Element.prototype.animate = function (keyframes, opts) {
      const anim = { onfinish: null, oncancel: null, cancel() { this.oncancel && this.oncancel(); }, finish() { this.onfinish && this.onfinish(); } };
      const dur = (opts && opts.duration) || 0;
      setTimeout(() => anim.onfinish && anim.onfinish(), Math.min(dur, 20));
      return anim;
    };
  }
  for (const f of ORDER) {
    try { window.eval(read(f)); }
    catch (e) { errs.push(`${f} threw: ${e.stack || e.message}`); }
  }
  await new Promise((r) => setTimeout(r, 700));
  return { window, document: window.document, errors: errs };
}

(async () => {
  console.log("\n— popover dashboard (#mock)");
  let { window, document: doc, errors: e1 } = await loadUI("#mock");
  errors.push(...e1);
  const $ = (s) => doc.querySelector(s);
  const $$ = (s) => [...doc.querySelectorAll(s)];
  ok("no runtime errors during boot", e1.length === 0, e1.slice(0, 3).join(" | "));
  ok("mock backend is wired", !!window.__TAURI__ && !!window.__TAURI__.core.invoke);
  ok("popover shell built", !!$("#root .app"));
  ok("header title present", /Top Frame/.test(($("#root .ttl b") || {}).textContent || ""));
  ok("tab bar has four tabs", $$(".seg button[data-t]").length === 4);
  ok("overview pane is active", $("#p-ov") && $("#p-ov").classList.contains("on"));
  ok("an Overview card or tile rendered", $$("#p-ov .tile, #p-ov .card").length > 0);

  console.log("\n— tab switching & content");
  for (const [id, label] of [["net", "Network"], ["proc", "Processes"], ["tools", "Tools"], ["ov", "Overview"]]) {
    const btn = $(`button[data-t="${id}"]`);
    if (btn) btn.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
    await new Promise((r) => setTimeout(r, 180));
    ok(`tab ${label} activates`, $(`#p-${id}`) && $(`#p-${id}`).classList.contains("on"));
    ok(`tab ${label} has content`, ($(`#p-${id}`) || {}).textContent.trim().length > 0);
  }

  console.log("\n— overview renders live stats");
  const ovText = ($("#p-ov") || {}).textContent || "";
  ok("overview shows a CPU reading", /CPU|cpu|\d+%/.test(ovText));
  ok("overview shows memory", /Mem|mem|RAM|\d+\.\d+ GB/.test(ovText));

  console.log("\n— overview interactions");
  // Customize opens the panel that ticks tiles and cards.
  const cust = $$("button").find((b) => /Customize/.test(b.textContent));
  if (cust) {
    cust.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
    await new Promise((r) => setTimeout(r, 120));
    ok("Customize opens its panel", $("#ov-custom") && !$("#ov-custom").hidden);
  } else ok("Customize button present", false);
  // Double-click a card header opens the more-stats pop-out; Escape closes it.
  const cardHead = $(".card[data-order-id] .ch");
  if (cardHead) {
    cardHead.dispatchEvent(new window.MouseEvent("dblclick", { bubbles: true }));
    await new Promise((r) => setTimeout(r, 200));
    ok("double-clicking a card opens the pop-out", $(".ov-pop") && !$(".ov-pop").hidden);
    doc.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await new Promise((r) => setTimeout(r, 150));
    ok("Escape closes the pop-out", !$(".ov-pop") || $(".ov-pop").hidden);
  } else ok("a card header exists to double-click", false);

  console.log("\n— processes filter");
  $(`button[data-t="proc"]`).dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
  await new Promise((r) => setTimeout(r, 250));
  const pf = $(".proc-find");
  if (pf) {
    pf.value = "chrome";
    pf.dispatchEvent(new window.Event("input", { bubbles: true }));
    await new Promise((r) => setTimeout(r, 250));
    ok("process filter accepts typing without error", e1.length === 0, e1.slice(0, 2).join(" | "));
  } else ok("process filter input exists", false);

  console.log("\n— command palette (⌘K)");
  doc.dispatchEvent(new window.KeyboardEvent("keydown", { key: "k", metaKey: true, bubbles: true }));
  await new Promise((r) => setTimeout(r, 350));
  ok("command palette opens on ⌘K", !!$(".cmdk"));
  const cmdkInput = $(".cmdk input");
  if (cmdkInput) {
    cmdkInput.value = "theme";
    cmdkInput.dispatchEvent(new window.Event("input", { bubbles: true }));
    await new Promise((r) => setTimeout(r, 200));
    ok("palette shows filtered commands", $(".cmdk .cmdk-l").children.length > 0);
    // Pick the first theme command: it applies the theme and rewrites the CSS variables on <html>.
    const first = $(".cmdk .cmdk-l button");
    if (first) {
      const before = doc.documentElement.style.cssText;
      first.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
      await new Promise((r) => setTimeout(r, 250));
      ok("applying a theme rewrites the CSS variables", doc.documentElement.style.cssText !== before || doc.documentElement.dataset.theme);
    }
  }
  doc.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await new Promise((r) => setTimeout(r, 200));
  ok("palette closes on Escape", !$(".cmdk:not(.out)"));

  console.log("\n— pure helpers exposed for self-test");
  ok("__minutesFrom is exposed", typeof window.__minutesFrom === "function");
  if (typeof window.__minutesFrom === "function") {
    ok("minutesFrom('1h30m') === 90", window.__minutesFrom("1h30m") === 90);
    ok("minutesFrom('90') === 90", window.__minutesFrom("90") === 90);
    ok("minutesFrom('25h') === null", window.__minutesFrom("25h") === null);
    ok("minutesFrom('1h 75m') === null", window.__minutesFrom("1h 75m") === null);
  }

  console.log("\n— settings window (#mock-settings)");
  let s = await loadUI("#mock-settings");
  errors.push(...s.errors);
  const $s = (q) => s.document.querySelector(q);
  const $$s = (q) => [...s.document.querySelectorAll(q)];
  ok("no runtime errors building settings", s.errors.length === 0, s.errors.slice(0, 3).join(" | "));
  ok("settings shell built", !!$s(".shell") || !!$s(".side"));
  ok("settings nav items built", $$s(".nav").length > 0);
  ok("settings content built", !!$s(".content"));
  // Open a couple of settings sections by clicking their nav buttons.
  for (const nav of $$s(".nav")) {
    const id = nav.dataset.id;
    nav.dispatchEvent(new s.window.MouseEvent("click", { bubbles: true }));
    await new Promise((r) => setTimeout(r, 60));
  }
  ok("clicking every settings nav item builds without error", s.errors.length === 0, s.errors.slice(0, 3).join(" | "));

  console.log(`\n${pass} passed, ${fail} failed, ${errors.length} captured errors`);
  if (errors.length) console.log("\nErrors:\n" + errors.slice(0, 20).join("\n"));
  process.exit(fail || errors.length ? 1 : 0);
})();
