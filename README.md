<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src-tauri/icons/128x128@2x.png">
    <img src="src-tauri/icons/dock-light.png" width="120" alt="Top Frame app icon">
  </picture>
</p>

<h1 align="center">Top Frame</h1>

<p align="center">
  <b>A lightweight macOS menu bar monitor &amp; manager.</b><br>
  Hide menu bar icons, watch every stat, and see your network — free, open source, and as low as 12 MB RAM at idle.<br>
  Built and maintained by <a href="https://github.com/OLLAMA123">@OLLAMA123</a> and <a href="https://github.com/Sollama123">@Sollama123</a>.
</p>

<p align="center">
  <a href="https://github.com/top-frame/top-frame/releases/latest"><img alt="Download the latest release" src="https://img.shields.io/github/v/release/top-frame/top-frame?label=download&color=0a84ff"></a>
  <img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-green">
  <img alt="macOS 12+" src="https://img.shields.io/badge/macOS-12%2B-blue">
  <img alt="Universal: Apple silicon and Intel" src="https://img.shields.io/badge/universal-arm64%20%2B%20x86__64-8e8e93">
  <img alt="As low as 12 MB of RAM at idle" src="https://img.shields.io/badge/RAM-from%2012%20MB%20idle-a284ff">
  <a href="https://github.com/top-frame/top-frame/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/top-frame/top-frame/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/top-frame/top-frame/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/top-frame/top-frame/total?color=30d158"></a>
  <a href="https://github.com/top-frame/top-frame"><img alt="GitHub stars" src="https://img.shields.io/github/stars/top-frame/top-frame?color=ff9f0a"></a>
</p>

<p align="center">
  <a href="#install"><b>Install</b></a> ·
  <a href="#core-modules">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#small-by-design">Architecture</a> ·
  <a href="#how-it-compares-to-bartender-ice-and-istat-menus">Compared</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="#transparency-and-limits">Limits</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="#top-frame-2--what-could-come-next">Top&nbsp;Frame&nbsp;2</a>
</p>

<p align="center">
  <img src="docs/screenshots/demo.webp" width="860" alt="Top Frame, a menu bar app for Mac: the dashboard with the At a glance rings, processor and memory, the Network tab, the command palette, five of the 40 themes, then a click that tucks menu bar icons behind the chevron">
</p>

**One free app instead of four or five.** Top Frame puts your Mac's stats in the menu bar, pings your hosts, keeps the Mac awake, limits battery charging and hides menu bar icons.

