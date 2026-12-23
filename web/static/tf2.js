/* Top Frame 2 playable concepts (home page and /top-frame-2/). Everything runs on one made-up day,
   sampled every two minutes: the replay draws it, the questions read it and the rules are tested
   against it, so the four demos always agree. Nothing here reads the visitor's computer. */
(() => {
  "use strict";
  const N = 720;
  const at = (hhmm) => { const [h, m] = hhmm.split(":").map(Number); return (h * 60 + m) / 2; };
  const clock = (i) => String(Math.floor(i / 30)).padStart(2, "0") + ":" + String((i % 30) * 2).padStart(2, "0");
  const calm = matchMedia("(prefers-reduced-motion: reduce)");

  // ---- The sample day --------------------------------------------------------------------------
  const wobble = (i, k) => (Math.sin(i * 0.37 * k) + Math.sin(i * 0.11 * k + 2) + Math.sin(i * 0.83 * k + 5)) / 3;
  const during = (i, from, to) => i >= at(from) && i < at(to);
  // 0 outside the span, 1 inside it, with a short ramp at both ends.
  const swell = (i, from, to, ramp = 4) => Math.max(0, Math.min(1, (i - at(from)) / ramp + 0.25, (at(to) - i) / ramp));
  const day = { cpu: [], temp: [], battery: [], net: [] };
  for (let i = 0; i < N; i++) {
    const awake = during(i, "08:00", "23:00");
    const cpu = awake ? 11 + wobble(i, 1) * 6 + 38 * swell(i, "14:26", "15:40") + 25 * swell(i, "14:30", "15:10") + 20 * swell(i, "18:04", "19:10") : 2 + wobble(i, 2);
    const warm = 38 + cpu * 0.44;
    day.cpu.push(Math.max(1, cpu));
    day.temp.push(i ? day.temp[i - 1] + (warm - day.temp[i - 1]) * 0.35 : warm);
    day.net.push(during(i, "10:32", "10:36") || !awake ? 0 : Math.max(0.1, 1.6 + wobble(i, 3) * 1.4 + 58 * swell(i, "14:50", "15:20") + 5 * swell(i, "18:04", "19:10")));
    const b = i ? day.battery[i - 1] : 100;
    day.battery.push(during(i, "18:00", "21:30") ? b - (during(i, "18:04", "19:10") ? 0.95 : 0.25) : Math.min(100, b + 0.9));
  }
  const EVENTS = [
    ["10:32", "10:36", "Wi-Fi dropped", "The Mac moved to another access point and was offline for four minutes."],
    ["14:26", "14:30", "Claude Code started", "One coding agent is working. The Mac stays awake for it."],
    ["14:30", "14:50", "Two agents at once", "Codex joined Claude Code, so the processor and the temperature climb together."],
    ["14:50", "15:20", "Backup on top", "A network backup started while the agents were still working."],
    ["18:04", "19:10", "Video call on battery", "The call drains the battery almost four times as fast as the rest of the evening."],
  ];
  function story(i) {
    const e = EVENTS.find(([from, to]) => during(i, from, to));
    if (e) return [e[2], e[3]];
    if (!during(i, "08:00", "23:00")) return ["Asleep", "The lid is closed and nothing needs attention."];
    if (during(i, "15:20", "15:40")) return ["Agents finishing", "The backup is done and the Mac is cooling down."];
    if (during(i, "18:00", "21:30")) return ["On battery", "Unplugged, with light work."];
    return ["All quiet", "Light work, nothing unusual."];
  }

  // ---- Prototype bench: the same sample day, shared with tf2-proto.js ---------------------------
  const api = (window.TF2 = { N, at, clock, day, during, swell, story, EVENTS });

  // ---- 1. Replay: drag anywhere on the day -----------------------------------------------------
  const replay = document.querySelector("[data-tf2-replay]");
  let seek = () => {};
  if (replay) {
    const q = (s) => replay.querySelector(s);
    const chart = q(".tf2-lanes"), range = q("input[type=range]"), play = q(".tf2-play");
    const out = Object.fromEntries([...replay.querySelectorAll("[data-out]")].map((n) => [n.dataset.out, n]));
    const top = { cpu: 100, temp: 90, battery: 100, net: 70 }, low = { cpu: 0, temp: 30, battery: 0, net: 0 };
    replay.querySelectorAll("path[data-lane]").forEach((p) => {
      const k = p.dataset.lane;
      const line = day[k].map((v, i) => i + " " + (39 - (v - low[k]) / (top[k] - low[k]) * 36).toFixed(1)).join("L");
      p.setAttribute("d", "M" + line + (p.classList.contains("fill") ? "L719 40L0 40Z" : ""));
    });
    let raf = 0;
    const show = (i) => {
      i = Math.max(0, Math.min(N - 1, Math.round(i)));
      const [title, text] = story(i);
      range.value = i;
      chart.style.setProperty("--at", i / (N - 1));
      const set = (k, v) => { if (out[k].textContent !== v) out[k].textContent = v; };
      set("time", clock(i));
      set("cpu", Math.round(day.cpu[i]) + "%");
      set("temp", Math.round(day.temp[i]) + " °C");
      set("battery", Math.round(day.battery[i]) + "%");
      set("net", day.net[i] ? day.net[i].toFixed(day.net[i] < 10 ? 1 : 0) + " MB/s" : "offline");
      set("title", title);
      set("text", text);
      range.setAttribute("aria-valuetext", `${clock(i)}, ${title}. Processor ${out.cpu.textContent}, ${out.temp.textContent}, battery ${out.battery.textContent}`);
    };
    const stop = () => { cancelAnimationFrame(raf); raf = 0; play.setAttribute("aria-pressed", "false"); play.querySelector("span").textContent = "Play the day"; };
    const glide = (from, to, ms, ease, done) => {
      cancelAnimationFrame(raf);
      const t0 = performance.now();
      const step = (t) => {
        const p = Math.min(1, Math.max(0, (t - t0) / ms));
        show(from + (to - from) * ease(p));
        if (p < 1) raf = requestAnimationFrame(step); else { raf = 0; if (done) done(); }
      };
      raf = requestAnimationFrame(step);
    };
    const settle = (p) => 1 - (1 - p) ** 4;
    seek = (i) => { stop(); if (calm.matches) show(i); else glide(+range.value, i, 700, settle); };
    api.jump = (i) => { replay.scrollIntoView({ behavior: calm.matches ? "auto" : "smooth", block: "center" }); seek(i); };
    const drag = (e) => { const r = chart.getBoundingClientRect(); show((e.clientX - r.left) / r.width * (N - 1)); };
    chart.addEventListener("pointerdown", (e) => { if (e.button) return; stop(); chart.setPointerCapture(e.pointerId); drag(e); });
    chart.addEventListener("pointermove", (e) => { if (chart.hasPointerCapture(e.pointerId)) drag(e); });
    range.addEventListener("input", () => { stop(); show(+range.value); });
    replay.querySelectorAll("[data-jump]").forEach((b) => b.addEventListener("click", () => seek(at(b.dataset.jump))));
    play.addEventListener("click", () => {
      if (raf) return stop();
      const from = +range.value > N - 40 ? at("08:00") : +range.value;
      play.setAttribute("aria-pressed", "true");
      play.querySelector("span").textContent = "Pause";
      glide(from, N - 1, (N - from) * 22, (p) => p, stop);
    });
    show(at("14:32"));
    // Once, when it first comes into view: the cursor sweeps in from the morning to 14:32.
    new IntersectionObserver((es, io) => {
      const seen = es[es.length - 1].isIntersecting;
      if (!seen) { if (raf) stop(); return; }
      if (replay.dataset.swept || calm.matches) return;
      replay.dataset.swept = "1";
      glide(at("08:00"), at("14:32"), 1500, settle);
    }, { threshold: 0.35 }).observe(replay);
  }

  // ---- 2. Ask: four questions this day can answer ------------------------------------------------
  const ask = document.querySelector("[data-tf2-ask]");
  if (ask) {
    const drop = (from, to) => Math.round(day.battery[at(from)] - day.battery[at(to)]);
    const peak = (k, from, to) => Math.round(Math.max(...day[k].slice(at(from), at(to))));
    const gb = (from, to) => Math.round(day.net.slice(at(from), at(to)).reduce((a, b) => a + b, 0) * 120 / 1000);
    const ANSWERS = [
      { q: "Why was my Mac slow this afternoon?", match: /slow|hot|warm|fan|lag|cpu|processor|afternoon/i, jump: "14:32",
        a: "Two coding agents were working at the same time.",
        why: [["Processor", peak("cpu", "14:26", "15:40") + "% at its highest"], ["Temperature", peak("temp", "14:26", "15:40") + " °C at its highest"], ["Lasted", "14:26 to 15:40"]] },
      { q: "What drained my battery?", match: /batter|drain|charge|power/i, jump: "18:30",
        a: `The video call. It used ${drop("18:04", "19:10")} of the ${drop("18:00", "21:28")} points you lost.`,
        why: [["Video call", drop("18:04", "19:10") + " points in 66 minutes"], ["Everything after it", drop("19:10", "21:28") + " points in over two hours"], ["Unplugged", "18:00 to 21:30"]] },
      { q: "Why did the Wi-Fi drop?", match: /wi-?fi|offline|internet|connection|drop/i, jump: "10:32",
        a: "The Mac switched to another access point.",
        why: [["Offline", "10:32 to 10:36"], ["Before and after", "same network, other access point"], ["Since then", "no more drops"]] },
      { q: "What used the most data?", match: /data|download|upload|network|traffic|backup/i, jump: "14:54",
        a: `The backup, with about ${gb("14:50", "15:20")} GB.`,
        why: [["Backup", "14:50 to 15:20"], ["Fastest", peak("net", "14:50", "15:20") + " MB/s"], ["Everything else today", "about " + (gb("08:00", "23:00") - gb("14:50", "15:20")) + " GB"]] },
    ];
    const box = ask.querySelector(".tf2-answer"), input = ask.querySelector("input"), chips = ask.querySelector(".tf2-chips");
    const node = (tag, text, cls) => { const n = document.createElement(tag); n.textContent = text; if (cls) n.className = cls; return n; };
    const answer = (hit, asked) => {
      box.replaceChildren(node("p", asked, "tf2-asked"), node("p", hit ? hit.a : "This sample day can’t answer that. Try one of the four questions.", "tf2-said"));
      chips.querySelectorAll("button").forEach((b, i) => b.setAttribute("aria-pressed", String(ANSWERS[i] === hit)));
      if (hit) {
        const dl = document.createElement("dl");
        for (const [k, v] of hit.why) { const d = document.createElement("div"); d.append(node("dt", k), node("dd", v)); dl.append(d); }
        box.append(dl);
        if (replay) {
          const go = node("button", `Show ${hit.jump} in the replay`, "button button-glass");
          go.type = "button";
          go.addEventListener("click", () => { replay.scrollIntoView({ behavior: calm.matches ? "auto" : "smooth", block: "center" }); seek(at(hit.jump)); });
          box.append(go);
        }
      }
      box.classList.remove("is-new"); void box.offsetWidth; box.classList.add("is-new");
    };
    ANSWERS.forEach((x) => { const b = node("button", x.q); b.type = "button"; b.addEventListener("click", () => { input.value = ""; answer(x, x.q); }); chips.append(b); });
    ask.querySelector("form").addEventListener("submit", (e) => {
      e.preventDefault();
      const asked = input.value.trim();
      if (asked) answer(ANSWERS.find((x) => x.match.test(asked)), asked);
    });
    answer(ANSWERS[0], ANSWERS[0].q);
  }

  // ---- 3. Rules: test a sentence against the same day --------------------------------------------
  const flow = document.querySelector("[data-tf2-flow]");
  if (flow) {
    const WHEN = {
      agent: (i) => during(i, "14:26", "15:40"),
      hot: (i) => day.temp[i] >= 60,
      call: (i) => during(i, "18:04", "19:10"),
      offline: (i) => during(i, "08:00", "23:00") && !day.net[i],
    };
    const IF = { always: () => true, battery: (i) => during(i, "18:00", "21:30"), plugged: (i) => !during(i, "18:00", "21:30"), low: (i) => day.battery[i] < 60 };
    const DO = { awake: "kept the Mac awake", pause: "paused the agents", dim: "dimmed the display", tell: "sent you a notification" };
    const [when, cond, act] = ["when", "if", "do"].map((n) => flow.querySelector(`[name=${n}]`));
    const strip = flow.querySelector(".tf2-strip"), result = flow.querySelector(".tf2-result");
    const run = () => {
      const spans = [];
      for (let i = 0; i < N; i++) {
        if (!WHEN[when.value](i) || !IF[cond.value](i)) continue;
        const last = spans[spans.length - 1];
        if (last && last[1] === i) last[1] = i + 1; else spans.push([i, i + 1]);
      }
      strip.replaceChildren(...spans.map(([a, b]) => { const s = document.createElement("i"); s.style.left = a / N * 100 + "%"; s.style.width = Math.max(0.6, (b - a) / N * 100) + "%"; return s; }));
      const times = spans.map(([a, b]) => act.value === "tell" ? "at " + clock(a) : `from ${clock(a)} to ${clock(b)}`);
      result.textContent = spans.length
        ? `On the sample day this would have ${DO[act.value]} ${times.length > 1 ? times.slice(0, -1).join(", ") + " and " + times[times.length - 1] : times[0]}.`
        : "On the sample day this would never have run.";
    };
    flow.addEventListener("change", run);
    run();
  }

  // ---- 4. Agents: pause them by hand or set a temperature limit ------------------------------------
  const agents = document.querySelector("[data-tf2-agents]");
  if (agents) {
    const rows = [...agents.querySelectorAll("[data-cpu]")].map((el) => ({ el, cpu: +el.dataset.cpu, btn: el.querySelector("button"), state: el.querySelector("small"), off: false }));
    const limit = agents.querySelector("input"), out = (k) => agents.querySelector(`[data-out=${k}]`);
    const heat = (list) => 38 + (8 + list.reduce((s, r) => s + r.cpu, 0)) * 0.44;
    const paint = () => {
      const running = rows.filter((r) => !r.off).sort((a, b) => a.cpu - b.cpu);
      const held = [];
      while (running.length && heat(running) > +limit.value) held.push(running.pop()); // heaviest first
      for (const r of rows) {
        const state = r.off ? "Paused by you" : held.includes(r) ? "Paused by the limit" : `Running, ${r.cpu}% of the processor`;
        r.state.textContent = state;
        r.el.classList.toggle("is-paused", !state.startsWith("Running"));
        r.btn.textContent = r.off ? "Resume" : "Pause";
        r.btn.setAttribute("aria-label", r.btn.textContent + " " + r.el.querySelector("b").textContent);
      }
      const t = Math.round(heat(running));
      out("limit").textContent = limit.value + " °C";
      out("heat").textContent = t + " °C";
      out("busy").textContent = 8 + running.reduce((s, r) => s + r.cpu, 0) + "%";
      agents.style.setProperty("--heat", ((t - 38) / 42).toFixed(3));
    };
    rows.forEach((r) => r.btn.addEventListener("click", () => { r.off = !r.off; paint(); }));
    limit.addEventListener("input", paint);
    paint();
  }

  // ---- The eight concept screens: click one to see it big ------------------------------------------
  const dialog = document.getElementById("vision-dialog");
  if (dialog) {
    const img = dialog.querySelector(".gallery-viewport img"), copy = dialog.querySelector(".vision-dialog-copy");
    document.querySelectorAll(".vision-open").forEach((btn) => btn.addEventListener("click", () => {
      const small = btn.querySelector("img"), cap = btn.parentElement.querySelector("figcaption");
      img.src = small.src;
      img.alt = small.alt;
      copy.querySelector("b").textContent = cap.querySelector("b").textContent;
      copy.querySelector("p").textContent = cap.querySelector("span").textContent;
      dialog.showModal();
      dialog.addEventListener("close", () => btn.focus(), { once: true }); // Safari does not focus a clicked button
    }));
    dialog.addEventListener("click", (e) => { if (e.target === dialog || e.target.closest("[data-close]")) dialog.close(); });
  }
})();
