# Charging a device

Shows on the dashboard when this Mac is charging a phone, tablet or other USB-C device: how much power the port is delivering, how full the device's battery is, and what that costs the Mac's own battery.

`render` is `dashboard`: Top Frame runs the script like any plugin and its rows appear on the dashboard's Overview (Plugins card and the plugin's detail page), not in the menu bar.

## Sample output

```text
Charging 9.0W · 70%
USB-C port 1: 9.0 W · 5.1 V · 1.75 A
Device battery: 70% · 99 of 140 mAh
Mac battery: 56% · on battery
Mac battery drain: 14.8 W · 29.6 %/h
Time left: 1h 43m
```

When no device is drawing power the first line reads `Nothing charging` and the rows say `No USB port is outputting power to a device` plus the Mac's own battery state. macOS only publishes `PowerOutDetails` while a port is outputting power; a Mac that reports no USB-PD state at all (no `FedDetails` either) gets `Charging not reported` instead of a guess.

## What it reads

`/usr/sbin/ioreg -r -c AppleSmartBattery -l -w0` — the same read-only IO Registry query the app itself uses, no root and no network. `permissions` is `{ "network": false }`.

- `PowerOutDetails` — one entry per USB-C port: `FilteredPower` (milliwatts out, falling back to `Watts`), `AdapterVoltage` (millivolts), `Current` (milliamps) and `PortIndex`. A port counts as charging when it outputs power or current.
- `FedDetails` — what a connected device reports over USB Power Delivery: `FedStateOfCharge` (percent), `FedRemainingCapacity` and `FedDesignCapacity` (mAh). The first entry with a capacity or charge is the attached device; devices that report nothing get `Device battery: not reported by the device`.
- Top-level battery keys: `CurrentCapacity` / `MaxCapacity` (charge), `ExternalConnected`, `IsCharging`, `FullyCharged`, `Voltage` (millivolts), `Amperage` (signed 64-bit, printed unsigned: a huge value is a negative current, meaning the battery is discharging), `TimeRemaining` / `AvgTimeToEmpty` (minutes) and `BatteryData.FullChargeCapacity` (mAh).
- **Mac battery drain** is measured discharge power: battery current × voltage. The `%/h` rate is that current over `FullChargeCapacity`. Both appear only while the Mac is actually on battery; plugged in, the row says `charging` (with `Full in:` when macOS gives a time) or `plugged in, full`.

## What it cannot show (and says so)

- **Device name and model**: macOS exposes no USB product name to a sandboxed plugin without extra permissions, so it is the device's battery and the port that are named.
- **A device that reports no battery**: some accessories draw power without reporting a charge level; the port row and total watts still show, the device row says not reported.
- **A Mac that reports no USB-PD state** (no `PowerOutDetails`, `FedDetails` or `PortControllerInfo`): the plugin says `Charging not reported`; it never claims nothing is charging when it cannot know. macOS only publishes `PowerOutDetails` while a port is outputting power, so with `FedDetails` present an absent `PowerOutDetails` means nothing is charging.
