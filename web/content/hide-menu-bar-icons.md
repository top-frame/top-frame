+++
title = "How to hide menu bar icons on a Mac (free)"
description = "Three ways to hide menu bar icons on a Mac: System Settings, Command-drag, or Top Frame, a free app that tucks them away on macOS 27 until you need them."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Hide icons"
short = "Hide menu bar icons"
blurb = "What macOS can do alone, and how to tuck icons away until you need them."
h1 = "How to hide menu bar icons on a Mac"
next = ["bartender-alternative", "menu-bar-system-monitor", "help"]
llms_title = "Hide menu bar icons on a Mac"
llms_blurb = "what macOS does alone, and hiding icons until you need them with Top Frame on macOS 27"
llms_order = 1
+++

You may not need an app. Start with what your Mac can do, and use one when you want icons out of sight but still a click away.

## Without an app

- **Move an icon:** hold <kbd>⌘</kbd> and drag it. Dragging some of macOS's own icons off the bar removes them.
- **Turn icons off:** in macOS 26 and later, **System Settings › Menu Bar** lists apps that may show an icon. Older versions have the section **Control Center** for macOS's own icons.
- **Ask the app:** many have a setting such as "Show in menu bar".

All of these remove the icon for good. You cannot look at it for a moment and have it disappear again.

## With Top Frame, on macOS 27

[Top Frame](@/_index.md) is free and open source. It hides the icons you choose and brings them back when you ask.

1. [Install it](@/help.md#install) and open **Settings › Hide icons**.
2. Switch hiding on.
3. Drag apps to **Hidden** or **Always hidden**. Apps you do not touch stay **Shown**.
4. Click the arrow in the menu bar to see the hidden icons. After 10 seconds they hide again. You can change that.

{{ <shot name="settings-hide" alt="Top Frame Settings, Hide icons" /> }}

### Ways to show hidden icons

| | |
| --- | --- |
| Click the arrow, or press <kbd>⌥⌘,</kbd> | Shows **Hidden** |
| Double-click the arrow, or press <kbd>⌃⌥⌘,</kbd> | Shows everything, also **Always hidden** |
| Middle click, or rest the pointer in the menu bar | Shows **Hidden**. Needs the Input Monitoring permission |
| Press <kbd>⌥⌘K</kbd> and type a name | Finds one app's icon |
| `topframe reveal` | From the Terminal or a script |

## Limits you should know

- **It needs macOS 27.** On macOS 12 to 26 Top Frame runs, but cannot hide other apps' icons.
- **It is experimental.** It uses an interface Apple does not document, so a macOS update can break it. Quitting Top Frame always brings every icon back.
- **It works per app.** Two icons of the same app go together.
- An app you just started can flash its icon for a moment.

On an older macOS, a dedicated app is the better choice: [Ice](https://github.com/jordanbaird/Ice) is free and needs macOS 14, and Bartender 7 supports macOS 26 and 27.

## An icon is missing and you did not hide it?

The menu bar is probably full. On a Mac with a notch, icons that do not fit are left out without a message. Quit an app you do not need, or hide some icons to make room.
