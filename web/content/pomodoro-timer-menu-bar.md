+++
title = "A focus and Pomodoro timer in the Mac menu bar (free)"
description = "Start a countdown or Pomodoro rounds from your Mac's menu bar, a shortcut, the Terminal or a link, and see the time left next to the clock. Free."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Keep awake and timers"
short = "Focus and Pomodoro timer"
blurb = "A countdown next to the clock, with or without rounds."
h1 = "A focus and Pomodoro timer in your menu bar"
next = ["keep-mac-awake", "cli", "hide-menu-bar-icons"]
llms_title = "Focus and Pomodoro timer"
llms_blurb = "countdown and rounds from the menu bar, a shortcut or the command line"
llms_order = 11
+++

[Top Frame](@/_index.md) is a free menu bar app with a timer built in.

## Start a timer

- **Dashboard:** **Timer** on the Overview starts 25 minutes. Under **Tools › Timer** you can type minutes, such as 45, or a time, such as 18:30.
- **Shortcut:** give *Start or stop a 25 minute focus timer* a key in **Settings › Shortcuts**.
- **Terminal:** `topframe timer 25`. `topframe timer pause`, `resume` and `stop` do what they say.
- **Shortcuts app or a link:** `topframe://timer?minutes=25`

To see the time left next to the clock, add **Timer** in **Settings › Menu bar**. At the end you get a notification with a sound. You can turn the sound off in **Settings › General**.

## Pomodoro rounds

Work, short break, repeat. Under the timer are two ready-made versions: **25 / 5**, four rounds, and **50 / 10**, three rounds. Each part starts the next one with a notification.

Your own rhythm, here 40 minutes of work, 8 minutes of break, three rounds:

```
topframe pomodoro 40 8 3
topframe pomodoro off
```

## Fewer interruptions

- **Quiet hours** in **Settings › Alerts** keep Top Frame's other notifications away.
- **Take a break** reminds you after 20 minutes to 2 hours at the Mac. Five minutes away start it anew.
