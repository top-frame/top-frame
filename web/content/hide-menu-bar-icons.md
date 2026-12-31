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
2. Leave **Hide menu bar icons** on. It's enabled on new installs, with every icon visible to start.
3. Filter the list by app name and drag icons to **Hidden** or **Always hidden**. You can switch off **Menu bar preview** for more room.
4. Click the chevron in the menu bar to see the hidden icons. After 10 seconds they hide again. You can change that.

### Ways to show hidden icons

| Do this | Result |
| --- | --- |
| Click the chevron, or press <kbd>⌥⌘,</kbd> | Shows **Hidden** |
| Double-click the chevron, or press <kbd>⌃⌥⌘,</kbd> | Shows everything, also **Always hidden** |
| Set **Chevron click** to **Shows them in a bar below**, then click the chevron | A small bar under the chevron lists the hidden icons; a click opens that icon's menu and the menu bar stays as it is. A shortcut of your own can open the same bar. Needs the Accessibility permission |
| Middle click, or rest the pointer in the menu bar | Shows **Hidden**. Needs the Input Monitoring permission |
| Press <kbd>⌥⌘K</kbd>, type a few letters, press Return | Opens that icon's menu, hidden or not. Needs the Accessibility permission; without it, the icon comes back for a few seconds |
| Wait until it matters | Battery can come back when it runs low, Wi-Fi when it drops, any other icon on conditions you pick |
| `topframe reveal` | From the Terminal or a script |

### Let an icon come back on your conditions

Settings › Hide icons › **Your own conditions**: choose an icon, then say when it should show. All conditions of an icon have to be true, and it hides again a few seconds after they end.

- The VPN app, while you are on any other Wi-Fi than the one at home.
- The microphone's app, while the camera or microphone is in use.
- The battery, below 30% and not on the charger.

You can use the power source, the battery level, a Wi-Fi network, a VPN, an external display, the camera or microphone, a running app, the app in front, full screen, and days and hours. The name of a Wi-Fi network needs Location Services; macOS asks once.

### Switch the whole layout

Under **Folders & layouts**, save the menu bar as it is now under a name, such as Work or Travel. Then press **Use**, or add a rule under **Switch by itself** with the same conditions. The first rule that fits wins. When none fits, your own settings are back. From a script: `topframe snapshot use Work`, and `topframe snapshot use auto` to let the rules choose again.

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
