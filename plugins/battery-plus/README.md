# Battery plus

The menu-bar item shows the charge, a state glyph and the pack temperature (`69% ↑ 28°`: ↑ charging, ↓ on battery, full when charged, AC plugged in but not charging). The
dropdown adds health, cycle count, the charger's rated wattage, and — the reason this plugin asks for
the `data` permission — the **overnight drain** and the time the Mac spent at 95% or more, read from
the history Top Frame itself recorded.

## Install

```console
$ topframe plugin install plugins/battery-plus
$ topframe plugin enable battery-plus
```

`render` is `both`, so the same rows also appear on the dashboard. `permissions` is
`{ "network": false, "data": true }`: the drain rows need read-only access to Top Frame's own
recording directory, and nothing here ever writes to it.

## What it reads

- `/usr/sbin/ioreg -r -c AppleSmartBattery -l` — a read-only IO Registry query, no root, no network.
  Charge is `CurrentCapacity / MaxCapacity`; health is `AppleRawMaxCapacity / DesignCapacity` (the
  same rule the app uses, so it reads 94% on a Mac whose top-level `MaxCapacity` is 100); cycles is
  `CycleCount`; temperature is `Temperature / 100` °C; the charger's rated watts is
  `AdapterDetails.Watts`.
- `$TOPFRAME_CONFIG_DIR/battery_cycles.json` — the app's per-day battery accounting. `days[<today>]`
  `.batt_s` is the measured time on battery today.
- `$TOPFRAME_CONFIG_DIR/dvr-<day>.jsonl` — the app's 10-second samples (`ts`, `battery`, `top`). The
  overnight drain is `(first charge − last charge) / hours` over 23:00 → 07:00 local when the
  sandbox exposes local time, and otherwise over the longest gap-free stretch that actually lost
  charge, reported as `2.2 %/h over 8h 0m`. Time at 95%+ counts the samples at or above 95% in the
  newest segment, the app's current day. The top drainer is the busiest process the app recorded in
  that window.
- `$TOPFRAME_CONFIG_DIR` is set by the app only because the manifest asks for `data`, and the sandbox
  grants reads of that directory and nothing else about it.

## What it cannot show (and says so)

- **No battery** (a desktop Mac): the bar prints `Batt n/a` and a `No battery on this Mac` row.
- **No temperature sensor**: many Apple-silicon Macs expose no pack `Temperature` to a plugin, so the
  row reads `Battery temperature: not reported - this Mac exposes no pack sensor to a plugin` and the
  bar drops the degrees.
- **No recordings yet** (DVR off, or a fresh install): the drain and 95% rows read
  `history not available yet - Top Frame needs to have recorded some`, and the top-drainer row reads
  `not recorded`. Nothing is invented.
- **No adapter**: `Charger: no adapter` on battery; `Charger: not reported` when the Mac is on AC but
  the IO Registry exposes no wattage.
- **Wall clock**: the app's sandbox does not let a plugin read the local timezone, so `date` answers
  in UTC there. The plugin therefore derives every day from the app's own recorded day keys and
  never from a guessed clock; only the human-readable "overnight, 23:00–07:00" label needs local
  time, and without it the quiet-stretch wording is used instead.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 10 s, no network, read-only data access.
- `battery-plus.sh` — the entry script.
