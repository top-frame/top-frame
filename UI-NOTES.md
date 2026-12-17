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


---

DONE: both edit sets applied to `ui/app.js` (smart-charging + calibration groups, `SECTION_FIELDS.battery`, merged return `[charge, adviceGroup, health, savings, ac, limit, smart, calibration]`) and the calibration mocks added to `ui/mock.js`. `node --check` passes on both files.

---

# UI notes — focus / energy profiles (#293)

The tray side is done (`src-tauri/src/profiles.rs`, settings, RPC). `ui/app.js` is owned by another
track, so the exact edits are below. No build step: `ui/` is served as-is, so save and reload.

Named profiles flip several system settings at once, and every change is recorded, so switching to
another profile or Restore puts the Mac back exactly as it was found. The app's existing "modes"
(`src-tauri/src/modes.rs`) stay as they are: profiles are a second, coarser layer.

## What the backend gives the page

One new settings key, read by `settings_get` / written by `settings_set`:

| key | type | meaning |
|-----|------|---------|
| `profiles` | `{ auto: bool }` | Follow the power source. Default `{ auto: false }`. |

Three RPC commands (in `src-tauri/src/app.rs`):

- `profiles` → the state: `{ manual, active, applied, auto, available }`
  - `manual`: the hand-picked profile or `null`; `active`: the profile in effect or `null`.
  - `applied`: `[{ knob, was }, …]` — what is currently held, and the value each knob had before.
  - `available`: `["performance", "silent", "battery"]`.
- `profile_set` `{ name }` → `{ outcome, status }`. `name` is one of the three, or
  `"off" | "none" | "restore"` to put everything back. `outcome` is
  `{ profile, failed }`: the profile now on (or `null`) and any knobs the system refused
  (a dismissed password dialog, say). `status` is the same shape as `profiles`.
- `profile_restore` → `{ outcome, status }`. Same as `profile_set` with `"restore"`.

Profiles and the settings save through the existing path; only the group and the buttons are new.

## Edit 1 — register the field for "Reset section"

`SECTION_FIELDS.general` (line 2515) holds the fields the General page resets. Add `profiles` to it:

```js
    general: ["paused", "dock_icon", "update_check", "update_beta", "timer_sound", "clocks", "profiles"], dashboard: ["dvr_enabled", "agent_history", "leak_hours", "ui_keep_s"],
```

## Edit 2 — a `profilesGroup()` and a row on the General page

Add this function next to `generalGroups()` (line ~2363):

```js
  // Focus / energy profiles: one click flips several system settings at once. The tray records
  // the prior value of everything it changes, so switching profile or Restore puts the Mac back.
  function profilesGroup() {
    const msg = el("div", "msg"), pills = el("div", "pill");
    const HELP = {
      performance: "Low Power Mode off; Spotlight indexing and Time Machine backups paused",
      silent: "Low Power Mode on and notifications muted",
      battery: "Low Power Mode on",
    };
    const summary = (o) => {
      const failed = (o && o.failed) || [];
      if (!o || !o.profile) return failed.length ? "Some settings could not be changed" : "Back to how it was";
      const label = o.profile[0].toUpperCase() + o.profile.slice(1);
      return failed.length ? label + " on: " + failed.join(", ") + " could not be changed" : label + " profile on";
    };
    const draw = (st) => {
      if (!ok(st)) { say(msg, st); pills.replaceChildren(); return; }
      pills.replaceChildren(...(st.available || []).map((name) => {
        const b = btn(name[0].toUpperCase() + name.slice(1), async (el2) => {
          el2.disabled = true; const r = await call("profile_set", { name }); el2.disabled = false;
          if (ok(r)) { draw(r.status); toast(summary(r.outcome)); } else say(msg, r);
        });
        if (name === st.active) b.classList.add("on");
        return b;
      }), btn("Restore", async (el2) => {
        el2.disabled = true; const r = await call("profile_restore"); el2.disabled = false;
        if (ok(r)) { draw(r.status); toast(summary(r.outcome)); } else say(msg, r);
      }, "mini"));
      msg.className = "msg";
      msg.textContent = st.active
        ? HELP[st.active] + (st.applied.length ? ` \u00b7 ${st.applied.length} setting${st.applied.length === 1 ? "" : "s"} held; Restore puts them back.` : "")
        : "No profile: the Mac is as you left it.";
    };
    call("profiles").then(draw);
    return group("Focus & energy profiles", pills, msg,
      row("Follow the power adapter", "Performance on the adapter, Battery on battery. Only settings that need no password move by themselves", onoff(S, "auto")),
      note("Silent and Performance can pause Spotlight indexing and Time Machine backups, which asks for your password once. Battery only uses Low Power Mode, so automatic switching never interrupts you."));
  }
```

Then add it to the end of `generalGroups()`'s `out.push(...)` list (after the "Monitoring" group,
line ~2383):

