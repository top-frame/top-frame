# UI notes — the 4.0 battery insight pack (#F15 F16 F17 F18 F19)

Backend only, in `src-tauri` (module `battins`). Five read-outs about the battery, all through **one**
RPC, `battery_insights`. Nothing is a bar module; the dashboard payload does not change.

| id | answer | shape under `battery_insights` |
|----|--------|--------------------------------|
| F15 charger | adapter rating, flow in/out of the pack, system draw | `charger` |
| F16 charge graph | charge % over the window, rate and average watts while rising | `charge_graph` |
| F17 sleep/wake | sleep and wake counts for 24 h, last sleep/wake, noisiest waker | `sleep` |
| F18 overnight drain | the last 23:00–07:00 window (or longest gap-free stretch) that lost charge | `overnight` |
| F19 aging forecast | health trend, months to the end-of-life line | `forecast` |

## Settings rows

Nested object `settings.battery`. Write it with the existing `settings_set` RPC (send the whole
`Settings` back), or edit the three fields in place from the Settings form and `PUT` it:

```json
{ "battery": { "power_log": false, "eol_pct": 80, "graph_minutes": 720 } }
```

| field | default | meaning |
|-------|---------|---------|
| `power_log` | `false` | F17: read `pmset -g log` (≈13 s, cached 5 min). Off: the sleep card says it is off and nothing runs. |
| `eol_pct` | `80` | F19: battery health (%) that counts as end of life. Clamped 50–95. |
| `graph_minutes` | `720` | F16: window of the charge-rate graph. Clamped 60–1440. |

Suggested Settings group **"Battery insights"** (under the Battery section):

- switch **Power log** — "Read the macOS power log for sleep and wake reasons. It takes about
  15 seconds and is only read while this is on; the result is reused for 5 minutes".
- number **End of life at** — "% health that counts as worn out for the aging forecast" (50–95, unit %).
- number **Graph window** — "Minutes of battery history shown on the charge graph" (60–1440, unit min).

## RPC

`battery_insights` (args: optional `{ "minutes": 60..1440 }` overrides `graph_minutes` for one call).
No arguments returns the whole pack. Runs off-thread, so it never blocks the RPC loop.

```jsonc
{
  "charger": {
    "state": "charging" | "full" | "on-adapter" | "on-battery" | "unknown",
    "rated_watts": 96 | null,          // adapter's rated wattage
    "pack_watts": 30.2 | null,         // flow in or out of the pack (direction follows `state`)
    "system_in_watts": 9.5 | null,     // instantaneous system draw (on AC)
    "percent": 72.0 | null,
    "note": null | "no adapter connected" | "plugged in, but drawing from the battery (charge limit)"
            | "this adapter reports no rated wattage" | "no battery on this Mac"
  },
  "charge_graph": {
    "available": true, "reason": null | "recording is off (turn on Timeline or the DVR)"
                 | "no recorded samples in this window" | "the charge did not rise in this window",
    "minutes": 720,
    "points": [ { "ts": 1766000000, "percent": 72.1, "watts": 30.2 | null } ],   // oldest first
    "rate_pct_per_h": 12.0 | null,     // over the rising stretch (lowest → highest in window)
    "watts_avg": 30.0 | null           // average of the non-null watts between those two points
  },
  "sleep": {
    "available": true, "reason": null | "sleep/wake diagnostics are off (turn on the power log in Settings)"
                 | "pmset did not answer (sleep/wake history needs macOS)",
    "events": [ { "ts": 1766000000, "kind": "Sleep" | "Wake" | "DarkWake", "reason": "Clamshell Sleep",
                  "on_battery": false, "charge": 100 | null, "secs": 28800 | null } ], // newest first, ≤ 50
    "sleeps_24h": 2, "darkwakes_24h": 1, "asleep_24h_s": 29400,
    "last_sleep": PowerEvent | null, "last_wake": PowerEvent | null,
    "top_wake_reason": "PWRB/HID Activity" | null
  },
  "overnight": {
    "available": true, "reason": null | "recording is off …" | "no recorded samples yet"
                 | "no gap-free stretch that lost charge",
    "kind": "night" | "stretch" | null, // night = the last 23:00–07:00 window; stretch = longest gap-free run
    "from": 1766000000 | null, "to": 1766028800 | null,
    "drop_pct": 10.0 | null, "hours": 8.0 | null, "rate_pct_per_h": 1.25 | null,
    "top_drainer": "backupd (42% CPU)" | null   // busiest recorded process in the window
  },
  "forecast": {
    "available": true, "reason": null | "needs a few days of nightly health rows (at least three samples over five days)"
                 | "health is not falling across these rows; no forecast to make",
    "eol_pct": 80,
    "points": [ { "date": "2026-11-30", "health": 90.0 | null, "cycles": 84 | null } ],
    "health_now": 90.0 | null, "cycles_now": 84 | null,
    "health_per_30d": -1.33 | null,     // negative while the pack loses health
    "months_to_eol": 7.4 | null,
    "eol_at": "2027-07-15" | null       // local YYYY-MM-DD
  }
}
```

