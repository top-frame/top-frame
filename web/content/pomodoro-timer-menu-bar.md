+++
title = "Pomodoro and focus timer in the Mac menu bar"
description = "Start a focus timer or a pomodoro from the Mac menu bar, a shortcut or the terminal, and watch it count down next to the clock. Free and open source."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Pomodoro and focus timer"
blurb = "A countdown and pomodoro rounds next to the clock."
h1 = "A pomodoro and focus timer in your Mac menu bar"
llms_title = "Pomodoro and focus timer"
llms_blurb = "menu bar countdown, rounds, CLI and URL"
llms_order = 12
+++

Top Frame has a free focus timer and pomodoro in the Mac menu bar. Start it from the menu, a shortcut or the terminal, and watch it count down next to the clock. A timer is one of those things you want one click away and never in a separate window. Top Frame has a focus timer and a pomodoro built into the same menu bar app that shows your stats, so there is nothing extra to install.

## Start a timer

- **From the dashboard**: Tools, Timer. Type minutes (`45`) or a clock time (`18:30`), and add five minutes or stop it at any point.
- **From a shortcut**: assign one to **Start or stop a 25 minute focus timer** under **Settings, Shortcuts**.
- **From the terminal**: `topframe timer 25`, and `topframe timer stop`.
- **From Shortcuts or a link**: `open "topframe://timer?minutes=25"`.

Add the **Timer** module under **Settings, Menu bar** to watch it count down as a ring next to the clock. When it ends you get a notification, with a sound you can switch off under **Settings, General, Timer** (it also plays at each pomodoro switch).

## Pomodoro rounds

Two presets sit under the timer: **25 / 5** (four rounds) and **50 / 10** (three rounds). Each focus round ends with a notification that starts the break, and each break ends with one that starts the next round, until the last round is done.

From the terminal, set your own: `topframe pomodoro 25 5 4` for 25 minutes of focus, 5 minutes of break and four rounds, and `topframe pomodoro off` to stop.

## Pair it with the rest

- **Quiet hours** under **Settings, Alerts** keep other notifications out of the way.
- **Take a break** under **Settings, Alerts** reminds you after 20 minutes to 2 hours at the Mac, and five minutes away resets it.
- **Keep awake** can hold the Mac awake for the same stretch: `topframe awake 25`.

Top Frame is free, GPL-3.0, has no account and no telemetry, and needs macOS 12 or later.
