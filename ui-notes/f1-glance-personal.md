# UI notes — glance modules: Next meeting, Reminders, Focus (#F1)

Backend only, in `src-tauri`. Three opt-in menu-bar modules that read personal data. This file lists
what the backend gives the UI, the exact copy, and the `ui/app.js` edits that put it on screen. No
build step: edit and reload.

Everything is delivered through the existing dashboard/popover payload. Nothing here changes the RPC
framing.

## Settings rows

All three are ordinary bar modules, so they need no new settings fields — a module is on when its id
is in the `bar` list (`settings.bar`, the `MODULES` order in `src-tauri/src/settings.rs`).

| row (module id) | label | type | default |
|-----------------|-------|------|---------|
| `meeting` | NEXT | bar-module toggle | **off** |
| `reminders` | DUE | bar-module toggle | **off** |
| `focus` | FOCUS | bar-module toggle | **off** |

Off means off: while none of the three is on the bar, `app::personal_tick` reads nothing, starts no
thread and touches no file. The bar face is `—` until data arrives.

## Bar faces

| module | on the bar when granted | when not granted / no data |
|--------|-------------------------|----------------------------|
| `meeting` | `<SHORTTITLE> 12m` (or `now`); tooltip `Title · 12m · Calendar` | `—`, tooltip = the calendar message below (or "No more events today" when granted) |
| `reminders` | `DUE 2/1` (overdue / due-today); tooltip `2 overdue · 1 due today` | `—`, tooltip = the reminders message below |
| `focus` | `FOCUS Work` when a Focus is on; tooltip `Work until 17:30` | `☾`, tooltip "No Focus mode is on", or the Focus message below |

Meeting titles are trimmed to 12 characters and uppercased; an empty title shows as `EVENT`.

## Popover content

The popover reads the dashboard payload. `dash` now carries one extra object, `personal` (below).
Each module has its own block; render `message` as the one-line state and, when non-empty, a
"Open System Settings" button that opens `settings_url` with the system open path.

## RPC

- `dash` → existing object plus `personal`, shaped exactly like this:

```json
{
  "meeting":   { "enabled": true, "access": "granted", "message": "",
                 "settings_url": "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars",
                 "error": null, "now": 1766000000,
                 "next":  { "title": "Standup", "calendar": "Work", "start": 1766000600, "end": 1766002400 },
                 "today": [ { "title": "Standup", "calendar": "Work", "start": 1766000600, "end": 1766002400 } ] },
  "reminders": { "enabled": true, "access": "granted", "message": "",
                 "settings_url": "x-apple.systempreferences:com.apple.preference.security?Privacy_Reminders",
                 "error": null, "overdue": 2, "due_today": 1,
                 "items": [ { "title": "Pay rent", "list": "Home", "due": 1765900000 } ] },
  "focus":     { "enabled": true, "state": "active", "name": "Work", "until": 1766023800,
                 "reason": "", "message": "" }
}
```

  - `meeting.access` / `reminders.access`: `"off"` | `"granted"` | `"not_granted"` | `"denied"` | `"unsupported"`.
  - `focus.state`: `"unknown"` | `"off"` | `"active"` | `"needs_fda"` | `"unsupported"`.
  - `until`, `next`, `due` and `error` are `null` when absent. `start`/`end`/`due`/`until`/`now` are Unix seconds.
  - When a module is off, its block is `{ "enabled": false, "message": "<…> is off", … }` with empty data.
- `personal_request` `{ "kind": "events" | "reminders" }` → `"asked"`. Shows the macOS permission
  prompt on the next main-thread turn and clears the cache so the next probe reads the real status.
  Wire this to the button shown next to the message when `access` is `"not_granted"` or `"denied"`.

## Exact permission copy per state

Copy lives in `src-tauri/src/personal.rs` so the bar, the RPC reply and this file cannot drift.

| module | access / state | `message` (exact) |
|--------|----------------|-------------------|
| meeting | `not_granted`, `denied` | `Calendar access not granted — open System Settings › Privacy & Security › Calendars` |
| meeting | `granted` | *(empty — show the data)* |
| meeting | `unsupported` | `Not available on this platform` |
| meeting | off | `Next meeting is off` |
| reminders | `not_granted`, `denied` | `Reminders access not granted — open System Settings › Privacy & Security › Reminders` |
| reminders | `granted` | *(empty — show the data)* |
| reminders | `unsupported` | `Not available on this platform` |
| reminders | off | `Reminders are off` |
| focus | `needs_fda` | `Focus status needs Full Disk Access` |
| focus | `active`, `off` | *(empty — show the name / the moon)* |
| focus | `unsupported` | `Not available on this platform` |
| focus | off | `Focus is off` |

Never invent a state: a denied calendar/reminders read or an unreadable Focus file shows the line
above, not a guessed value. The bar shows `—` (meeting/reminders) or `☾` (focus) in those states.

## What the user must approve in System Settings

macOS asks once, on first read of an enabled module. Until it is answered the state is
`not_granted` and the copy above is shown.

- **Next meeting** → Privacy & Security › **Calendars** → enable Top Frame.
- **Reminders** → Privacy & Security › **Reminders** → enable Top Frame.
- **Focus** → Privacy & Security › **Full Disk Access** → enable Top Frame (probed on this Mac
  2026-12-17: `~/Library/DoNotDisturb/DB/Assertions.json` returns "Operation not permitted"
  without it, and the old `defaults -currentHost … doNotDisturb` key no longer exists, so Focus
  honestly reports "needs Full Disk Access" instead of a fake state).
