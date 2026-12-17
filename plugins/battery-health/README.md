# Battery health

Menu-bar item showing the battery's health percentage and cycle count, with the charge level in
the dropdown. `render` is `both`, so the same rows also appear on the dashboard.

## Install

```console
$ topframe plugin install plugins/battery-health
$ topframe plugin enable battery-health
```

## What it reads

`/usr/sbin/ioreg -r -c AppleSmartBattery` only — a read-only IO Registry query, no root and no
network. Battery health is the top-level `MaxCapacity` macOS reports; if a Mac exposes capacities
instead (some Intel models), health is `FullChargeCapacity / DesignCapacity`.

## What it cannot show

- On a desktop Mac (no battery) it prints `Batt n/a` and a `No battery on this Mac` row.
- `Condition` (Normal / Service Recommended) is only in `system_profiler SPPowerDataType`, which the
  plugin sandbox only partly allows, so it is not shown.
- Battery temperature and time-remaining are not reported.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 5 s, no network, no data access.
- `battery-health.sh` — the entry script.
