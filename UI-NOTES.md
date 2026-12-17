# UI notes — smart charging (#273)

The backend is done and shipped in `src-tauri` (settings, decision logic, RPC). This file lists
the exact `ui/app.js` edits that put it on the Battery page. No build step: edit and reload.

## What the backend gives the page

Three new keys in the settings object `S` (top level, seen by `settings_get`/`settings_set`):

| key | type | meaning |
|-----|------|---------|
| `charge_smart` | bool | Smart charging on. Off by default. |
| `charge_full_by` | number | Full-by time, minutes after midnight (0–1439). Default `420` (07:00). |
| `charge_hot_pause` | bool | Pause a running top-up above ~35 °C. Default on. |

Two RPC commands (in `src-tauri/src/app.rs`):

- `charge_status` → `{ smart, full_by, hot_pause, state, temp, hot, next, presets }`
  - `state`: `"off"` | `"holding"` | `"topping"` | `"paused"`
  - `temp`: pack temperature in °C, or `null`
  - `next`: label like `"today at 06:15"`, or `null`
  - `presets`: `[[id, label], …]`
- `charge_preset` `{ preset: id }` → applies the preset to the settings and returns the new
  `charge_status`.

The three fields are plain settings, so the existing `save()`/`settings_set` path already stores
them; only the time picker and the preset row need new code.

## Edit 1 — register the fields for "Reset section"

`SECTION_FIELDS` (around line 2518) has no `battery` key. Add one with the three fields, next to
the other sections:

```js
    lid: ["lid"], schedule: ["schedule"], battery: ["charge_smart", "charge_full_by", "charge_hot_pause"], keys: ["hotkeys"], appearance: [], about: []
```

## Edit 2 — extra rows in `batteryGroups()` (around line 2551)

Keep the existing `limit` group as-is. After its definition, add the smart-charging group, then
return it with the others.

Insert directly after the `limit` group block (after the `call("charge_get").then(drawLimit);`
line, ~2565):

```js
    // Smart charging: sit at the limit above and add ONE top-up so the pack is full by a set
    // time. macOS only accepts 80/85/90/95/100, so 80% is the floor: top Frame can add a top-up
    // or hold at 80-100, never hold the pack below 80%. That is macOS's own limit, not a bug.
    const smartMsg = el("div", "msg"), smartPill = el("div", "pill");
    const byIn = el("input"); byIn.type = "time"; byIn.value = hhmm(S.charge_full_by ?? 420);
    byIn._settingPath = settingPath(S, "charge_full_by");
    byIn.addEventListener("change", () => { const [h, m] = byIn.value.split(":").map(Number); if (Number.isFinite(h)) { S.charge_full_by = h * 60 + (m || 0); save(); } });
    const smart = group("Smart charging",
      row("Hold, then top up by a time", "Sits at the limit above and charges to 100% so the pack is full by the time you set; macOS drops back to the limit afterwards", onoff(S, "charge_smart")),
      row("Full by", "Local, 24-hour. The top-up starts about 45 minutes before this", byIn),
      row("Don't charge a hot pack", "Pauses the top-up above 35 \u00b0C and resumes once the pack cools", onoff(S, "charge_hot_pause")),
      row("Presets", null, smartPill),
      smartMsg,
      note("macOS only accepts limits of 80, 85, 90, 95 or 100, so 80% is the floor: Top Frame can add a top-up or hold at 80-100, never hold below 80%."));
    const drawSmart = (st) => {
      smartMsg.className = "msg";
      if (!ok(st)) { say(smartMsg, st); smartPill.replaceChildren(); return; }
      smartPill.replaceChildren(...(st.presets || []).map(([id, label]) => btn(label, async (b) => {
        b.disabled = true; const q = await call("charge_preset", { preset: id }); b.disabled = false;
        if (ok(q)) { toast(label); location.reload(); } else say(smartMsg, q);
      })));
      const what = { off: "Off: holding at the limit only", holding: "Holding at the limit", topping: "Topping up to 100%", paused: "Paused: the pack is hot" }[st.state] || "";
      smartMsg.textContent = [what, st.next ? "next top-up " + st.next : "", st.temp != null ? "pack " + tmp(st.temp) : ""].filter(Boolean).join(" \u00b7 ") + ".";
    };
    const smartTimer = setInterval(async () => { if (!smart.isConnected) return clearInterval(smartTimer); drawSmart(await call("charge_status")); }, 2000);
    call("charge_status").then(drawSmart);
```

