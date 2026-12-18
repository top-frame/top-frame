# UI notes — the 5.0 system insight pack (#F22 F23 F24 F25 F27 F29)

Backend only, in `src-tauri`. Six read-outs about the Mac itself, all behind **one** master switch:

| id | what it answers |
|----|-----------------|
| F22 `disk_forecast` | how fast the boot volume fills, and the date it would be full |
| F23 `smart` | the disk's own health verdict, in plain words |
| F24 `thermal_history` | has the Mac been slowing itself down, and for how long |
| F25 `memory_leaks` | which apps are growing, and how fast, in MB/min |
| F27 `crash_digest` | what has been crashing lately |
| F29 `ports` | which TCP ports are listening, and what opened or closed |

Nothing is a bar module. There is **no new menu-bar face** and no change to the dashboard's existing
keys: the dashboard payload gains exactly one boolean, `insights`, and the detail is fetched with one
new RPC, `system_insights`. Nothing is read, forked or written while the pack is off.

## Settings rows

One nested object, `settings.insights`. Write it with the existing `settings_set` RPC (send the whole
`Settings` back, as the settings window already does); `sanitize()` clamps the numbers.

| key | label | type | default | range / notes |
|-----|-------|------|---------|---------------|
| `insights.enabled` | System insights | master toggle | **false** | while false: no sampling, no `lsof`/`diskutil`, no files |
| `insights.disk_forecast` | Disk fill forecast | toggle | true | off → `disk_forecast: null` + a note |
| `insights.smart` | Disk health (SMART) | toggle | true | off → `smart: null` + a note |
| `insights.thermal_history` | Thermal history | toggle | true | off → `thermal.off: true` |
| `insights.memory_leaks` | Memory growth | toggle | true | off → `memory_leaks: []` |
| `insights.crash_digest` | Crash digest | toggle | true | off → `crash_digest: null` + a note |
| `insights.ports` | Listening ports | toggle | true | off → `ports.listening: []` + a note |
| `insights.forecast_days` | Forecast window | number (days) | 30 | clamped 7–365 |
| `insights.crash_days` | Crash window | number (days) | 7 | clamped 1–90 |
| `insights.leak_floor_mb` | Watch apps above | number (MB) | 200 | clamped 50–64000 |

Show the six per-feature toggles only while `enabled` is on, and grey them out (or hide) when it is off.

### Settings JSON

```json
"insights": {
  "enabled": false,
  "disk_forecast": true, "smart": true, "thermal_history": true,
  "memory_leaks": true, "crash_digest": true, "ports": true,
  "forecast_days": 30, "crash_days": 7, "leak_floor_mb": 200
}
```

## Dashboard payload

`dash` gains one key, alongside `wifi_roam`:

```json
{ "insights": false }
```