```js
        adv(row("Clocks", "Extra time zones, e.g. Europe/Berlin, Asia/Tokyo. The first one feeds the Clock module.", text(() => S.clocks.join(", "), (v) => (S.clocks = v.split(",")), "America/New_York, Asia/Tokyo")))),
      profilesGroup(),
    );
```

## Edit 3 — a hotkey (optional, in `keyGroups()` if you want a row)

The tray registers one new `HOTKEYS` id, `profile_cycle` (default none, like `timer` and
`folder_cycle`), which cycles Performance → Silent → Battery → Restore. It shows up in
Settings › Shortcuts through the existing `hotkeys_default` list, so no code change is needed to
bind it; the row already lists every `HOTKEYS` id.

## Edit 4 — a mock for the UI dev server (optional, `ui/mock.js`)

```js
    profiles: () => ({ manual: "performance", active: "performance", applied: [{ knob: "spotlight", was: true }, { knob: "time_machine", was: true }], auto: false, available: ["performance", "silent", "battery"] }),
    profile_set: ({ name }) => ({ outcome: { profile: name === "restore" ? null : name, failed: [] }, status: { manual: name === "restore" ? null : name, active: name === "restore" ? null : name, applied: [], auto: false, available: ["performance", "silent", "battery"] } }),
    profile_restore: () => ({ outcome: { profile: null, failed: [] }, status: { manual: null, active: null, applied: [], auto: false, available: ["performance", "silent", "battery"] } }),
```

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

All already in scope: `group`, `row`, `btn`, `el`, `call`, `ok`, `say`, `toast`, `onoff`, `note`,
`adv`, `text`. Nothing new to define.

## Honest copy the UI must keep

- Battery is Low Power Mode alone, on purpose: Spotlight and Time Machine need an administrator
  prompt, and an automatic switch must not open one just because a cable moved.
- A knob whose state cannot be read is left alone (Do Not Disturb is ignored by newer macOS), so
  Silent may mute nothing on some systems. Say "muted" only when it is.
- `profile_set` on Performance or Silent asks for the password once *per knob it changes*; if the
  dialog is dismissed, `outcome.failed` lists what did not change. Do not claim a profile applied
  in full when `failed` is non-empty.
- A profile is not undone by quitting Top Frame: Spotlight or Time Machine stay paused until you
  Restore or change them in System Settings.

# UI notes — plugin `data` permission badge (#291, #292)

`plugins.rs` now has a second declared permission. A manifest may ask for
`"permissions": { "network": true, "data": true }`.

- `data` (read-only) opens the app's own data directory to the plugin and exports
  `$TOPFRAME_CONFIG_DIR`. Writes stay denied, so a plugin can read your recordings and never
  rewrite them. It is off unless the manifest asks, and it is never grantable from a pasted blob
  or the gallery (same rule as `network`).
- The plugin store built for #292 already shows a permission line per card
  (`asks for network access` / `no network access`). Extend that one line to name **both**:

```js
const perm = (p) => {
  const bits = [];
  if (p?.network) bits.push("network");
  if (p?.data) bits.push("read your recordings");
  return bits.length ? `asks for ${bits.join(" and ")}` : "no permissions";
};
```

- Keep the wording honest: `data` is read-only, so say "read your recordings", not "access your
  data". Do not claim a plugin can change anything.
---

# UI notes — per-display bar (#265)

The backend is done (`src-tauri`). `ui/app.js` is owned by another track, so the exact edit is
below. No build step: `ui/` is served as-is, so save and reload.

## What the backend gives the page

One new top-level settings key:

| key | type | meaning |
|-----|------|---------|
| `bar_displays` | object | Display name → item list. A display **not** named here follows the global `bar`. An empty list behaves like an empty `bar` (the combined fallback item). Empty object (default) = one bar everywhere. |

One new RPC (in `src-tauri/src/app.rs`):

