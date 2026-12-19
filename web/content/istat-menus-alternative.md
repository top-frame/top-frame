+++
title = "Free iStat Menus and Stats alternative for Mac"
description = "Top Frame shows CPU, GPU, memory, disk, network, battery and temperatures in the menu bar for free. A feature-by-feature look next to iStat Menus and Stats."
updated = 2026-12-15
template = "page.html"
[extra]
short = "Free iStat Menus alternative"
blurb = "CPU, GPU, memory, battery and temperatures in the menu bar."
h1 = "A free iStat Menus and Stats alternative"
llms_title = "Free iStat Menus and Stats alternative"
llms_blurb = "system monitor in the menu bar"
llms_order = 2
+++

If you want CPU, memory and temperatures in the menu bar without a licence, the usual choices are the paid iStat Menus and the free open-source Stats. Top Frame covers the same core ground and adds a few things from other apps, so you can drop one or two menu bar utilities.

## What the monitor shows

- **CPU:** total with user, system and idle split, per-core usage grouped into efficiency and performance cores, load average, uptime, temperature, frequency per cluster, and top processes.
- **GPU:** utilization and clock, plus temperature where the Mac exposes a GPU sensor.
- **Memory:** breakdown, swap, pressure and top processes.
- **Disk:** usage, read and write speed, SMART health and top disk processes.
- **Network:** speed, totals, Wi-Fi, public IP and top processes.
- **Battery:** level, time left, draw, charger wattage, maximum capacity, cycles and temperature.
- **Sensors and power:** grouped temperatures, fans, voltages, currents and whole-Mac power, with menu bar modules for power and fans.
- Widgets: bars, line, gauge, ring, pie and text, all monochrome, with threshold notifications and history graphs.

## Where it differs on purpose

| | iStat Menus | Stats | Top Frame |
|---|---|---|---|
| Price | Paid | Free, open source | Free, GPL-3.0 |
| Weather, news and similar extras | Included | Not the focus | Left out: Mac telemetry only |
| Fan control | Available | Not maintained | Not implemented, it would need a root helper |
| Remote dashboard, desktop widgets | Varies by app | Not covered | None by design: no account, no server |
| Also in the app | System monitoring | System monitoring | Ping and DNS, keep-awake, charge limit, icon hiding on macOS 27 |

Top Frame is built to stay light. The menu bar process has no web view, the dashboard is a separate process that exits when closed, and the project measured about 19 to 22 MB at idle. Method and caveats are in [RAM.md](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md). Monitoring works on macOS 12 and later, on Apple Silicon and Intel.

If you rely on iStat Menus extras such as weather, or need fan control, Top Frame is not a replacement for those parts. For plain system telemetry in the menu bar, it is a free option that also gives you a network view with latency, packet loss and DNS resolver timing. See the [detailed iStat Menus and Stats tables](https://github.com/top-frame/top-frame/blob/main/docs/COMPARISON.md).
