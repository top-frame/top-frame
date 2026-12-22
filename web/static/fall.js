/* 5.0 page: as you scroll, big letters drop into a heap, then fly up and become a macOS menu bar.
   The bar is real markup. Each letter is measured against the bar's own text, so it lands exactly on
   its glyph; the crisp bar then takes over. Scrolling only sets a target and one loop eases towards
   it, so mouse wheels feel smooth too. Nothing runs while the section is off screen. */
(() => {
  "use strict";
  const section = document.querySelector(".fall");
  if (!section || !window.IntersectionObserver || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const stage = section.querySelector(".fall-stage"), big = section.querySelector(".fall-big"), bar = section.querySelector(".fall-bar");
  const wall = section.querySelector(".fall-wall"), copy = section.querySelector(".fall-copy");
  const clamp = (x) => Math.max(0, Math.min(1, x));
  const span = (p, from, to) => clamp((p - from) / (to - from));
  const ease = (t) => t * t * t * (t * (t * 6 - 15) + 10);
  let letters = [], now = 0, goal = 0, raf = 0, last = 0, near = false, travel = 1;

  function build() {
    // The same heap every time: a small seeded generator instead of Math.random.
    let seed = 24122026;
    const rnd = () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 4294967296; };
    big.textContent = "";
    letters = [];
    for (const word of bar.querySelectorAll("[data-w]")) {
      if (!word.getClientRects().length) continue; // hidden at this width
      const box = document.createElement("span"), text = word.firstChild;
      [...text.data].forEach((c, i) => { const el = document.createElement("i"); el.textContent = c; box.append(el); letters.push({ el, text, i }); });
      big.append(box);
    }
    const s = stage.getBoundingClientRect(), W = s.width, H = s.height, size = parseFloat(getComputedStyle(big).fontSize), range = document.createRange();
    for (const l of letters) {
      const a = l.el.getBoundingClientRect();
      range.setStart(l.text, l.i); range.setEnd(l.text, l.i + 1);
      const b = range.getBoundingClientRect();
      l.w = a.width; l.x = a.left + a.width / 2 - s.left; l.y = a.top + a.height / 2 - s.top;
      l.tx = b.left + b.width / 2 - s.left - l.x; l.ty = b.top + b.height / 2 - s.top - l.y;
      l.small = parseFloat(getComputedStyle(l.text.parentElement).fontSize) / size;
      l.end = b.left - s.left;
    }
    // Drop them one by one onto a height map, so later letters come to rest on earlier ones.
    const step = 6, heights = new Float32Array(Math.ceil(W / step) + 1), spread = Math.min(W * 0.34, size * 5);
    const order = letters.map((l) => [l.y * 0.6 + rnd() * H * 0.5, l]).sort((a, b) => b[0] - a[0]).map((x) => x[1]);
    order.forEach((l, k) => {
      const turn = (rnd() - 0.5) * 2.6, c = Math.abs(Math.cos(turn)), n = Math.abs(Math.sin(turn)), tall = size * 0.72;
      const hw = (l.w * c + tall * n) / 2, hh = (l.w * n + tall * c) / 2;
      // Of a few landing spots, take the lowest: letters roll off a peak instead of building a tower.
      let x = 0, from = 0, to = 0, rest = Infinity;
      for (let tries = 0; tries < 5; tries++) {
        const cx = Math.max(hw + 8, Math.min(W - hw - 8, W / 2 + (rnd() + rnd() - 1) * spread * 1.35));
        const i = Math.max(0, Math.floor((cx - hw * 0.6) / step)), j = Math.min(heights.length - 1, Math.ceil((cx + hw * 0.6) / step));
        const top = Math.max(...heights.subarray(i, j + 1));
        if (top < rest) { x = cx; from = i; to = j; rest = top; }
      }
      for (let j = from; j <= to; j++) heights[j] = rest + hh * 1.45;
      l.hx = x - l.x; l.hy = H - 10 - rest - hh - l.y; l.turn = turn;
      l.drop = 0.05 + 0.2 * k / order.length;
      l.rise = 0.47 + 0.15 * l.end / W + 0.03 * rnd();
      l.arc = (rnd() - 0.5) * W * 0.16;
    });
    travel = Math.max(1, section.offsetHeight - H);
  }

  function draw(p) {
    for (const l of letters) {
      const f = span(p, l.drop, l.drop + 0.17), r = ease(span(p, l.rise, l.rise + 0.25));
      // Free fall, then one small hop on landing.
      const hop = span(f, 0.66, 1), down = f < 0.66 ? (f / 0.66) ** 2 : 1 - 0.07 * 4 * hop * (1 - hop);
      const x = l.hx * f * (1 - r) + l.tx * r + l.arc * Math.sin(Math.PI * r), y = l.hy * down * (1 - r) + l.ty * r;
      l.el.style.transform = `translate3d(${x.toFixed(2)}px,${y.toFixed(2)}px,0) rotate(${(l.turn * Math.min(1, f / 0.66) * (1 - r)).toFixed(4)}rad) scale(${(l.small ** r).toFixed(4)})`;
    }
    const swap = span(p, 0.905, 0.935);
    big.style.opacity = 1 - swap;
    bar.style.opacity = swap;
    const w = ease(span(p, 0.44, 0.62));
    wall.style.opacity = w;
    stage.classList.toggle("on-wall", w > 0.45); // one color switch for all letters, not one per frame
    const c = ease(span(p, 0.88, 0.96));
    copy.style.opacity = c;
    copy.style.transform = `translateY(${((1 - c) * 28).toFixed(1)}px)`;
  }

  function aim() { goal = clamp((stage.getBoundingClientRect().top - section.getBoundingClientRect().top) / travel); }
  function loop(t) {
    const dt = Math.min(0.05, (t - last) / 1000 || 0.016);
    last = t;
    now += (goal - now) * (1 - Math.exp(-dt * 11));
    const done = Math.abs(goal - now) < 0.0004;
    if (done) now = goal;
    draw(now);
    raf = done ? 0 : requestAnimationFrame(loop);
  }
  function wake() { if (near) { aim(); if (!raf) { last = performance.now(); raf = requestAnimationFrame(loop); } } }
  function reset() { build(); aim(); now = goal; draw(now); }

  addEventListener("scroll", wake, { passive: true });
  let width = 0, height = 0;
  new ResizeObserver(() => { if (stage.offsetWidth !== width || stage.offsetHeight !== height) { width = stage.offsetWidth; height = stage.offsetHeight; reset(); } }).observe(stage);
  new IntersectionObserver((es) => { near = es[es.length - 1].isIntersecting; stage.classList.toggle("is-far", !near); wake(); }, { rootMargin: "30% 0px" }).observe(section);
})();
