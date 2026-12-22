+++
title = "Set a battery charge limit on a Mac (80%), free"
description = "Stop your MacBook from charging at 80, 85, 90 or 95 percent with macOS 26.4 or later, charge to full once, and have it full by a set time."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Keep awake and timers"
short = "Battery charge limit"
blurb = "Stop at 80 to 95 percent, and still be full when you leave."
h1 = "Set a battery charge limit on your Mac"
next = ["keep-mac-awake-lid-closed", "menu-bar-system-monitor", "compare"]
llms_title = "Mac battery charge limit"
llms_blurb = "80 to 95 percent on macOS 26.4 or later, full by a time"
llms_order = 10
+++

A battery that sits at 100% all day wears faster. If your MacBook is usually plugged in, let it stop earlier.

**You need** a Mac laptop with **macOS 26.4 or later**. The limit is part of macOS. Top Frame sets it from the menu bar or the command line and adds a few things around it. Because macOS enforces it, it also holds while the Mac sleeps.

## Set the limit

- **In Top Frame:** choose 80, 85, 90, 95 or 100% in the dashboard under **Tools**, or in **Settings › Battery**.
- **In the Terminal:** `topframe charge 80`. `topframe charge off` removes the limit.
- **Before a trip:** `topframe charge full` charges to 100% once. Then the limit applies again.

{{ <shot name="settings-battery" alt="Top Frame Settings, Battery: charge, health and charging" /> }}

## Full when you leave

With **Full by a set time**, the Mac waits at the limit and starts charging about 90 minutes before the time you set. (5.0)

**Hold at 80% while the battery is hot** pauses charging above 35 °C, for example under load on a charger. (5.0)

## What Top Frame cannot do

- Set less than 80%. macOS does not offer it.
- Use up the battery while the Mac is plugged in.
- Set a limit on a macOS older than 26.4.

[AlDente](https://apphousekitchen.com/aldente-overview/) lets you choose any limit and can discharge while plugged in. Its paid version adds heat protection and calibration.

## Is it worth it?

It depends on your day. If the Mac is on a desk with power, a limit costs you nothing. If you need every hour of battery, charge to 100% and use it. **Settings › Battery** shows health and charge cycles over time, so you can see how yours is doing.

A web page cannot change the limit: links to Top Frame are not allowed to.