The RPC does not error when a part is missing: read `available` / `reason` and show the plain
reason text instead of a number. The battery rows only exist once a day (written by the sampler even
when the DVR is off), so `forecast.points` is the long-run history and `forecast.available` is false
on a fresh install.

## Card

Suggested: one **"Battery insights"** card on the Overview tab next to the battery card (or in the
Battery dashboard section), refreshed at most every 15 s, on demand when it is not visible. Draw:

- **Charger**: a `kvEl` row — State (`charging` → "Charging", etc.), Adapter (`96 W`), Pack (`30.2 W`),
  System (`9.5 W`), and `note` in `msg err` when present.
- **Charge graph**: a sparkline over `charge_graph.points[].percent` (the existing `spark`/canvas
  helper takes a numeric array + `--net-a`/`--disk-a` color), with "12.0 %/h · ~30 W" when present;
  otherwise the `reason` text.
- **Sleep/wake**: `sleeps_24h` sleeps, `darkwakes_24h` dark wakes, "asleep 8 h 10 m" from
  `asleep_24h_s`; `last_wake.reason` / `last_sleep.reason`; "noisiest waker: {top_wake_reason}";
  up to 8 `sleep.events` as `listEl` rows (`kind`, `reason`, relative time from `ts`).
- **Overnight**: `drop_pct` over `hours` ("night of 23:00–07:00" vs "longest recorded stretch"),
  `rate_pct_per_h`, `top_drainer`. `kind === "night"` → title the row "Last night".
- **Aging forecast**: `health_now` + `cycles_now`, `health_per_30d` ("-1.3% per 30 days"),
  `months_to_eol` ("about 7 months to 80%") and `eol_at`; else `reason`.

## Honest notes (repeat these in the UI where they apply)

- The charger view is the sampler's last reading (`iokit::battery`), not a new probe; on a desktop
  (no battery) every `charger` field is `null` with the note "no battery on this Mac".
- The charge graph and the overnight drain only have data while Timeline/DVR recording is on
  (`charge_graph.reason` / `overnight.reason` say so).
- The sleep/wake diagnostics are opt-in (`settings.battery.power_log`) because `pmset -g log`
  costs about 13 s of CPU/IO. While off the card shows the reason instead of numbers.
- `eol_pct` is a user choice, not a manufacturer spec; the forecast is straight-line least squares
  over the recorded daily health rows and needs at least 3 rows over 5 days.
- The overnight `night` window uses a fixed UTC offset (no DST table): on the one night a year the
  clock changes inside 23:00–07:00 the edge is off by an hour. The value is still labelled as that
  window.
- `stretch` only accepts samples no more than 20 minutes apart (the recorder writes every 10 s);
  a larger hole is missing data, not a recorded stretch.
