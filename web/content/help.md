+++
title = "Install Top Frame, first steps and help"
description = "Install Top Frame on a Mac, open it when macOS says it is damaged or blocked, what each permission is for, and what to do when nothing shows in the menu bar."
updated = 2026-12-25
template = "page.html"
[extra]
kind = "help"
short = "Install and help"
blurb = "Installing, the first start, permissions, and what to do when something is missing."
h1 = "Install, first steps and help"
llms_title = "Install Top Frame, first steps and help"
llms_blurb = "installing, the unsigned-app warning, permissions, troubleshooting, uninstalling"
llms_order = 0
+++

## Install {#install}

**With [Homebrew](https://brew.sh).** macOS shows no warning this way:

```
brew tap top-frame/top-frame https://github.com/top-frame/top-frame
brew install --cask top-frame/top-frame/top-frame
```

**By hand.** [Download the .dmg](../#download), open it and drag Top Frame to Applications. Then read the next section, because macOS will block the first start.

## macOS says it is damaged or cannot be opened {#blocked}

If macOS says Top Frame is damaged or blocked, the file is fine: Top Frame is ad-hoc signed and not notarized by Apple, so macOS blocks it until you allow it. macOS says this about apps that Apple has not checked in advance, which needs a paid developer account the project does not have.

Run this once in the Terminal, then open Top Frame again:

```
xattr -dr com.apple.quarantine "/Applications/Top Frame.app"
```

It removes the "downloaded from the internet" mark from this one app. It does not change your security settings.

To check first that you have the original file, compare its checksum with `SHA256SUMS.txt` on the [release page](https://github.com/top-frame/top-frame/releases/latest):

```
shasum -a 256 ~/Downloads/Top-Frame-*.dmg
```

## First steps

1. Three readings appear in the menu bar: CPU, memory and ping. **Click one** for the dashboard. **Right-click** it for the menu.
2. **Settings › Menu bar:** choose other readings.
3. **Settings › Hide icons** (macOS 27): switch it on and sort your apps. [How that works](@/hide-menu-bar-icons.md)
4. **Settings › General:** start Top Frame at login.

## Nothing shows in the menu bar {#nothing}

- **macOS 26 and later:** open **System Settings › Menu Bar** and allow Top Frame.
- **The menu bar is full.** macOS leaves out what does not fit, most often on a Mac with a notch. Open Top Frame again from Applications to get the dashboard, then choose fewer readings.

## Hidden icons do not come back {#icons}

Press <kbd>⌃⌥⌘,</kbd>, or quit Top Frame. Both bring every icon back. If only hover or middle click does nothing, allow **Input Monitoring** in System Settings › Privacy & Security.

## The Mac does not sleep {#sleep}

Look at **Keep awake** in the menu: a session may be running, or something set to start one, such as an app or a call. Quitting Top Frame always restores normal sleep.

## Permissions {#permissions}

None of these is needed to start. macOS asks when you turn on the feature.

| Permission | For |
| --- | --- |
| Menu Bar (macOS 26 and later) | Showing anything in the menu bar |
| Input Monitoring | Showing icons on hover and middle click, hiding them when you click elsewhere |
| Accessibility (5.1) | Opening an icon's menu, putting icons in order, opening Notification Center |
| Location Services | The name of your Wi-Fi network. macOS ties the two together; Top Frame never reads where you are |
| Calendars, Reminders (5.0) | The next meeting and open reminders. Read only |
| Menu bar switches (5.0.6) | Hiding only the icons you pick. One click on Allow in the window Top Frame opens |
| Full Disk Access (5.0) | The Focus reading. Optional |
| Your password | Installing the helper for a closed lid, shutting down and Low Power Mode, once. Changing DNS servers, each time |

## The Mac app updates itself. How do I stop that? {#updates}

Settings › General has the switch. With it off, use `brew upgrade --cask top-frame` or download a new copy.

## Remove Top Frame {#remove}

If you use the helper, remove it first under **Power helper** in **Settings › General**. Then quit Top Frame and either run `brew uninstall --cask top-frame`, or move the app to the Trash. Your settings are in `~/Library/Application Support/io.github.ollama123.barwatch`.

## Ask for help

Run `topframe doctor` ([how](@/cli.md)) and [open an issue](https://github.com/top-frame/top-frame/issues/new/choose) with what it prints, your Mac model and your macOS version. Questions fit in the [discussions](https://github.com/top-frame/top-frame/discussions). Please report security problems [privately](https://github.com/top-frame/top-frame/blob/main/SECURITY.md).

Writing about Top Frame? The [press kit](@/press.md) has the facts, icon and screenshots.
