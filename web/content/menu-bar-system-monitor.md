+++
title = "Show CPU, memory and network in the Mac menu bar (free)"
description = "How to see CPU, memory, network speed, ping and temperature in your Mac's menu bar with Top Frame, a free open-source app, and find out what slows it down."
updated = 2026-12-22
template = "page.html"
[extra]
short = "CPU, memory and network in the menu bar"
blurb = "Choose readings, read them right, find what slows the Mac down."
h1 = "See CPU, memory and network in your Mac's menu bar"
llms_title = "CPU, memory and network in the Mac menu bar"
llms_blurb = "choose readings, understand them, and find what slows the Mac down"
llms_order = 4
+++

Top Frame shows CPU, memory, network speed, ping and temperature in the Mac menu bar, for free and as open source. macOS has no menu bar readings for CPU or memory; Activity Monitor is a window you open. Top Frame works on macOS 12 and later.

## Set it up

1. [Install Top Frame](@/help.md#install) and start it. CPU, memory and ping appear in the menu bar.
2. Open **Settings › Menu bar** and choose what you want to see: processor, graphics, memory, disk, network, battery, temperature, fans, power, Wi-Fi, VPN, clocks and more.
3. Choose how each one looks: a number, bars, a line, a ring or a pie. **Numbers only** switches all graphs off.

## What the numbers mean

- **CPU** is the load of all cores together. High for a moment is normal. High for minutes means one app is busy.
- **Memory** near 80% is fine: macOS uses free memory on purpose. Look at memory *pressure* and *swap* in the dashboard. If both grow, you have too much open.
- **Network** shows what goes down and up right now. A full line makes video calls stutter.
- **Ping** is how long an answer from the internet takes. Below 50 ms feels instant.

## Find what slows your Mac down

Open the dashboard and choose **Processes**. It lists the apps that use the most processor time, memory, disk, network and energy.

To be told without looking, open **Settings › Alerts** and set a limit, such as CPU above 90% for a minute. Alerts are off until you turn them on.

## What it costs

A monitor should not be the thing that slows your Mac down. Top Frame's menu bar part is a small native program. The dashboard is a separate one that ends when you close it. The [measurements](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md) list memory and processor time, and the Mac they were taken on.

See also: [a free Stats alternative](@/stats-alternative.md), with the license and macOS versions of each.
