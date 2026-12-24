/* Top Frame 5.0 launch bits shared by every page: the Christmas Eve countdown (the big one on the
   release page, the home hero launch bar and the short chip in the 5.0 nav tab) and the
   Let-it-snow toggle. Nothing here is needed to read a page. */
(() => {
  "use strict";
  const ready = (fn) => (document.readyState === "loading" ? document.addEventListener("DOMContentLoaded", fn, { once: true }) : fn());

  // --- the Christmas Eve countdown -------------------------------------------------------------
  const pad = (n) => String(n).padStart(2, "0");
  function tickCountdowns(boxes) {
    let running = false;
    const now = Date.now();
    for (const box of boxes) {
      // Released before midnight west of the publisher: the build knows, the visitor's clock does not.
      const out = box.hasAttribute("data-out"), ms = out ? 0 : new Date(box.dataset.xmas).getTime() - now;
      if (ms > 0) running = true;
      if (box.hasAttribute("data-cd-short")) { // the little chip inside the 5.0 nav tab
        if (ms > 0) {
          const s = Math.floor(ms / 1000), d = Math.floor(s / 86400), h = Math.floor(s / 3600) % 24;
          box.textContent = d > 0 ? d + "d " + h + "h" : h + "h " + Math.floor(s / 60) % 60 + "m";
        } else box.textContent = "out now";
        box.hidden = !(ms > 0 || out);
        continue;
      }
      const clock = box.querySelector(".rel-clock, .hero-launch-clock");
      // The clock alone never claims the release is out: is-out and data-out come from the build, which
      // knows the latest published version (Pages rebuilds when a release is published).
      if (!(ms > 0)) { box.classList.remove("is-ready"); box.classList.add("is-past"); if (clock) clock.hidden = true; continue; }
      const cells = {};
      box.querySelectorAll("[data-cd]").forEach((el) => { cells[el.dataset.cd] = el; });
      const s = Math.floor(ms / 1000);
      const v = { d: Math.floor(s / 86400), h: Math.floor(s / 3600) % 24, m: Math.floor(s / 60) % 60, s: s % 60 };
      for (const k in v) if (cells[k]) cells[k].textContent = pad(v[k]);
      box.classList.add("is-ready");
      if (clock) clock.hidden = false;
    }
    return running;
  }
  // Every second while a big clock is on screen, once a minute for the chip, not at all in a hidden tab or after launch.
  ready(() => {
    const boxes = document.querySelectorAll("[data-xmas]"), seen = new Set();
    let timer;
    const run = () => {
      clearTimeout(timer);
      if (document.hidden || !tickCountdowns(boxes)) return;
      const step = seen.size || !window.IntersectionObserver ? 1000 : 60000;
      timer = setTimeout(run, step - Date.now() % step);
    };
    run();
    document.addEventListener("visibilitychange", run);
    if (window.IntersectionObserver) {
      const io = new IntersectionObserver((es) => { es.forEach((e) => (e.isIntersecting ? seen.add(e.target) : seen.delete(e.target))); run(); });
      boxes.forEach((b) => { if (!b.hasAttribute("data-cd-short")) io.observe(b); });
    }
  });

  // --- live demos: the app starts when its frame is about to scroll into view. The browser's own
  // loading="lazy" starts it up to 2500px early, which cost phones a full copy of the app on page load.
  ready(() => {
    const load = (f) => { if (!f.getAttribute("src")) f.src = f.dataset.src; };
    const frames = document.querySelectorAll("iframe[data-near]");
    if (!window.IntersectionObserver) { frames.forEach(load); return; }
    const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { io.unobserve(e.target); load(e.target); } }), { rootMargin: "500px 0px" });
    frames.forEach((f) => io.observe(f));
  });

  // --- Let it snow: full-page snowfall, remembered between pages and visits ---------------------
  const KEY = "top-frame-snow";
  const still = !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  let layer = null;
  function buildLayer() {
    if (layer) return layer;
    layer = document.createElement("div");
    layer.className = "snow-layer" + (still ? " still" : "");
    layer.setAttribute("aria-hidden", "true");
    const n = still ? 16 : (window.innerWidth < 640 ? 22 : 34);
    for (let i = 0; i < n; i++) {
      const s = document.createElement("span");
      if (i % 4 !== 0) s.className = "dot"; else s.textContent = i % 8 === 0 ? "❄" : "❅";
      const left = Math.max(0, Math.min(99, (i / n) * 100 + (Math.random() * 4 - 2)));
      const size = (0.55 + Math.random() * 0.85).toFixed(2);
      if (still) {
        s.style.cssText = "left:" + left.toFixed(1) + "%;top:" + (4 + Math.random() * 88).toFixed(1) + "%;font-size:" + size + "em;opacity:" + (0.35 + Math.random() * 0.35).toFixed(2) + ";";
      } else {
        const dur = 7 + Math.random() * 9;
        s.style.cssText = "left:" + left.toFixed(1) + "%;font-size:" + size + "em;animation-duration:" + dur.toFixed(1) + "s;animation-delay:" + (-Math.random() * dur).toFixed(1) + "s;--drift:" + Math.round((Math.random() * 2 - 1) * 9) + "vw;";
      }
      layer.append(s);
    }
    // On a page with the photo hero, snow falls in its sky, behind the words and buttons; elsewhere behind the page.
    (document.querySelector(".hero-landscape") || document.body).append(layer);
    return layer;
  }
  function syncButtons(on) {
    document.querySelectorAll(".snow-toggle").forEach((b) => {
      const label = on ? "Turn off snow" : "Let it snow";
      b.setAttribute("aria-pressed", on ? "true" : "false");
      b.setAttribute("aria-label", label); // same words as the visible label
      const t = b.querySelector(".snow-toggle-txt");
      if (t) t.textContent = label;
    });
  }
  function setSnow(on, save) {
    document.documentElement.classList.toggle("snowing", on);
    if (on) buildLayer();
    if (layer) layer.hidden = !on;
    syncButtons(on);
    if (save) { try { localStorage.setItem(KEY, on ? "1" : "0"); } catch (_) { /* private mode */ } }
  }
  ready(() => {
    const toggles = document.querySelectorAll(".snow-toggle");
    if (toggles.length) {
      toggles.forEach((b) => b.addEventListener("click", () => setSnow(!document.documentElement.classList.contains("snowing"), true)));
      let saved = null;
      try { saved = localStorage.getItem(KEY); } catch (_) { /* private mode */ }
      setSnow(saved === "1", false);
    }
    // other pages in the same visit stay in sync when snow is toggled
    window.addEventListener("storage", (e) => { if (e.key === KEY) setSnow(e.newValue === "1", false); });
  });
})();
