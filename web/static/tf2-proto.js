/* Top Frame 2 prototype bench: cards 09–33 from the build plan, each a small demo on the same
   made-up sample day as tf2.js. Nothing here reads the visitor's Mac, uses a network or stores data. */
(() => {
  "use strict";
  const bench = document.querySelector("[data-tf2-bench]");
  const T = window.TF2;
  if (!bench || !T) return;
  const { N, at, clock, day, during, story } = T;
  const $ = (root, sel) => root.querySelector(sel);
  const $$ = (root, sel) => [...root.querySelectorAll(sel)];
  const card = (n) => $(bench, `[data-proto="${n}"]`);
  const r = (n) => Math.round(n);
  const peak = (arr) => arr.reduce((best, v, i) => (v > arr[best] ? i : best), 0);
  const NS = "http://www.w3.org/2000/svg";
  const node = (tag, text, cls) => { const n = document.createElement(tag); if (text != null) n.textContent = text; if (cls) n.className = cls; return n; };
  const btn = (text, cls) => { const b = node("button", text, cls); b.type = "button"; return b; };
  const setText = (n, text) => { if (n && n.textContent !== text) n.textContent = text; };
  const on = (n, type, fn) => { if (n) n.addEventListener(type, fn); };
  const svg = (tag, attrs) => { const n = document.createElementNS(NS, tag); for (const [k, v] of Object.entries(attrs || {})) n.setAttribute(k, v); return n; };
  const option = (value, text) => { const o = document.createElement("option"); o.value = value; o.textContent = text; return o; };
  const renderFacts = (dl, pairs) => {
    if (!dl) return;
    dl.replaceChildren(...pairs.map(([k, v]) => {
      const row = node("div"), dt = node("dt", k), dd = node("dd", v);
      row.append(dt, dd);
      return row;
    }));
  };
  const fmtMin = (m) => String(Math.floor(m / 60)).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0");

  // ---- Lane filter ---------------------------------------------------------------------------
  const cards = $$(bench, ".tf2-proto");
  const count = $(bench, "[data-bench-count]");
  const LANES = { a: "A · Answers", b: "B · Replay", c: "C · Agents", d: "D · Surfaces", e: "E · Energy" };
  $$(bench, "[data-lane-filter]").forEach((b) => on(b, "click", () => {
    const lane = b.dataset.laneFilter;
    $$(bench, "[data-lane-filter]").forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
    let shown = 0;
    cards.forEach((c) => { const show = lane === "all" || c.dataset.lane === lane; c.hidden = !show; if (show) shown++; });
    setText(count, lane === "all" ? `Showing all ${shown} prototypes.` : `Showing ${shown} prototypes in ${LANES[lane]}.`);
  }));

  // ---- 09 · Why now? -------------------------------------------------------------------------
  {
    const c = card("09");
    if (c) {
      const time = $(c, "[data-why-time]"), said = $(c, "[data-why-said]"), stamp = $(c, "[data-why-clock]");
      const facts = $(c, "[data-why-facts]");
      const i = () => Math.max(0, Math.min(N - 1, +time.value));
      const paint = () => {
        const k = i(), title = story(k)[0];
        time.setAttribute("aria-valuetext", clock(k));
        setText(stamp, clock(k));
        let sentence, rows;
        if (title === "Asleep") {
          sentence = "Nothing is wrong: the Mac is asleep.";
          rows = [["Processor", r(day.cpu[k]) + "%"], ["Temperature", r(day.temp[k]) + " °C"], ["Network", "off"]];
        } else if (during(k, "14:26", "15:40")) {
          sentence = k < at("15:20") ? "Two coding agents are sharing the processor." : "The agents are finishing; the processor is cooling down.";
          rows = [["Processor", r(day.cpu[k]) + "%"], ["Temperature", r(day.temp[k]) + " °C"], ["Agents working", k < at("15:10") ? "2" : "1"]];
        } else if (during(k, "18:04", "19:10")) {
          sentence = "The video call is using the processor and draining the battery.";
          rows = [["Processor", r(day.cpu[k]) + "%"], ["Temperature", r(day.temp[k]) + " °C"], ["Battery", r(day.battery[k]) + "% — falling fast"]];
        } else if (during(k, "08:00", "23:00") && !day.net[k]) {
          sentence = "The network is offline: Wi-Fi moved to another access point.";
          rows = [["Processor", r(day.cpu[k]) + "%"], ["Temperature", r(day.temp[k]) + " °C"], ["Network", "offline"]];
        } else {
          sentence = "Nothing unusual: light work and the processor is nearly idle.";
          rows = [["Processor", r(day.cpu[k]) + "%"], ["Temperature", r(day.temp[k]) + " °C"], ["Battery", r(day.battery[k]) + "%"]];
        }
        setText(said, sentence);
        renderFacts(facts, rows);
      };
      on(time, "input", paint);
      paint();
    }
  }

  // ---- 10 · Baseline compare -----------------------------------------------------------------
  {
    const c = card("10");
    if (c) {
      const svgRoot = $(c, "[data-base-chart]"), hour = $(c, "[data-base-hour]"), hourOut = $(c, "[data-base-hour-out]"), out = $(c, "[data-base-out]");
      const metricBtns = $$(c, "[data-base-metric]");
      const METRICS = {
        cpu: { name: "Processor", unit: "%", digits: 0, need: 10, usual: (h) => (h < 8 || h >= 23 ? 3.2 : 13 + 9 * Math.sin(Math.PI * (h - 8) / 15)) },
        temp: { name: "Temperature", unit: " °C", digits: 0, need: 4, usual: (h) => 35.5 + 0.42 * (h < 8 || h >= 23 ? 3.2 : 13 + 9 * Math.sin(Math.PI * (h - 8) / 15)) },
        net: { name: "Network", unit: " MB/s", digits: 1, need: 8, usual: (h) => (h < 8 || h >= 23 ? 0.15 : 1.8 + 4 * Math.max(0, Math.sin(Math.PI * (h - 11) / 11))) },
      };
      const hourly = {};
      ["cpu", "temp", "net"].forEach((k) => {
        const sums = Array(24).fill(0), nums = Array(24).fill(0);
        for (let i = 0; i < N; i++) { const h = Math.floor(i / 30); sums[h] += day[k][i]; nums[h]++; }
        hourly[k] = sums.map((s, h) => s / nums[h]);
      });
      let metric = "cpu";
      const paint = () => {
        const m = METRICS[metric], h = +hour.value, today = hourly[metric];
        const usual = today.map((_, x) => m.usual(x));
        const max = Math.max(...today, ...usual) * 1.14 || 1;
        const left = 5, right = 5, top = 6, bottom = 13, w = 240 - left - right, hgt = 74 - top - bottom;
        const x = (x) => left + (x + 0.5) * w / 24, y = (v) => top + (1 - v / max) * hgt;
        let markup = `<polyline class="proto-chart-base" points="${usual.map((v, i) => x(i).toFixed(1) + "," + y(v).toFixed(1)).join(" ")}"/>`;
        today.forEach((v, i) => {
          const unusual = Math.abs(v - usual[i]) > Math.max(m.need, usual[i] * 0.45);
          const bx = left + i * w / 24 + 1.2, by = y(v), bh = Math.max(0.5, top + hgt - by);
          markup += `<rect class="proto-chart-bar${unusual ? " is-unusual" : ""}${i === h ? " is-picked" : ""}" x="${bx.toFixed(1)}" y="${by.toFixed(1)}" width="${(w / 24 - 2.4).toFixed(1)}" height="${bh.toFixed(1)}" rx="1"/>`;
        });
        markup += `<line class="proto-chart-cursor" x1="${x(h).toFixed(1)}" x2="${x(h).toFixed(1)}" y1="${top - 3}" y2="${top + hgt + 2}"/>`;
        svgRoot.innerHTML = markup;
        const a = today[h], b = usual[h], diff = a - b, fmt = (v) => v.toFixed(m.digits);
        const verdict = Math.abs(diff) > Math.max(m.need, b * 0.45)
          ? `${Math.abs(diff).toFixed(m.digits)} ${m.unit.trim()} ${diff > 0 ? "above" : "below"} your last 14 days — ${diff > 0 ? "unusual" : "quieter than usual"}.`
          : "Within your usual range for this hour.";
        setText(out, `${String(h).padStart(2, "0")}:00–${String(h + 1).padStart(2, "0")}:00 · ${m.name} averaged ${fmt(a)}${m.unit} today vs ${fmt(b)}${m.unit} usual — ${verdict}`);
        setText(hourOut, String(h).padStart(2, "0") + ":00");
        hour.setAttribute("aria-valuetext", `${String(h).padStart(2, "0")}:00`);
        metricBtns.forEach((x2) => x2.setAttribute("aria-pressed", String(x2.dataset.baseMetric === metric)));
      };
      metricBtns.forEach((b) => on(b, "click", () => { metric = b.dataset.baseMetric; paint(); }));
      on(hour, "input", paint);
      paint();
    }
  }

  // ---- 11 · Ask without a model --------------------------------------------------------------
  {
    const c = card("11");
    if (c) {
      const input = $(c, "[data-digest-q]"), list = $(c, "[data-digest-list]"), status = $(c, "[data-digest-count]");
      const chips = $$(c, "[data-digest-chip]"), clear = $(c, "[data-digest-clear]");
      const callDrop = r(day.battery[at("18:04")] - day.battery[at("19:10")]);
      const eveningDrop = r(day.battery[at("18:00")] - day.battery[at("21:30")]);
      const ENTRIES = [
        { time: "08:00–09:00", title: "Quiet start", text: "Processor about 12%, no agents working.", keys: "morning quiet idle start" },
        { time: "10:32–10:36", title: "Wi-Fi dropped", text: "Offline for four minutes while the Mac moved to another access point.", keys: "wifi wi-fi network offline internet drop connection" },
        { time: "12:00–13:00", title: "Lunch lull", text: "Processor about 9%, battery charged on mains.", keys: "lunch noon quiet idle" },
        { time: "14:26–14:50", title: "Claude Code working", text: "One coding agent, processor around 46%.", keys: "claude code coding agent work cpu" },
        { time: "14:30–15:10", title: "Two agents at once", text: `Claude Code and Codex together: processor peaked near ${r(Math.max(...day.cpu))}% and the Mac reached ${r(Math.max(...day.temp))} °C.`, keys: "codex claude agents hot slow temperature cpu" },
        { time: "14:50–15:20", title: "Backup on top", text: `Network peaked near ${r(Math.max(...day.net))} MB/s while the agents were still working.`, keys: "backup network data download traffic" },
        { time: "18:04–19:10", title: "Video call on battery", text: `The call used ${callDrop} of the ${eveningDrop} battery points lost after 18:00.`, keys: "video call battery drain unplugged power" },
        { time: "21:30", title: "Unplugged", text: "On battery with light work until the lid closed at 23:00.", keys: "evening battery unplugged sleep" },
      ];
      const rows = ENTRIES.map((e) => {
        const li = node("li");
        li.append(node("b", `${e.time} · ${e.title}`), node("span", e.text));
        list.append(li);
        return { el: li, hay: `${e.time} ${e.title} ${e.text} ${e.keys}`.toLowerCase() };
      });
      const paint = () => {
        const q = input.value.trim().toLowerCase();
        const tokens = q.split(/[^a-z0-9-]+/).filter(Boolean);
        let shown = 0;
        rows.forEach((row) => { const hit = !tokens.length || tokens.every((t) => row.hay.includes(t)); row.el.hidden = !hit; if (hit) shown++; });
        chips.forEach((ch) => ch.setAttribute("aria-pressed", String(ch.dataset.digestChip.toLowerCase() === q)));
        setText(status, tokens.length
          ? shown ? `Showing ${shown} of ${ENTRIES.length} digest notes.` : `No digest row matches that. The digest holds ${ENTRIES.length} notes and won’t guess.`
          : `${ENTRIES.length} digest notes from yesterday. No model, no network.`);
      };
      on(input, "input", paint);
      on(clear, "click", () => { input.value = ""; paint(); input.focus(); });
      chips.forEach((ch) => on(ch, "click", () => { input.value = ch.dataset.digestChip; paint(); }));
      paint();
    }
  }

  // ---- 12 · Weekly letter --------------------------------------------------------------------
  {
    const c = card("12");
    if (c) {
      const box = $(c, "[data-letter-text]");
      const checks = $$(c, "[data-letter-sec]");
      const hotAt = peak(day.temp);
      const callDrop = r(day.battery[at("18:04")] - day.battery[at("19:10")]);
      const eveningDrop = r(day.battery[at("18:00")] - day.battery[at("21:30")]);
      const SECTIONS = {
        hot: () => `What ran hot: at ${clock(hotAt)}, the Mac reached ${r(day.temp[hotAt])} °C while two coding agents worked.`,
        cost: () => `What it cost: the battery fell ${eveningDrop} points after 18:00; the video call used ${callDrop} of them.`,
        warnings: () => "What it warned about: the Wi-Fi dropped once, for four minutes at 10:32. Nothing else needed a warning.",
      };
      const paint = () => {
        const chosen = checks.filter((x) => x.checked).map((x) => x.dataset.letterSec);
        if (!chosen.length) { box.replaceChildren(node("p", "The letter is empty. Choose a section to write.")); return; }
        box.replaceChildren(node("b", "Monday note from this Mac"), ...chosen.map((k) => node("p", SECTIONS[k]())));
      };
      checks.forEach((x) => on(x, "change", paint));
      paint();
    }
  }

  // ---- 13 · Change log of your Mac -----------------------------------------------------------
  {
    const c = card("13");
    if (c) {
      const out = $(c, "[data-change-out]");
      const filters = $$(c, "[data-change-filter]");
      const items = $$(c, "[data-change-list] li");
      let filter = "all";
      const paint = () => {
        let shown = 0, expected = 0;
        items.forEach((li) => {
          const vis = filter === "all" || li.dataset.changeKind === filter;
          li.hidden = !vis;
          if (vis) shown++;
          if (li.classList.contains("is-ok")) expected++;
        });
        filters.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.changeFilter === filter)));
        setText(out, `Showing ${shown} of ${items.length} changes · ${expected} marked as expected.`);
      };
      filters.forEach((b) => on(b, "click", () => { filter = b.dataset.changeFilter; paint(); }));
      $$(c, "[data-change-ok]").forEach((b) => on(b, "click", () => {
        const li = b.closest("li"), ok = !li.classList.contains("is-ok");
        li.classList.toggle("is-ok", ok);
        b.setAttribute("aria-pressed", String(ok));
        setText(b, ok ? "Expected" : "That was me");
        b.setAttribute("aria-label", `${ok ? "Expected" : "That was me"}: ${b.dataset.changeItem}`);
        paint();
      }));
      paint();
    }
  }

  // ---- 14 · Anomaly diary --------------------------------------------------------------------
  {
    const c = card("14");
    if (c) {
      const run = $(c, "[data-diary-run]"), list = $(c, "[data-diary-list]"), out = $(c, "[data-diary-out]");
      const hot = peak(day.temp), noisy = peak(day.net);
      const callDrop = r(day.battery[at("18:04")] - day.battery[at("19:10")]);
      const eveningDrop = r(day.battery[at("18:00")] - day.battery[at("21:30")]);
      const NOTES = [
        ["10:00 · Wi-Fi dropped", "The network fell to zero from 10:32 to 10:36. Everything else that hour was ordinary."],
        ["14:00 · Two agents at once", `Processor climbed with Claude Code and Codex together; temperature peaked at ${r(day.temp[hot])} °C at ${clock(hot)}.`],
        ["15:00 · Backup and cool-down", `Network peaked near ${r(day.net[noisy])} MB/s at ${clock(noisy)} during the backup; the Mac cooled once the agents finished at 15:40.`],
        ["18:00 · Video call on battery", `Battery fell ${eveningDrop} points between 18:00 and 21:30; the call alone used ${callDrop} of them.`],
      ];
      let wrote = false;
      on(run, "click", () => {
        list.replaceChildren(...NOTES.map(([title, text]) => {
          const li = node("li"), d = document.createElement("details"), s = document.createElement("summary"), p = node("p", text);
          d.open = true;
          s.textContent = title;
          d.append(s, p);
          li.append(d);
          return li;
        }));
        setText(out, wrote ? "Wrote the same 4 notes again. Every other hour looked like this Mac." : "Wrote 4 notes for yesterday. Every other hour looked like this Mac.");
        wrote = true;
        setText(run, "Run it again");
      });
    }
  }

  // ---- 15 · Saved moments --------------------------------------------------------------------
  {
    const c = card("15");
    if (c) {
      const pick = $(c, "[data-saved-pick]"), now = $(c, "[data-saved-now]"), list = $(c, "[data-saved-list]"), count = $(c, "[data-saved-count]");
      const pin = $(c, "[data-saved-pin]"), jump = $(c, "[data-saved-jump]");
      const iCall = at("18:30");
      const MOMENTS = {
        "14:32": { name: "Fan spike", text: `Processor ${r(day.cpu[at("14:32")])}%, temperature ${r(day.temp[at("14:32")])} °C, two agents working.` },
        "18:30": { name: "Call drain", text: `Battery ${r(day.battery[iCall])}%, falling about 0.5 points a minute during the video call.` },
        "10:34": { name: "Wi-Fi drop", text: "Network offline for four minutes while the Mac changed access point." },
      };
      const pinned = new Set();
      const paintMoment = () => {
        const m = MOMENTS[pick.value];
        setText(now, `${pick.value} · ${m.name}: ${m.text}`);
        const has = pinned.has(pick.value);
        setText(pin, has ? "Unpin this moment" : "Pin this moment");
        pin.setAttribute("aria-pressed", String(has));
        count.textContent = `Pinned ${pinned.size} of 3 moments in this demo (no file is written).`;
        list.replaceChildren(...[...pinned].map((t) => {
          const li = node("li"), label = node("span", `${t} · ${MOMENTS[t].name} · 60 seconds of samples`), rm = btn("Unpin");
          rm.setAttribute("aria-label", `Unpin ${t} ${MOMENTS[t].name}`);
          on(rm, "click", () => { pinned.delete(t); paintMoment(); });
          li.append(label, rm);
          return li;
        }));
      };
      on(pick, "change", paintMoment);
      on(pin, "click", () => { if (pinned.has(pick.value)) pinned.delete(pick.value); else pinned.add(pick.value); paintMoment(); });
      on(jump, "click", () => { if (T.jump) T.jump(at(pick.value)); });
      paintMoment();
    }
  }

  // ---- 16 · Yesterday, scrubbed --------------------------------------------------------------
  {
    const c = card("16");
    if (c) {
      const pick = $(c, "[data-loud-pick]"), out = $(c, "[data-loud-out]"), jump = $(c, "[data-loud-jump]");
      const cpuI = peak(day.cpu), tempI = peak(day.temp), netI = peak(day.net);
      const callDrop = r(day.battery[at("18:04")] - day.battery[at("19:10")]);
      const LOUD = [
        { i: cpuI, label: `Processor peak · ${clock(cpuI)}`, text: `processor reached ${r(day.cpu[cpuI])}% during “${story(cpuI)[0]}”.` },
        { i: tempI, label: `Heat peak · ${clock(tempI)}`, text: `temperature reached ${r(day.temp[tempI])} °C.` },
        { i: at("18:30"), label: "Battery drain · 18:04–19:10", text: `the video call used ${callDrop} battery points in 66 minutes.` },
        { i: netI, label: `Network peak · ${clock(netI)}`, text: `the backup reached ${r(day.net[netI])} MB/s.` },
        { i: at("10:34"), label: "Wi-Fi drop · 10:32–10:36", text: "the Mac was offline for four minutes." },
      ];
      pick.replaceChildren(...LOUD.map((m, idx) => option(String(idx), m.label)));
      const paint = () => {
        const m = LOUD[+pick.value];
        setText(out, `${clock(m.i)} · ${m.label.split(" · ")[0]}: ${m.text}`);
      };
      on(pick, "change", paint);
      on(jump, "click", () => { if (T.jump) T.jump(LOUD[+pick.value].i); });
      paint();
    }
  }

  // ---- 17 · Clock of the day -----------------------------------------------------------------
  {
    const c = card("17");
    if (c) {
      const map = $(c, "[data-clock-map]"), time = $(c, "[data-clock-time]"), out = $(c, "[data-clock-out]"), jump = $(c, "[data-clock-jump]");
      const metricBtns = $$(c, "[data-clock-metric]");
      const MET = {
        cpu: { name: "Processor", unit: "%", lo: 0, hi: 90, text: (k) => r(day.cpu[k]) + "%" },
        temp: { name: "Temperature", unit: " °C", lo: 35, hi: 75, text: (k) => r(day.temp[k]) + " °C" },
        net: { name: "Network", unit: " MB/s", lo: 0, hi: 65, text: (k) => r(day.net[k]) + " MB/s" },
      };
      const W = 240, H = 150, CW = 10, CH = 5;
      const rects = [];
      for (let h = 0; h < 24; h++) for (let m = 0; m < 30; m++) {
        const k = h * 30 + m, rect = svg("rect", { x: h * CW + 0.4, y: m * CH + 0.35, width: CW - 0.8, height: CH - 0.7, rx: 0.7 });
        map.append(rect);
        rects.push({ rect, k });
      }
      const sel = svg("rect", { x: 0, y: 0, width: CW - 0.8, height: CH - 0.7, rx: 0.7, fill: "none", stroke: "#fff", "stroke-width": 0.8, "pointer-events": "none" });
      map.append(sel);
      let metric = "cpu", current = at("14:32");
      const heat = (t) => `hsl(${(225 - 205 * Math.max(0, Math.min(1, t))).toFixed(0)} 78% ${(28 + 32 * Math.max(0, Math.min(1, t))).toFixed(0)}%)`;
      const paint = () => {
        const m = MET[metric];
        rects.forEach(({ rect, k }) => rect.setAttribute("fill", heat((day[metric][k] - m.lo) / (m.hi - m.lo))));
        const h = Math.floor(current / 30), mi = current % 30;
        sel.setAttribute("x", h * CW + 0.4);
        sel.setAttribute("y", mi * CH + 0.35);
        time.value = current;
        time.setAttribute("aria-valuetext", clock(current));
        metricBtns.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.clockMetric === metric)));
        setText(out, `${clock(current)} · ${m.name} ${m.text(current)} — ${story(current)[0]}.`);
      };
      const setIndex = (k) => { current = Math.max(0, Math.min(N - 1, k)); paint(); };
      on(time, "input", () => setIndex(+time.value));
      const fromPointer = (e) => {
        const rect = map.getBoundingClientRect();
        const h = Math.min(23, Math.max(0, Math.floor((e.clientX - rect.left) / rect.width * 24)));
        const m = Math.min(29, Math.max(0, Math.floor((e.clientY - rect.top) / rect.height * 30)));
        setIndex(h * 30 + m);
      };
      on(map, "pointerdown", (e) => { if (e.button) return; e.preventDefault(); map.setPointerCapture(e.pointerId); fromPointer(e); });
      on(map, "pointermove", (e) => { if (map.hasPointerCapture(e.pointerId)) fromPointer(e); });
      metricBtns.forEach((b) => on(b, "click", () => { metric = b.dataset.clockMetric; paint(); }));
      on(jump, "click", () => { if (T.jump) T.jump(current); });
      paint();
    }
  }

  // ---- 18 · While you were away --------------------------------------------------------------
  {
    const c = card("18");
    if (c) {
      const from = $(c, "[data-away-from]"), to = $(c, "[data-away-to]"), out = $(c, "[data-away-out]"), list = $(c, "[data-away-list]");
      for (let m = 8 * 60; m <= 23 * 60; m += 30) {
        const t = fmtMin(m);
        from.append(option(t, t));
        to.append(option(t, t));
      }
      from.value = "15:00";
      to.value = "18:30";
      const paint = () => {
        const a = at(from.value), b = at(to.value);
        if (b <= a) {
          setText(out, "Pick an opening time after the lid closed.");
          list.replaceChildren();
          return;
        }
        const b0 = r(day.battery[a]), b1 = r(day.battery[b]), diff = b0 - b1;
        setText(out, `Lid closed at ${from.value}, opened at ${to.value}. Battery went from ${b0}% to ${b1}% (${diff >= 0 ? "down" : "up"} ${Math.abs(diff)} points).`);
        const notes = [];
        for (const ev of T.EVENTS) {
          if (at(ev[0]) < b && at(ev[1]) > a) notes.push(`${ev[0]}–${ev[1]} · ${ev[2]}`);
        }
        if (at("15:20") < b && at("15:40") > a) notes.push("15:20–15:40 · The Mac cooled down as the agents finished");
        let topCpu = 0, topTemp = 0;
        for (let i = a; i < b && i < N; i++) { if (day.cpu[i] > topCpu) topCpu = day.cpu[i]; if (day.temp[i] > topTemp) topTemp = day.temp[i]; }
        notes.push(`Processor peaked at ${r(topCpu)}% and temperature at ${r(topTemp)} °C while you were away.`);
        list.replaceChildren(...notes.map((t) => node("li", t)));
      };
      on(from, "change", paint);
      on(to, "change", paint);
      paint();
    }
  }

  // ---- 19 · Agent ledger ---------------------------------------------------------------------
  {
    const c = card("19");
    if (c) {
      const list = $(c, "[data-ledger-list]"), out = $(c, "[data-ledger-out]");
      const sortBtns = $$(c, "[data-ledger-sort]");
      const LEDGER = [
        { name: "Claude Code", minutes: 74, coreMin: 118, runs: 1 },
        { name: "Codex", minutes: 40, coreMin: 52, runs: 1 },
        { name: "OpenCode", minutes: 37, coreMin: 28, runs: 2 },
        { name: "Gemini CLI", minutes: 14, coreMin: 8, runs: 1 },
      ];
      let sort = "minutes";
      const paint = () => {
        sortBtns.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.ledgerSort === sort)));
        const rows = [...LEDGER].sort((a, b) => sort === "name" ? a.name.localeCompare(b.name) : b[sort] - a[sort]);
        const max = Math.max(...LEDGER.map((x) => x.minutes));
        list.replaceChildren(...rows.map((x) => {
          const li = node("li");
          const top = node("div", null, "proto-ledger-top");
          top.append(node("b", x.name), node("span", `${x.minutes} min · ${(x.coreMin / x.minutes).toFixed(1)} cores · ${x.runs} ${x.runs === 1 ? "run" : "runs"}`));
          const bar = node("i", null, "proto-bar");
          const fill = node("i");
          fill.style.width = (x.minutes / max * 100).toFixed(1) + "%";
          bar.append(fill);
          li.append(top, bar);
          return li;
        }));
        const total = LEDGER.reduce((s, x) => s + x.minutes, 0);
        setText(out, `Sorted by ${{ minutes: "minutes running", coreMin: "core-minutes", name: "name" }[sort]}. ${total} agent-minutes across four agents on the sample day.`);
      };
      sortBtns.forEach((b) => on(b, "click", () => { sort = b.dataset.ledgerSort; paint(); }));
      paint();
    }
  }

  // ---- 20 · Agent guard ----------------------------------------------------------------------
  {
    const c = card("20");
    if (c) {
      const agent = $(c, "[data-guard-agent]"), cond = $(c, "[data-guard-cond]"), mins = $(c, "[data-guard-mins]"), minsOut = $(c, "[data-guard-mins-out]"), out = $(c, "[data-guard-out]");
      const LOAD = {
        "Claude Code": [{ from: "14:26", to: "15:40", cores: 1.7 }],
        "Codex": [{ from: "14:30", to: "15:10", cores: 1.3 }],
        "OpenCode": [{ from: "09:12", to: "09:34", cores: 0.7 }, { from: "16:05", to: "16:20", cores: 0.9 }],
        "Gemini CLI": [{ from: "11:04", to: "11:18", cores: 0.6 }],
      };
      const paint = () => {
        const need = +cond.value, limit = +mins.value;
        setText(minsOut, limit + " min");
        mins.setAttribute("aria-valuetext", `${limit} minutes`);
        const hits = LOAD[agent.value].filter((b) => b.cores >= need && (at(b.to) - at(b.from)) * 2 >= limit);
        if (!hits.length) {
          setText(out, `Would not have warned yesterday: ${agent.value} never held ${need} ${need === 1 ? "core" : "cores"} for ${limit} minutes in a row.`);
          return;
        }
        const first = hits[0], lasted = Math.round((at(first.to) - at(first.from)) * 2);
        setText(out, hits.length === 1
          ? `Would have warned once, at ${first.from} — ${agent.value} held ${first.cores} cores for ${lasted} minutes. It only sends a notice, never a command.`
          : `Would have warned ${hits.length} times; the first at ${first.from}, when ${agent.value} held ${first.cores} cores for ${lasted} minutes. It only sends a notice, never a command.`);
      };
      [agent, cond, mins].forEach((n) => on(n, "input", paint));
      [agent, cond].forEach((n) => on(n, "change", paint));
      paint();
    }
  }

  // ---- 21 · Agent wrap-up --------------------------------------------------------------------
  {
    const c = card("21");
    if (c) {
      const notice = $(c, "[data-wrap-card]"), terminal = $(c, "[data-wrap-terminal]"), note = $(c, "[data-wrap-note]");
      const agentBtns = $$(c, "[data-wrap-agent]");
      const WRAPS = {
        "Claude Code": { from: "14:26", to: "15:40", minutes: 74, coreMin: 118, runs: 1 },
        "Codex": { from: "14:30", to: "15:10", minutes: 40, coreMin: 52, runs: 1 },
        "OpenCode": { from: "09:12", to: "16:20", minutes: 37, coreMin: 28, runs: 2 },
        "Gemini CLI": { from: "11:04", to: "11:18", minutes: 14, coreMin: 8, runs: 1 },
      };
      let current = "Claude Code";
      const paint = () => {
        const w = WRAPS[current];
        agentBtns.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.wrapAgent === current)));
        notice.replaceChildren(
          node("b", `${current} finished`),
          node("span", `Ran for ${w.minutes} minutes (${w.from}–${w.to}) and used ${w.coreMin} CPU-minutes across ${w.runs} ${w.runs === 1 ? "run" : "runs"}.`),
        );
        setText(note, "One click would open its terminal. Demo only.");
      };
      agentBtns.forEach((b) => on(b, "click", () => { current = b.dataset.wrapAgent; paint(); }));
      on(terminal, "click", () => setText(note, `Demo only — would focus the terminal where ${current} ran.`));
      paint();
    }
  }

  // ---- 22 · Agent budget ---------------------------------------------------------------------
  {
    const c = card("22");
    if (c) {
      const list = $(c, "[data-budget-list]"), out = $(c, "[data-budget-out]");
      const BUDGETS = [
        { name: "Claude Code", used: 118, budget: 120 },
        { name: "Codex", used: 52, budget: 40 },
        { name: "OpenCode", used: 28, budget: 30 },
        { name: "Gemini CLI", used: 8, budget: 20 },
      ];
      const rows = BUDGETS.map((b) => {
        const li = node("li");
        const head = node("div", null, "proto-budget-head");
        const label = node("span", null, "proto-budget-name");
        label.append(node("b", b.name), node("small", ""));
        const steppers = node("span", null, "proto-stepper");
        const minus = btn("−"), plus = btn("+");
        minus.setAttribute("aria-label", `Lower ${b.name} budget`);
        plus.setAttribute("aria-label", `Raise ${b.name} budget`);
        steppers.append(minus, plus);
        head.append(label, steppers);
        const bar = node("i", null, "proto-bar");
        const fill = node("i");
        bar.append(fill);
        li.append(head, bar);
        list.append(li);
        return { ...b, li, small: $(label, "small"), minus, plus, fill, bar };
      });
      const paint = () => {
        let over = 0;
        rows.forEach((row) => {
          const isOver = row.used > row.budget;
          if (isOver) over++;
          setText(row.small, `${row.used} of ${row.budget} CPU-min${isOver ? " — over budget" : ""}`);
          row.fill.style.width = Math.min(100, row.used / row.budget * 100).toFixed(1) + "%";
          row.bar.classList.toggle("is-over", isOver);
          row.minus.disabled = row.budget <= 10;
          row.plus.disabled = row.budget >= 300;
        });
        setText(out, over ? `${over} of 4 agents over budget. Each would send one notice — no process is killed.` : "All 4 agents within budget. No notices would be sent.");
      };
      rows.forEach((row) => {
        on(row.minus, "click", () => { row.budget = Math.max(10, row.budget - 10); paint(); });
        on(row.plus, "click", () => { row.budget = Math.min(300, row.budget + 10); paint(); });
      });
      paint();
    }
  }

  // ---- 23 · Flow phrasebook ------------------------------------------------------------------
  {
    const c = card("23");
    if (c) {
      const pick = $(c, "[data-phrase-pick]"), now = $(c, "[data-phrase-now]"), stamp = $(c, "[data-phrase-clock]"), said = $(c, "[data-phrase-said]"), out = $(c, "[data-phrase-out]");
      const WHEN = {
        agent: (i) => during(i, "14:26", "15:40"),
        hot: (i) => day.temp[i] >= 60,
        call: (i) => during(i, "18:04", "19:10"),
        offline: (i) => during(i, "08:00", "23:00") && !day.net[i],
      };
      const IF = { always: () => true, plugged: (i) => !during(i, "18:00", "21:30"), battery: (i) => during(i, "18:00", "21:30"), low: (i) => day.battery[i] < 60 };
      const PHRASES = [
        { when: "agent", if: "battery", do: "pause", text: "When an agent is working and it is on battery, pause the agents.", act: "paused the agents" },
        { when: "hot", if: "plugged", do: "tell", text: "When the Mac gets hot and it is plugged in, tell me.", act: "sent you a notice" },
        { when: "call", if: "always", do: "awake", text: "When a video call starts, keep the Mac awake.", act: "kept the Mac awake" },
        { when: "offline", if: "always", do: "tell", text: "When the Wi-Fi drops, tell me.", act: "sent you a notice" },
        { when: "agent", if: "low", do: "pause", text: "When an agent is working and the battery is below 60%, pause the agents.", act: "paused the agents" },
      ];
      const paint = () => {
        const i = +now.value, p = PHRASES[+pick.value], fires = WHEN[p.when](i) && IF[p.if](i);
        setText(said, p.text);
        setText(stamp, clock(i));
        now.setAttribute("aria-valuetext", clock(i));
        setText(out, fires ? `At ${clock(i)}: would fire — ${p.act}.` : `At ${clock(i)}: would not fire now.`);
      };
      [pick, now].forEach((n) => on(n, "input", paint));
      on(pick, "change", paint);
      paint();
    }
  }

  // ---- 24 · Action palette -------------------------------------------------------------------
  {
    const c = card("24");
    if (c) {
      const input = $(c, "[data-palette-q]"), list = $(c, "[data-palette-list]"), count = $(c, "[data-palette-count]"), out = $(c, "[data-palette-out]");
      const panel = $(c, "[data-palette-approve]"), title = $(c, "[data-palette-title]"), ok = $(c, "[data-palette-ok]"), cancel = $(c, "[data-palette-cancel]");
      const ACTIONS = ["Pause the agents", "Keep the Mac awake", "Dim the display", "Show the replay", "Ask about today", "Hold charge at 80%", "Lock the screen", "Put the Mac to sleep"];
      let pending = null, opener = null;
      const items = ACTIONS.map((label) => {
        const li = node("li"), b = btn(label);
        li.append(b);
        list.append(li);
        on(b, "click", () => {
          pending = label;
          opener = b;
          setText(title, label);
          panel.hidden = false;
          ok.focus();
        });
        return { li, b, label: label.toLowerCase() };
      });
      const close = () => {
        pending = null;
        panel.hidden = true;
        const target = opener && !opener.closest("li").hidden ? opener : input;
        opener = null;
        if (target) target.focus();
      };
      const filter = () => {
        const q = input.value.trim().toLowerCase();
        let shown = 0;
        items.forEach(({ li, label }) => { const hit = !q || label.includes(q); li.hidden = !hit; if (hit) shown++; });
        setText(count, `Showing ${shown} of ${ACTIONS.length} actions.`);
      };
      on(input, "input", filter);
      on(ok, "click", () => { const label = pending || ""; close(); setText(out, `Approved in demo: ${label}. Nothing on your Mac changed.`); });
      on(cancel, "click", () => { close(); setText(out, "Cancelled. Nothing ran."); });
      on(c, "keydown", (e) => { if (e.key === "Escape" && !panel.hidden) { close(); setText(out, "Cancelled. Nothing ran."); } });
      filter();
      panel.hidden = true;
    }
  }

  // ---- 25 · Menu bar mini-HUD ----------------------------------------------------------------
  {
    const c = card("25");
    if (c) {
      const toggle = $(c, "[data-hud-toggle]"), panel = $(c, "[data-hud-panel]"), summary = $(c, "[data-hud-summary]");
      const why = $(c, "[data-hud-why]"), facts = $(c, "[data-hud-facts]"), note = $(c, "[data-hud-note]");
      const pause = $(c, "[data-hud-pause]"), cool = $(c, "[data-hud-cool]"), replay = $(c, "[data-hud-replay]");
      const i = at("14:32");
      let paused = false;
      const paint = () => {
        setText(summary, paused ? "No agents" : "2 agents");
        setText(why, paused ? "You paused both agents in this demo. The processor is back to light work." : "Two coding agents are sharing the processor.");
        renderFacts(facts, paused
          ? [["Processor", "14%"], ["Temperature", "48 °C"], ["Battery", r(day.battery[i]) + "%"]]
          : [["Processor", r(day.cpu[i]) + "%"], ["Temperature", r(day.temp[i]) + " °C"], ["Battery", r(day.battery[i]) + "%"]]);
        setText(pause, paused ? "Resume agents" : "Pause agents");
      };
      const setOpen = (open) => {
        panel.hidden = !open;
        toggle.setAttribute("aria-expanded", String(open));
      };
      on(toggle, "click", () => setOpen(panel.hidden));
      on(pause, "click", () => { paused = !paused; paint(); setText(note, paused ? "Agents paused in the demo only." : "Agents resumed in the demo only."); });
      on(cool, "click", () => setText(note, "Demo only: the fan curve would step up for a minute."));
      on(replay, "click", () => { setText(note, "Opening 14:32 in the replay."); if (T.jump) T.jump(at("14:32")); });
      on(c, "keydown", (e) => { if (e.key === "Escape" && !panel.hidden) { setOpen(false); toggle.focus(); } });
      paint();
      panel.hidden = true;
      toggle.setAttribute("aria-expanded", "false");
    }
  }

  // ---- 26 · Agent lane -----------------------------------------------------------------------
  {
    const c = card("26");
    if (c) {
      const base = $(c, "[data-agents-lane]"), count = $(c, "[data-lane-count]"), boxes = $$(c, "[data-agent-toggle]");
      const paint = () => {
        const n = boxes.filter((b) => b.checked).length;
        setText(count, n === 0 ? "No agents working" : n === 1 ? "1 agent working" : `${n} agents working`);
        base.classList.toggle("is-working", n > 0);
      };
      boxes.forEach((b) => on(b, "change", paint));
      paint();
    }
  }

  // ---- 27 · Hotkey tour ----------------------------------------------------------------------
  {
    const c = card("27");
    if (c) {
      const input = $(c, "[data-hotkey-input]"), list = $(c, "[data-hotkey-list]"), out = $(c, "[data-hotkey-out]");
      const COMMANDS = [
        { keys: "rep", label: "Show the replay", msg: "Demo only: the replay would open at 14:32." },
        { keys: "ask", label: "Ask about this Mac", msg: "Demo only: the Ask panel would open." },
        { keys: "pau", label: "Pause the agents", msg: "Demo only: Pause the agents would ask for approval." },
        { keys: "awa", label: "Keep the Mac awake for an hour", msg: "Demo only: keep awake would ask for approval." },
        { keys: "chi", label: "Check the charge limit", msg: "Demo only: the charge limit is 80%." },
        { keys: "dim", label: "Dim the display", msg: "Demo only: display dimming would ask for approval." },
        { keys: "loc", label: "Lock the screen", msg: "Demo only: lock screen would ask for approval." },
        { keys: "sle", label: "Put the Mac to sleep", msg: "Demo only: sleep would ask for approval." },
      ];
      let shown = COMMANDS;
      const run = (cmd) => { setText(out, cmd.msg); input.value = ""; paint(); };
      const paint = () => {
        const q = input.value.trim().toLowerCase();
        shown = COMMANDS.filter((cmd) => !q || cmd.keys.startsWith(q) || cmd.label.toLowerCase().includes(q));
        list.replaceChildren(...shown.map((cmd) => {
          const li = node("li"), b = btn("", "proto-hotkey-row");
          b.append(node("kbd", cmd.keys), node("span", cmd.label));
          on(b, "click", () => run(cmd));
          li.append(b);
          return li;
        }));
        if (!shown.length) list.append(node("li", "No command starts with those letters.", "proto-empty"));
      };
      on(input, "input", paint);
      on(input, "keydown", (e) => {
        if (e.key === "Enter") { e.preventDefault(); if (shown.length) run(shown[0]); }
        else if (e.key === "Escape") { input.value = ""; paint(); }
      });
      paint();
    }
  }

  // ---- 28 · Pocket page over the LAN ---------------------------------------------------------
  {
    const c = card("28");
    if (c) {
      const badge = $(c, "[data-pocket-badge]"), msg = $(c, "[data-pocket-msg]"), qr = $(c, "[data-pocket-qr]");
      const pair = $(c, "[data-pocket-pair]"), sleep = $(c, "[data-pocket-sleep]"), lock = $(c, "[data-pocket-lock]");
      const code = svg("svg", { viewBox: "0 0 13 13", "aria-hidden": "true", focusable: "false" });
      for (let y = 0; y < 13; y++) for (let x = 0; x < 13; x++) {
        const corner = (x < 3 && y < 3) || (x > 9 && y < 3) || (x < 3 && y > 9);
        let on;
        if (corner) { const lx = x < 3 ? x : x - 10, ly = y < 3 ? y : y - 10; on = !(lx === 1 && ly === 1); }
        else on = (x * 3 + y * 5 + x * y) % 7 < 3;
        if (on) code.append(svg("rect", { x, y, width: 1, height: 1, fill: "#0b1226" }));
      }
      qr.append(code);
      let paired = false;
      const paint = () => {
        setText(badge, paired ? "Paired (demo)" : "Not paired");
        setText(pair, paired ? "Unpair" : "Pair this phone");
        qr.hidden = !paired;
        sleep.disabled = !paired;
        lock.disabled = !paired;
        setText(msg, paired ? "Top Frame is reachable on this fake LAN. Pick an action below." : "Pair to see this Mac on your phone.");
      };
      on(pair, "click", () => { paired = !paired; paint(); });
      on(sleep, "click", () => setText(msg, "Sleep requested (demo only) — your Mac would go to sleep."));
      on(lock, "click", () => setText(msg, "Lock requested (demo only) — the screen would lock."));
      paint();
    }
  }

  // ---- 29 · Notch pill -----------------------------------------------------------------------
  {
    const c = card("29");
    if (c) {
      const base = $(c, "[data-proto-notch]"), toggle = $(c, "[data-notch-toggle]"), label = $(c, "[data-notch-label]"), out = $(c, "[data-notch-out]"), note = $(c, "[data-notch-note]");
      const verdicts = $$(c, "[data-notch-verdict]");
      const t = r(day.temp[at("14:32")]), b = r(day.battery[at("14:32")]);
      let open = false;
      const paint = () => {
        base.classList.toggle("is-open", open);
        toggle.setAttribute("aria-expanded", String(open));
        setText(label, open ? `2 agents · ${t} °C · ${b}%` : "2 agents");
        setText(out, open ? "Expanded: agents, temperature and battery in one live pill." : "Collapsed: just the agent count beside the notch.");
      };
      on(toggle, "click", () => { open = !open; paint(); });
      verdicts.forEach((b2) => on(b2, "click", () => {
        verdicts.forEach((x) => x.setAttribute("aria-pressed", String(x === b2)));
        setText(note, b2.dataset.notchVerdict === "keep"
          ? "Your verdict: keep — still a one-day spike, not a commitment."
          : "Your verdict: shelve — the honest default for a timeboxed spike.");
      }));
      paint();
    }
  }

  // ---- 30 · Charge orbit ---------------------------------------------------------------------
  {
    const c = card("30");
    if (c) {
      const leave = $(c, "[data-charge-leave]"), now = $(c, "[data-charge-now]"), nowOut = $(c, "[data-charge-now-out]");
      const hold = $(c, "[data-charge-hold]"), top = $(c, "[data-charge-top]"), out = $(c, "[data-charge-out]");
      const nowMin = 13 * 60 + 30;
      for (let h = 14; h <= 20; h++) leave.append(option(String(h) + ":00", String(h) + ":00"));
      leave.value = "15:00";
      const paint = () => {
        const battery = +now.value, leaveTxt = leave.value, leaveMin = +leaveTxt.slice(0, 2) * 60 + +leaveTxt.slice(3);
        const topStart = Math.max(nowMin, leaveMin - 40), span = Math.max(30, leaveMin - nowMin);
        const holdPct = Math.max(0, Math.min(100, (topStart - nowMin) / span * 100));
        hold.style.width = holdPct.toFixed(1) + "%";
        top.style.width = (100 - holdPct).toFixed(1) + "%";
        setText(nowOut, battery + "%");
        now.setAttribute("aria-valuetext", battery + "%");
        let text;
        if (battery >= 80) text = `Battery is ${battery}% — already above the 80% hold. Hold until ${fmtMin(topStart)}, then top up to 95% before you leave at ${leaveTxt}.`;
        else if (topStart <= nowMin) text = `Leaving at ${leaveTxt} is close: skip the hold and top up from ${battery}% right now.`;
        else text = `Hold at 80% now (battery is ${battery}%), then top up to 95% from ${fmtMin(topStart)} so you leave at ${leaveTxt}.`;
        setText(out, text);
      };
      on(leave, "change", paint);
      on(now, "input", paint);
      paint();
    }
  }

  // ---- 31 · Heat pause -----------------------------------------------------------------------
  {
    const c = card("31");
    if (c) {
      const temp = $(c, "[data-heat-temp]"), tempOut = $(c, "[data-heat-temp-out]"), state = $(c, "[data-heat-state]"), out = $(c, "[data-heat-out]");
      let charging = true;
      const paint = () => {
        const t = +temp.value;
        if (t >= 38) charging = false;
        else if (t <= 35) charging = true;
        setText(tempOut, t + " °C");
        temp.setAttribute("aria-valuetext", t + " degrees");
        state.classList.toggle("is-paused", !charging);
        setText(state, charging ? "Charging" : "Charging paused");
        setText(out, charging
          ? `Charging at ${t} °C. If the battery reaches 38 °C, the rule pauses charging until it falls below 35 °C.`
          : `Battery is ${t} °C. Charging stays paused until the battery falls below 35 °C, then resumes on its own.`);
      };
      on(temp, "input", paint);
      paint();
    }
  }

  // ---- 32 · Battery wear outlook -------------------------------------------------------------
  {
    const c = card("32");
    if (c) {
      const cycles = $(c, "[data-wear-cycles]"), cyclesOut = $(c, "[data-wear-cycles-out]"), out = $(c, "[data-wear-out]"), bar = $(c, "[data-wear-bar]");
      const limitBtns = $$(c, "[data-wear-limit]");
      let limit = "80";
      const paint = () => {
        const n = +cycles.value, perYear = n * 52;
        const loss = perYear / 100 * (limit === "80" ? 1.1 : 1.8) + 1.2;
        const lo = Math.max(0, 100 - loss - 1.5), hi = Math.min(100, 100 - loss + 1.5);
        setText(cyclesOut, n + "/week");
        cycles.setAttribute("aria-valuetext", `${n} cycles per week`);
        setText(out, `After a year: about ${r(lo)}–${r(hi)}% health (${perYear} cycles), ${limit === "80" ? "holding at 80%" : "charging to 100%"}.`);
        limitBtns.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.wearLimit === limit)));
        const left = Math.max(0, Math.min(100, (lo - 80) / 20 * 100));
        const width = Math.max(2, Math.min(100 - left, (hi - lo) / 20 * 100));
        bar.style.left = left.toFixed(1) + "%";
        bar.style.width = width.toFixed(1) + "%";
      };
      on(cycles, "input", paint);
      limitBtns.forEach((b) => on(b, "click", () => { limit = b.dataset.wearLimit; paint(); }));
      paint();
    }
  }

  // ---- 33 · Energy budget per app ------------------------------------------------------------
  {
    const c = card("33");
    if (c) {
      const list = $(c, "[data-energy-list]"), out = $(c, "[data-energy-out]");
      const APPS = [
        { name: "Video call", used: 38, budget: 25 },
        { name: "Claude Code", used: 24, budget: 30 },
        { name: "Codex", used: 17, budget: 15 },
        { name: "Backup", used: 11, budget: 20 },
        { name: "Safari", used: 6, budget: 15 },
      ];
      const rows = APPS.map((app) => {
        const li = node("li");
        const head = node("div", null, "proto-budget-head");
        const label = node("span", null, "proto-budget-name");
        label.append(node("b", app.name), node("small", ""));
        const steppers = node("span", null, "proto-stepper");
        const minus = btn("−"), plus = btn("+");
        minus.setAttribute("aria-label", `Lower ${app.name} budget`);
        plus.setAttribute("aria-label", `Raise ${app.name} budget`);
        steppers.append(minus, plus);
        head.append(label, steppers);
        const bar = node("i", null, "proto-bar");
        const fill = node("i");
        bar.append(fill);
        li.append(head, bar);
        list.append(li);
        return { ...app, small: $(label, "small"), minus, plus, bar, fill };
      });
      const paint = () => {
        let over = 0;
        rows.forEach((row) => {
          const isOver = row.used > row.budget;
          if (isOver) over++;
          setText(row.small, `${row.used} of ${row.budget} energy points${isOver ? " — over budget" : ""}`);
          row.fill.style.width = Math.min(100, row.used / row.budget * 100).toFixed(1) + "%";
          row.bar.classList.toggle("is-over", isOver);
          row.minus.disabled = row.budget <= 5;
          row.plus.disabled = row.budget >= 60;
        });
        setText(out, over ? `${over} of 5 apps over budget. Each would send one notice — no app is quit.` : "All 5 apps within budget. No notices would be sent.");
      };
      rows.forEach((row) => {
        on(row.minus, "click", () => { row.budget = Math.max(5, row.budget - 5); paint(); });
        on(row.plus, "click", () => { row.budget = Math.min(60, row.budget + 5); paint(); });
      });
      paint();
    }
  }
})();
