// Top Frame site: small progressive enhancements. Everything works without it.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const root = document.documentElement;
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const fine = matchMedia('(hover: hover) and (pointer: fine)');
const vt = fn => {
  if (!document.startViewTransition || calm.matches || document.hidden) return fn(), null;
  const t = document.startViewTransition(fn);
  t.ready.catch(() => {});
  t.finished.catch(() => {});
  return t;
};
const plainClick = e => !(e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey);

// ---- Visibility: reveals, in-view flags, header material, scrollspy --------
const reveal = new IntersectionObserver(entries => {
  for (const e of entries) if (e.isIntersecting) { e.target.classList.add('in'); reveal.unobserve(e.target); }
}, { rootMargin: '0px 0px -8% 0px', threshold: 0.12 });
$$('[data-reveal]').forEach(el => reveal.observe(el));

const inview = new IntersectionObserver(entries => {
  for (const e of entries) e.target.classList.toggle('inview', e.isIntersecting);
});
$$('.hero, .ticker, .bar-demo').forEach(el => inview.observe(el));

const header = $('.site-header');
const sentinel = document.createElement('div');
sentinel.style.cssText = 'position:absolute;top:0;left:0;width:1px;height:32px;pointer-events:none';
document.body.prepend(sentinel);
new IntersectionObserver(([e]) => header.classList.toggle('scrolled', !e.isIntersecting)).observe(sentinel);

