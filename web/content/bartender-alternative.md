+++
title = "Free Bartender alternative for Mac: what you get, what you miss"
description = "Top Frame is a free, open-source way to hide menu bar icons on macOS 27. An honest comparison with Bartender 7, and what to use on older macOS versions."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Command line and comparisons"
short = "A free Bartender alternative"
blurb = "What Top Frame does, what only Bartender does, and what to use before macOS 27."
h1 = "A free Bartender alternative"
next = ["hide-menu-bar-icons", "compare", "istat-menus-alternative"]
llms_title = "Free Bartender alternative"
llms_blurb = "honest comparison with Bartender 7, and what to use before macOS 27"
llms_order = 14
+++

**The short answer.** On macOS 27, Top Frame hides the icons you choose and is free. If you have macOS 26, or you want a separate bar for hidden icons, triggers or styling, Bartender does more. On macOS 14 to 26, look at the free [Ice](https://github.com/jordanbaird/Ice) first.

| | Top Frame | Bartender 7 |
| --- | --- | --- |
| Price | Free, open source | Paid, with a trial |
| macOS | 27 for hiding. The rest from 12 | 26 and 27 |
| Hide icons you choose | Yes, per app | Yes |
| Show by click, shortcut or hover | Yes | Yes |
| Find an icon by typing | Yes | Yes |
| Separate bar for hidden icons | No | Yes |
| Show an icon when something happens | No | Yes |
| Colours and shapes for the menu bar | No | Yes |
| CPU, memory, battery, ping | Yes | Not its job |
| Keep the Mac awake, charge limit | Yes | Not its job |

What is said about Bartender comes from [its website](https://www.macbartender.com/), read on 22 December 2026.

## What to expect from Top Frame

Hiding is marked **experimental**, and that is meant seriously. It uses an interface in macOS 27 that Apple does not document. It works per app, a newly started app can flash its icon, and a macOS update can break it. Quitting Top Frame always brings every icon back, so trying it is safe.

[How to set it up](@/hide-menu-bar-icons.md)

## Why people pick it

- It replaces more than one app: readings, network checks, keep awake and a charge limit are in it too.
- No account, no telemetry, and the [source code](https://github.com/top-frame/top-frame) is public.
- It can be scripted: `topframe hide`, `topframe reveal`, and links for Shortcuts.
