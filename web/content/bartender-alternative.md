+++
title = "Free Bartender alternative for Mac: hide menu bar icons"
description = "Top Frame hides the menu bar icons you pick on macOS 27 and is free and open source. See what it does, what it does not, and how it differs from Bartender."
updated = 2026-12-25
template = "page.html"
[extra]
short = "Free Bartender alternative"
blurb = "Hide the menu bar icons you pick on macOS 27."
h1 = "A free Bartender alternative for your Mac menu bar"
llms_title = "Free Bartender alternative"
llms_blurb = "hide menu bar icons on macOS 27"
llms_order = 2
+++

People look for a Bartender alternative mostly to declutter a crowded menu bar without paying for a license. Top Frame can do that job, with one important limit up front: **hiding icons is experimental and works on macOS 27 only.** On macOS 12 to 26 Top Frame still runs, but it does not hide other apps' icons.

## How to hide menu bar icons with Top Frame

1. Install Top Frame and open **Settings, Hide icons**.
2. Switch hiding on.
3. Drag the apps you want out of the way into **Hidden** or **Always hidden**. Apps you do not touch stay visible.
4. Reveal hidden icons with the chevron, the hotkeys, hovering the menu bar, or a middle click. They can hide again after a delay or when you click elsewhere.

macOS 26 and later also ask you to allow each app's menu bar items under System Settings, Menu Bar. If an icon never shows up, that permission is the first thing to check.

## What you get

- Three sections per app: Visible, Hidden, Always hidden.
- The same three sections for macOS's own items: the clock, Control Center, Wi-Fi, Bluetooth, battery, sound, displays, keyboard and Screen Mirroring.
- Reveal by chevron (click toggles, double-click reveals everything), the hotkeys Option-Command-comma and Control-Option-Command-comma, hover with a delay, middle click, or an opt-in click on empty menu bar space.
- Option-Command-K: type a few letters, press Return, and that icon's real menu opens, hidden or not (5.1, needs the Accessibility permission).
- The hidden icons as a menu under the chevron, and real icons in the order you choose (5.1).
- Separators and app launchers.
- Actions in the Shortcuts app, a command line (`topframe hide`, `topframe reveal`) and `topframe://` links.
- Free, GPL-3.0, no account, no telemetry. The menu bar process can use as little as 12 MB of RAM at idle with a minimal layout and the dashboard closed.

## Honest differences from Bartender

| | Bartender | Top Frame |
|---|---|---|
| Price | Paid license | Free, open source |
| Icon hiding | Long-established, animated | Experimental, macOS 27 only, no animation styles of its own |
| Per-display behaviour | Not something Top Frame claims to match | Readings per display; a display can show every icon while the pointer is on it (5.1). No separate set of hidden icons per display |
| Beyond hiding | Focused on the menu bar | Also a system monitor, ping and DNS view, keep-awake and a charge limit |

If you need hiding that works on an older macOS today, a dedicated hiding app is the safer choice. If you are on macOS 27 and want hiding plus monitoring in one small app, Top Frame fits. The full feature tables are on the [comparison page](@/compare.md) and the limits are listed under [Limits](https://github.com/top-frame/top-frame#limits) in the README.
