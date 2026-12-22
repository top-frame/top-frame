+++
title = "Keep your Mac awake: timers, triggers and the caffeinate command"
description = "Stop your Mac from sleeping for an hour, until a clock time, or while an app, a download or a call runs. Free, with Top Frame or with Apple's caffeinate."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Keep awake and timers"
short = "Keep your Mac awake"
blurb = "For a time, until a clock time, or while something runs."
h1 = "Keep your Mac awake"
next = ["keep-mac-awake-lid-closed", "keep-mac-awake-ai-agents", "pomodoro-timer-menu-bar"]
llms_title = "Keep your Mac awake"
llms_blurb = "timers, triggers and caffeinate"
llms_order = 7
+++

## Once, without an app

Apple's own command keeps the Mac awake for an hour:

```
caffeinate -dt 3600
```

`-d` keeps the display on too. Close the Terminal window to stop. For more than that, a menu bar app is easier.

## With Top Frame

[Top Frame](@/_index.md) is a free menu bar app. Click a reading, then **Keep awake**, and choose a length up to 24 hours, a clock time such as 18:30, or until you stop it. <kbd>⌥⌘A</kbd> starts and stops it from anywhere.

{{ <shot name="settings-awake" alt="Top Frame Settings, Keep awake" /> }}

You choose whether the display stays on, what happens at the end (nothing, display off, or sleep), and at which battery level and temperature it stops.

## Automatically

Under **Settings › Keep awake**, a session can start by itself and end when the reason is gone:

- a chosen app runs, or an app fills the screen
- a download or upload is running
- a call is on, or sound plays
- an [AI coding agent](@/keep-mac-awake-ai-agents.md) is working
- power is connected, the battery is above a level, or the processor is busy
- an external display, a chosen Wi-Fi network or a Bluetooth device is connected
- on weekdays and hours you set

## With the lid closed

Works too, also on battery. It needs your password once. [How it works, and what to watch out for](@/keep-mac-awake-lid-closed.md)

## From a script or a Shortcut

```
topframe awake 30
topframe awake off
```

The link `topframe://awake?minutes=30` does the same.

## Top Frame or Amphetamine?

[Amphetamine](https://apps.apple.com/us/app/amphetamine/id937984704) is free, too, and has more triggers, for example for USB devices, drives and VPN. Take it if keeping the Mac awake is all you need. Top Frame fits if you also want readings, network checks or a charge limit in the same app.
