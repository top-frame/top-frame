/* Top Frame 5.0 release page (web/templates/whatsnew.html only): scroll progress, the live menu-bar
   strip, the plugin-tile spotlight, the Overview tiles that reorder, the Homebrew and share copy
   buttons, the theme toggle, the quick-jump palette (⌘K), the tour video, and smooth in-page links.
   Content never waits on this script: nothing is hidden until it runs, and prefers-reduced-motion
   turns the motion off. */
(() => {
  "use strict";
  const reduced = !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  const ready = (fn) => (document.readyState === "loading" ? document.addEventListener("DOMContentLoaded", fn, { once: true }) : fn());

  ready(() => {
    // --- scroll progress line --------------------------------------------------------------
    const bar = document.querySelector(".rel-progress");
    if (bar) {
      let raf = 0;
      const update = () => {
        raf = 0;
        const max = document.documentElement.scrollHeight - window.innerHeight;
        bar.style.setProperty("--p", (max > 0 ? Math.min(1, Math.max(0, window.scrollY / max)) : 0).toFixed(4));
      };
      const onScroll = () => { if (!raf) raf = requestAnimationFrame(update); };
      window.addEventListener("scroll", onScroll, { passive: true });
      window.addEventListener("resize", onScroll);
      update();
    }

    // --- the live menu-bar strip -------------------------------------------------------------
    const live = {
      cpu: document.querySelector('[data-live="cpu"]'),
      mem: document.querySelector('[data-live="mem"]'),
      ping: document.querySelector('[data-live="ping"]'),
    };
    if (!reduced && live.cpu) {
      const rnd = (lo, hi) => lo + Math.random() * (hi - lo);
      const set = (el, text) => {
        if (!el || el.textContent === text) return;
        el.textContent = text;
        el.classList.add("tick");
        setTimeout(() => el.classList.remove("tick"), 480);
      };
      setInterval(() => {
        set(live.cpu, Math.round(rnd(9, 58)) + "%");
        set(live.mem, Math.round(rnd(38, 51)) + "%");
        set(live.ping, Math.round(rnd(9, 32)) + " ms");
      }, 1600);
    }

    // --- plugin tiles: one spotlight at a time ------------------------------------------------
    const plugs = [...document.querySelectorAll(".art-plug .plug")];
    if (!reduced && plugs.length) {
      let at = 4;
      const step = () => {
        plugs.forEach((p, i) => p.classList.toggle("on", i === at));
        at = (at + 1 + Math.floor(Math.random() * 3)) % plugs.length;
      };
      step();
      setInterval(step, 1500);
    }

    // --- Overview tiles that reorder (FLIP) ---------------------------------------------------
    const board = document.getElementById("ov-board");
    if (board && board.children.length > 1 && !reduced && typeof Element.prototype.animate === "function") {
      const swap = () => {
        const kids = [...board.children];
        const before = new Map(kids.map((k) => [k, k.getBoundingClientRect()]));
        board.append(kids[0]); // first tile goes to the end; the rest slide up into place
        kids.forEach((k) => {
          const a = before.get(k), b = k.getBoundingClientRect();
          const dx = a.left - b.left, dy = a.top - b.top;
          if (dx || dy) k.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 680, easing: "cubic-bezier(.2,.8,.2,1)" });
        });
      };
      let stop = false;
      const tick = () => { if (!stop && document.visibilityState !== "hidden") swap(); };
      setInterval(tick, 2800);
      if ("IntersectionObserver" in window) {
        new IntersectionObserver((es) => { stop = !es.some((e) => e.isIntersecting); }).observe(board);
      }
    }

    // --- copy the Homebrew commands ------------------------------------------------------------
    document.querySelectorAll(".commands").forEach((box) => {
      const btn = box.querySelector("button"), code = box.querySelector("code"), out = box.querySelector(".copy-feedback");
      if (!btn || !code) return;
      btn.hidden = false;
      let t;
      btn.addEventListener("click", () => {
        const okCopy = () => { out.textContent = "Copied"; clearTimeout(t); t = setTimeout(() => { out.textContent = ""; }, 2600); };
        const fallback = () => { getSelection().selectAllChildren(code); out.textContent = "Select and copy the commands manually."; };
        if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(code.textContent).then(okCopy, fallback);
        else fallback();
      });
    });

    // --- the demo iframe is the real 440x720 popover; Settings widens the frame to its 900 window
    const demo = document.querySelector(".rel-demo");
    const demoFrame = document.getElementById("live-frame");
    if (demo && demoFrame) {
      const fit = () => {
        try { demo.classList.toggle("is-settings", demoFrame.contentWindow.location.hash.indexOf("#mock-settings") === 0); } catch (_) { /* not same-origin */ }
      };
      demoFrame.addEventListener("load", fit);
      fit();
    }

    // --- the theme switcher: click a swatch, the Appearance preview follows ------------------------
    const THEME_PALETTES = {
      gingerbread: { name: "Gingerbread", bg: "#fdf3e7", panel: "#fffaf3", fg: "#3e2416", track: "rgba(62,36,22,.15)", acc: "#c0562b", acc2: "#d2691e" },
      frosted: { name: "Frosted", bg: "#eef6fd", panel: "#ffffff", fg: "#16324a", track: "rgba(22,50,74,.14)", acc: "#2e86c8", acc2: "#7a6fd0" },
      bubbly: { name: "Bubbly", bg: "#fdf1fb", panel: "#ffffff", fg: "#3d1747", track: "rgba(61,23,71,.14)", acc: "#ff4fb3", acc2: "#3b9dff" },
      sunrise: { name: "Sunrise", bg: "#fff2e3", panel: "#fffaf2", fg: "#40210d", track: "rgba(64,33,13,.15)", acc: "#ff7a1a", acc2: "#e0508a" },
      sakura: { name: "Sakura", bg: "#fff4f8", panel: "#ffffff", fg: "#3a1f2e", track: "rgba(58,31,46,.14)", acc: "#e8618c", acc2: "#6b8fe8" },
      matcha: { name: "Matcha", bg: "#e8f0df", panel: "#f3f7eb", fg: "#253b2c", track: "rgba(37,59,44,.16)", acc: "#4f8a5b", acc2: "#c7793c" },
      aurora: { name: "Aurora", bg: "#050c19", panel: "#0a1526", fg: "#e4f5ff", track: "rgba(228,245,255,.17)", acc: "#2ee8b5", acc2: "#4d9fff" },
      "synthwave-84": { name: "Synthwave ’84", bg: "#241b2f", panel: "#2b2138", fg: "#f8f4ff", track: "rgba(255,255,255,.16)", acc: "#ff7edb", acc2: "#36f9f6" },
    };
    const artThm = document.querySelector(".art-thm");
    const thmBtns = [...document.querySelectorAll(".thm-sw-btn")];
    if (artThm && thmBtns.length) {
      const pickTheme = (key) => {
        const t = THEME_PALETTES[key];
        if (!t) return;
        const name = artThm.querySelector("[data-thm-name]");
        if (name) name.textContent = "Theme: " + t.name;
        artThm.style.setProperty("--p-bg", t.bg);
        artThm.style.setProperty("--p-panel", t.panel);
        artThm.style.setProperty("--p-fg", t.fg);
        artThm.style.setProperty("--p-track", t.track);
        artThm.style.setProperty("--p-acc", t.acc);
        artThm.style.setProperty("--p-acc2", t.acc2);
        for (const b of thmBtns) {
          const on = b.dataset.thm === key;
          b.classList.toggle("is-on", on);
          b.setAttribute("aria-pressed", on ? "true" : "false");
        }
      };
      thmBtns.forEach((b) => b.addEventListener("click", () => pickTheme(b.dataset.thm)));
    }

    // --- the site theme toggle in the header (same key as the homepage: top-frame-theme) -------
    const themeBtn = document.querySelector(".rel-head .theme-toggle");
    if (themeBtn) {
      themeBtn.hidden = false;
      themeBtn.addEventListener("click", () => {
        const dark = document.documentElement.dataset.theme !== "dark";
        if (dark) document.documentElement.dataset.theme = "dark"; else delete document.documentElement.dataset.theme;
        try { localStorage.setItem("top-frame-theme", dark ? "dark" : "light"); } catch (_) { /* private mode */ }
      });
    }

    // --- quick jump (⌘K / Ctrl+K): filters the links in the palette list, Enter follows the first ---
    const pal = document.getElementById("palette");
    const palBtn = document.querySelector(".rel-head .palette-open");
    if (pal && palBtn) {
      const input = pal.querySelector("input");
      const links = [...pal.querySelectorAll("#palette-list a")];
      const filter = () => {
        const q = input.value.trim().toLowerCase();
        links.forEach((a) => { a.parentElement.hidden = !a.textContent.toLowerCase().includes(q); });
      };
      const open = () => { input.value = ""; filter(); pal.showModal(); input.focus(); };
      palBtn.hidden = false;
      palBtn.addEventListener("click", open);
      input.addEventListener("input", filter);
      input.addEventListener("keydown", (e) => {
        if (e.key !== "Enter") return;
        const first = links.find((a) => !a.parentElement.hidden);
        if (first) { e.preventDefault(); pal.close(); first.click(); }
      });
      document.addEventListener("keydown", (e) => {
        if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") { e.preventDefault(); if (pal.open) pal.close(); else open(); }
      });
      pal.addEventListener("click", (e) => { if (e.target === pal) pal.close(); });
      const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
      const key = mac ? "⌘K" : "Ctrl+K";
      palBtn.title = "Quick navigation (" + key + ")";
      palBtn.setAttribute("aria-label", "Quick navigation, " + key);
      const label = palBtn.querySelector(".palette-key");
      if (label) { label.textContent = key; label.hidden = false; }
    }

    // --- copy the page link to share -------------------------------------------------------------
    document.querySelectorAll(".rel-share").forEach((box) => {
      const btn = box.querySelector(".rel-share-copy"), out = box.querySelector(".rel-share-feedback");
      if (!btn || !out) return;
      let t;
      btn.addEventListener("click", () => {
        const say = (msg) => { out.textContent = msg; clearTimeout(t); t = setTimeout(() => { out.textContent = ""; }, 2600); };
        if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(location.href).then(() => say("Link copied"), () => say("Copy the address bar link."));
        else say("Copy the address bar link.");
      });
    });

    // --- the 27-second tour: play (muted, looping) only while it is on screen, never with reduced motion
    const clip = document.getElementById("clip-video");
    if (clip && !reduced && "IntersectionObserver" in window) {
      const io = new IntersectionObserver((es) => es.forEach((e) => {
        if (e.isIntersecting) { if (clip.paused) { const p = clip.play(); if (p && p.catch) p.catch(() => {}); } }
        else if (!clip.paused) clip.pause();
      }), { threshold: 0.35 });
      io.observe(clip);
    }

    // --- smooth in-page links ------------------------------------------------------------------
    document.querySelectorAll('.rel-actions a[href^="#"], .rel-scroll a[href^="#"]').forEach((a) => {
      a.addEventListener("click", (ev) => {
        const id = a.getAttribute("href").slice(1);
        const to = document.getElementById(id);
        if (!to) return;
        ev.preventDefault();
        try { history.pushState(null, "", "#" + id); } catch (_) { /* file: URLs */ }
        to.scrollIntoView({ behavior: reduced ? "auto" : "smooth", block: "start" });
      });
    });
  });
})();

// ---- Live app demos: each embed runs the real dashboard, which redraws every second. Pause the
// ones scrolled out of view (or hidden, like the closed dropdown) so only what you see does work.
(() => {
  if (!('IntersectionObserver' in window)) return;
  const seen = new WeakMap();
  const apply = f => { try { f.contentWindow.__hidden = !seen.get(f); } catch (_) { /* not same-origin */ } };
  const io = new IntersectionObserver(es => es.forEach(e => { seen.set(e.target, e.isIntersecting); apply(e.target); }), { rootMargin: '200px 0px' });
  document.querySelectorAll('iframe[src*="app/index.html"], iframe[data-src*="app/index.html"]').forEach(f => {
    io.observe(f);
    f.addEventListener('load', () => apply(f)); // a fresh document starts unpaused
  });
})();

// ---- Endless animations (ribbon, pulses, gradient title) pause in sections that are off screen.
(() => {
  if (!('IntersectionObserver' in window)) return;
  const io = new IntersectionObserver(es => es.forEach(e => e.target.classList.toggle('rel-off', !e.isIntersecting)));
  document.querySelectorAll('section, header.rel-hero, .rel-hero').forEach(s => io.observe(s));
})();