Change the return at the end of `batteryGroups()` (~line 2650) from:

```js
    return [charge, health, savings, ac, limit];
```

to:

```js
    return [charge, health, savings, ac, limit, smart];
```

## Helpers used

All already in scope at that point: `group`, `row`, `btn`, `el`, `call`, `ok`, `toast`,
`onoff`, `note`, `say`, `tmp`, `hhmm`, `settingPath`, `save`. Nothing new to define.

## Honest copy the UI must keep

The 80% floor is macOS's, not Top Frame's. The note row above says so. Do not claim Top Frame can
hold a limit below 80%, and do not claim it can stop a charge the user started by hand outside
Top Frame (the hot-pack pause only touches a top-up Top Frame itself asked for).
---

# UI notes — battery calibration (#274)

The tray side is done (RPC + log + reminder). `ui/app.js` is owned by another track, so the exact
edits are below. No build step: `ui/` is served as-is, so save and reload.

## RPCs added (all JSON, same shape as the rest)

| Command | Args | Returns |
| --- | --- | --- |
| `calibration` | — | `{entries, days, last, due}` — the whole log oldest first, the cadence, the latest entry (or `null`), and whether a cycle is due. |
| `calibration_stamp` | — | `{stamped: true, entry}` — logs "I calibrated today" (dated now, `manual: true`). |
| `calibration_export` | `{format: "json" \| "csv"}` | `{format, data}` — the log as text. |
| `calibration_full` | — | `{charge}` — lifts the charge limit for one cycle (`charge::run(&["full"])`); macOS restores the limit after. |

Log file: `battery_calibration.jsonl`, beside `battery_history.jsonl` in the app's data dir.

## Edit 1 — a Calibration group in `batteryGroups()` (ui/app.js ~line 2536)

`batteryGroups()` builds `const limit = group("Charge limit", ...)` then a `draw(...)` callback and a
2 s timer. Paste this block **after** the `limit` group is built (just before `const draw = (d) => {`):

```js
    // Calibration: an optional full cycle keeps the fuel gauge honest. It does not change battery
    // health (modern Macs manage that themselves), so this is opt-in and the copy says so.
    const calRows = el("div", "kv"), calMsg = el("div", "msg"), calExports = el("div", "pill");
    const calExport = (fmt, label) => btn(label, async (b) => {
      b.disabled = true;
      const r = await call("calibration_export", { format: fmt });
      b.disabled = false;
      if (!ok(r)) return say(calMsg, r);
      const w = await call("export_file", { name: "topframe-calibration." + fmt, text: r.data });
      toast(ok(w) ? "Saved to Downloads" : errText(w));
    }, "mini");
    calExports.append(calExport("csv", "Export CSV"), calExport("json", "Export JSON"));
    const calLift = btn("Charge to 100% once", async (b) => {
      b.disabled = true; const r = await call("calibration_full"); b.disabled = false;
      if (ok(r)) toast("Charging to 100% this time"); else say(calMsg, r);
    });
    const calStamp = btn("I calibrated today", async (b) => {
      b.disabled = true; const r = await call("calibration_stamp"); b.disabled = false;
      if (ok(r)) { toast("Calibration logged"); void loadCal(); } else say(calMsg, r);
    });
    const calibration = group("Calibration", calRows, calMsg,
      row("I calibrated today", "Log a full cycle by hand, dated today", calStamp),
      row("Remind me every", "0 = off. For gauge accuracy only; modern Macs manage battery health themselves", amount(S.alerts, "battery_calibration_days", 0, 365, "days")),
      row("Charge limit in the way?", "Calibrating needs one unimpeded charge to 100%; macOS puts the limit back after", calLift),
      row("Export the log", "Beside battery history, as JSON or CSV", calExports),
      el("div", "sub", "Optional: a full cycle — run down to the floor, then one uninterrupted charge to 100% — keeps the fuel gauge accurate. It does not change battery health."));
    async function loadCal() {
      const r = await call("calibration");
      if (!ok(r)) { say(calMsg, r); return; }
      calRows.replaceChildren(...kvEl([
        ["Last calibrated", r.last ? r.last.date + (r.last.manual ? " (by hand)" : "") : "never"],
        ["Reminder", r.days > 0 ? (r.due ? "due now" : "not due") : "off"],
        ["Logged cycles", String(r.entries.length)],
      ]).childNodes);
      // Offer the lift only when macOS actually holds a limit below 100%.
      const c = await call("charge_get");
      calLift.hidden = !(ok(c) && c.supported && c.limit < 100);
    }
    loadCal();
```