- **System monitor:** CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures. A free [iStat Menus](https://top-frame.github.io/top-frame/istat-menus-alternative/) and [Stats](https://top-frame.github.io/top-frame/stats-alternative/) alternative.
- **Hide menu bar icons:** a free [Bartender alternative](https://top-frame.github.io/top-frame/bartender-alternative/). Needs macOS 27 and is experimental.
- **Network:** ping, packet loss and DNS response time, live in the menu bar.
- **Power:** keep the Mac awake, also while a coding agent works, cap the battery charge, and choose what closing the lid does.

No account, no telemetry, no subscription. [Version 5.1](https://github.com/top-frame/top-frame/releases/latest) is the current stable release. [Website](https://top-frame.github.io/top-frame/) · [Install](#install) · [FAQ](#faq)

The install is one command — [Homebrew](https://brew.sh) is the recommended, default path and clears the quarantine so you never see a “Top Frame is damaged” dialog:

```bash
brew tap top-frame/top-frame https://github.com/top-frame/top-frame
brew install --cask top-frame/top-frame/top-frame
```

Prefer a raw download? The [releases page](https://github.com/top-frame/top-frame/releases) has the DMG and a ZIP, with the manual first-open steps under [Install](#install).

If Top Frame earns a place in your menu bar, [a star on GitHub](https://github.com/top-frame/top-frame) helps other Mac users find it.

> Built in Rust with a native AppKit menu bar process and an on-demand Tauri dashboard. **No web view runs at idle** — the menu bar process is Rust and status items only.

---

## Screenshots

### The menu bar, up close

<p align="center">
  <img src="docs/screenshots/menu-bar.png" width="860" alt="Top Frame in the macOS menu bar, enlarged: the chevron for hidden icons, CPU 26% with a graph, RAM 43%, upload and download speed, ping 12 ms and battery 80%. Below, the same CPU reading as bars, line, gauge, ring, pie and number">
  <br><sub><b>What sits in your menu bar</b>, drawn by the app's own code and enlarged about three times.</sub>
</p>

### The dashboard

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-light.png" width="410" alt="Top Frame dashboard in light mode: Activity Rings for CPU, memory, disk and battery, then the CPU and memory cards">
      <br><sub><b>Dashboard · Light</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-dark.png" width="410" alt="Top Frame dashboard in dark mode: Activity Rings for CPU, memory, disk and battery, then the CPU and memory cards">
      <br><sub><b>Dashboard · Dark</b></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/command-palette-dark.png" width="410" alt="Top Frame command palette (⌘K) searching for keep awake">
      <br><sub><b>Command palette (⌘K)</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/network-dark.png" width="410" alt="Top Frame Network tab: ping latency, packet loss, jitter and DNS latency">
      <br><sub><b>Network tab</b></sub>
    </td>
  </tr>
</table>

### Settings and themes

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-light.png" width="410" alt="Top Frame Settings in light mode: what shows in the menu bar and how it looks">
      <br><sub><b>Settings · Light</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-dark.png" width="410" alt="Top Frame Settings in dark mode: the theme grid under Appearance">
      <br><sub><b>Settings · Dark</b></sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/themes.png" width="860" alt="The Top Frame dashboard in five of its 40 themes: Matcha, Tokyo Night, Synthwave '84, Sakura and Blueprint">
  <br><sub><b>Five of the 40 themes</b>: Matcha, Tokyo Night, Synthwave ’84, Sakura and Blueprint. <a href="docs/THEMES.md">See them all</a></sub>
</p>

<p align="center"><em>The app's real interface with sample data. The menu bar follows your wallpaper and system theme.</em></p>

---

## What's new in 5.1

**Real menu bar icons, better under control:** open any icon's menu with **⌥⌘K**, list the hidden ones under the
chevron, put them in your own order, and let Battery and Wi-Fi come back when they matter. There are new items for your
menu bar, such as Siri, media keys and Notification Center, and **thirteen actions in the Shortcuts app**.
Hiding icons needs macOS 27. [Read the changelog](CHANGELOG.md#510).

## What's new in 5.0

**The biggest update yet**, released on 24 December 2026: weather, your next meeting, reminders,
countdowns and Bluetooth batteries in the menu bar, **automation rules** and webhooks, energy profiles, **phone
hotspot** statistics, **35 bundled plugins**, and a dashboard that moves smoothly.
[See it on the website](https://top-frame.github.io/top-frame/whats-new-5/) ·
[read the changelog](CHANGELOG.md#500) · [download it](https://github.com/top-frame/top-frame/releases/latest).

## Folders, modes and the local MCP bridge (since 1.0)

Create menu bar folders and display-triggered layout snapshots under **Settings › Hide icons**.
Use **Tools › Modes** or `topframe mode` for temporary monitoring and power presets. **Settings › Plugins**
opens with a store of **46 plugins that ship with the app**: each one is checked before a release, runs in the app's
sandbox and starts switched off. It also manages [plugins you add yourself](docs/PLUGINS.md), which nobody has checked
for you. **Settings › System history**
shows recorded system history once you turn it on.

The local bridge is available through `topframe mcp`. Its six read-only tools report the Mac's status
over stdio. Optional writes require the Settings toggle, a token from `topframe mcp token` provided
in `TOPFRAME_MCP_TOKEN`, and a confirmation on the Mac for every write. See [Modes](docs/MODES.md)
and [the release notes](CHANGELOG.md#100).

## Why Top Frame

- **One app instead of four.** The calm menu bar of Dimble, the network and DNS view of PingBar and the system monitor of Stats, plus keep-awake, a charge limit and a lid action.
- **Tiny by design.** As low as **12 MB RAM at idle** with a minimal menu bar. The dashboard runs in a separate process that exits when you close it.
- **Private.** No account, no telemetry. Settings and recorded history stay on your Mac; the app's outbound requests are listed under [Privacy & security](#privacy--security).
- **Free and open.** GPL-3.0-or-later. It reimplements ideas from other open-source apps in Rust — see [Credits](#license--credits).

---

## Small by design

Top Frame is deliberately small. The menu bar process never loads a web view; it is Rust plus AppKit status items. Clicking an item starts a **second, short-lived process** for the dashboard, which exits — with its WebKit helpers and every byte they held — when you close the window.

| | Measured on an M3 Max, macOS 27 |
|---|---|
| **Menu bar process, idle** | **12 MB** with just the CPU item and **15 MB** with the default items in a 5.1.14 test |
| **Web views at idle** | **0** |
| **Dashboard** | a separate process, gone when closed |
| **CPU** | about 0.35% of one core over 12 hours on the 5.0 beta |

- **Sampling is selective.** Sensors, Wi-Fi, Bluetooth and process data are sampled when a dashboard, menu module, alert or recording requests them. History lives in fixed-size ring buffers, and the heap is trimmed back to the OS after start-up and every close.
- **Graphs are plain Rust.** Status items are 36 px template images drawn without a chart library, and sent to macOS only when they change.

Details and the measurement method: [docs/RAM.md](docs/RAM.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

<a name="what-it-does"></a>

## Core modules

Five pillars. Each one is a click away in the dashboard, and every value can live in the menu bar.

### 1. System & Sensor Monitor

- **CPU**: total, user / system / idle, per-core grouped into efficiency and performance cores, load average, uptime and temperature.
- **Memory**: App / Wired / Compressed / Cached / Free exactly as Activity Monitor counts them, swap, pressure level.
- **GPU**: utilization (and temperature where the Mac exposes a GPU sensor). **Disks**: usage, read/write speed, SMART health, top disk processes.
- **Network**: download/upload with history and today's usage, interface addresses, optional public IP, and Wi-Fi signal, noise, link speed, channel and band.
- **Battery**: level, state, time left, draw, charger wattage, maximum capacity, cycles and temperature, with a **cycle-care** estimate of the cycles avoided by running from the adapter.
- **Sensors**: grouped temperatures, **Bluetooth** peripheral batteries, and **Clocks** for any time zones. Plus **Power & fans** (fan speeds, whole-Mac power, voltages, currents, cluster and GPU clocks).
- **New in 5.0**: weather, next meeting, reminders, Time Machine and countdowns in the menu bar.
- **Widgets per module**: history bars, history line, bar, ring, pie or number only, and a global **Numbers only** switch. One item per module or one combined item.
- **Dashboard**: a **Simple** view of large or compact number tiles (click one for its card) and a **Detailed** view of cards; pick which in Settings › Dashboard. In the command palette (⌘K), use the arrow keys to highlight a command and Shift+Enter to pin or unpin it.

### 2. Ping, DNS & Network

- ICMP latency to up to four hosts, **no root needed**, with optional `tcp:host:443` probes for hosts that drop ping.
- Packet loss (passive or active), jitter, min / avg / max, a quality grade and a sparkline with loss marks.
- **DNS**: when resolver probing is on, latency checks go to the system resolver and the built-in public resolvers 1.1.1.1, 8.8.8.8 and 9.9.9.9. DNS settings also offer one-click presets (Cloudflare, Google, Quad9, NextDNS, AdGuard, 114DNS, **dnscrypt-proxy**), custom servers and cache flush.
- **Captive portal** detection with an "Open login" button and optional DNS auto-revert; an **outage log** that survives restarts.
- **Status dot** (PingBar-style): centre colour is latency, ring is packet loss, with amber and red loss thresholds.
- **Speed test** (`networkQuality`): download/upload, latency under load, a bufferbloat grade and a verdict (Wi-Fi link vs internet line). **Per-app data usage** for today / 7 / 30 days, with CSV or JSON export.
- **Monthly data plan**: GB used and left, the pace of the month, and a notice at 80% and at the limit, for all networks or only hotspots and metered Wi-Fi.
- **Network tools**: port check, DNS lookup, Wake-on-LAN, plus the router and an active VPN.
- **Phone hotspot** (5.0): data used, speed, time connected and the Mac's battery drain while the internet comes from an iPhone or iPad. Hidden when it does not.

### 3. Smart Keep Awake

- Sessions of any length up to 24 h, until a clock time (type `18:30`) or open-ended — from the dashboard, the menu, `topframe awake 30` or `topframe://awake?minutes=30`. Optionally let the display sleep.
- **Triggers**: on the power adapter, above a battery level, while the CPU is busy, while chosen apps run, on chosen Wi-Fi networks, with an external display, during a download, on a call, while audio plays, or on a weekly schedule.
- **AI agents**: stays awake while Claude Code, Codex, Cursor Agent, Aider, OpenCode, Gemini CLI, Kilo Code, Goose, Amp, Crush or Qwen Code is working, then lets the Mac sleep once it is done — with a notification. Agents can keep working with the lid closed.
- **Keep awake with the lid closed**, on battery or power, with or without a display. It goes through the power helper, which asks for your password once, not per session.
- **Power bank mode**: charge a phone from a Mac sitting lid-closed in a bag. Keeps the ports powered, sleeps the screen, turns on Low Power Mode, quiets Top Frame and stops on a battery floor or a CPU-temperature limit.

### 4. Menu Bar Manager

- **Hide icons** (macOS 27, experimental): pick the apps to hide; everything else stays. **Visible / Hidden / Always hidden** sections per app, like Dimble, and for the clock, Control Center and the other system items, or switch off **Keep other apps visible** to hide every app not in Visible.
- Reveal with the **chevron** (click toggles, double-click reveals everything), **⌥⌘,**, **⌃⌥⌘,**, **hover**, middle click, or the menu. Hide again after a delay or when you click elsewhere.
- **Find an icon and open its menu** with **⌥⌘K**: type a few letters, press Return, and the real menu opens, hidden or not. Give an icon a short name or a shortcut of its own. Needs Accessibility; without it, the icon comes back for a few seconds. The chevron can also **show the hidden icons in a small bar below it**, or list them in a menu, instead of bringing them back.
- **Hidden until it matters**: Battery comes back when it runs low, Wi-Fi when it drops, and any other icon on conditions you pick: power, battery level, Wi-Fi network, VPN, external display, camera or microphone, a running app, the app in front, full screen, days and hours. A display can show everything while the pointer is on it. **Live Activities** stay on the bar.
- **Layouts that switch by themselves**: save a layout for work and one for travel, and let the same conditions choose, or switch with one click or `topframe snapshot use Work`.
- **Order the real icons** from Settings or with `topframe move Tailscale after Wi-Fi` (needs Accessibility).
- **Twelve chevron styles** (line, circle, grid, panel, dots…), at the left or the right end, and **icon spacing** from 1 to 28 px, or in one click (Tight / Compact / Roomy / macOS default).
- **Layout editor** with app icons and drag-and-drop; per-app `topframe move`. Extras: app launchers, Shortcut buttons, separators, AirDrop, Lock screen, Siri, Quick Note, Notification Center, media keys, your Shortcuts and a user switcher.
- **Menu bar colour**: one colour or a gradient, see-through, and red when the internet is down or the battery is low. A **colour picker** copies any colour on screen.
- **Date**, **Today**, **Load average** and a **Privacy** indicator (● CAM / ● MIC only while the camera or microphone is in use).

### 5. Power & Lid Utilities

- **Charge limit**: stop charging at 80 / 85 / 90 / 95% (Mac laptops with macOS 26.4 or later; it is macOS's own limit, so it holds while asleep and needs no password), or charge to 100% once before a trip.
- **Lid action**: closing the lid shuts down, restarts, or does a hard shut down / restart — with a countdown (opening the lid cancels), conditions (battery/adapter/external display), presets and a dry run. Off until you switch it on. An optional **hook script** runs as you, never as admin.
- **Scheduled power**: shut down or restart at a set time, with a countdown you can cancel.
- The optional **root helper** is installed only when you turn on something that needs it (closed lid, power bank mode, Lid action, Scheduled power, Low Power Mode); it runs only allow-listed commands. See [docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md).
- **Automation** (5.0): rules such as "when the CPU stays above 90%, notify me", webhooks and energy profiles that restore your settings afterwards.
- **Mac toolbox**: toggle Dark Mode, desktop icons and hidden files; restart Finder or the Dock; screen saver; mute the mic; eject external disks; Time Machine status. **Sleep display** / **Sleep Mac**.

---

## Install

Top Frame is ad-hoc signed, not notarized, so macOS may warn about a downloaded app. Homebrew and the one-command script clear that for you — you will not see the "Top Frame is damaged" dialog.

### Install Top Frame with Homebrew (recommended)

```bash
brew tap top-frame/top-frame https://github.com/top-frame/top-frame
brew install --cask top-frame/top-frame/top-frame
```

The cask clears the download quarantine in a postflight step, so there is no "Open Anyway" detour. After that, Top Frame updates itself.

### Install with one command (curl script, checks the SHA-256)

```bash
curl -fsSL https://raw.githubusercontent.com/top-frame/top-frame/main/scripts/install.sh | bash
```

It downloads the latest release, verifies its SHA-256, installs Top Frame in Applications, clears the quarantine and opens it. After that Top Frame keeps itself up to date: it checks every 6 hours and installs new versions on its own while you are not using it (Settings › General).

<details>
<summary><b>Prefer the raw DMG? (and clearing "Top Frame is damaged")</b></summary>

Download the latest `.dmg` from [Releases](https://github.com/top-frame/top-frame/releases) and drag **Top Frame** to Applications. Because Top Frame is ad-hoc signed and not notarized, macOS may flag a downloaded copy; if it says the app is **"damaged"** or **"cannot be opened"**, that is the download quarantine, not the app. Run this once:

```bash
xattr -dr com.apple.quarantine "/Applications/Top Frame.app"
```

</details>

### Windows and Linux (preview builds)

Windows and Linux builds ship with every release, next to the dmg. They run a smaller
set of features; [docs/PLATFORMS.md](docs/PLATFORMS.md) lists exactly which ones.

- **Windows 10 or 11:** download `Top-Frame-<version>-Windows-x64-setup.exe` (or the `.msi`) from
  [Releases](https://github.com/top-frame/top-frame/releases) and run it. The build is not code-signed,
  so SmartScreen may ask you to choose **More info › Run anyway**.
- **Debian or Ubuntu:** `sudo apt install ./Top-Frame-<version>-Linux-amd64.deb`.
- **Any other Linux:** download the `.AppImage`, run `chmod +x` on it and start it. The tray icon
  needs a tray host; GNOME shows it only with the AppIndicator extension, and keep awake needs systemd.

### Build from source

```bash
git clone https://github.com/top-frame/top-frame && cd top-frame
npm install && npm run tauri build      # needs Rust (rustup) and the Xcode command line tools
```

Windows and Linux builds need the same Rust toolchain. On Windows, `npm run tauri build` makes the
NSIS and MSI installers (Visual Studio Build Tools with the C++ workload). On Linux, install the
WebKitGTK 4.1, GTK 3 and appindicator development packages first (see `.github/workflows/release.yml`
for the exact list), then run the same command.

<details>
<summary><b>Gatekeeper, notarization and "damaged"</b></summary>

Top Frame is free and open source (GPL-3.0) and **not notarized yet**: an Apple Developer account costs $99/year, which the project does not have. The build is ad-hoc signed, so a raw DMG download may be flagged. Homebrew and the install script clear the quarantine for you; if you used the DMG, run the `xattr` line above once.

</details>

<details>
<summary><b>macOS 26/27 menu-bar permission</b></summary>

macOS 26 and later ask you to allow every app's menu bar items under **System Settings › Menu Bar**. If nothing appears, that is the reason. A full menu bar also hides the newest items.

</details>

<details>
<summary><b>Optional <code>topframe</code> command, auto-updates and moving the app</b></summary>

The `topframe` command is inside the app. Give it its short name once, then open a new Terminal window:

```bash
echo "alias topframe='\"/Applications/Top Frame.app/Contents/MacOS/barwatch\"'" >> ~/.zshrc
```

If you move the app manually, toggle **Launch at login** off and back on to refresh its path.

</details>

---

## How it compares to Bartender, Ice and iStat Menus

Top Frame is a free alternative to Bartender, Ice, iStat Menus, Stats, Amphetamine and AlDente in one native app.

| | Bartender + iStat + Amphetamine + AlDente | Top Frame |
|---|---|---|
| **Cost** | Bartender and iStat Menus are paid, Amphetamine is free | **Free, GPL-3.0 open source** |
| **Memory** | Four apps running side by side | **From 12 MB RAM at idle** |
| **Privacy** | Each app has its own policy | **Zero telemetry, no account** |
| **Menu bar hiding** | Mature, animated | Experimental (macOS 27), per app |

Feature-by-feature tables against **Dimble, PingBar, Stats, iStat Menus, Amphetamine and AlDente** are in **[the full comparison](https://top-frame.github.io/top-frame/compare/)**, including what Top Frame does not do.

---

## Deep dives

<details>
<summary><b>Command line and <code>topframe://</code> URLs</b></summary>

Thirteen actions about menu bar icons are in the Shortcuts app under **Top Frame** (macOS 14 and later). Everything else is scriptable too, also from Raycast or BetterTouchTool:

```bash
topframe toggle | hide | reveal | reveal-all | reveal-always | bar | open | settings
topframe awake on | off          topframe timer 25 | stop | status | pause | resume
topframe charge 80 | off | full  (battery charge limit)
topframe pause | resume | status | stats | quit
topframe pomodoro [work [break [rounds]]] | off
topframe powerbank on | off      topframe lid on | off | 60 | skip | cancel | status
topframe search <text>           topframe separator add | remove
topframe layout [set JSON|FILE]  topframe move <app> visible|hidden|always-hidden|forget
topframe open-icon <icon>        topframe show-icon <icon> | icons | notification-center
topframe tint RRGGBB [RRGGBB] | off | on        topframe color   (menu bar colour, colour picker)
topframe move <icon> before | after <icon>
open "topframe://toggle"         open "topframe://timer?minutes=25"
```

Every command with an example: **[command line reference](https://top-frame.github.io/top-frame/cli/)**.

`topframe status` prints JSON — the current modes plus a compact system snapshot (`cpu`, `mem_*`, `disk_*`, `net_*`, `battery`, `wifi`, `vpn`, thermal) and the first ping target. It is the `system_snapshot` primitive the local MCP bridge exposes.

Any web page can open a `topframe://` link, so links cannot open an icon's menu, arm the lid action, switch on power bank mode, change the charge limit or install the power helper (disarming, skipping and cancelling work); use the menu or the command line for those.

</details>

<details>
<summary><b>The 40 themes</b></summary>

Settings › Appearance ships **40 themes** — fifteen in its theme grid (System, Graphite, High Contrast, Midnight, Nord, Dracula, Solarized Light, Solarized Dark, Catppuccin Latte, Catppuccin Mocha, Tokyo Night, Gruvbox, Rosé Pine, Monokai, Ocean) and the other twenty-five behind its **More themes** button, with the theme in use always shown in the grid. All forty: System, Graphite, High Contrast, Midnight, Nord, Dracula, Solarized Light, Solarized Dark, Catppuccin Latte, Catppuccin Mocha, Tokyo Night, Gruvbox, Rosé Pine, Monokai, Ocean, Forest, Sunset, Paper, Candy Cane, Snowfall, Evergreen, Midnight Gold, String Lights, Nord Light, Gruvbox Light, Synthwave ’84, Kanagawa, Everforest, Ayu Mirage, Solar Flare, OLED Pure Black, Matcha, Blueprint, Bubbly, Sunrise, Sakura, Aurora, Cocoa, Gingerbread and Frosted. Each recolours the dashboard and settings (cards, rings, graphs and chips), and each has a `Theme: …` command in the palette.

There is also an accent colour (nine swatches or any colour), text size (90–200%), a compact density, custom themes you export/edit/apply as JSON, **Christmas lights** — a switchable string of twinkling bulbs across the top of the window — and **Snow** — a switchable, compositor-only snowfall across the window; both off by default.

Every theme, palette by palette: **[docs/THEMES.md](docs/THEMES.md)**.

</details>

<details>
<summary><b>Development and the UI mock</b></summary>

```bash
cargo test --manifest-path src-tauri/Cargo.toml --features custom-protocol
cargo run  --manifest-path src-tauri/Cargo.toml --features custom-protocol          # tray process
TOPFRAME_DEBUG=1 cargo run ... -- --show                                           # + settings, logs status items
python3 -m http.server -d ui 8000   # then open http://localhost:8000/#mock to design the UI with fake data
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). `scripts/measure-ram.sh` reproduces the memory numbers above.

</details>

---

## FAQ

### How do I hide menu bar icons on a Mac for free?

Install Top Frame, open Settings › Hide icons, and drag apps to Hidden or Always hidden. Hiding is enabled for new installs, and all icons start visible. Turn off Menu bar preview if you want more room in the editor. Reveal with the chevron or press <kbd>⌥⌘,</kbd>. Needs macOS 27 (hiding uses a private macOS 27 API, so it is experimental).

### Is Top Frame a Bartender or Ice alternative?

Yes for hiding icons, though that part is still experimental while Bartender's is mature. It also replaces a system monitor (Stats / iStat Menus), a ping and DNS monitor (PingBar), a keep-awake app (Amphetamine) and a charge limiter (AlDente).

### How much memory and battery does it use?

As low as 12 MB of RAM for the macOS menu bar process with just the CPU item and the dashboard closed. Memory use varies with your Mac and settings. See [docs/RAM.md](docs/RAM.md).

### Does it work on Apple Silicon and Intel?

Yes, every release is a universal app. Monitoring works on macOS 12 and later, including macOS 26; hiding icons needs macOS 27. On macOS 26 and later, allow Top Frame under System Settings › Menu Bar or nothing appears. Release builds have only been tested on arm64.

### Does it collect data?

No. No telemetry and no account. The only traffic is the probes and checks listed under [Privacy & security](#privacy--security).

### Is there a free alternative to iStat Menus or Stats?

Yes. Top Frame shows CPU, GPU, memory, disk, network, battery and temperatures in the menu bar, with per-module graphs. See [the comparison](https://top-frame.github.io/top-frame/compare/).

### Top Frame's icons do not appear in the menu bar

On macOS 26 and later, allow Top Frame under System Settings › Menu Bar. A full menu bar also hides the newest items, so show fewer modules. Opening Top Frame again from Applications brings up the dashboard.

### Hidden icons do not come back, or hover does nothing

<kbd>⌃⌥⌘,</kbd> or `topframe reveal-all` shows every icon. So does quitting Top Frame. If it crashed, open it again, or switch the app on under System Settings › Menu Bar. Hover, middle click and "hide when I click elsewhere" need **Input Monitoring**; the shortcuts and the chevron do not.

### macOS says Top Frame is "damaged" or cannot be opened

The download is fine: macOS says this about apps Apple has not notarized. Install with [Homebrew](#install), or run the one `xattr` line under [Install](#install). More answers are on the [help page](https://top-frame.github.io/top-frame/help/), and `topframe doctor` prints a diagnosis for a [bug report](https://github.com/top-frame/top-frame/issues/new/choose).

---

## Permissions

Top Frame works without any of these. macOS asks when you turn on the feature that needs one.

| Permission | What needs it |
| --- | --- |
| Menu Bar (macOS 26 and later) | Showing anything in the menu bar |
| Input Monitoring | Showing hidden icons on hover or middle click, hiding them when you click elsewhere |
| Accessibility *(5.1)* | Opening an icon's menu, putting icons in order, opening Notification Center |
| Location Services | The name of your Wi-Fi network. macOS ties the two together; your location is never read |
| Calendars, Reminders *(5.0)* | The Next meeting and Reminders readings. Read only |
| Menu bar switches *(5.0.6)* | Hiding only the icons you pick. Top Frame opens the window for it: one click on **Allow** |
| Full Disk Access *(5.0)* | The Focus reading |
| Your password, once | Installing the **power helper**: closed lid, Lid action, Scheduled power, Low Power Mode. Changing DNS asks every time |

The power helper is a small background service that runs as administrator and accepts only a
[fixed list of commands](docs/SECURITY_ARCHITECTURE.md). Remove it in Settings › General.

---

<a name="privacy"></a>

## Privacy & security

Settings and history stay on your Mac. No telemetry, no account. These are all the connections the app makes:

| Connects to | Why | When |
| --- | --- | --- |
| Your ping hosts (1.1.1.1 and 8.8.8.8 at first) | Ping | While ping is on |
| Your DNS server, 1.1.1.1, 8.8.8.8, 9.9.9.9 | DNS response time | Every 20 s. Can be turned off |
| `captive.apple.com` | Notices hotel and train Wi-Fi sign-in pages | Every minute. Can be turned off |
| `api.github.com`, `github.com` | Updates | Every 6 hours. Can be turned off |
| `ipinfo.io` | Place of the VPN exit | Every 15 minutes on a VPN. Can be turned off |
| `api.ipify.org` | Your public address | Only if you turn it on |
| `open-meteo.com` *(5.0)* | Weather and air quality | Only if you set a place |
| `raw.githubusercontent.com` | Plugin gallery | Only when you open or install from it |
| Addresses you enter | Webhooks, speed test, plugins | Only if you set them up |

The speed test uses macOS's own `networkQuality` tool. A plugin can use the network only if it says so before you turn
it on. Changing DNS goes through macOS's own administrator dialog; Top Frame never stores a password.

How the pieces fit together, and what each process is allowed to do: **[docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md)**. To report a vulnerability privately, see [SECURITY.md](SECURITY.md).

---

<a name="limits"></a>

## Transparency and limits

- **Icon hiding is experimental.** It works per app and needs macOS 27. Apps you pick go by macOS's own switch under System Settings › Menu Bar, which Top Frame puts back when it quits. macOS wants one click on **Allow** for that. Until then a pick that would take other icons along stays visible. The clock, the other system items and *Keep other apps visible* off go by a private API (`MenuBarClientCore`, the same mechanism Dimble relies on), which also takes away Focus, AirDrop and apps that run from outside the Applications folder. Apple may change either in any point release. Hotkeys, `topframe reveal` and `topframe://reveal-all` always work, even if the icons are gone.
- **Not notarized.** The build is ad-hoc signed; see the Gatekeeper note above.
- **Apple silicon first.** Release builds are universal but have only been tested on arm64.
- **macOS first; Windows and Linux are previews.** Since 2.0 each release ships a Windows installer (`setup.exe`, `msi`) and Linux packages (`deb`, `AppImage`). They are built and tested in CI but not yet tried by hand, and they have one tray icon, no icon hiding, no charge control and no plugins; temperatures and fans are read on Linux only. `topframe platform` prints what the build in front of you can actually do. See [docs/PLATFORMS.md](docs/PLATFORMS.md).
- **Hiding a system item hides more.** While one is hidden, or *Keep other apps visible* is off, macOS itself also takes away some Control Center extras (AirDrop, Focus, a running timer) and icons of apps that run from outside the Applications folder. Settings › Hide icons names those apps. Top Frame itself has to be in the Applications folder for this; a copy elsewhere leaves the clock alone and offers to move itself.
- **Notifications** are delivered with `osascript`, so macOS attributes them to *Script Editor*.
- **Wi-Fi network names** need a one-time Location Services permission (macOS rule); Top Frame never reads your location. Fan control is not offered.
- **Menu bar space is finite**: macOS silently drops items that do not fit. Show fewer modules or use Hide.

Found a visual problem with icon hiding, or a fix? **We want to hear it** — open the [macOS 27 visual feedback form](https://github.com/top-frame/top-frame/issues/new?template=macos27_visual_feedback.yml) or the [bug report](https://github.com/top-frame/top-frame/issues/new?template=bug_report.yml).

---

## Top Frame 2 — what could come next

Top Frame 5.0 is the last major release of Top Frame 1. Here is the direction we are exploring for
**Top Frame 2**, the next generation expected in early 2027. The goal is to keep the core lightweight, local-first, opt-in and GPL-3.0. **These are rough concept prototypes drawn for the concept,
not shipping software and not a commitment.**

<p align="center">
  <a href="docs/TOP-FRAME-2.md"><img src="docs/top-frame-2/01-ask.png" width="410" alt="Concept prototype: Ask Top Frame answers 'Why is my Mac slow right now?' on-device"></a>
  <a href="docs/TOP-FRAME-2.md"><img src="docs/top-frame-2/02-replay.png" width="410" alt="Concept prototype: System replay scrubs CPU, memory, network and battery back to 14:32"></a>
</p>
<p align="center">
  <a href="docs/TOP-FRAME-2.md"><img src="docs/top-frame-2/03-agents.png" width="410" alt="Concept prototype: Agent cockpit for Claude Code, Codex, OpenCode and Gemini CLI"></a>
  <a href="docs/TOP-FRAME-2.md"><img src="docs/top-frame-2/06-pulse.png" width="410" alt="Concept prototype: Pulse, a one-gesture HUD around the menu bar"></a>
</p>

**The eight prototypes:** Ask Top Frame (local answers) · System replay (scrub the past) ·
Agent cockpit (every coding agent in one lane) · Flow studio (automations that draw themselves) ·
Everywhere widgets (desktop, Lock Screen, Control Center, notch) · Pulse (one gesture for the whole Mac) ·
In your pocket (iPhone, iPad, Apple Watch) · Energy autopilot (charge plans and a wear forecast).

**[Try four of them in your browser](https://top-frame.github.io/top-frame/top-frame-2/)** ·
**[Read the full vision and all eight prototypes → docs/TOP-FRAME-2.md](docs/TOP-FRAME-2.md)** ·
[see it on the website](https://top-frame.github.io/top-frame/#top-frame-2) ·
[the build plan — 25 prototypes, 62 more ideas, 36 mockups (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf) ·
[tell us what to build](https://github.com/top-frame/top-frame/discussions).

---

## Documentation

Step-by-step guides live on the website: [hide menu bar icons](https://top-frame.github.io/top-frame/bartender-alternative/) ·
[system monitor](https://top-frame.github.io/top-frame/istat-menus-alternative/) ·
[temperatures](https://top-frame.github.io/top-frame/mac-temperature-monitor/) ·
[network](https://top-frame.github.io/top-frame/network-monitor/) ·
[Wi-Fi and VPN](https://top-frame.github.io/top-frame/wifi-vpn-menu-bar/) ·
[keep awake](https://top-frame.github.io/top-frame/keep-mac-awake/) ·
[AI agents](https://top-frame.github.io/top-frame/keep-mac-awake-ai-agents/) ·
[charge limit](https://top-frame.github.io/top-frame/battery-charge-limit/) ·
[pomodoro](https://top-frame.github.io/top-frame/pomodoro-timer-menu-bar/) ·
[all guides](https://top-frame.github.io/top-frame/guides/) ·
[press kit](https://top-frame.github.io/top-frame/press/).

| Doc | What |
|---|---|
| [CHANGELOG.md](CHANGELOG.md) | Every release and its notes (the same text as the Releases page) |
| [ROADMAP.md](ROADMAP.md) | Where the project is going: what's shipped, what's on the bench, and how to suggest a feature |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | The two-process design, sampling and status items |
| [docs/RAM.md](docs/RAM.md) | Memory and CPU numbers, and how to reproduce them |
| [Comparison](https://top-frame.github.io/top-frame/compare/) | Feature by feature, next to the apps it replaces |
| [docs/THEMES.md](docs/THEMES.md) | All 40 themes, palette by palette |
| [docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md) | Privilege model, IPC socket and the root helper |
| [docs/PLATFORMS.md](docs/PLATFORMS.md) | macOS, Windows and Linux: what is portable, the boundary contract, and the state of the port |
| [docs/PLUGINS.md](docs/PLUGINS.md) | The 46 plugins in the store, and adding your own |
| [docs/PLUGIN-AUTHORING.md](docs/PLUGIN-AUTHORING.md) | How to write a plugin |
| [ASK-MY-MAC.md](ASK-MY-MAC.md) | Ask what your Mac did, answered from its own history |
| [docs/COMPATIBLE-APPS.md](docs/COMPATIBLE-APPS.md) | Apps that work with Top Frame, and the one-word code to install each |
| [docs/TOP-BAR-COMPATIBLE.md](docs/TOP-BAR-COMPATIBLE.md) | The one-page contract for a top-bar-compatible app |
| [docs/MAKING-YOUR-APP-COMPATIBLE.md](docs/MAKING-YOUR-APP-COMPATIBLE.md) | Developer guide: make your own app show up in the menu bar — a `state` command and a URL scheme (`topframe guide`) |
| [docs/MODES.md](docs/MODES.md) | The runtime modes (Gaming, Work, Meeting, Battery Saver, Cooldown) |
| [docs/LAUNCH.md](docs/LAUNCH.md) | Launch kit: verified facts, channel rules, ready-to-paste copy and owner-only steps |
| [docs/TOP-FRAME-2.md](docs/TOP-FRAME-2.md) | Top Frame 2 vision: eight concept prototypes for the next generation (not shipping software) |
| [Top Frame 2 — The prototype plan (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf) | How Top Frame 2 would be built: 25 small prototypes in a few weeks on the existing Rust + Tauri 2 code, a long list of 62 more ideas and 36 mockups (a plan with estimates, not a commitment) |

---

## License & credits

GPL-3.0-or-later — see [LICENSE](LICENSE). Copyright © 2026 OLLAMA123 and Sollama123. Top Frame contains no code from Dimble (GPL-3.0), PingBar (MIT) or Stats (MIT); it reimplements their ideas in Rust. Thanks to their authors.