`true` only while `settings.insights.enabled` is on. Use it to decide whether to show the pack's card
and to decide whether calling `system_insights` is worth a round trip. (It is not the same value as the
RPC's `system_insights` **name** — the flag is the boolean, the RPC is the detail.)

## RPC

### `system_insights {}`

No arguments. Returns the whole pack. If the pack is off it returns an error string
`"System insights are off"` — check the `insights` flag first and don't call it when it is false.

Reply, with every key present (unavailable pieces are `null`):

```json
{
  "generated": 1766000000,
  "disk_forecast": {
    "free": 123456789012, "total": 994662584320, "used_pct": 87.6,
    "per_day": 3221225472.0, "days_left": 38.2, "full_by": "2027-01-24",
    "samples": 12, "note": null
  },
  "smart": {
    "verdict": "Good", "status": "Verified", "temperature_c": 32,
    "spare_available_pct": 100, "spare_threshold_pct": 99, "life_used_pct": 0,
    "power_on_hours": 127, "unsafe_shutdowns": 331, "media_errors": 0,
    "reasons": []
  },
  "thermal": {
    "state": 0, "state_name": "Normal", "low_power": false, "since_s": 1840,
    "throttled_secs_1h": 0,
    "points": [ { "ts": 1765990000, "state": 0, "low_power": false } ],
    "off": false
  },
  "memory_leaks": [
    { "name": "neko", "pid": 1234, "rss_mb": 812.4,
      "slope_mb_min": 4.2, "growth_mb": 96.0, "minutes": 22.9 }
  ],
  "crash_digest": {
    "total": 5, "scanned": 12,
    "folder": "/Users/you/Library/Logs/DiagnosticReports",
    "groups": [
      { "app": "Google Drive", "count": 3,
        "last": "2026-12-11 15:54:44.00 -0500", "bug_types": ["309"] }
    ],
    "note": null
  },
  "ports": {
    "listening": [
      { "proto": "TCP", "command": "rapportd", "pid": 694,
        "addr": "*:49676", "port": 49676, "since": 1765990000 }
    ],
    "events": [
      { "ts": 1766000000, "proto": "TCP", "port": 49676,
        "command": "rapportd", "pid": 694, "opened": true }
    ],
    "unavailable": null
  },
  "notes": []
}
```

### Field notes

**`disk_forecast`** — `free`/`total` are bytes; `used_pct` is `0–100` (one decimal is enough).
`per_day` is bytes *removed* per day (positive means filling up), `null` when there is no forecast.
`days_left` is a float, `null` when the volume is not shrinking or there is not enough history.
`full_by` is a local `YYYY-MM-DD`, `null` unless `days_left` is known. `samples` is how many daily
rows the average used. `note` is the plain reason when there is no deadline:
`"not enough history yet — the forecast starts after a day of use"` or `"the volume is not filling up"`.
Render `null` as `—`, never as "0 days".

**`smart`** — `verdict` is `"Good"`, `"Watch"`, `"Failing"` or `"Unknown"`; colour it green / amber /
red / grey. `status` is macOS's own word (`Verified`, …) or `null`. `temperature_c` is already
converted from the device's Kelvin when needed. `spare_threshold_pct` is the wear-out level the device
reports for `spare_available_pct`. `life_used_pct` is how much of the rated write life is used.
`reasons` is empty for `Good` and otherwise holds one plain sentence per problem. The whole object is
`null` when macOS exposes no SMART data for this disk (see the note text).

**`thermal`** — `state` is `0..3`; `state_name` is the ready label: `Normal`, `Fair`,
`Serious: slowed down`, `Critical: slowed down`. `since_s` is how long the current state has held.
`throttled_secs_1h` is the number of seconds in the last hour spent at `state >= 2` (worth a small
"slow for 4m in the last hour" line). `points` is a sparse series for a sparkline, oldest first:
one point per state change, otherwise one every 30 s, capped at 240 points.
**Check `off` first**: when it is `true` (feature off, or the app just started and has not sampled yet)
the rest of the object is zeros and an empty `points` — do not show that as "Normal".

**`memory_leaks`** — worst first, at most 10. `rss_mb` is the current memory (Activity Monitor's
"Memory" column), `slope_mb_min` is the least-squares growth over the window, `growth_mb` the net
growth, `minutes` the window length. Empty array means "nothing growing", not "feature broken"; say so
in words rather than showing a spinner. Each row is a candidate, not a verdict — word it as
"growing 4.2 MB/min for 23 min".

**`crash_digest`** — `total` is the reports found inside `crash_days`, `scanned` how many `.ips` files
were read at all (the newest 200), `folder` is where they live (show it so the user can open it).
`groups` is sorted by `count` then newest, at most 12. `last` and `bug_types` are the raw strings
macOS wrote — `last` is *not* ISO-8601 (e.g. `2026-12-11 15:54:44.00 -0500`), so don't feed it
straight to `new Date()` if you need a sort key; trim its first 10 characters for a date, or just show
it. There is no per-crash detail and no click-through: the digest is a summary only.
`note` is set when nothing matched: `"no crashes in the last 7 days"`.

**`ports`** — `listening` is sorted by port then pid; `since` is when Top Frame first saw that
process holding the port (Unix seconds). `events` is newest first, capped at 50, `opened` is `true`
for a new listener and `false` for one that went away. `unavailable` is a reason string when `lsof`
could not be read this time — **the previous list is kept** in that case, so show the list with the
reason as a caveat rather than emptying the table.

**`notes`** — one short plain sentence per feature that is switched off or could not be read, e.g.
`"ports: /usr/sbin/lsof did not answer (it may need Full Disk Access)"`,
`"macOS does not expose SMART data for this disk"`, `"the crash digest is switched off"`.
Render them as a small footnote area under the pack; they are the honest explanation for a `null`
or an empty block, so prefer them over inventing a state.

## Command line

`topframe insights` prints the same `system_insights` reply as JSON (it needs the pack switched on,
otherwise it prints the off error).

## Exact copy for the degraded states

Keep these words for the cases the backend reports, so the UI and the reply cannot drift:

| case | show |
|------|------|
| pack off | the card is hidden (`insights: false`); if shown anyway, `System insights are off` |
| `disk_forecast.note` | the note text verbatim (see above) |
| `smart == null` | `—` plus the SMART note from `notes` |
| `thermal.off == true` | `—`; do not show a state |
| `memory_leaks` empty | `Nothing is growing right now` |
| `crash_digest.note` | the note text verbatim (`no crashes in the last N days`) |
| `ports.unavailable` | the reason string, above the last known list |
| `power_on_hours`, `media_errors`, `spare_*` null | `—` |

Never invent a number: `null`, `—` or the note text is the honest answer, and the backend already
sends one of them.

## Honest limits (worth a tooltip, not a promise)

- **Thermal history is in memory only.** It starts when the app starts and is cleared when the
  feature is switched off; a restart loses it. The ring holds ~2 hours at one point per 30 s.
- **Memory growth is in memory only**, and it needs at least three observations over at least 3
  minutes to report anything, so a fresh start shows `[]` for the first few minutes. Only the top
  processes (roughly the 12 biggest, above `leak_floor_mb`) are watched, one reading every 30 s
  (60 s when the leak alert is also on), and nothing is sampled while the app is paused, in Power
  Bank mode, or in Minimal mode.
- **The disk forecast needs a calendar day of history.** The first row is written today, so there is
  no deadline until at least two rows exist on different days. It only ever looks at the largest
  volume. It does not guess when the volume is not shrinking.
- **The crash digest reads only the first line of the newest 200 `.ips` files**, grouped by app. No
  symbols, no per-crash detail. If the folder cannot be read it says so instead of showing zero.
- **Ports are TCP only.** UDP listeners are not read (macOS `lsof` prints their address as `*:*`,
  with no port to show), and a port that was already open when the pack started has no earlier
  `since`.
- **SMART is whatever macOS will tell us.** On a disk that exposes no SMART keys the pack returns
  `smart: null` with a reason — it never falls back to a guess, and it never runs `smartctl`.
