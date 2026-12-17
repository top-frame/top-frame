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

# UI notes — rules engine (#287)

The tray side is done (rules are evaluated on each sampler tick, persisted to `rules.json`, and
exposed over RPC). `ui/app.js` is owned by another track, so the exact edits are below.

## RPCs added (all JSON, same shape as the rest)

| Command | Args | Returns |
| --- | --- | --- |
| `rules` | — | `{rules, allow_commands, metrics, actions}` — the list, the global command permission, and the allowed metric/action ids. |
| `rules_add` | `{rule}` | `{rule, rules}` — adds (assigning an id) and returns the stored rule plus the list. |
| `rules_delete` | `{id}` | `{removed, rules}` — `removed:false` when the id was not found. |
| `rules_toggle` | `{id, enabled}` | `{found, rules}` — turns one rule on or off. |
| `rules_dry_run` | — | `{would_fire, allow_commands}` — what WOULD fire against the latest sample, without firing or arming anything. |

A rule is `{id, name, enabled, metric, cmp, value, hold_s, action, arg, allow_command}`:

- `metric` is one of `cpu | mem | temp | disk | battery | ping` (the `metrics` array).
- `cmp` is one of `> | < | >= | <=`.
- `disk` means **free** space in %. `ping` is the best target's average, in ms.
- `action` is one of `notify | command | charge_limit | dns` (the `actions` array).
- `arg` is the notification body (currently unused — the backend writes the sentence), the shell
  command / Shortcut, the charge limit (`80`–`100`), or a DNS preset id (`cloudflare`, …).
- `hold_s` is how long the comparison must stay true; a disabled rule is never evaluated, and a
  rule fires once per sustained stretch.

Files/Settings: rules live in `rules.json` in the app's data dir; the one new setting is
`S.rules_allow_commands` (default `false`).

## Edit 1 — a Rules group in the Settings page

Add near the other groups (settings are in scope as `S`, saved through the existing save path):

```js
    const rulesMsg = el("div", "msg"), ruleList = el("div", "pill");

    // One row per rule: name + condition, an on/off switch, and a delete button.
    const ruleRow = (r) => {
      const label = r.name || (r.metric + " " + r.cmp + " " + r.value);
      const desc = `${r.metric} ${r.cmp} ${r.value} for ${r.hold_s}s → ${r.action}` +
        (r.action === "command" && !r.allow_command ? " (blocked: rule opt-in off)" : "");
      const on = onoff(r, "enabled");
      on.onchange = async () => {
        const q = await call("rules_toggle", { id: r.id, enabled: on.checked });
        if (!ok(q)) { on.checked = !on.checked; return say(rulesMsg, q); }
        void drawRules();
      };
      const del = btn("Delete", async (b) => {
        b.disabled = true; const q = await call("rules_delete", { id: r.id }); b.disabled = false;
        if (ok(q)) { toast("Rule deleted"); void drawRules(); } else say(rulesMsg, q);
      });
      return row(label, desc, el("div", "pill", on, del));
    };

    // The add form: metric / cmp / value / hold / action / arg, plus the per-rule command opt-in.
    const newRule = () => {
      const metric = el("select"), cmp = el("select"), action = el("select");
      metric.replaceChildren(...["cpu", "mem", "temp", "disk", "battery", "ping"].map((m) => new Option(m, m)));
      cmp.replaceChildren(...[">", "<", ">=", "<="].map((c) => new Option(c, c)));
      action.replaceChildren(...["notify", "command", "charge_limit", "dns"].map((a) => new Option(a, a)));
      const value = el("input"); value.type = "number"; value.value = "90"; value.style.width = "6em";
      const hold = el("input"); hold.type = "number"; hold.value = "60"; hold.style.width = "6em";
      const name = el("input"); name.placeholder = "Name (optional)";
      const arg = el("input"); arg.placeholder = "Arg (command, limit 80–100, or DNS preset)";
      const allow = onoff({ allow_command: false }, "allow_command");
      const add = btn("Add rule", async (b) => {
        b.disabled = true;
        const q = await call("rules_add", { rule: {
          name: name.value, metric: metric.value, cmp: cmp.value,
          value: Number(value.value), hold_s: Number(hold.value),
          action: action.value, arg: arg.value, allow_command: allow.checked,
        } });
        b.disabled = false;
        if (ok(q)) { toast("Rule added"); void drawRules(); } else say(rulesMsg, q);
      });
      return el("div", "sub",
        metric, " ", cmp, " ", value, " for ", hold, "s → ", action, " ", arg, " ", name, " ", allow, " ", add);
    };

    const checkNow = btn("Check now", async (b) => {
      b.disabled = true; const q = await call("rules_dry_run"); b.disabled = false;
      if (!ok(q)) return say(rulesMsg, q);
      rulesMsg.textContent = (q.would_fire || []).length
        ? "Would fire now: " + q.would_fire.map((f) => f.name + " → " + f.action + (f.allowed ? "" : " (blocked)")).join(", ")
        : "No rule would fire right now.";
    });

    const drawRules = async () => {
      const q = await call("rules");
      if (!ok(q)) return say(rulesMsg, q);
      ruleList.replaceChildren(...(q.rules || []).map(ruleRow));
      if (!(q.rules || []).length) ruleList.textContent = "No rules yet.";
    };

    const rulesGroup = group("Rules",
      row("Allow commands", "Lets an opted-in rule run a shell command or Shortcut. Off by default; a blocked rule still notifies", onoff(S, "rules_allow_commands")),
      ruleList, newRule(), row("Test", "Show what would fire against the latest sample — nothing is run", checkNow), rulesMsg);

    call("rules").then(drawRules);
```

Then add `rulesGroup` to the returned array of whatever group function the Settings page uses
(`return [..., rulesGroup];`).

Notes:
- `S.rules_allow_commands` is saved through the existing settings save; the per-rule
  `allow_command` checkbox is separate, and a command only runs when **both** are on.
- `rules_toggle`, `rules_delete` and `rules_add` all return the fresh list, so `drawRules()` re-fetches.
- `group`, `row`, `btn`, `el`, `call`, `ok`, `say`, `toast`, `onoff` are the existing helpers.
- Mode/profile actions are not in this cut (a TODO in `src-tauri/src/rules.rs`); only the four
  action kinds above are accepted.