const navLinks = $$('.desktop-nav a[href^="#"]');
const spy = new IntersectionObserver(entries => {
  for (const e of entries) {
    if (!e.isIntersecting) continue;
    navLinks.forEach(a => a.hash === '#' + e.target.id ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current'));
  }
}, { rootMargin: '-35% 0px -60% 0px' });
navLinks.forEach(a => { const s = $(a.hash); if (s) spy.observe(s); });

// ---- Theme: circular reveal from the toggle --------------------------------
$('.theme-toggle').addEventListener('click', e => {
  const next = root.dataset.theme === 'dark' ? 'light' : 'dark';
  const apply = () => {
    if (next === 'dark') root.dataset.theme = 'dark'; else delete root.dataset.theme;
    try { localStorage.setItem('top-frame-theme', next); } catch {}
  };
  root.classList.add('vt-theme');
  const t = vt(apply);
  if (!t) return root.classList.remove('vt-theme');
  const b = e.currentTarget.getBoundingClientRect();
  const x = b.left + b.width / 2, y = b.top + b.height / 2;
  const r = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  t.ready.then(() => root.animate(
    { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${r}px at ${x}px ${y}px)`] },
    { duration: 560, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)', pseudoElement: '::view-transition-new(root)' })).catch(() => {});
  const done = () => root.classList.remove('vt-theme');
  t.finished.then(done, done);
});

// ---- Disclosures (mobile nav, download menu) --------------------------------
const disclosures = $$('details.disclosure');
document.addEventListener('pointerdown', e => disclosures.forEach(d => { if (d.open && !d.contains(e.target)) d.open = false; }));
document.addEventListener('keydown', e => {
  if (e.key !== 'Escape') return;
  disclosures.forEach(d => { if (d.open) { d.open = false; $('summary', d).focus({ preventScroll: true }); } });
});
disclosures.forEach(d => $('.popover', d).addEventListener('click', e => { if (e.target.closest('a')) d.open = false; }));

// ---- Platform detection and download picker ---------------------------------
const radios = $$('.platform-options input');
const pill = $('.platform-pill');
const ua = (navigator.userAgentData?.platform || navigator.platform || navigator.userAgent).toLowerCase();
const phone = navigator.userAgentData?.mobile || /iphone|ipod|android/.test(ua);
const visitor = phone ? 'phone' : ua.includes('win') ? 'windows' : ua.includes('linux') && !ua.includes('android') ? 'linux' : 'macos';
function movePill() {
  const label = radios.find(r => r.checked)?.closest('label');
  if (!label || !pill) return;
  pill.style.setProperty('--x', label.offsetLeft + 'px');
  pill.style.setProperty('--y', label.offsetTop + 'px');
  pill.style.setProperty('--w', label.offsetWidth + 'px');
  pill.style.setProperty('--h', label.offsetHeight + 'px');
}
function choose(platform) {
  const r = radios.find(x => x.value === platform);
  if (r && !r.checked) { r.checked = true; movePill(); }
}
radios.forEach(r => r.addEventListener('change', movePill));
new ResizeObserver(movePill).observe($('.platform-options'));
choose(visitor);

// Windows and Linux visitors get their own primary button.
const primary = {
  windows: ['Download for Windows', 'Windows-x64-setup.exe', 'windows'],
  linux: ['Download for Linux', 'Linux-x86_64.AppImage', 'linux'],
}[visitor];
const macButton = $('.mac-download');
const closingButton = $('[data-dl]');
// iPhone and Android: the Mac app is not offered as their download; the note says so instead.
if (phone) {
  macButton.parentElement.hidden = true;
  closingButton.hidden = true;
  $$('.phone-note').forEach(n => { n.hidden = false; });
}
if (primary) {
  for (const a of [macButton, closingButton]) {
    a.href = a.href.replace('macOS.dmg', primary[1]);
    $('use', a).setAttribute('href', 'images/marks.svg#' + primary[2]);
    const label = a === closingButton ? $('[data-dl-label]', a) : [...a.childNodes].find(n => n.nodeType === 3 && n.textContent.trim());
    if (label) label.textContent = (a === closingButton ? '' : ' ') + primary[0];
    if (a === macButton) {
      const hint = $('.sr-only', a);
      if (hint) hint.textContent = primary[2] === 'windows' ? 'Windows setup EXE' : 'Linux AppImage';
    }
    a.removeAttribute('aria-haspopup');
  }
  $(`[data-checksum="${visitor}"]`).hidden = false;
}
// Each platform's first-run dialog; macOS keeps #install-help.
const showHelp = e => { if (plainClick(e)) setTimeout(() => $(primary ? `#${visitor}-install-help` : '#install-help').showModal(), 350); };
macButton.addEventListener('click', showHelp);
closingButton.addEventListener('click', showHelp);

function openTerminal() { choose('macos'); $$('#terminal details').forEach(d => { d.open = true; }); }
const menuTargets = ['macos', 'windows', 'linux'];
$$('.download-menu .popover a').forEach((a, i) => a.addEventListener('click', () => menuTargets[i] ? choose(menuTargets[i]) : openTerminal()));
$('[data-brew]').addEventListener('click', openTerminal);

// ---- Copy buttons -----------------------------------------------------------
const CHECK = '<svg width="17" height="17" aria-hidden="true"><use href="#i-check"></use></svg>';
$$('.commands').forEach(box => {
  const btn = $('button', box), code = $('code', box), status = $('.copy-feedback', box);
  const icon = btn.innerHTML;
  let timer;
  btn.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      status.textContent = 'Copied';
      btn.innerHTML = CHECK;
      btn.classList.add('copied');
    } catch {
      getSelection().selectAllChildren(code);
      status.textContent = 'Select and copy the commands manually.';
    }
    clearTimeout(timer);
    timer = setTimeout(() => { status.textContent = ''; btn.innerHTML = icon; btn.classList.remove('copied'); }, 2600);
  });
});

// ---- Screenshots: feature preview and gallery -------------------------------
const SHOTS = [
  ['settings-dark', 'Settings', 'Top Frame 5.0 Settings in dark mode: General, Appearance, Dashboard, Menu bar, Hide icons, Plugins and the rest of the sidebar sections'],
  ['settings-light', 'Settings in light mode', 'Top Frame 5.0 Settings in light mode, with the sidebar and the General section'],
  ['wide-dark', 'Detailed dashboard', 'Top Frame activity rings beside CPU, memory and network graphs in the wide dashboard'],
  ['menubar', 'Live menu bar', 'A real macOS menu bar with Top Frame reading CPU, memory and ping beside the chevron that reveals hidden icons'],
  ['overview-dark', 'Overview in dark mode', 'Top Frame activity rings, CPU usage by core and memory use in dark mode'],
  ['overview-light', 'Overview in light mode', 'CPU, memory, disk and battery activity rings and CPU details in light mode'],
  ['simple-dark', 'Simple dashboard', 'Compact tiles for CPU, memory, GPU, disk, battery, ping and network speeds'],
  ['network-dark', 'Network diagnostics', 'Latency plots with jitter, packet loss and DNS timings for several resolvers'],
  ['processes-dark', 'Processes', 'Top processes by CPU, memory and disk activity'],
  ['tools-dark', 'Tools', 'Keep awake options, coding agent activity, timers and menu bar icon status'],
  ['command-palette-dark', 'Command palette', 'The command palette searching for awake with keep-awake actions available'],
];
const shot = id => SHOTS.find(s => s[0] === id);
const format = id => id === 'wide-dark' ? 'wide' : id === 'menubar' ? 'strip' : id.startsWith('settings') ? 'settings' : 'portrait';
const size = id => ({ settings: [1880, 1280], wide: [2112, 1432], portrait: [792, 1512], strip: [2940, 64] })[format(id)];
const src = id => `shots/${id}.avif`;
const ready = url => { const im = new Image(); im.src = url; return im.decode().catch(() => {}); };
function show(img, id) {
  const [w, h] = size(id);
  img.width = w; img.height = h;
  img.src = src(id);
  img.alt = shot(id)[2];
  img.className = 'capture ' + format(id);
}

const previewLink = $('.preview-link');
const previewImg = $('img', previewLink);
const previewCaption = $('.shot-caption > span', previewLink);
previewLink.dataset.id = 'overview-light';
$$('.feature-list details').forEach(d => d.addEventListener('toggle', async () => {
  const id = d.dataset.shot;
  if (!d.open || previewLink.dataset.id === id) return;
  previewLink.dataset.id = id;
  await ready(src(id));
  if (previewLink.dataset.id !== id) return;
  vt(() => {
    show(previewImg, id);
    previewLink.href = `shots/${id}.webp`;
    previewCaption.firstChild.textContent = shot(id)[1] + ' ';
  });
}));

const gallery = $('#gallery');
const gImg = $('.gallery-viewport img', gallery);
const dots = $('.gallery-dots', gallery);
dots.innerHTML = '<li></li>'.repeat(SHOTS.length);
let gIndex = 0, stepSeq = 0, enterAnim = null;
function paint() {
  const [id, title] = SHOTS[gIndex];
  show(gImg, id);
  $('.gallery-name', gallery).textContent = title;
  $('.gallery-count', gallery).textContent = `${gIndex + 1} of ${SHOTS.length} · Sample data`;
  $('.full-size', gallery).href = `shots/${id}.webp`;
  $$('li', dots).forEach((li, i) => li.classList.toggle('on', i === gIndex));
}
async function step(dir, from = 0) {
  const seq = ++stepSeq;
  gIndex = (gIndex + dir + SHOTS.length) % SHOTS.length;
  const quick = calm.matches;
  const out = gImg.animate([{ transform: `translateX(${from}px)` }, { transform: `translateX(${from - dir * 80}px)`, opacity: 0 }],
    { duration: quick ? 0 : 170, easing: 'ease-in', fill: 'forwards' });
  await Promise.all([ready(src(SHOTS[gIndex][0])), out.finished]);
  // A newer step has taken over: it paints its own image and animates in.
  if (seq !== stepSeq) { out.cancel(); return; }
  paint();
  out.cancel();
  if (enterAnim) enterAnim.cancel();
  if (!quick) enterAnim = gImg.animate([{ transform: `translateX(${dir * 80}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }],
    { duration: 380, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' });
}
function openGallery(id) {
  gIndex = Math.max(0, SHOTS.findIndex(s => s[0] === id));
  paint();
  gallery.showModal();
}
const mainShot = () => 'settings-dark';
$$('a[aria-haspopup="dialog"]').forEach(a => a.addEventListener('click', e => {
  if (!plainClick(e) || a === macButton) return;
  e.preventDefault();
  const m = a.getAttribute('href').match(/shots\/([\w-]+)\.webp/);
  openGallery(m && !a.classList.contains('product-preview') ? m[1] : mainShot());
}));
$$('[data-step]', gallery).forEach(b => b.addEventListener('click', () => step(+b.dataset.step)));
gallery.addEventListener('keydown', e => {
  if (e.key === 'ArrowRight') step(1);
  if (e.key === 'ArrowLeft') step(-1);
});

// Swipe: the image follows the pointer 1:1, then commits by projected momentum.
let drag = null;
const viewport = $('.gallery-viewport', gallery);
viewport.addEventListener('pointerdown', e => {
  if (e.button) return;
  viewport.setPointerCapture(e.pointerId);
  drag = { x: e.clientX, dx: 0, t: e.timeStamp, v: 0 };
});
viewport.addEventListener('pointermove', e => {
  if (!drag) return;
  const dx = e.clientX - drag.x, dt = Math.max(1, e.timeStamp - drag.t);
  drag.v = (dx - drag.dx) / dt * 1000;
  drag.dx = dx;
  drag.t = e.timeStamp;
  gImg.style.transform = `translateX(${dx}px)`;
});
const release = () => {
  if (!drag) return;
  const { dx, v } = drag;
  drag = null;
  gImg.style.transform = '';
  const projected = dx + (v / 1000) * 0.99 / (1 - 0.99);
  if (Math.abs(projected) > 120) step(projected < 0 ? 1 : -1, dx);
  else if (dx) gImg.animate([{ transform: `translateX(${dx}px)` }, { transform: 'none' }], { duration: 420, easing: 'cubic-bezier(0.34, 1.4, 0.64, 1)' });
};
viewport.addEventListener('pointerup', release);
viewport.addEventListener('pointercancel', release);

$$('dialog.modal').forEach(d => d.addEventListener('click', e => {
  if (e.target === d || e.target.closest('[data-close]')) d.close();
}));

// ---- Top Frame 2 vision prototypes: click any card to see it big ---------------------
(() => {
  const vd = $('#vision-dialog');
  if (!vd) return;
  const vImg = $('.gallery-viewport img', vd);
  const vName = $('.vision-dialog-name', vd);
  const vText = $('.vision-dialog-text', vd);
  let vOpener = null;
  $$('.vision-open').forEach(btn => btn.addEventListener('click', () => {
    const src = btn.dataset.vision;
    if (!src) return;
    vImg.src = src;
    vImg.alt = btn.querySelector('img')?.alt || '';
    vName.textContent = btn.dataset.visionTitle || '';
    vText.textContent = btn.dataset.visionText || '';
    vOpener = btn;
    if (!vd.open) vd.showModal();
  }));
  vd.addEventListener('close', () => { if (vOpener) vOpener.focus(); });
})();

// ---- Stats count up once -------------------------------------------------------
const counter = new IntersectionObserver(entries => {
  for (const e of entries) {
    if (!e.isIntersecting) continue;
    counter.unobserve(e.target);
    const el = e.target, to = +el.dataset.count;
    if (!to || calm.matches) continue;
    const t0 = performance.now();
    const tick = now => {
      const p = Math.min(1, (now - t0) / 1300);
      el.textContent = Math.round(to * (1 - (1 - p) ** 4));
      if (p < 1) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  }
}, { threshold: 0.6 });
$$('[data-count]').forEach(el => counter.observe(el));

// ---- Hero: the window leans toward the pointer ------------------------------------
const tilt = $('.product-preview .tilt');
if (fine.matches && !calm.matches) {
  const hero = $('.hero');
  let frame = 0;
  hero.addEventListener('pointermove', e => {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      const r = tilt.getBoundingClientRect();
      tilt.style.setProperty('--rx', ((e.clientX - r.left - r.width / 2) / innerWidth * 6).toFixed(2) + 'deg');
      tilt.style.setProperty('--ry', (-(e.clientY - r.top - r.height / 2) / innerHeight * 4).toFixed(2) + 'deg');
    });
  });
  hero.addEventListener('pointerleave', () => { tilt.style.setProperty('--rx', '0deg'); tilt.style.setProperty('--ry', '0deg'); });
}

// ---- ⌘K quick navigation -------------------------------------------------------------
const palette = $('#palette');
const pInput = $('input', palette);
const pList = $('#palette-list');
const go = hash => { $(hash)?.scrollIntoView({ behavior: calm.matches ? 'auto' : 'smooth' }); history.replaceState(null, '', hash); };
const openExternal = url => window.open(url, '_blank', 'noopener');
const ACTIONS = [
  ['Features', 'Section', () => go('#features')],
  ['Menu bar demo', 'Section', () => go('#menu-bar')],
  ['Platforms', 'Section', () => go('#platforms')],
  ['Compare apps', 'Section', () => go('#compare')],
  ['Download', 'Section', () => go('#download')],
  ['Download for macOS', 'Download', () => { choose('macos'); go('#download'); }],
  ['Download for Windows', 'Download', () => { choose('windows'); go('#download'); }],
  ['Download for Linux', 'Download', () => { choose('linux'); go('#download'); }],
  ['Homebrew install', 'macOS', () => { openTerminal(); go('#terminal'); }],
  ['Privacy & performance', 'Section', () => go('#privacy')],
  ['FAQ', 'Section', () => go('#faq')],
  ['Feedback', 'Section', () => go('#feedback')],
  // GitHub links open in a new tab so the landing page stays where the visitor left it.
  ['Report a bug', 'GitHub', () => openExternal('https://github.com/top-frame/top-frame/issues/new?template=bug_report.yml')],
  ['Suggest a feature', 'GitHub', () => openExternal('https://github.com/top-frame/top-frame/issues/new?template=feature_request.yml')],
  ['Ask a question', 'GitHub', () => openExternal('https://github.com/top-frame/top-frame/discussions')],
  ['Screenshots', 'Gallery', () => openGallery(mainShot())],
  ['Top Frame 2 vision', 'Section', () => go('#top-frame-2')],
  ['Switch theme', 'Appearance', () => $('.theme-toggle').click()],
  ['Source code', 'GitHub', () => openExternal('https://github.com/top-frame/top-frame')],
  ['Changelog', 'GitHub', () => openExternal('https://github.com/top-frame/top-frame/blob/main/CHANGELOG.md')],
];
let pItems = ACTIONS, pSel = 0;
function select(i) {
  pSel = (i + pItems.length) % pItems.length;
  $$('li', pList).forEach((li, k) => li.setAttribute('aria-selected', k === pSel));
  $('#pal-' + pSel)?.scrollIntoView({ block: 'nearest' });
  pInput.setAttribute('aria-activedescendant', 'pal-' + pSel);
}
function renderPalette() {
  const q = pInput.value.trim().toLowerCase();
  pItems = ACTIONS.filter(([t, k]) => (t + ' ' + k).toLowerCase().includes(q));
  pList.innerHTML = pItems.length
    ? pItems.map(([t, k], i) => `<li role="option" id="pal-${i}" style="--i:${i}">${t}<span>${k}</span></li>`).join('')
    : '<li class="empty">No matches</li>';
  if (pItems.length) select(0); else pInput.removeAttribute('aria-activedescendant');
}
function runPalette(i) { const a = pItems[i]; if (!a) return; palette.close(); a[2](); }
function openPalette() { pInput.value = ''; renderPalette(); palette.showModal(); pInput.focus(); }
pInput.addEventListener('input', renderPalette);
pInput.addEventListener('keydown', e => {
  if (e.isComposing || e.keyCode === 229) return; // IME: Enter and arrows edit the composition
  if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && pItems.length) { e.preventDefault(); select(pSel + (e.key === 'ArrowDown' ? 1 : -1)); }
  if (e.key === 'Enter') { e.preventDefault(); runPalette(pSel); }
});
pList.addEventListener('click', e => { const li = e.target.closest('li[role=option]'); if (li) runPalette(+li.id.slice(4)); });
palette.addEventListener('click', e => { if (e.target === palette) palette.close(); });
// The shortcut label shows only where a hardware keyboard is likely (a fine pointer), so touch visitors never see it.
const paletteBtn = $('.palette-open');
const paletteKey = ua.includes('mac') ? 'Cmd+K' : 'Ctrl+K';
if (fine.matches) {
  const keyLabel = $('.palette-key', paletteBtn);
  keyLabel.textContent = paletteKey;
  keyLabel.hidden = false;
  paletteBtn.setAttribute('aria-label', `Quick navigation, ${paletteKey}`);
  paletteBtn.title = `Quick navigation (${paletteKey})`;
}
paletteBtn.addEventListener('click', openPalette);
document.addEventListener('keydown', e => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); palette.open ? palette.close() : openPalette(); }
});

// ---- The macOS desktop demo: the dropdown and the Settings window really work --------
(() => {
  const stage = $('.mac');
  if (!stage) return;
  const pop = $('#mac-pop', stage);
  const win = $('#mac-win', stage);
  const popFrame = pop && pop.querySelector('iframe');
  const toggle = $('.mb-topframe', stage);
  if (!pop || !win || !popFrame) return;

  // The dropdown stays hidden until it is opened, so its live app is only booted on first open
  // (and warmed on first hover/focus) instead of booting a third copy of the app on page load.
  const popLoad = () => {
    const lazy = popFrame.getAttribute('data-src');
    if (lazy && !popFrame.getAttribute('src')) popFrame.setAttribute('src', lazy);
  };
  const popOpen = v => {
    pop.classList.toggle('is-open', v);
    if (toggle) toggle.setAttribute('aria-expanded', String(v));
    if (v) popLoad();
  };
  const winOpen = v => win.classList.toggle('is-open', v);
  // The window shows the app's own dashboard (Overview), the same surface the Mac app pins open.
  // The dropdown's Settings entry swaps it to the app's Settings view, exactly as the app does.
  const winFrame = win.querySelector('iframe');
  // The two views are the same document with a different hash, and a hash-only src change never
  // reloads an iframe, so the embedded app wouldn't re-read its hash. A differing query string
  // makes it a real navigation, so the app actually switches to Overview or Settings.
  const winSrc = view => view === 'settings' ? 'app/index.html?v=s#mock-settings' : 'app/index.html?v=d#mock';
  const winShow = view => {
    if (winFrame) {
      const src = winSrc(view);
      if (winFrame.getAttribute('src') !== src) winFrame.setAttribute('src', src);
    }
    winOpen(true);
  };

  // The dropdown is the app's real 396x756 popover; scale it with the desktop (which stands in
  // for a 1440px-wide screen) so it keeps the app's true proportions instead of squashing, and
  // hang it under the menu bar item that opens it, the way macOS drops a menu bar popover.
  const fitPop = () => {
    const r = stage.getBoundingClientRect();
    if (!r.width) return;
    if (window.matchMedia('(max-width: 40rem)').matches) {
      stage.style.removeProperty('--pop-scale');
      stage.style.removeProperty('--pop-left');
      return;
    }
    stage.style.setProperty('--pop-scale', Math.min(1, r.width / 1440).toFixed(4));
    if (!toggle) return;
    const t = toggle.getBoundingClientRect();
    if (!t.width) return;
    const centre = t.left + t.width / 2 - r.left;
    const maxLeft = Math.max(12, r.width - 396 - 12);
    stage.style.setProperty('--pop-left', Math.min(Math.max(centre - 198, 12), maxLeft).toFixed(1) + 'px');
  };
  fitPop();
  window.addEventListener('resize', fitPop);
  if (window.ResizeObserver) new ResizeObserver(fitPop).observe(stage);

  // the Top Frame readings in the menu bar drop the dropdown down, like the real item
  if (toggle) {
    toggle.addEventListener('click', () => popOpen(!pop.classList.contains('is-open')));
    toggle.addEventListener('pointerenter', popLoad, { once: true });
    toggle.addEventListener('focus', popLoad, { once: true });
  }

  // the window's red dot closes it (and puts the dashboard back)
  const closeDot = $('.mac-close', win);
  if (closeDot) closeDot.addEventListener('click', () => { winShow('dash'); winOpen(false); if (toggle) toggle.focus(); });

  // The app is same-origin, so we can listen inside it and catch the actions it would hand
  // to macOS (open Settings, quit) and play them out on the scene instead of a dead click.
  const onFrame = (frame, fn) => {
    const run = () => { try { if (frame.contentDocument) fn(frame.contentDocument); } catch (e) {} };
    frame.addEventListener('load', run); // fires again once the app document replaces about:blank
    run();
  };
  onFrame(popFrame, doc => {
    if (doc.__wired) return;
    doc.__wired = true;
    doc.addEventListener('click', e => {
      const b = e.target.closest('button, a, [role="tab"]');
      if (!b) return;
      const label = (b.textContent || '').trim();
      if (b.id === 'b-set' || /^(Customize|Manage plugins)$/i.test(label)) { winShow('settings'); popOpen(false); }
      else if (b.id === 'b-quit') popOpen(false);
    }, true);
  });
})();

// ---- The Agents section: the app's Tools tab, live and interactive --------------------
(() => {
  const phone = $('.agents-phone');
  if (!phone) return;
  // Render the live app at the popover's true 396x756 and scale it to the column width, so it
  // lays out exactly as the app does and stays clickable.
  const fit = () => {
    const w = phone.getBoundingClientRect().width;
    if (w) phone.style.setProperty('--agents-scale', (w / 396).toFixed(4));
  };
  fit();
  window.addEventListener('resize', fit);
  if (window.ResizeObserver) new ResizeObserver(fit).observe(phone);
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
