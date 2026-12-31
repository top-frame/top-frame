+++
title = "Top Frame vs Bartender, iStat Menus, Stats and more"
description = "Top Frame next to Bartender, Dimble, PingBar, Stats, iStat Menus, Amphetamine and AlDente, feature by feature, including where Top Frame falls short."
updated = 2026-12-22
template = "page.html"
[extra]
short = "App comparisons"
blurb = "Bartender, Dimble, PingBar, Stats, iStat Menus, Amphetamine and AlDente, side by side."
h1 = "How Top Frame compares"
llms_title = "Top Frame vs Bartender, iStat Menus, Stats and more"
llms_blurb = "feature-by-feature comparison with Bartender, Dimble, PingBar, Stats, iStat Menus, Amphetamine and AlDente"
llms_order = 18
+++

This page compares Top Frame feature by feature with the apps people use to hide menu bar icons (Bartender, Dimble) and watch the system (Stats, iStat Menus), plus the network (PingBar), keep-awake (Amphetamine) and battery (AlDente) tools it overlaps with, including where it falls short. Top Frame merges the ideas of three open-source menu bar apps into one small native tool, and adds keep-awake, a charge limit, a lid action and more.

Top Frame's icon hiding is still experimental and needs macOS 27, while Bartender's is mature. The tables below say where Top Frame matches an app, where it only partly does, and where it does not try.

Legend: ✅ done · 🟡 partly · ❌ not implemented.

## The bundle it replaces

| | Bartender + iStat Menus + Amphetamine + AlDente | Top Frame |
|---|---|---|
| **Cost** | Bartender and iStat Menus are paid, Amphetamine is free | **Free, GPL-3.0-or-later open source** |
| **Memory** | Four apps running side by side | **From 12 MB RAM at idle** |
| **Privacy** | Each app has its own policy | **Zero telemetry, no account** |
| **Approach** | Four separate menu bar apps | One app, one menu bar process |

## Dimble

| Dimble feature | Top Frame |
| --- | --- |
| Hide and reveal menu bar icons on macOS 27 | ✅ same system mechanism |
| Visible / Hidden / Always hidden sections | ✅ per app |
| Layout editor with app icons and drag and drop | ✅ three sections with app icons; drag, the › button or ← → |
| Reveal: hotkeys ⌥⌘, and ⌃⌥⌘, | ✅ |
| Reveal on hover with delay | ✅ |
| Reveal by clicking empty menu bar space, middle click | ✅ both (empty-space click is opt-in; clicks that open a menu or hit an icon are ignored) |
| Auto-hide after a delay or on click elsewhere | ✅ |
| Animation styles (instant, smooth, fade) | ❌ macOS' own animation |
| Panel or row with hidden icons, type to find | ✅ the chevron can show them in a small bar below it, or list them in a menu; type to find with the finder |
| Search the menu bar (⌥⌘K) | ✅ ⌥⌘K, a few letters, Return: the icon's real menu opens, hidden or not (5.1, needs Accessibility). Short names, most used first, a shortcut per icon |
| Order the real icons | 🟡 from Settings or `topframe move A after B` (5.1, needs Accessibility); not put back by itself when macOS shifts one |
| Icons that come back when they matter | ✅ Battery and Wi-Fi rules (5.1), and conditions of your own for any icon |
| Keep Live Activities | ✅ 5.1: macOS shows them next to the clock while they run, with its own items (needs an administrator account) |
| Shortcuts actions, `dimble://` links | ✅ thirteen Shortcuts actions (5.1), a command line and `topframe://` links: layout get / set, move (also next to another icon), separators, show or open an icon, search |
| Per-display behavior | ✅ readings per display in 5.0; a display can show every icon in 5.1 |
| Built-in replacements (media, AirDrop, camera pill, focus…) | ✅ Siri, Quick Note, media keys, Notification Center, your Shortcuts by folder and a user switcher (5.1), AirDrop, Lock screen, Shortcut buttons, keep-awake and timer, Now Playing (Music, Spotify), a ● CAM / MIC privacy indicator (text, not a notch pill); the current Focus in 5.0 (needs Full Disk Access) |
| Separators, app launchers | ✅ |
| Menu bar icon styles | ✅ twelve chevron styles |
| Tighter icon spacing | ✅ a slider from 1 to 28 px (5.1), or one-click Tight / Compact / Roomy / default, with a "Restart menu bar" button to apply it to the system's icons |
| Update checks | ✅ every 6 hours, installs by itself (can be switched off), plus a one-line installer |

## Bartender

| Bartender feature | Top Frame |
| --- | --- |
| Show an item on a condition (triggers) | ✅ any icon, on macOS 27: power, battery level, Wi-Fi network, VPN, external display, camera or microphone, a running app, days and hours. No location or image triggers |
| Profiles: whole menu bar presets, switched by hand or by a trigger | ✅ saved layouts, switched with a click, `topframe snapshot use` or the same conditions |
| Search and open any item from the keyboard | ✅ ⌥⌘K (needs Accessibility) |
| Tighter item spacing | ✅ |
| Your own menu bar items from scripts | ✅ plugins |
| A second bar for hidden items | ✅ a small bar under the chevron (off unless you pick it) |
| Menu bar colors, gradients and outlines | ❌ |
| macOS before 27 | ❌ hiding needs macOS 27 |

