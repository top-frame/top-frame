+++
title = "Free Amphetamine alternative: Caffeine and KeepingYouAwake"
description = "Keep a Mac awake without an app, or with KeepingYouAwake, Amphetamine or Top Frame. Compares caffeinate and both apps. Checked 22 December 2026."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Amphetamine alternative"
blurb = "Amphetamine, KeepingYouAwake, the built-in caffeinate command, and Top Frame's keep-awake timers."
h1 = "Free alternatives to Amphetamine and Caffeine for your Mac"
llms_title = "Free Amphetamine alternative: Caffeine and KeepingYouAwake"
llms_blurb = "Amphetamine, KeepingYouAwake, caffeinate and Top Frame compared for keeping a Mac awake"
llms_order = 23
+++

To keep a Mac awake without an app, use the `caffeinate` command that ships with macOS. For a menu bar switch, KeepingYouAwake is a free, MIT-licensed app that wraps `caffeinate`. Amphetamine is free too and sits in the Mac App Store. Top Frame adds timers, triggers and a closed-lid option to the same menu bar app as its monitors. The tools differ on closed laptops. `caffeinate` prevents sleep for a time you set and does not manage the lid. KeepingYouAwake prevents sleep on desktop Macs, and on a laptop only while its lid is open. Amphetamine's listing does not say how it handles a closed lid, so check its own documentation. Top Frame can keep a laptop awake with the lid closed, on battery, within the limits set in the app.

Facts about other apps come from their App Store pages and GitHub repositories. Checked 22 December 2026.

## The built-in command: caffeinate

`caffeinate` is a command-line tool that comes with macOS. The manual page on this Mac lists these options:

- `-d` prevents the display from sleeping.
- `-i` prevents the system from sleeping when idle.
- `-s` prevents the system from sleeping, on power.
- `-u` declares that the user is active.
- `-t` sets a timeout in seconds, for example `caffeinate -t 3600` for one hour.

Run `caffeinate -d -t 3600` in Terminal to keep the display on for an hour. The command stops at the timeout. It is the most direct way to keep a Mac awake for a fixed time, and it needs nothing installed.

Limits: it has no menu bar switch and no schedule. Its `-w` option keeps it awake while a process ID you give it is running.

## KeepingYouAwake

[KeepingYouAwake](https://github.com/newmarcel/KeepingYouAwake) is a small menu bar app that wraps `caffeinate`. Its README says:

- **License:** MIT.
- **Requirements:** macOS 10.13 and newer, for the current release line. The README lists older releases for older macOS.
- **Latest release:** 1.6.8, published 12 September 2025. The repository was last updated on 15 August 2026.
- **Limits:** it prevents sleep only on desktop Macs and on portable Macs with the lid open. The README says this is for macOS limits and thermal reasons, so a closed laptop is not kept awake.

The README also says the original Caffeine, by Lighthead Software, is no longer updated, and that KeepingYouAwake was written as a replacement. KeepingYouAwake's README says Caffeine has not been updated in a while, so this page does not treat it as a live option.

## Amphetamine

[Amphetamine](https://apps.apple.com/us/app/amphetamine/id937984704) is free in the Mac App Store, by William Gustafson. Its listing describes it as a keep-awake utility. Two things to check on the listing before you install:

- **macOS version.** The App Store page gives two minimum versions in different places, so read the requirements shown on the page you install from.
- **Latest version.** The version history on the listing shows 5.3.2 with a date in November 2023. Check the listing for a newer version.

Amphetamine is a fair choice if you want an App Store install and a menu bar app for keep-awake.

## Top Frame

Top Frame's keep awake is in the menu bar. You can start a session for a set time, until you stop it, or with a trigger. It also has a closed-lid option that works on battery and without an external display, with the heat and battery limits set in the app. The full steps are in [the keep-awake guide](@/keep-mac-awake.md) and [the closed-lid guide](@/keep-mac-awake-lid-closed.md).

Top Frame is free, GPL-3.0 and has no account or telemetry, and it needs macOS 12 or later.

## Which to choose

**Use `caffeinate`** when you want one fixed time from Terminal and no app at all.

**Use KeepingYouAwake** when you want a menu bar switch under MIT, and you use the Mac at a desk or with the lid open.

**Use Amphetamine** when you want a free keep-awake app from the Mac App Store.

**Use Top Frame** when you want keep-awake next to monitoring, ping and DNS, a charge limit, and closed-lid sessions with limits.

## Questions

**Does caffeinate keep the Mac awake with the lid closed?**
The manual lists sleep prevention options, but on a laptop with the lid closed, macOS sleeps the Mac unless the conditions in the lid guide are met. Read [the closed-lid guide](@/keep-mac-awake-lid-closed.md) before relying on it.

**Does KeepingYouAwake keep a laptop awake with the lid closed?**
No. Its README says it prevents sleep only on desktop Macs and on portable Macs with an open lid.

**Is Amphetamine the same as Caffeine?**
No. Caffeine is an older app by Lighthead Software. KeepingYouAwake's README says it has not been updated in a while.

**Which one uses the least resources?**
Not measured here. `caffeinate` is a command, not an app, so it uses no menu bar space at all.

## Related pages

- [Keep your Mac awake](@/keep-mac-awake.md)
- [Keep your Mac awake while an AI agent works](@/keep-mac-awake-ai-agents.md)
- [Keep a Mac awake with the lid closed](@/keep-mac-awake-lid-closed.md)
- [Top Frame compared with other apps](@/compare.md)
