+++
title = "How to hide menu bar icons on a Mac (free)"
description = "Three ways to hide menu bar icons on a Mac: System Settings, Command-drag, or Top Frame, a free app that tucks them away on macOS 27 until you need them."
updated = 2026-12-25
template = "page.html"
[extra]
short = "Hide menu bar icons"
blurb = "What macOS can do alone, and how to tuck icons away until you need them."
h1 = "How to hide menu bar icons on a Mac"
llms_title = "Hide menu bar icons on a Mac"
llms_blurb = "what macOS does alone, and hiding icons until you need them with Top Frame on macOS 27"
llms_order = 1
+++

To hide menu bar icons on a Mac, first remove the ones you do not use with Command-drag, or switch off some system items in System Settings. Top Frame can tuck other icons away on macOS 27, where the feature is experimental. You may not need an app: start with what your Mac can do, and use one when you want icons out of sight but still a click away.

## Without an app

- **Move an icon:** hold <kbd>⌘</kbd> and drag it. Dragging some of macOS's own icons off the bar removes them.
- **Turn icons off:** in macOS 26 and later, **System Settings › Menu Bar** lists apps that may show an icon. Older versions have the section **Control Center** for macOS's own icons.
- **Ask the app:** many have a setting such as "Show in menu bar".

All of these remove the icon for good. You cannot look at it for a moment and have it disappear again.

## With Top Frame, on macOS 27

[Top Frame](../) is free and open source. It hides the icons you choose and brings them back when you ask.

1. [Install it](@/help.md#install) and open **Settings › Hide icons**.
2. Switch hiding on.
3. Drag apps to **Hidden** or **Always hidden**. Apps you do not touch stay **Visible**.
4. Click the chevron in the menu bar to see the hidden icons. After 10 seconds they hide again. You can change that.

### Ways to show hidden icons

| Do this | Result |
| --- | --- |
| Click the chevron, or press <kbd>⌥⌘,</kbd> | Shows **Hidden** |
| Double-click the chevron, or press <kbd>⌃⌥⌘,</kbd> | Shows everything, also **Always hidden** |
| Middle click, or rest the pointer in the menu bar | Shows **Hidden**. Needs the Input Monitoring permission |
| Press <kbd>⌥⌘K</kbd>, type a few letters, press Return | Opens that icon's menu, hidden or not. Needs the Accessibility permission; without it, the icon comes back for a few seconds |
| Wait until it matters | Battery can come back when it runs low, Wi-Fi when it drops |
| `topframe reveal` | From the Terminal or a script |

## Limits you should know

- **It needs macOS 27.** On macOS 12 to 26 Top Frame runs, but cannot hide other apps' icons.
- **It is experimental.** It uses interfaces Apple does not document, so a macOS update can break it. Quitting Top Frame always brings every icon back.
- **It works per app.** Two icons of the same app go together.
- **It needs one click from you.** macOS keeps the switches for single icons to itself. Top Frame opens a window for that the first time: click **Allow**, and an app you hide goes alone.
- **Hiding one of macOS's own items, such as the clock, can take others along.** macOS then also hides Focus, AirDrop and the icons of apps that run from outside the Applications folder. Settings names those apps. Top Frame itself has to be in the Applications folder too.
- An app you just started can flash its icon for a moment.

On an older macOS, a dedicated app is the better choice: [Ice](https://github.com/jordanbaird/Ice) is free and needs macOS 14, and Bartender 7 supports macOS 26 and 27.

## An icon is missing and you did not hide it?

The menu bar is probably full. On a Mac with a notch, icons that do not fit are left out without a message. Quit an app you do not need, or hide some icons to make room.

See also: [icons hidden by the MacBook notch](@/menu-bar-icons-hidden-behind-notch.md), [a free Ice alternative](@/ice-alternative.md) and [a free Hidden Bar alternative](@/hidden-bar-alternative.md).
