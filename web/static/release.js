/* Top Frame 5.0 release page (kind = "release" only): scroll progress line, the framed live demo,
   reveal-on-scroll for headings / cards / the demo, count-up highlights, and smooth in-page links.
   Nothing here is needed to read the page: without this script everything is simply visible. */
(() => {
  "use strict";
  const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const ready = (fn) => (document.readyState === "loading" ? document.addEventListener("DOMContentLoaded", fn, { once: true }) : fn());

  ready(() => {
    // --- 1. scroll progress line ---------------------------------------------------------
    const bar = document.querySelector(".rel-progress");
    if (bar) {
      let raf = 0;
      const update = () => {
        raf = 0;
        const max = document.documentElement.scrollHeight - window.innerHeight;
        const p = max > 0 ? Math.min(1, Math.max(0, window.scrollY / max)) : 0;
        bar.style.setProperty("--p", p.toFixed(4));
      };
      const onScroll = () => { if (!raf) raf = requestAnimationFrame(update); };
      window.addEventListener("scroll", onScroll, { passive: true });
      window.addEventListener("resize", onScroll);
      update();
    }

    // --- 2. frame the live demo iframe ---------------------------------------------------
    const frame = document.querySelector(".doc iframe");
    if (frame) {
      const wrap = document.createElement("div");
      wrap.className = "rel-demo";
      wrap.id = "live-demo";
      const barEl = document.createElement("div");
      barEl.className = "rel-demo-bar";
      const dots = document.createElement("span");
      dots.className = "rel-demo-dots";
      dots.setAttribute("aria-hidden", "true");
      for (let i = 0; i < 3; i++) dots.append(document.createElement("i"));
      const url = document.createElement("span");
      url.className = "rel-demo-url";
      const live = document.createElement("span");
      live.className = "rel-demo-live";
      live.setAttribute("aria-hidden", "true");
      url.append(live, "Top Frame 5.0 — live demo, running on sample data");
      const open = document.createElement("a");
      open.className = "rel-demo-open";
      open.href = frame.getAttribute("src") || "../app/index.html#mock";
      open.target = "_blank";
      open.rel = "noopener";
      open.textContent = "Open full page \u2197";
      open.setAttribute("aria-label", "Open the live Top Frame 5.0 demo in a new tab");
      barEl.append(dots, url, open);
      frame.parentNode.insertBefore(wrap, frame);
      wrap.append(barEl, frame);
      frame.setAttribute("loading", "eager");
      frame.style.height = frame.style.height || "640px";
    }

    // --- 3. reveal on scroll ---------------------------------------------------------------
    const targets = [...document.querySelectorAll(".doc h2, .doc > p, .doc ul, .rel-demo")];
    if (reduced || !("IntersectionObserver" in window)) {
      // leave everything as it is: visible
    } else if (targets.length) {
      targets.forEach((t) => t.classList.add("rel-reveal"));
      document.documentElement.classList.add("rel-anim");
      let batch = 0, lastAt = 0;
      const io = new IntersectionObserver((entries) => {
        const now = performance.now();
        if (now - lastAt > 320) batch = 0;
        lastAt = now;
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          const d = Math.min(270, batch * 45);
          batch++;
          e.target.style.setProperty("--rd", d + "ms");
          e.target.classList.add("in");
          io.unobserve(e.target);
        }
      }, { rootMargin: "0px 0px -8% 0px", threshold: 0.06 });
      targets.forEach((t) => io.observe(t));
    }

    // --- 4. count-up highlights --------------------------------------------------------------
    const nums = [...document.querySelectorAll(".rel-stats b[data-count]")];
    const fly = (el) => {
      const target = parseInt(el.dataset.count, 10) || 0;
      if (target <= 0) return;
      const t0 = performance.now(), dur = 950;
      const step = (now) => {
        const k = Math.min(1, (now - t0) / dur);
        const eased = 1 - Math.pow(1 - k, 3);
        el.textContent = String(Math.round(target * eased));
        if (k < 1) requestAnimationFrame(step); else el.textContent = String(target);
      };
      el.textContent = "0";
      requestAnimationFrame(step);
    };
    if (!reduced && nums.length && "IntersectionObserver" in window) {
      const io = new IntersectionObserver((entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          fly(e.target);
          io.unobserve(e.target);
        }
      }, { threshold: 0.5 });
      nums.forEach((n) => io.observe(n));
    }
    // staggered entrance for the highlight cards (--i drives the animation-delay)
    document.querySelectorAll(".rel-stat").forEach((s, i) => s.style.setProperty("--i", String(i)));

    // --- 5. smooth in-page links -----------------------------------------------------------
    document.querySelectorAll('.rel-actions a[href^="#"], .rel-scroll a[href^="#"]').forEach((a) => {
      a.addEventListener("click", (ev) => {
        const id = a.getAttribute("href").slice(1);
        const to = document.getElementById(id) || (id === "main" ? document.getElementById("main") : null);
        if (!to) return;
        ev.preventDefault();
        try { history.pushState(null, "", "#" + id); } catch (_) { /* file: URLs */ }
        to.scrollIntoView({ behavior: reduced ? "auto" : "smooth", block: "start" });
      });
    });
  });
})();
