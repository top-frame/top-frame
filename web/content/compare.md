+++
title = "Top Frame compared with Bartender, Ice, iStat Menus, Stats and more"
description = "Where the free menu bar app Top Frame is enough, and where Bartender, Ice, iStat Menus, Stats, Amphetamine or AlDente is the better choice."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Command line and comparisons"
short = "Full comparison"
blurb = "Bartender, Ice, iStat Menus, Stats, Amphetamine and AlDente."
h1 = "How Top Frame compares"
next = ["bartender-alternative", "istat-menus-alternative", "keep-mac-awake"]
llms_title = "Top Frame vs Bartender, Ice, iStat Menus, Stats, Amphetamine and AlDente"
llms_blurb = "where Top Frame is enough and where the other app is better"
llms_order = 13
+++

Top Frame does the main jobs of several menu bar apps in one. Each of those apps goes deeper in its own
field. This page says where Top Frame is enough and where the other app is the better choice.

What is said about other apps comes from their own pages, read on 22 December 2026
([Bartender](https://www.macbartender.com/), [Ice](https://github.com/jordanbaird/Ice),
[iStat Menus](https://bjango.com/mac/istatmenus/), [Stats](https://github.com/exelban/stats),
[Amphetamine](https://apps.apple.com/us/app/amphetamine/id937984704),
[AlDente](https://apphousekitchen.com/aldente-overview/)). Something out of date?
[Tell us](https://github.com/top-frame/top-frame/issues).

| | Top Frame | Choose the other app if |
| --- | --- | --- |
| **Bartender** | Hides icons on macOS 27, free and open source | you have macOS 26 or older, or want a separate bar for hidden icons, triggers and menu bar styling |
| **Ice** | The same, plus monitoring and keep awake | you have macOS 14 to 26 |
| **iStat Menus** | The same readings, free | you want to control fans or set up very detailed menu bar graphs |
| **Stats** | Similar readings, plus ping, DNS, icons and keep awake | you only want readings, in one of its 37 languages |
| **Amphetamine** | Timers, triggers and closed lid | you want triggers for USB devices, drives, VPN or IP address |
| **AlDente** | macOS's own charge limit, 80 to 95% | you want any limit you like, discharging while plugged in, or have a macOS older than 26.4 |

Legend for the tables: **yes**, **partly**, **no**.

## Hiding icons

| | Top Frame |
| --- | --- |
| Shown, Hidden and Always hidden sections, by drag and drop | yes, one setting per app |
| Show with a click, a shortcut, hover, empty menu bar space or middle click | yes |
| Hide again after a delay or a click elsewhere | yes |
| Find a menu bar app by typing | yes, <kbd>⌥⌘K</kbd> |
| Icon spacing | partly: tight, compact, roomy or default |
| Different layouts per display | partly: readings per display in 5.0, hidden icons not yet ([#265](https://github.com/top-frame/top-frame/issues/265)) |
| macOS 26 and older | no |
| Two icons of the same app in different sections | no |
| Separate bar for hidden icons, menu bar colours and shapes | no |

## Readings

| | Top Frame |
| --- | --- |
| CPU with cores, load and clock speed; graphics; memory; disks; network | yes |
| Temperatures, voltages, power, fan speed | yes |
| Battery health, cycles, power, biggest users | yes |
| Per-app network use | yes |
| Graphs in the menu bar | yes: bars, line, ring, pie, gauge, number. Redrawn every 6 seconds at most |
| Weather | in 5.0 |
| Fan control | no. It needs a permanent root service that writes to the hardware |
| Remote dashboard, desktop widgets | no |

## Network

| | Top Frame |
| --- | --- |
| Ping several hosts, by ICMP, TCP port or web address | yes |
| Loss, jitter, quality grade, outage log | yes |
| DNS response time, one-click DNS servers, cache flush | yes |
| Sign-in page warning | yes |
| Speed test with delay under load | yes |

## Keep awake

| | Top Frame |
| --- | --- |
| For a time, until a clock time, or until stopped | yes |
| With the lid closed | yes. On battery or without an external display it needs the [power helper](https://github.com/top-frame/top-frame/blob/main/docs/SECURITY_ARCHITECTURE.md#the-power-helper) (your password once) |
| Automatic: apps, charger, battery level, CPU, display, Wi-Fi, Bluetooth device, download, call, audio, schedule | yes |
| Automatic: AI coding agents while they work | yes |
| Power bank mode with a battery and temperature limit | yes |

## Battery

| | Top Frame |
| --- | --- |
| Charge limit | partly: 80, 85, 90, 95 or 100%, on macOS 26.4 or later. macOS enforces it, so it also holds while the Mac sleeps |
| Charge to 100% once | yes |
| Full by a set time, hold at 80% while the battery is hot | yes |
| Discharge while plugged in, automatic calibration | no |

## What is different by design

- **Free and open source.** GPL-3.0, no paid version, no account, no telemetry.
- **Small.** No browser runs until you open the dashboard. [Measurements](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md).
- **Nothing runs as administrator** until you turn on a feature that needs it.
- **Hiding icons is experimental.** It uses a private macOS interface. [Limits](https://github.com/top-frame/top-frame#limits).

Dimble (icon hiding on macOS 27) and PingBar (network status) inspired Top Frame, together with Stats.
