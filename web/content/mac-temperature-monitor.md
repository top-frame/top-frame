+++
title = "Mac CPU temperature in the menu bar: free monitor"
description = "See your Mac's CPU, GPU and battery temperatures and fan speeds in the menu bar, and get a notification before it runs hot. Free and open source."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Temperature and fan monitor"
blurb = "CPU, GPU and battery temperatures, fan speeds and heat alerts."
h1 = "See your Mac's temperature in the menu bar"
llms_title = "Temperature and fan monitor"
llms_blurb = "CPU, GPU and battery temperatures, fan speeds, heat alerts"
llms_order = 10
+++

Top Frame shows your Mac's CPU, GPU and battery temperatures and fan speeds in the menu bar, for free, and can alert you when a temperature crosses a limit you set. A Mac that runs hot gets slower before it gets loud: macOS throttles the chip to cool it down. Top Frame puts the CPU temperature next to the clock, so you can see heat build up, and it can tell you when it crosses a line you set.

## What it reads

- **CPU temperature**, in the menu bar or on the dashboard's CPU card.
- **GPU temperature**, where the Mac exposes a GPU sensor.
- **Battery temperature**, on the Battery page.
- **Sensors**: every temperature the Mac reports, grouped, on one page.
- **Power and fans**: fan speeds, whole-Mac power, voltages, currents, and cluster and GPU clocks.

Top Frame reads fans; it does not control them. If you want to set fan curves, that is a different kind of app.

## Put it in the menu bar

Open **Settings, Menu bar** and add the **Temp** module. **Fan** and **Power** are modules too, so you can show fan speed or watts alongside it. Each module shows its number with a small gauge or graph, or the number alone if you switch graphs off.

## Get told before it gets hot

Under **Settings, Alerts**:

- **CPU temperature above**: a notification when the CPU passes your limit (40 to 120 °C, 95 °C by default once alerts are on).
- **Thermal throttling**: a notification when macOS itself starts slowing the Mac down to cool it.

Under **Settings, Alerts, Automatic modes**, **Thermal Cooldown** can switch on by itself at serious or critical thermal pressure. It is reversible and off until you enable it.

## In a bag

If you charge a phone from a closed Mac, **Power bank** mode can stop at a CPU temperature you choose, because a bag has no airflow.

## How it compares

iStat Menus and Stats show the same sensors and are the best-known options. Top Frame is free and open source and puts the temperature in the same small app as the rest of your monitoring, icon hiding and keep-awake. The full table is in the [feature comparison](@/compare.md).
