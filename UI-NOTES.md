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
