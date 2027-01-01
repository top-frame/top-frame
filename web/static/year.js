// 2026 year in review: New Year countdown, chapter scrollspy and card reveals.
// Everything on the page reads fine with scripts off.
(function () {
  'use strict';

  // Local midnight, so the countdown flips when the year does where the reader is.
  var midnight = new Date(2027, 0, 1, 0, 0, 0);
  var clocks = document.querySelectorAll('[data-ny-countdown], [data-ny-long]');
  if (clocks.length) {
    var pad = function (n) { return (n < 10 ? '0' : '') + n; };
    var tick = function () {
      var left = Math.max(0, midnight - new Date());
      var text, long;
      if (left <= 0) {
        text = 'Happy 2027';
        long = 'It is 2027 — Happy New Year';
      } else {
        var mins = Math.floor(left / 60000);
        var d = Math.floor(mins / 1440), h = Math.floor((mins % 1440) / 60), m = mins % 60;
        text = '2027 in ' + (d > 0 ? d + 'd ' + h + 'h' : h > 0 ? h + 'h ' + pad(m) + 'm' : m + 'm');
        var parts = [];
        if (d > 0) parts.push(d + (d === 1 ? ' day' : ' days'));
        if (h > 0) parts.push(h + (h === 1 ? ' hour' : ' hours'));
        if (m > 0 || !parts.length) parts.push(m + (m === 1 ? ' minute' : ' minutes'));
        long = '2027 begins in ' + parts.join(' ');
      }
      clocks.forEach(function (el) {
        el.textContent = el.hasAttribute('data-ny-long') ? long : text;
        el.hidden = false;
      });
    };
    tick();
    setInterval(tick, 30000);
  }

  var reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // Scrollspy for the chapter rail.
  var railLinks = Array.prototype.slice.call(document.querySelectorAll('.yr-rail a[href^="#ch-"]'));
  var chapters = railLinks.map(function (a) { return document.getElementById(a.getAttribute('href').slice(1)); });
  if (railLinks.length && chapters.length && 'IntersectionObserver' in window) {
    var current = function (id) {
      railLinks.forEach(function (a) {
        if (a.getAttribute('href') === '#' + id) a.setAttribute('aria-current', 'true');
        else a.removeAttribute('aria-current');
      });
    };
    current(chapters[0].id);
    var spy = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) current(entry.target.id);
      });
    }, { rootMargin: '-30% 0px -60% 0px', threshold: 0 });
    chapters.forEach(function (ch) { if (ch) spy.observe(ch); });
    railLinks.forEach(function (a) {
      a.addEventListener('click', function () { current(a.getAttribute('href').slice(1)); });
    });
  }

  // Reveal cards as they scroll in, unless the reader asked for less motion.
  if (!reduce && 'IntersectionObserver' in window) {
    var items = document.querySelectorAll('[data-yr-reveal]');
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          entry.target.classList.add('is-in');
          io.unobserve(entry.target);
        }
      });
    }, { rootMargin: '0px 0px -8% 0px', threshold: 0 });
    items.forEach(function (el, i) {
      el.classList.add('yr-reveal');
      el.style.transitionDelay = (i % 6) * 45 + 'ms';
      io.observe(el);
    });
  }
})();
