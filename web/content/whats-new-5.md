+++
title = "What's new in Top Frame 5.0"
description = "Top Frame 5.0 for Mac: a simpler dashboard, weather and meetings in the menu bar, rules, webhooks, 34 plugins, smarter charging and less memory."
updated = 2026-12-22
template = "page.html"
[extra]
short = "What's new in 5.0"
blurb = "The simpler dashboard, new readings, rules, plugins and charging."
h1 = "What's new in Top Frame 5.0"
film = "The launch film, 5.0. It was made before the last betas: the dashboard looks different now, and Modes replaced the energy profiles it shows."
llms_title = "What's new in Top Frame 5.0"
llms_blurb = "simpler dashboard, new menu bar readings, rules, webhooks, plugins, charging, less memory"
llms_order = 17
+++

Top Frame 5.0 is the biggest update so far. The number 4 was skipped. Everything new is off until you turn it on, and your settings from 2.9 are kept.

[The showcase](@/5.md), with a demo you can click · [Every change](https://github.com/top-frame/top-frame/blob/main/CHANGELOG.md)

## A dashboard you can read at a glance

First what needs your attention, then four switches, then one grid of readings. Click a tile to see more in place. There are no separate simple and detailed views any more.

{{ <shot name="overview" alt="The 5.0 dashboard: what needs attention, four switches and a grid of readings" /> }}

## More in the menu bar

- **Weather and air quality** for a place you choose. No key needed.
- **Your next meeting**, open **reminders** and the current **Focus**.
- **Time Machine**, **Bluetooth batteries**, the **audio output**, **VPN** and Wi-Fi details.
- **Countdowns** to a date, **clipboard history** and a **scratchpad**.
- Different readings on each display.

## It acts for you

- **Rules:** when the CPU stays above 90% for five minutes, on battery, at the office Wi-Fi: notify, run a Shortcut, change the charge limit or switch DNS.
- **Webhooks:** send alerts to your own address.
- **34 plugins** in Settings: Docker, GitHub, Pi-hole, stocks, daylight and more. Each runs in a sandbox and says what it may use. [About plugins](https://github.com/top-frame/top-frame/blob/main/docs/PLUGINS.md)

## Battery

- **Full by a set time:** wait at the limit, then charge so that the battery is full when you leave.
- **Hold at 80% while the battery is hot.**
- What charged it, what drained it overnight, and how its health develops.

## Lighter

5.0 uses macOS's space-saving memory layout. On our test Mac the menu bar part took 13 MB after 12 hours of normal use. [How we measured](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md)