Then add the group to the returned array (the last line of `batteryGroups()`):

```js
    return [charge, health, savings, ac, limit, calibration];
```

Notes:
- `S.alerts.battery_calibration_days` already exists in the settings payload; `amount(...)` saves it
  through the existing settings save. `0` (the default) means off, so nothing nags until asked.
- `calLift.hidden` starts `false`; `loadCal()` sets it on the first `charge_get` reply.
- `group`, `row`, `btn`, `el`, `call`, `ok`, `say`, `toast`, `kvEl`, `amount` are the existing helpers.
- `export_file` is the existing "save to Downloads" RPC used by the data-usage export.

## Edit 2 — a mock for the UI dev server (ui/mock.js, optional)

So the page renders under the mock server, add these to the same object that already mocks
`battery_history` (ui/mock.js ~line 70):

```js
    calibration: () => ({ entries: [{ date: "2026-11-01", ts: 1793520000, start_pct: 7, end_pct: 100, cycles: 420, secs: 5400, manual: false, interrupted: false }], days: 90, last: { date: "2026-11-01", ts: 1793520000, start_pct: 7, end_pct: 100, cycles: 420, secs: 5400, manual: false, interrupted: false }, due: false }),
    calibration_stamp: () => ({ stamped: true }),
    calibration_export: () => ({ format: "json", data: "[]" }),
    calibration_full: () => ({ charge: { supported: true, limit: 100, limits: [80, 85, 90, 95, 100] } }),
```
---

# UI notes — timeline replay (#288)

The tray side is done (setting + query RPC). `ui/app.js` is owned by another track, so the exact
edits are below. No build step: `ui/` is served as-is, so save and reload.

## What the backend gives the page

One settings key `S.timeline_enabled` (`bool`, **default `false`**). It is a plain setting, so the
existing `save()`/`settings_set` path already stores it. While it is off the sampler records
nothing extra and the query below reads nothing from disk.

One RPC command `timeline`:

| Arg | Type | Meaning |
| --- | --- | --- |
| `from` | number | Unix seconds; start of the window (optional) |
| `to` | number | Unix seconds; end of the window (optional, defaults to now) |
| `minutes` | number | Lookback in minutes used when `from` is not given (default `60`) |

Returns `{ enabled, from, to, samples, battery }`:

- `enabled: false` and both arrays empty when the setting is off — i.e. the caller asked for a
  feature it has not switched on.
- `samples`: the recorded `dvr` buckets, oldest first. Each is
  `{ ts, cpu, gpu, mem, read, write, down, up, battery, temp, system_watts, charger_watts, marks }`.
  `gpu`, `battery` and `temp` are `null` on a Mac that does not report them; `marks` lists any
  recorded anomaly ("High CPU", "Thermal pressure", …).
- `battery`: the battery-health series inside the window, `{ date, health, cycles, avoided_cycles,
  charge_limit }`, one row per **day** (not per sample).

The window is only as deep as the recorder already keeps (~two daily files), so scrubbing further
back shows nothing — retention is deliberately unchanged.

## Edit 1 — the setting, in the History group (`dashboardGroups()`, ~line 1926)

The History group already holds the DVR toggle. Add the timeline toggle right after it:

