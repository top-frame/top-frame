+++
title = "Keep your Mac awake: free app with timers and triggers"
description = "Keep a Mac awake for a set time, until a clock time or while an app runs, even with the lid closed. Free and open source, an Amphetamine-style option."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Keep your Mac awake"
blurb = "Timers, triggers, AI agents and closed-lid sessions."
h1 = "Keep your Mac awake with a free menu bar app"
llms_title = "Keep your Mac awake"
llms_blurb = "timers, triggers, AI agents, lid closed"
llms_order = 5
+++

To keep a Mac awake, Top Frame's keep awake holds it for a set time, until a clock time, or while an app runs, and it is free and open source. Macs sleep to save power, which is a problem during a long download, a build or a presentation. macOS ships a `caffeinate` command, and many people use an app such as Amphetamine. Top Frame does the same job from the menu bar app that already shows your stats.

## Start a session

- From the dashboard or the menu bar menu, choose a length up to 24 hours, type a clock time such as `18:30`, or leave it open-ended.
- From the command line: `topframe awake 30` for 30 minutes, `topframe awake off` to stop.
- From a link or a Shortcut: `topframe://awake?minutes=30`.
- Optionally let the display sleep while the Mac stays awake.

## Let it decide for you

Triggers keep the Mac awake automatically: while on the power adapter, above a battery level, while the CPU is busy, while chosen apps run, on chosen Wi-Fi networks, with an external display, during a download, on a call, while audio plays, or on a weekly schedule.

It can also watch **AI coding agents**. It stays awake while Claude Code, Codex, Cursor Agent, Aider, OpenCode, Gemini CLI, Kilo Code, Goose, Amp, Crush or Qwen Code is working, then lets the Mac sleep when the agent is done and sends a notification.

## Lid closed and power bank mode

Keeping a Mac awake with the lid closed goes through the power helper, which asks for your password once, not per session. [How it works, with and without a display](@/keep-mac-awake-lid-closed.md). **Power bank mode** is for charging a phone from a Mac in a bag: it keeps the ports powered, sleeps the screen, turns on Low Power Mode, and stops at a battery floor or a CPU-temperature limit. Treat any closed-lid use with care for heat, and use the temperature limit.

## Compared with Amphetamine

The project's [comparison table](@/compare.md) lists timed and open-ended sessions, triggers, closed-lid use, power bank mode, display-only sleep and session notifications as covered. Amphetamine is a dedicated, long-established app that does only this; Top Frame is the better fit if you also want a system monitor, network view or a battery charge limit (80 to 95 percent, using macOS's native limit on macOS 26.4 and later) in the same app.

Top Frame is free, GPL-3.0, has no account and no telemetry, and needs macOS 12 or later.

See also: [free Amphetamine, KeepingYouAwake and caffeinate alternatives](@/amphetamine-alternative.md).
