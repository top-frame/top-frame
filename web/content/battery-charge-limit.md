+++
title = "Mac battery charge limit: free menu bar app, an AlDente-style option"
description = "Stop your MacBook charging at 80, 85, 90 or 95 percent with Top Frame, a free open-source menu bar app. Uses macOS's own limit on macOS 26.4 and later."
updated = 2026-12-15
template = "page.html"
[extra]
short = "Mac battery charge limit"
blurb = "Hold the charge at 80 to 95 percent on macOS 26.4 and later."
h1 = "Set a battery charge limit on your Mac for free"
llms_title = "Mac battery charge limit"
llms_blurb = "80 to 95 percent, macOS 26.4+"
llms_order = 4
+++

A MacBook that sits on the charger all day spends hours at 100 percent, which wears the battery faster. A charge limit stops charging at a lower level and runs the Mac from the adapter instead. Top Frame has one built in, in the same small menu bar app that monitors your Mac.

**Requirement up front:** the charge limit needs a Mac laptop on **macOS 26.4 or later**. It uses macOS's own charge limit, so it holds while the Mac sleeps and asks for no password. On older macOS versions Top Frame still runs, without this feature.

## How to set it

- In the dashboard, pick **80, 85, 90 or 95 percent**.
- From the command line: `topframe charge 80`, `topframe charge off` to remove the limit.
- Before a trip: `topframe charge full` charges to 100 percent once, then the limit applies again.

Web links cannot change the charge limit, so a page you visit cannot change it behind your back. Use the menu or the command line.

## What else you see

- Battery health, cycle count and battery temperature.
- An estimate of the charge cycles avoided by running from the adapter.
- An honest battery-wear band instead of a single number that jumps around.

## Compared with AlDente

| | AlDente | Top Frame |
|---|---|---|
| Charge limit | Yes | 80 to 95 percent, macOS 26.4+ |
| Charge to 100 percent once | Yes | `topframe charge full` |
| Health, cycles, temperature | Yes | Yes, plus cycles avoided |
| Active discharge, heat protection | Yes | No active discharge; power bank mode stops at a CPU-temperature limit |
| Beyond the battery | Focused on charging | Also a system monitor, menu bar icon hiding, ping and DNS view and keep-awake |

AlDente is a dedicated, mature charging app and covers older macOS versions. Top Frame fits if you are on macOS 26.4 or later and want the charge limit in the same app as your system monitor. Feature tables are in the [comparison document](https://github.com/top-frame/top-frame/blob/main/docs/COMPARISON.md).

Top Frame is free, GPL-3.0, has no account and no telemetry, and needs macOS 12 or later.