```js
    row("Timeline replay", "Keep scrubbable gauge samples so the dashboard can look back at any moment. Off by default; shares the DVR's two-day window.", onoff(S, "timeline_enabled")),
```

## Edit 2 — a Timeline card (`buildOverview()`, ~line 738)

Build the card once with the other cards, then let `drawTimeline` fill it. It re-reads only when the
slider moves or every 5 s while the card is on screen, so it never polls per frame.

```js
    // Timeline replay (#288): scrub back over the recorded gauges. The slider is the whole window;
    // dragging it re-reads the sample at that moment. Nothing is recorded or shown until the
    // "Timeline replay" setting is on.
    ov.timeline = (() => {
      const cardEl = card("Timeline", "clock", "--misc-a", "--misc-b", "");
      const range = el("input"); range.type = "range"; range.min = "0"; range.max = "100"; range.value = "100";
      range.setAttribute("aria-label", "Scrub through recorded history");
      const when = el("div", "sub", "—");
      const readout = el("div");
      let lastAt = 0;
      range.addEventListener("input", () => drawTimeline(true));
      cardEl.append(range, when, readout);
      cardEl.draw = drawTimeline;
      return cardEl;

      async function drawTimeline(force) {
        if (!S.timeline_enabled) { when.textContent = "Off — turn on Timeline replay in Dashboard settings."; readout.replaceChildren(); return; }
        const at = Date.now();
        if (!force && at - lastAt < 5000) return;      // the slider still gets an instant redraw
        lastAt = at;
        const to = Math.floor(at / 1000), from = to - 6 * 3600;
        const r = await call("timeline", { from, to });
        if (!ok(r)) { say(when, r); readout.replaceChildren(); return; }
        if (!r.samples.length) { when.textContent = "No samples recorded in this window yet."; readout.replaceChildren(); return; }
        const s = r.samples[Math.round((r.samples.length - 1) * (Number(range.value) / 100))];
        when.textContent = new Date(s.ts * 1000).toLocaleString() + (s.marks?.length ? " · " + s.marks.join(", ") : "");
        readout.replaceChildren(...kvEl([
          ["CPU", pct(s.cpu)],
          ["Memory", gb(s.mem)],
          ...(s.gpu != null ? [["GPU", pct(s.gpu)]] : []),
          ...(s.temp != null ? [["Temp", tmp(s.temp)]] : []),
          ["Down", rate(s.down)],
          ["Up", rate(s.up)],
          ...(s.battery != null ? [["Battery", pct(s.battery)]] : []),
        ]).childNodes);
      }
    })();
```

Then put the card on the Overview page — add `ov.timeline` to the append at the end of
`buildOverview()` (~line 756):

```js
    p.append(ov.view, ov.tiles, ov.rings, ov.timeline, ov.cpu, ov.mem, ov.net, ov.vpn, ov.wifi, ov.disk, ov.batt, ov.gpu, ov.sens, ov.pwr, ov.bt, ov.clk, ov.plugins);
```

And refresh it with the rest of the page — in `render(d)` (~line 1723) add one line:

```js
    ov.timeline?.draw();
```

## Helpers used

All already in scope: `card`, `el`, `call`, `ok`, `say`, `kvEl`, `pct`, `gb`, `tmp`, `rate`,
`onoff`, `row`, `group`, `S`, `lastDash`. Nothing new to define.

## Edit 3 — mock for the UI dev server (`ui/mock.js`, optional)

Add beside the other mocks so the page renders under the dev server:

```js
    timeline: () => ({ enabled: true, from: 0, to: 1, samples: [{ ts: 1793520000, cpu: 14, gpu: null, mem: 8589934592, read: 0, write: 0, down: 262144, up: 65536, battery: 72, temp: 41.5, marks: [] }], battery: [] }),
```

## Honest copy the UI must keep

- Off by default, and off means **nothing** is recorded — the setting says so.
- The window is only the recorder's own few days; do not promise unlimited history.
- `battery` is a per-**day** health series, not a per-sample battery gauge; the per-sample gauge is
  `samples[].battery`.
