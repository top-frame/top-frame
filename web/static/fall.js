/* 5.0 page: big letters you can grab and throw drop into a heap, then fly up and become a macOS menu bar.
   Scrolling only picks the stage (words, heap, bar); the motion is a small rigid-body simulation with
   random timing and spin, so no two runs look the same. Each letter is a rotated box around its ink. The bar is
   real markup: letters are measured against its text, land exactly on it, then the crisp bar takes over.
   Nothing runs while the section is off screen or everything has come to rest. */
(() => {
  "use strict";
  const section = document.querySelector(".fall");
  if (!section || !window.IntersectionObserver || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const stage = section.querySelector(".fall-stage"), big = section.querySelector(".fall-big"), bar = section.querySelector(".fall-bar");
  const WORDS = 0, HEAP = 1, BAR = 2;
  const GRAVITY = 2800, BOUNCE = 0.16, FRICTION = 0.7, TOP_SPEED = 2600, PULL = 220, DAMP = 27.5;
  const ground = { k: 255, x: 0, y: 0, vx: 0, vy: 0, w: 0, im: 0, ii: 0 };
  const any = (n) => (Math.random() - 0.5) * 2 * n;
  const cap = (v, n) => Math.max(-n, Math.min(n, v));
  let letters = [], mode = WORDS, still = 0, age = 0, grab = null, raf = 0, last = 0, near = false, W = 0, H = 0;

  /* ---------- layout ---------- */
  function build() {
    const now = new Date(), part = (o) => now.toLocaleString("en-US", o);
    const time = part({ hour: "numeric", minute: "2-digit" }).split(/\s/);
    [part({ weekday: "short" }), part({ month: "short" }), String(now.getDate()), ...time].forEach((t, i) => { bar.querySelectorAll(".fall-clock [data-w]")[i].textContent = t; });
    big.textContent = "";
    letters = [];
    for (const word of bar.querySelectorAll("[data-w]")) {
      if (!word.getClientRects().length) continue; // hidden at this width
      const box = document.createElement("span"), text = word.firstChild;
      [...text.data].forEach((c, i) => { const el = document.createElement("i"); el.textContent = c; box.append(el); letters.push({ k: letters.length, el, c, text, i }); });
      big.append(box);
    }
    const s = stage.getBoundingClientRect(), css = getComputedStyle(big), size = parseFloat(css.fontSize), range = document.createRange();
    const pen = document.createElement("canvas").getContext("2d");
    pen.font = `${css.fontWeight} ${size}px ${css.fontFamily}`;
    W = s.width; H = s.height;
    for (const l of letters) {
      const a = l.el.getBoundingClientRect(), m = pen.measureText(l.c);
      range.setStart(l.text, l.i); range.setEnd(l.text, l.i + 1);
      const b = range.getBoundingClientRect();
      // The ink's center, measured from the center of the letter's box.
      const ox = (m.actualBoundingBoxRight - m.actualBoundingBoxLeft - m.width) / 2;
      const oy = (m.fontBoundingBoxAscent - m.fontBoundingBoxDescent - m.actualBoundingBoxAscent + m.actualBoundingBoxDescent) / 2;
      l.hw = Math.max(3, (m.actualBoundingBoxRight + m.actualBoundingBoxLeft) / 2);
      l.hh = Math.max(3, (m.actualBoundingBoxAscent + m.actualBoundingBoxDescent) / 2);
      l.small = parseFloat(getComputedStyle(l.text.parentElement).fontSize) / size;
      l.homeX = a.left + a.width / 2 - s.left + ox; l.homeY = a.top + a.height / 2 - s.top + oy;
      l.barX = b.left + b.width / 2 - s.left + ox * l.small; l.barY = b.top + b.height / 2 - s.top + oy * l.small;
      l.el.style.transformOrigin = `${a.width / 2 + ox}px ${a.height / 2 + oy}px`;
      const mass = l.hw * l.hh / 400;
      l.im = 1 / mass; l.ii = 3 / (mass * (l.hw * l.hw + l.hh * l.hh));
      l.vx = l.vy = l.w = l.a = l.wait = 0; l.solid = false;
      place(l, WORDS);
    }
  }
  const goal = (l, m) => m === BAR ? [l.barX, l.barY, l.small] : [l.homeX, l.homeY, 1];
  function place(l, m) { [l.x, l.y, l.s] = goal(l, m); l.a = l.vx = l.vy = l.w = 0; l.done = true; }

  /* ---------- stages ---------- */
  function wanted() {
    const p = (stage.getBoundingClientRect().top - section.getBoundingClientRect().top) / Math.max(1, section.offsetHeight - H);
    return p < 0.05 ? WORDS : p < 0.30 ? HEAP : BAR;
  }
  function go(next) {
    mode = next; still = age = 0; drop();
    for (const l of letters) {
      l.done = false;
      l.wait = next === HEAP ? Math.random() * 1.1 : next === BAR ? 0.18 * l.barX / W + Math.random() * 0.06 : Math.random() * 0.4;
    }
    show(false);
  }
  function show(set) {
    stage.classList.toggle("is-heap", mode === HEAP);
    stage.classList.toggle("is-bar", mode === BAR);
    stage.classList.toggle("is-set", mode === BAR && set);
  }
  function start(l) { // this letter's turn to leave
    l.solid = mode === HEAP;
    if (l.solid) l.w += any(0.9); // straight down, with a hint of spin
    else { l.vx += any(420); l.vy -= Math.random() * 300; l.a = Math.atan2(Math.sin(l.a), Math.cos(l.a)); }
  }

  /* ---------- physics ---------- */
  const contacts = [];
  let before = new Map(); // last step's contact forces, a head start that keeps the heap steady
  function touch(a, b, nx, ny, x, y, depth, n) { // the normal points from a to b
    const ax = x - a.x, ay = y - a.y, bx = x - b.x, by = y - b.y;
    const an = ax * ny - ay * nx, bn = bx * ny - by * nx, at = ax * nx + ay * ny, bt = bx * nx + by * ny; // tangent = (-ny, nx)
    const im = a.im + b.im, c = { a, b, nx, ny, ax, ay, bx, by, an, bn, at, bt, depth, push: 0, rub: 0, key: (a.k * 256 + b.k) * 4 + n };
    c.mn = 1 / (im + an * an * a.ii + bn * bn * b.ii);
    c.mt = 1 / (im + at * at * a.ii + bt * bt * b.ii);
    const v = (b.vx - b.w * by - a.vx + a.w * ay) * nx + (b.vy + b.w * bx - a.vy - a.w * ax) * ny;
    c.bounce = v < -110 ? -v * BOUNCE : 0;
    const old = before.get(c.key);
    if (old && old.nx * nx + old.ny * ny > 0.95) { c.push = old.push; c.rub = old.rub; }
    contacts.push(c);
  }
  // Two rotated boxes: find the axis they overlap least on, then clip the touching edge against it.
  function collide(a, b) {
    const dx = b.x - a.x, dy = b.y - a.y;
    if (dx * dx + dy * dy > (a.r + b.r) ** 2) return;
    let best = Infinity, ref, other, nx, ny, half, side;
    for (let k = 0; k < 4; k++) {
      const o = k < 2 ? a : b, t = k < 2 ? b : a, flat = k % 2 === 0;
      const ux = flat ? o.cos : -o.sin, uy = flat ? o.sin : o.cos, own = flat ? o.ex : o.ey;
      const d = (t.x - o.x) * ux + (t.y - o.y) * uy;
      const over = own + t.ex * Math.abs(t.cos * ux + t.sin * uy) + t.ey * Math.abs(t.cos * uy - t.sin * ux) - Math.abs(d);
      if (over <= 0) return;
      if (over < best - 0.4) { best = over; ref = o; other = t; const g = d < 0 ? -1 : 1; nx = ux * g; ny = uy * g; half = own; side = flat ? o.ey : o.ex; }
    }
    const p = nx * other.cos + ny * other.sin, q = ny * other.cos - nx * other.sin; // the normal, seen from the other box
    let x1, y1, x2, y2;
    if (Math.abs(p) > Math.abs(q)) { x1 = x2 = p > 0 ? -other.ex : other.ex; y1 = -other.ey; y2 = other.ey; } else { y1 = y2 = q > 0 ? -other.ey : other.ey; x1 = -other.ex; x2 = other.ex; }
    const at = (x, y) => { const rx = other.x + x * other.cos - y * other.sin - ref.x, ry = other.y + x * other.sin + y * other.cos - ref.y; return [ry * nx - rx * ny, rx * nx + ry * ny]; };
    const [t1, d1] = at(x1, y1), [t2, d2] = at(x2, y2);
    for (const end of [0, 1]) {
      const t = cap(end ? t2 : t1, side), f = Math.abs(t2 - t1) < 1e-6 ? end : Math.max(0, Math.min(1, (t - t1) / (t2 - t1))), d = d1 + (d2 - d1) * f;
      if (d < half) touch(ref, other, nx, ny, ref.x + nx * d - ny * t, ref.y + ny * d + nx * t, half - d, end);
    }
  }
  function edges(l) {
    if (l.y + l.r < H - 6 && l.y - l.r > 0 && l.x - l.r > 0 && l.x + l.r < W) return;
    for (let n = 0; n < 4; n++) {
      const u = n & 1 ? 1 : -1, v = n & 2 ? 1 : -1;
      const x = l.x + u * l.ex * l.cos - v * l.ey * l.sin, y = l.y + u * l.ex * l.sin + v * l.ey * l.cos;
      if (y > H - 6) touch(l, ground, 0, 1, x, y, y - H + 6, n);
      if (y < 0) touch(l, ground, 0, -1, x, y, -y, n);
      if (x < 0) touch(l, ground, -1, 0, x, y, -x, n);
      if (x > W) touch(l, ground, 1, 0, x, y, x - W, n);
    }
  }
  function hit(c, x, y) {
    const { a, b } = c;
    a.vx -= x * a.im; a.vy -= y * a.im; a.w -= (c.ax * y - c.ay * x) * a.ii;
    b.vx += x * b.im; b.vy += y * b.im; b.w += (c.bx * y - c.by * x) * b.ii;
  }
  function hold(h) { // the pointer pulls on the exact spot that was grabbed
    const { l } = grab, rx = grab.lx * l.cos - grab.ly * l.sin, ry = grab.lx * l.sin + grab.ly * l.cos;
    const k = Math.min(30, 0.35 / h);
    const jx = (cap((grab.x - l.x - rx) * k, TOP_SPEED) - l.vx + l.w * ry) / (l.im + ry * ry * l.ii);
    l.vx += jx * l.im; l.w -= ry * jx * l.ii;
    const jy = (cap((grab.y - l.y - ry) * k, TOP_SPEED) - l.vy - l.w * rx) / (l.im + rx * rx * l.ii);
    l.vy += jy * l.im; l.w += rx * jy * l.ii;
  }
  function step(h) {
    const solid = [];
    // Now and then two letters keep each other trembling. A heap that takes too long gets heavier air, more every second.
    age = grab ? 0 : age + h;
    const air = 1 - Math.min(0.5, Math.max(0, age - 4) * 40 * h);
    for (const l of letters) {
      if (l.wait > 0 && (l.wait -= h) <= 0) start(l);
      if (l.solid) {
        l.vy += GRAVITY * h; l.w *= grab && grab.l === l ? 1 - 5 * h : 1 - 0.6 * h;
        l.s += (1 - l.s) * Math.min(1, h * 12);
        l.cos = Math.cos(l.a); l.sin = Math.sin(l.a); l.ex = l.hw * l.s; l.ey = l.hh * l.s; l.r = Math.hypot(l.ex, l.ey);
        solid.push(l);
      } else if (!l.done && l.wait <= 0) {
        const [x, y, s] = goal(l, mode);
        l.vx += ((x - l.x) * PULL - l.vx * DAMP) * h; l.vy += ((y - l.y) * PULL - l.vy * DAMP) * h; l.w += (-l.a * PULL - l.w * DAMP) * h;
        l.x += l.vx * h; l.y += l.vy * h; l.a += l.w * h; l.s += (s - l.s) * Math.min(1, h * 15);
        if (Math.abs(x - l.x) + Math.abs(y - l.y) < 0.5 && Math.abs(l.vx) + Math.abs(l.vy) < 14 && Math.abs(l.a) < 0.02) place(l, mode);
      }
    }
    contacts.length = 0;
    for (let i = 0; i < solid.length; i++) { edges(solid[i]); for (let j = i + 1; j < solid.length; j++) collide(solid[i], solid[j]); }
    for (const c of contacts) hit(c, c.nx * c.push - c.ny * c.rub, c.ny * c.push + c.nx * c.rub);
    before = new Map(contacts.map((c) => [c.key, c]));
    for (let n = 0; n < 12; n++) {
      if (grab) hold(h);
      for (const c of contacts) {
        const { a, b, nx, ny } = c;
        let vx = b.vx - b.w * c.by - a.vx + a.w * c.ay, vy = b.vy + b.w * c.bx - a.vy - a.w * c.ax;
        const rub = cap(c.rub - (vy * nx - vx * ny) * c.mt, FRICTION * c.push), dr = rub - c.rub;
        c.rub = rub; hit(c, -ny * dr, nx * dr);
        vx = b.vx - b.w * c.by - a.vx + a.w * c.ay; vy = b.vy + b.w * c.bx - a.vy - a.w * c.ax;
        const push = Math.max(0, c.push - (vx * nx + vy * ny - c.bounce) * c.mn), dp = push - c.push;
        c.push = push; hit(c, nx * dp, ny * dp);
      }
    }
    // Ease overlaps apart by position, which adds no energy, so the heap does not jitter or burst.
    for (const c of contacts) {
      const fix = Math.max(0, c.depth - 0.6) * 0.22 / (c.a.im + c.b.im);
      c.a.x -= c.nx * fix * c.a.im; c.a.y -= c.ny * fix * c.a.im; c.b.x += c.nx * fix * c.b.im; c.b.y += c.ny * fix * c.b.im;
    }
    for (const l of solid) {
      l.vx *= air; l.vy *= air; l.w *= air;
      l.vx = cap(l.vx, TOP_SPEED); l.vy = cap(l.vy, TOP_SPEED); l.w = cap(l.w, 16);
      if (Math.abs(l.vx) + Math.abs(l.vy) + Math.abs(l.w) * 12 < 30) { l.vx *= 0.9; l.vy *= 0.9; l.w *= 0.9; } // nearly still: settle
      l.x += l.vx * h; l.y += l.vy * h; l.a += l.w * h;
    }
  }

  /* ---------- the loop ---------- */
  function draw() {
    for (const l of letters) l.el.style.transform = `translate3d(${(l.x - l.homeX).toFixed(2)}px,${(l.y - l.homeY).toFixed(2)}px,0) rotate(${l.a.toFixed(4)}rad) scale(${l.s.toFixed(4)})`;
  }
  function loop(t) {
    const dt = Math.min(1 / 30, Math.max(0.001, (t - last) / 1000)), n = Math.max(1, Math.round(dt * 120));
    last = t;
    const want = wanted();
    // Scrolling straight into the bar zone still lets the letters drop first.
    if (want === BAR && mode === WORDS) go(HEAP);
    else if (want !== mode) go(want);
    for (let i = 0; i < n; i++) step(dt / n);
    draw();
    let rest;
    if (mode === HEAP) {
      still = !grab && letters.every((l) => l.solid && Math.abs(l.vx) + Math.abs(l.vy) + Math.abs(l.w) * 12 < 16) ? still + dt : 0;
      rest = still > 0.35;
    } else {
      rest = letters.every((l) => l.done);
      if (rest) show(true);
    }
    raf = near && !(rest && want === mode) ? requestAnimationFrame(loop) : 0;
  }
  function wake() { if (near && !raf) { last = performance.now(); raf = requestAnimationFrame(loop); } }

  /* ---------- grabbing ---------- */
  const point = (e) => { const s = stage.getBoundingClientRect(); return [cap(e.clientX - s.left, W), Math.max(0, Math.min(H, e.clientY - s.top))]; };
  function drop() { grab = null; stage.classList.remove("is-grabbing"); }
  big.addEventListener("pointerdown", (e) => {
    const l = letters.find((x) => x.el === e.target);
    if (!l || !l.solid || grab || e.button) return;
    const [x, y] = point(e), dx = x - l.x, dy = y - l.y, cos = Math.cos(l.a), sin = Math.sin(l.a);
    grab = { l, id: e.pointerId, x, y, lx: dx * cos + dy * sin, ly: dy * cos - dx * sin, at: e.timeStamp, sx: e.clientX, sy: e.clientY, mine: false };
    stage.classList.add("is-grabbing");
    wake();
  });
  big.addEventListener("mousedown", (e) => e.preventDefault()); // dragging must not select text
  addEventListener("pointermove", (e) => { if (grab && e.pointerId === grab.id) [grab.x, grab.y] = point(e); }, { passive: true });
  for (const end of ["pointerup", "pointercancel"]) addEventListener(end, (e) => { if (grab && e.pointerId === grab.id) drop(); });
  // Touch: a quick vertical swipe still scrolls the page; a short press or a sideways move holds the letter.
  big.addEventListener("touchmove", (e) => {
    if (!grab) return;
    const f = e.touches[0];
    grab.mine = grab.mine || e.timeStamp - grab.at > 130 || Math.abs(f.clientX - grab.sx) > Math.abs(f.clientY - grab.sy);
    if (grab.mine && e.cancelable) e.preventDefault();
  }, { passive: false });

  addEventListener("scroll", wake, { passive: true });
  let width = 0, height = 0;
  new ResizeObserver(() => {
    if (stage.offsetWidth === width && Math.abs(stage.offsetHeight - height) < 1) return;
    width = stage.offsetWidth; height = stage.offsetHeight;
    drop(); build();
    mode = wanted();
    for (const l of letters) if (mode === HEAP) { l.solid = true; l.done = false; } else place(l, mode);
    show(mode === BAR); draw(); wake();
  }).observe(stage);
  new IntersectionObserver((es) => { near = es[es.length - 1].isIntersecting; stage.classList.toggle("is-far", !near); wake(); }, { rootMargin: "30% 0px" }).observe(section);
})();
