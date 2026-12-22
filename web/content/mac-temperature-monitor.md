+++
title = "See your Mac's CPU temperature in the menu bar (free)"
description = "Show CPU temperature and fan speed in the Mac menu bar, understand which values are normal, and get an alert before macOS slows your Mac down."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Watch your Mac"
short = "Temperature and fans"
blurb = "CPU temperature and fan speed, what is normal, and an alert."
h1 = "See your Mac's temperature in the menu bar"
next = ["menu-bar-system-monitor", "istat-menus-alternative", "keep-mac-awake-lid-closed"]
llms_title = "Mac temperature and fan monitor"
llms_blurb = "CPU temperature and fan speed in the menu bar, heat alerts"
llms_order = 4
+++

When a Mac gets too hot, macOS slows it down. The temperature tells you before you notice.

## Show it

1. [Install Top Frame](@/help.md#install), a free menu bar app.
2. In **Settings › Menu bar**, add **Temperature**. You can add **Fans** and **Power** too.
3. Click it for the dashboard, which also shows the graphics and battery temperature and every other sensor your Mac reports.

## What is normal?

It depends on the Mac and the work. A chip at 40 to 60 °C is relaxed. 80 to 100 °C is common under heavy load, and macOS protects the chip by itself. What matters is whether macOS is slowing the Mac down. Top Frame shows that as well.

## Get an alert

In **Settings › Alerts**, switch on alerts and choose **CPU is hot** (above 95 °C to begin with). **Slowed down by heat** tells you when macOS starts to slow the Mac down.

**Cooldown** is a mode that measures less and pauses keep awake. It can switch on by itself when the Mac is hot, if you allow it in **Settings › Automation**.

## It is hot. What helps?

- Look at **Processes** in the dashboard and quit what is busy for no reason.
- Keep the vents free. A bed or a bag holds the heat.
- Do not work a closed Mac hard. [More about closed lids](@/keep-mac-awake-lid-closed.md)

Top Frame reads fan speeds and does not change them. Apps that control fans, such as iStat Menus, need full rights over your Mac all the time.
