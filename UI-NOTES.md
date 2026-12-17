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
