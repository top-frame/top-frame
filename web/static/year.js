// 2026 year in review: countdown, chapter scrollspy, card reveals, release-pulse
// scrubber and the searchable release index. Everything reads fine with scripts off.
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

  // Release pulse: pick any of the 34 days by click, drag or arrow keys; Play steps the year.
  var chart = document.querySelector('[data-yr-chart]');
  var dataEl = document.getElementById('yr-data');
  var bands = chart && dataEl ? Array.prototype.slice.call(chart.querySelectorAll('.yr-bar')) : [];
  if (bands.length && dataEl) {
    var year;
    try { year = JSON.parse(dataEl.textContent); } catch (e) { year = null; }
    if (year && year.days && year.days.length === bands.length) {
      var dateEl = document.querySelector('[data-yr-date]');
      var countEl = document.querySelector('[data-yr-count]');
      var countLabel = document.querySelector('[data-yr-count-label]');
      var chLink = document.querySelector('[data-yr-chlink]');
      var tagList = document.querySelector('[data-yr-tags]');
      var live = document.querySelector('[data-yr-live]');
      var play = document.querySelector('[data-yr-play]');
      var at = 27; // 25 December, the 9-release peak
      var timer = null;

      var plural = function (n) { return n === 1 ? 'release' : 'releases'; };

      var show = function (i, moveFocus) {
        i = Math.max(0, Math.min(bands.length - 1, i));
        at = i;
        var d = year.days[i];
        var ch = year.chapters[d.ch - 1];
        bands.forEach(function (b, j) {
          if (j === i) b.setAttribute('aria-current', 'true');
          else b.removeAttribute('aria-current');
          b.tabIndex = j === i ? 0 : -1;
        });
        if (dateEl) {
          dateEl.setAttribute('datetime', d.date);
          dateEl.textContent = d.long;
        }
        if (countEl) countEl.textContent = String(d.n);
        if (countLabel) countLabel.textContent = plural(d.n);
        if (chLink) {
          chLink.setAttribute('href', '#ch-' + d.ch);
          chLink.textContent = 'Chapter ' + d.ch + ' \u00b7 ' + ch.title;
        }
        if (tagList) {
          tagList.textContent = '';
          if (!d.n) {
            var none = document.createElement('li');
            none.className = 'yr-tag-none';
            none.textContent = 'Nothing shipped this day.';
            tagList.appendChild(none);
          } else {
            d.v.forEach(function (tag, k) {
              var li = document.createElement('li');
              var a = document.createElement('a');
              a.className = 'yr-tag-link';
              a.href = d.u[k];
              a.textContent = tag;
              li.appendChild(a);
              tagList.appendChild(li);
            });
          }
        }
        if (live) live.textContent = d.long + ': ' + d.n + ' ' + plural(d.n) + '. Chapter ' + d.ch + ', ' + ch.title + '.';
        if (moveFocus) bands[i].focus();
      };

      var stop = function () {
        if (timer) { clearInterval(timer); timer = null; }
        if (play) {
          play.setAttribute('aria-pressed', 'false');
          play.textContent = 'Play the year';
        }
      };

      var start = function () {
        if (at >= bands.length - 1) show(0, false);
        if (play) {
          play.setAttribute('aria-pressed', 'true');
          play.textContent = 'Pause';
        }
        timer = setInterval(function () {
          if (at >= bands.length - 1) { stop(); return; }
          show(at + 1, false);
        }, 420);
      };

      var dayOf = function (el) {
        var bar = el && el.closest ? el.closest('.yr-bar') : null;
        return bar ? bands.indexOf(bar) : -1;
      };
      // Fall back to the nearest bar so a click in the gap or above a short bar still counts.
      var nearestDay = function (x) {
        var best = -1, dist = Infinity;
        bands.forEach(function (b, j) {
          var r = b.getBoundingClientRect();
          var d = x < r.left ? r.left - x : x > r.right ? x - r.right : 0;
          if (d < dist) { dist = d; best = j; }
        });
        return best;
      };

      bands.forEach(function (b, i) {
        b.addEventListener('click', function (e) {
          e.preventDefault();
          show(i, false);
        });
        b.addEventListener('keydown', function (e) {
          var next = -1;
          if (e.key === 'ArrowRight' || e.key === 'ArrowDown') next = Math.min(bands.length - 1, i + 1);
          else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') next = Math.max(0, i - 1);
          else if (e.key === 'Home') next = 0;
          else if (e.key === 'End') next = bands.length - 1;
          else if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); show(i, true); return; }
          if (next >= 0) {
            e.preventDefault();
            show(next, true);
          }
        });
      });

      // Drag across the bars like a scrubber. touch-action: pan-y keeps vertical scroll.
      var dragging = false;
      var scrub = function (e) {
        var day = dayOf(document.elementFromPoint(e.clientX, e.clientY));
        if (day < 0) day = nearestDay(e.clientX);
        if (day >= 0 && day !== at) show(day, false);
      };
      chart.addEventListener('pointerdown', function (e) {
        if (e.button && e.button !== 0) return;
        var day = dayOf(e.target);
        if (day < 0) day = nearestDay(e.clientX);
        if (day < 0) return;
        dragging = true;
        if (chart.setPointerCapture) { try { chart.setPointerCapture(e.pointerId); } catch (err) {} }
        if (timer) stop();
        show(day, false);
      });
      chart.addEventListener('pointermove', function (e) { if (dragging) scrub(e); });
      var endDrag = function () { dragging = false; };
      chart.addEventListener('pointerup', endDrag);
      chart.addEventListener('pointercancel', endDrag);

      if (play) {
        play.addEventListener('click', function () {
          if (timer) stop(); else start();
        });
      }

      show(at, false);
      if (!reduce) chart.classList.add('is-ready');
    }
  }

  // Release index: filter the server-rendered list by text and chapter.
  var index = document.querySelector('[data-yr-index]');
  var search = document.querySelector('[data-yr-search]');
  var chapterSel = document.querySelector('[data-yr-chapter]');
  if (index && search && chapterSel) {
    var rows = Array.prototype.slice.call(index.querySelectorAll('.yr-rel'));
    rows.forEach(function (row) {
      row._hay = (row.getAttribute('data-search') || row.textContent).toLowerCase();
    });
    var countOut = document.querySelector('[data-yr-index-count]');
    var empty = document.querySelector('[data-yr-empty]');
    var clearTop = document.querySelector('.yr-filter [data-yr-clear]');
    var total = rows.length;

    var filter = function () {
      var query = search.value.trim().toLowerCase();
      var terms = query ? query.split(/\s+/) : [];
      var ch = chapterSel.value;
      var shown = 0;
      rows.forEach(function (row) {
        var ok = (!ch || row.getAttribute('data-ch') === ch);
        if (ok && terms.length) {
          for (var t = 0; t < terms.length; t++) {
            if (row._hay.indexOf(terms[t]) === -1) { ok = false; break; }
          }
        }
        row.hidden = !ok;
        if (ok) shown++;
      });
      if (countOut) {
        countOut.textContent = (ch || terms.length) ? 'Showing ' + shown + ' of ' + total : total + ' releases';
      }
      if (empty) empty.hidden = shown > 0;
      if (clearTop) clearTop.hidden = !(query || ch);
    };

    var reset = function () {
      search.value = '';
      chapterSel.value = '';
      filter();
      search.focus();
    };

    search.addEventListener('input', filter);
    search.addEventListener('keydown', function (e) {
      if (e.key === 'Escape' && search.value) {
        e.preventDefault();
        search.value = '';
        filter();
      }
    });
    chapterSel.addEventListener('change', filter);
    document.querySelectorAll('[data-yr-clear]').forEach(function (btn) {
      btn.addEventListener('click', reset);
    });
    filter();
  }

  // Early days: pick a build to see what it added, search those commands, tick switches.
  var demo = document.querySelector('[data-yr-demo]');
  if (demo) {
    var builds = Array.prototype.slice.call(demo.querySelectorAll('[data-yr-build]'));
    var drows = Array.prototype.slice.call(demo.querySelectorAll('.yr-demo-row'));
    var dsearch = demo.querySelector('[data-yr-demo-search]');
    var dver = demo.querySelector('[data-yr-demo-ver]');
    var dclock = demo.querySelector('[data-yr-demo-clock]');
    var dcount = demo.querySelector('[data-yr-demo-count]');
    var dnote = demo.querySelector('[data-yr-demo-note]');
    var dnames = ['v0.2.0', 'v0.3–v0.8', 'v0.8.1–v0.16', 'v1.0.1–v2.7.1'];
    var dvers = [
      'v0.2.0 · 28 November 2026',
      'v0.3 – v0.8 · 29–30 November 2026',
      'v0.8.1 – v0.16 · 1–8 December 2026',
      'v1.0.1 – v2.7.1 · 10–15 December 2026'
    ];
    var dclocks = ['Sat 28 Nov', 'Sun 29 Nov', 'Tue 1 Dec', 'Thu 10 Dec'];
    var dflat = 'Drawn from the release notes — a small model of the app, not the app itself.';
    var build = 0;

    var demoFilter = function () {
      var q = (dsearch.value || '').trim().toLowerCase();
      var inBuild = 0, shown = 0, on = 0, later = -1;
      drows.forEach(function (row) {
        var era = Number(row.getAttribute('data-era'));
        var match = !q || row.textContent.toLowerCase().indexOf(q) !== -1;
        var here = era <= build;
        if (here) {
          inBuild++;
          if (match) shown++;
          if (row.querySelector('input').checked) on++;
        } else if (match && later < 0) {
          later = era;
        }
        row.hidden = !(here && match);
      });
      dcount.textContent = q
        ? 'Showing ' + shown + ' of ' + inBuild + ' commands'
        : inBuild + ' commands in ' + dnames[build] + ' · ' + on + ' on';
      dnote.textContent = q && shown === 0
        ? (later >= 0
          ? 'That one arrives in ' + dnames[later] + ' — pick that build to see it.'
          : 'No early build had a command matching “' + q + '”.')
        : dflat;
    };

    builds.forEach(function (btn, i) {
      btn.addEventListener('click', function () {
        build = Number(btn.getAttribute('data-yr-build'));
        builds.forEach(function (b) { b.setAttribute('aria-pressed', b === btn ? 'true' : 'false'); });
        dver.textContent = dvers[build];
        dclock.textContent = dclocks[build];
        demoFilter();
      });
      if (i === 0 && btn.getAttribute('aria-pressed') !== 'true') btn.setAttribute('aria-pressed', 'true');
    });

    dsearch.addEventListener('input', demoFilter);
    dsearch.addEventListener('keydown', function (e) {
      if (e.key === 'Escape' && dsearch.value) {
        e.preventDefault();
        dsearch.value = '';
        demoFilter();
      }
    });
    drows.forEach(function (row) {
      row.querySelector('input').addEventListener('change', demoFilter);
    });
    demoFilter();
  }
})();
