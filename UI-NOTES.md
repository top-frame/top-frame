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