- `displays` → `[{ name, active, custom, items }, …]`
  - `name`: the display's AppKit name (the settings key)
  - `active`: the display currently hosting the menu bar
  - `custom`: whether `bar_displays[name]` is set (a checkbox's state)
  - `items`: the display's item list, or the global `bar` when `custom` is false

`bar_displays` is a plain settings field, so the existing `save()`/`settings_set` path already
stores it.

## Edit — one row per display on the Layouts/hide page

Add this group next to the "Folders & layouts" group (`batteryGroups`-style: `out.push(...)`, once
the page has read the displays). It lists every attached display with a toggle: on = this display
gets the "minimal" bar, off = it follows the global `bar`. Adjust the minimal list to taste.

```js
    // Per-display bar (#265): AppKit has no per-screen status item, so Top Frame shows the item
    // list of the display hosting the menu bar. Everything here is the global `bar` unless a
    // display is named below.
    const MINIMAL_BAR = ["cpu", "mem", "clock"]; // what "minimal" means; the global bar is the rest
    const dispRows = el("div", "kv");
    const displays = group("Bar per display",
      dispRows,
      note("macOS shows one menu bar item across displays, so Top Frame follows the display you are on. A display left off follows the full bar."));
    (async () => {
      const r = await call("displays");
      if (!ok(r)) { say(dispRows, r); return; }
      dispRows.replaceChildren(...r.map((d) => {
        const box = el("input"); box.type = "checkbox"; box.checked = !!d.custom;
        box.addEventListener("change", () => {
          S.bar_displays ||= {};
          if (box.checked) S.bar_displays[d.name] = [...MINIMAL_BAR];
          else delete S.bar_displays[d.name];
          save();
          toast(box.checked ? "Minimal bar on " + d.name : d.name + " follows the full bar");
        });
        return row(d.name + (d.active ? " (this one)" : ""), null, box);
      }));
    })();
```

Add `displays` to the same settings section as the hide page, if the page filters by section, and
add nothing to `SECTION_FIELDS`: `bar_displays` resets with the whole settings, like `bar`.

## Honest copy the UI must keep

There is **no per-screen status item** on macOS: an `NSStatusItem` lands on every menu bar. Top
Frame therefore swaps the item list to match the display whose menu bar is active, so a switch can
briefly re-lay out the items on the other screen. Do not claim two independent bars at once.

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
# UI notes — per-app network monitor (#290)

The tray side is done (`src-tauri/src/netmon.rs` + the `net_mon` RPC). `ui/app.js` is owned by
another track, so the exact edit is below. No build step: save and reload.

## What the backend gives the page

One RPC, no arguments:

```
net_mon → {
  span_s: number,          // seconds the current reading spans (0 while warming up)
  apps:  [{ name, pid, rx, tx, rx_bps, tx_bps, bps }],   // ranked by bps, fastest first
  top:   { name, pid, rx, tx, rx_bps, tx_bps, bps } | null
}
```

`rx`/`tx` are bytes moved over the window (not lifetime totals), `*_bps` are bytes per second. The
tray holds a short rolling window of `nettop -P -l 1 -x` samples, so each poll is cheap (about
10 ms; the first call of a fresh process waits ~0.4 s while it takes a second reading to form a
rate). Unprivileged: no root, no prompt.

## Edit — a "Network by app" card in `buildNetwork()` (ui/app.js ~line 1079)

Append the card after the Data usage card (`p.append(du);`), still inside `buildNetwork()`:

```js
    // Live per-app bandwidth (#290): the tray keeps a rolling nettop window, so a poll is a rate,
    // not a cumulative total. Sortable: tap a header to rank by total, download, upload or name.
    const na = card("Network by app", "activity", "--net-a", "--net-b", "");
    const naMsg = el("div", "sub", "Measuring…"), naList = el("div", "list"), naHead = el("div", "pill");
    let naSort = "bps", naLast = null;
    const naCols = { bps: "Total", rx_bps: "Download", tx_bps: "Upload", name: "App" };
    const naBtns = Object.entries(naCols).map(([k, label]) =>
      btn(label, () => { naSort = k; naBtns.forEach((b, j) => b.classList.toggle("primary", Object.keys(naCols)[j] === k)); drawByApp(); }, "mini"));
    naHead.append(...naBtns);
    function drawByApp() {
      const r = naLast; if (!r) return;
      set(na.cv, r.top ? clean(r.top.name) : "");
      set(naMsg, r.span_s ? `Over the last ${r.span_s.toFixed(0)} s.` : "Warming up — a rate needs a second reading.");
      const rows = (r.apps || []).slice().sort((a, b) => (naSort === "name" ? a.name.localeCompare(b.name) : b[naSort] - a[naSort]));
      naList.replaceChildren(...(rows.length
        ? rows.slice(0, 12).map((x, i) => liRow(`${i === 0 ? "▲ " : ""}${clean(x.name)}`, `↓ ${rate(x.rx_bps)}/s · ↑ ${rate(x.tx_bps)}/s`))
        : [liRow(r.span_s ? "Nothing is using the network" : "Measuring…", "")]));
    }
    const naTimer = setInterval(async () => {
      if (!na.isConnected) return clearInterval(naTimer);
      const r = await call("net_mon");
      if (ok(r)) { naLast = r; drawByApp(); } else say(naMsg, r);
    }, 2000);
    na.append(naHead, naMsg, naList);
    p.append(na);
    call("net_mon").then((r) => { if (ok(r)) { naLast = r; drawByApp(); } });
    naBtns[0].classList.add("primary");
```

Then the card is on the Network tab. Helpers used, all already in scope at that point: `card`,
`btn`, `el`, `set`, `call`, `ok`, `say`, `clean`, `rate`, `liRow`. Nothing new to define.

## Keeping it honest

- The list is what `nettop` attributes to a process; traffic of sockets that open and close between
  two samples is not seen (the daily Data usage card already shows that as "Other").
- The times shown are the window, not per-app active time: "Over the last N s" is the whole window.

## The blocker is a separate piece (do NOT build it here)

Blocking an app's traffic needs a **Network Extension** (`NEFilterDataProvider`) and its
entitlement, which only works in a signed, notarized app — that is the work in **#262 (sign &
notarize)**, and it is its own feature. This monitor only measures. `src-tauri/src/netmon.rs`
carries the matching `TODO(blocking …)` note; do not add a "Block" button until that lands.

