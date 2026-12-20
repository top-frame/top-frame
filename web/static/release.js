/* Top Frame 5.0 release page (web/templates/whatsnew.html only): scroll progress, reveal on
   scroll, count-up highlights, the live menu-bar strip, the plugin-tile spotlight, the Overview
   tiles that reorder, the Homebrew copy button and smooth in-page links.
   Nothing here is needed to read the page, and prefers-reduced-motion turns the motion off. */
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

    // --- reveal on scroll ------------------------------------------------------------------
    const reveals = [...document.querySelectorAll("[data-reveal]")];
    if (reduced || !("IntersectionObserver" in window)) {
      // nothing to do: everything stays visible
    } else if (reveals.length) {
      document.documentElement.classList.add("rel-anim");
      let batch = 0, lastAt = 0;
      const io = new IntersectionObserver((entries) => {
        const now = performance.now();
        if (now - lastAt > 320) batch = 0;
        lastAt = now;
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          e.target.style.setProperty("--rd", Math.min(240, batch * 45) + "ms");
          batch++;
          e.target.classList.add("in");
          io.unobserve(e.target);
        }
      }, { rootMargin: "0px 0px -7% 0px", threshold: 0.06 });
      reveals.forEach((el) => io.observe(el));
    }

    // --- count-up highlights -----------------------------------------------------------------
    const nums = [...document.querySelectorAll(".rel-stats b[data-count]")];
    const count = (el) => {
      const target = parseInt(el.dataset.count, 10) || 0;
      if (target < 20) return; // 2 and 8 pop in place; only the big numbers count up
      const t0 = performance.now(), dur = 950;
      const step = (now) => {
        const k = Math.min(1, (now - t0) / dur), eased = 1 - Math.pow(1 - k, 3);
        el.textContent = String(Math.round(target * eased));
        if (k < 1) requestAnimationFrame(step); else el.textContent = String(target);
      };
      el.textContent = "0";
      requestAnimationFrame(step);
    };
    if (!reduced && nums.length && "IntersectionObserver" in window) {
      const io = new IntersectionObserver((entries) => {
        for (const e of entries) { if (e.isIntersecting) { count(e.target); io.unobserve(e.target); } }
      }, { threshold: 0.5 });
      nums.forEach((n) => io.observe(n));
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
      const tile = (i) => board.children[i];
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

    // --- the Christmas Eve countdown -----------------------------------------------------------
    const xmas = document.querySelector(".rel-count[data-xmas]");
    if (xmas) {
      const target = new Date(xmas.dataset.xmas);
      const clock = xmas.querySelector(".rel-clock");
      const cells = {};
      xmas.querySelectorAll("[data-cd]").forEach((el) => { cells[el.dataset.cd] = el; });
      const pad = (n) => String(n).padStart(2, "0");
      const tick = () => {
        const ms = target.getTime() - Date.now();
        if (!(ms > 0)) { xmas.classList.remove("is-ready"); xmas.classList.add("is-out"); if (clock) clock.hidden = true; return true; }
        const s = Math.floor(ms / 1000);
        const v = { d: Math.floor(s / 86400), h: Math.floor(s / 3600) % 24, m: Math.floor(s / 60) % 60, s: s % 60 };
        for (const k in v) if (cells[k]) cells[k].textContent = pad(v[k]);
        xmas.classList.add("is-ready");
        if (clock) clock.hidden = false;
        return false;
      };
      if (!tick()) setInterval(tick, 1000);
    }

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
