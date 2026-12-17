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

# UI notes — energy attribution (#289)

The tray side is done: it ranks apps by how much of the battery they used since the Mac was last
unplugged, using `ps` as an unprivileged energy proxy. `ui/app.js` is owned by another track, so
the exact edits are below. No build step: save and reload.

## RPC added (all JSON, same shape as the rest)

| Command | Args | Returns |
| --- | --- | --- |
| `energy` | — | The current battery session while on battery, else the last finished one. |

```jsonc
{
  "on_battery": true,          // a session is running now; false shows the last one
  "session_start": 1793520000, // unix seconds, null before the first unplug
  "session_end":  1793530000,  // last tick on battery, or the replug
  "elapsed_secs": 3600,
  "drain_pct":    12.4,        // battery % lost this session (0 if unknown or still charging)
  "apps":         3,           // apps tracked, before the top-8 cut
  "top": [                     // highest CPU share first
    { "name": "Safari", "share_pct": 41.2, "pct": 5.1, "cpu_secs": 148.0 },
    { "name": "WindowServer", "share_pct": 22.5, "pct": 2.8, "cpu_secs": 81.0 }
  ]
}
```

`share_pct` is the app's share of the session's total CPU seconds; `pct` is that share of the
measured battery drop ("this app used ~5.1% of the battery"). The tray samples `ps` every 10 s and
only while it matters (on battery, or with the dashboard open), and never in power-bank/minimal
mode.

## Edit — an "Energy" group in `batteryGroups()` (ui/app.js ~line 2533)

Its `return` is at ~line 2684. Paste this block just before that `return` (after the `Time on AC`
group is built):

```js
    // Energy attribution (#289): which apps used the battery since the last unplug. The tray
    // estimates this from each app's CPU share, since the real per-process energy counters need
    // root. GPU and disk work is not counted, so the note says so and the ranking is honest.
    const energyRows = el("div", "list"), energyMsg = el("div", "msg"), energyNote = el("div", "sub");
    energyNote.style.marginTop = "10px";
    const energy = group("Energy", energyRows, energyMsg, energyNote);
    const drawEnergy = (r) => {
      energyMsg.className = "msg";
      if (!ok(r)) { say(energyMsg, r); energyRows.replaceChildren(); return; }
      if (!r.session_start) {
        energyRows.replaceChildren(el("div", "sub", "No battery session yet: unplug the Mac and this fills in."));
        energyNote.textContent = "";
        return;
      }
      energyMsg.textContent = `${r.drain_pct > 0 ? pct(r.drain_pct) + " of battery used" : "No measurable drain"} ${r.on_battery ? "so far" : "in the last session"}, over ${dur(r.elapsed_secs)}${r.apps ? " · " + r.apps + (r.apps === 1 ? " app" : " apps") : ""}.`;
      energyRows.replaceChildren(...(r.top && r.top.length
        ? r.top.map((e) => liRow(e.name, `${e.share_pct.toFixed(0)}% · ${e.pct.toFixed(1)}% of battery`))
        : [el("div", "sub", "Nothing used measurable CPU yet.")]));
      energyNote.textContent = "Estimated from each app's CPU share, sampled every 10 s while the dashboard is open or the Mac is on battery. Real per-process energy counters need root, which Top Frame never asks for; GPU and disk work is not counted, so a game or video encoder can rank lower than it should.";
    };
    const energyTimer = setInterval(async () => {
      if (!energy.isConnected) return clearInterval(energyTimer);
      drawEnergy(await call("energy"));
    }, 5000);
    call("energy").then(drawEnergy);
```

Then change the last line of `batteryGroups()` from:

```js
    return [charge, adviceGroup, health, savings, ac, limit];
```

to:

```js
    return [charge, adviceGroup, health, savings, ac, limit, energy];
```

Helpers used, all already in scope at that point: `el`, `group`, `listEl`'s `liRow`, `call`, `ok`,
`say`, `pct`, `dur`. Nothing new to define.

## Edit 2 — a mock for the UI dev server (ui/mock.js, optional)

So the page renders under the mock server, add this beside the `battery_history` mock:

```js
    energy: () => ({ on_battery: true, session_start: 1793520000, session_end: 1793530000, elapsed_secs: 3600, drain_pct: 12.4, apps: 3, top: [
      { name: "Safari", share_pct: 41.2, pct: 5.1, cpu_secs: 148.0 },
      { name: "WindowServer", share_pct: 22.5, pct: 2.8, cpu_secs: 81.0 },
      { name: "kernel_task", share_pct: 12.0, pct: 1.5, cpu_secs: 43.2 },
    ] }),
```

## Honest copy the UI must keep

The ranking is a CPU-share proxy, not macOS's own energy counters: per-process energy impact needs
`powermetrics` (root). Do not claim it accounts for GPU or disk, and do not claim it is exact. It
is a ranking and a rough "x% of the battery" estimate, tied to the measured percent drop.