## PingBar

| PingBar feature | Top Frame |
| --- | --- |
| Latency in the menu bar, loss ring | ✅ ring widget and a status dot (centre: latency, ring: loss) |
| Packet loss passive / active, window, thresholds | ✅ |
| Sparkline with avg / min / max | ✅ plus jitter and grade |
| Interface addresses, DNS resolvers | ✅ plus resolver latency |
| One-click DNS presets incl. dnscrypt-proxy | ✅ plus custom servers and flush |
| Captive portal detection, DNS auto-revert | ✅ |
| Preferences (interval, host, thresholds, login item) | ✅ |
| HTTP HEAD probes of a URL | ✅ `https://` targets: time to first byte of a HEAD reply, 5xx counts as down |

## Stats

| Stats feature | Top Frame |
| --- | --- |
| CPU (usage, split, cores, load, uptime, top processes) | ✅ |
| CPU frequency | ✅ per cluster, plus GPU clock (IOReport, no privileges) |
| GPU utilization | ✅ |
| Memory (breakdown, swap, pressure, top processes) | ✅ |
| Disk (usage, I/O, SMART, top processes) | ✅ |
| Network (speed, totals, Wi-Fi, public IP, top processes) | ✅ |
| Battery (health, cycles, power, adapter, top energy) | ✅ |
| Sensors: temperatures | ✅ |
| Sensors: voltage, power, fans | ✅ SMC + IOReport, menu bar modules for power and fans |
| Fan control | ❌ needs a root helper writing the SMC (unmaintained in Stats too) |
| Bluetooth device batteries | 🟡 Apple HID peripherals |
| Multiple time zone clock | ✅ |
| Widgets: mini, line, bar, pie, text, speed, battery | ✅ bars, line, gauge, ring, pie, text (monochrome) |
| Notifications and thresholds | ✅ |
| Update interval, Dock icon, launch at login | ✅ |
| Remote dashboard, macOS desktop widgets | ❌ by design: no account, no server |

## iStat Menus

| iStat Menus feature | Top Frame |
| --- | --- |
| CPU, memory, GPU, disk, network, battery, sensors in the menu bar | ✅ |
| Per-core CPU, load average, temperatures | ✅ grouped by efficiency / performance cores |
| Fans, voltages, currents, power draw, clocks | ✅ Power & fans card and menu bar modules |
| Weather, news and other extras | 🟡 weather and air quality in 5.0, no news |
| Historical graphs in the menu bar | ✅ history bars and line |

## Amphetamine

| Amphetamine feature | Top Frame |
| --- | --- |
| Keep the Mac awake, timed or open-ended | ✅ any length up to 24 h, a clock time, or open-ended |
| Triggers (apps, adapter, CPU, downloads, displays…) | ✅ plus calls, audio and a weekly schedule |
| AI agents | ✅ stays awake while a coding agent works, sleeps when it is done |
| Keep awake with the lid closed | ✅ with power, an external display and input devices macOS does it alone; on battery or without a display Top Frame uses its power helper (your password once) |
| Power bank mode (charge a device in a bag) | ✅ with a battery floor and a CPU-temperature limit |
| Display-only sleep, session notifications | ✅ |

## AlDente

| AlDente feature | Top Frame |
| --- | --- |
| Battery charge limit (80–95%) | ✅ uses macOS's native charge limit (macOS 26.4+), holds while asleep |
| Charge to 100% once | ✅ `topframe charge full` |
| Battery health, cycles, temperature | ✅ plus an estimate of the cycles avoided by running from the adapter |
| Heat / discharge protection | 🟡 5.0 can hold at 80% while the battery is hot; no active discharge |

## Where Top Frame differs on purpose

- **No account and no server.** Nothing syncs anywhere; there is no remote dashboard and no cloud.
- **No browser at idle.** The menu bar process has no web view; the dashboard is a short-lived second process. See [RAM.md](https://github.com/top-frame/top-frame/blob/main/docs/RAM.md).
- **Fan control is left out.** It needs a root helper writing the SMC — a privilege and a risk Top Frame does not take on.
- **Icon hiding is experimental** and macOS 27 only. See the README's [Limits](https://github.com/top-frame/top-frame#limits) section.

If you need icon hiding that works on an older macOS today, or fan control, a dedicated app is the safer choice. For plain menu bar monitoring, network checks, keep-awake and a charge limit in one small app, Top Frame is free and open source.

Top Frame is free, GPL-3.0, has no account and no telemetry, and needs macOS 12 or later. Longer reads: [a free Bartender alternative](@/bartender-alternative.md) and [a free iStat Menus and Stats alternative](@/istat-menus-alternative.md).

More alternatives with their own pages: [Ice](@/ice-alternative.md), [Hidden Bar](@/hidden-bar-alternative.md), [Stats](@/stats-alternative.md), [icons hidden by the MacBook notch](@/menu-bar-icons-hidden-behind-notch.md), [AlDente](@/aldente-alternative.md) and [Amphetamine, KeepingYouAwake and caffeinate](@/amphetamine-alternative.md). For a short, sourced description of the app to quote, see the [press kit](@/press.md).