## Optional mock for the UI dev server (ui/mock.js)

```js
    net_mon: () => ({ span_s: 4, apps: [{ name: "Google Chrome", pid: 812, rx: 302_000, tx: 18_000, rx_bps: 75_500, tx_bps: 4_500, bps: 80_000 }, { name: "Dropbox", pid: 915, rx: 40_000, tx: 60_000, rx_bps: 10_000, tx_bps: 15_000, bps: 25_000 }], top: { name: "Google Chrome", pid: 812, rx: 302_000, tx: 18_000, rx_bps: 75_500, tx_bps: 4_500, bps: 80_000 } }),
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

---

# Power helper: what SMAppService still needs (#263)

The power helper can now be installed two ways, chosen at runtime by one pure function
(`tools::helper_backend(bundled, signed, macos13plus)`):

- **SMAppService** (macOS 13+) — a daemon that ships **inside the app bundle** and is registered with
  `ServiceManagement`; no administrator password.
- **LaunchDaemon** (unchanged) — the root plist + shell script written by the one-password
  `osascript` prompt in `/Library`. This is the fallback and still the default.

`helper_install()` / `helper_uninstall()` / `helper_installed()` / `helper_current()` /
`helper_supports()` / `helper_send()` all keep working for both. `helper_send()` is unchanged: both
backends end in the same root daemon listening on `/var/run/io.github.ollama123.barwatch.power.fifo`.

**Nothing is different today, and that is expected.** Top Frame is ad-hoc signed
(`tauri.conf.json` → `signingIdentity: "-"`, see #262), so the capability check reports
`signed = false` and every build keeps using the LaunchDaemon path. The SMAppService arm compiles
and is exercised only through the unit-tested `helper_backend` decision; it is not faked and not
claimed to work.

## What SMAppService still needs (all missing in this repo)

1. **A Developer ID signature.** The check accepts only a bundle that passes
   `codesign --verify --deep --strict` *and* whose `codesign -dv` report contains
   `Authority=Developer ID Application`. Ad-hoc and unsigned builds are refused (that is the
   honest part of this change). This is exactly what #262 (sign & notarize) would provide, and it
   is deferred — no Apple Developer ID is available yet.

2. **The daemon plist inside the bundle.** Nothing builds
   `Top Frame.app/Contents/Library/LaunchDaemons/io.github.ollama123.barwatch.power.plist` today.
   It has to be added to the bundle (a Tauri `bundle.resources` entry, or a build step), and its
   `ProgramArguments` must point at a helper **inside the bundle** (a `BundleProgram` relative to
   `Contents/…`), not at `/Library/PrivilegedHelperTools/…`.

3. **The helper program/script inside the bundle.** The current `HELPER` script is written into
   `/Library` by the password path. For SMAppService the same script (or a built helper) must ship
   in the app bundle and be signed with the **same identity** as the app — SMAppService refuses a
   daemon whose signature does not match the app's.

4. **The `$1` uid argument cannot be baked into a static, bundled plist.** The LaunchDaemon install
   passes the installing user's uid as `$1` (the script `chown`s the fifo to it). A plist shipped in
   the signed bundle is fixed at build time, so the bundled helper must work out the allowed user
   itself (or the fifo ownership scheme must change). This is a real design change to `HELPER` and
   is **not implemented** here.

5. **Admin approval in System Settings.** Registering a *daemon* via SMAppService does not run it
   immediately: an administrator approves it under System Settings › General › Login Items &
   Extensions. `helper_installed()` already counts the `RequiresApproval` status as installed, so the
   app will not re-register in a loop while it waits.

6. **Uninstall differs.** `helper_uninstall()` unregisters the service instead of deleting files
   from `/Library`; there is no password prompt on that path.

## Not touched (other owners)

- `src-tauri/src/main.rs`: the `--help` line says `helper install  (re)install the root power helper
  (one password)`. That is still true for the LaunchDaemon default; if/when SMAppService becomes the
  active path, this copy needs a follow-up. `main.rs` is outside this change.
- `ui/app.js`: untouched (owned elsewhere). No UI change is needed — the RPCs and their replies are
  the same on both backends.
