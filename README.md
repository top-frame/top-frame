<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src-tauri/icons/128x128@2x.png">
    <img src="src-tauri/icons/dock-light.png" width="120" alt="Top Frame app icon">
  </picture>
</p>

<h1 align="center">Top Frame</h1>

<p align="center">
  <b>A lightweight macOS menu bar monitor &amp; manager.</b><br>
  Hide menu bar icons, watch every stat, and see your network — free, open source, and about 19–22 MB idle.<br>
  Built and maintained by <a href="https://github.com/OLLAMA123">@OLLAMA123</a> and <a href="https://github.com/Sollama123">@Sollama123</a>.
</p>

<p align="center">
  <a href="https://github.com/top-frame/top-frame/releases/latest"><img alt="Download the latest release" src="https://img.shields.io/github/v/release/top-frame/top-frame?label=download&color=0a84ff"></a>
  <img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-green">
  <img alt="macOS 12+" src="https://img.shields.io/badge/macOS-12%2B-blue">
  <img alt="Universal: Apple silicon and Intel" src="https://img.shields.io/badge/universal-arm64%20%2B%20x86__64-8e8e93">
  <img alt="About 19–22 MB of RAM while idle" src="https://img.shields.io/badge/RAM-19--22%20MB%20idle-a284ff">
  <a href="https://github.com/top-frame/top-frame/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/top-frame/top-frame/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/top-frame/top-frame/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/top-frame/top-frame/total?color=30d158"></a>
  <a href="https://github.com/top-frame/top-frame/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/top-frame/top-frame?color=ff9f0a"></a>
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
  <a href="#top-frame-2">Top Frame 2</a>
</p>

<p align="center">
  <img src="docs/screenshots/demo.gif" width="620" alt="Top Frame menu bar app for Mac: menu bar items, Activity Rings, spring animations, the command palette and the simple view, on macOS">
</p>

**Top Frame is a free, open-source menu bar app for Mac.** It hides menu bar icons (macOS 27; a free [Bartender alternative](docs/COMPARISON.md)), works as a system monitor (an iStat Menus and Stats alternative) and shows CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures in the menu bar, pings your hosts, measures DNS and packet loss, keeps your Mac awake, caps battery charge and can act when you close the lid. No account, no telemetry, no subscription. [Website](https://top-frame.github.io/top-frame/) · [Install](#install) · [FAQ](#faq)

The install is one command — [Homebrew](https://brew.sh) is the recommended, default path and clears the quarantine so you never see a “Top Frame is damaged” dialog:

```bash
brew tap top-frame/top-frame https://github.com/top-frame/top-frame
brew trust top-frame/top-frame          # once; Homebrew 7 requires it for a third-party tap
brew install --cask top-frame/top-frame/top-frame
```

Prefer a raw download? The [releases page](https://github.com/top-frame/top-frame/releases) has the DMG and a ZIP, with the manual first-open steps under [Install](#install).

> Built in Rust with a native AppKit menu bar process and an on-demand Tauri dashboard. **No web view ever runs at idle** — the menu bar process is Rust and status items only.

---

## Top Frame 2 — what could come next

Top Frame 5.0 is the last major release of Top Frame 1. Here is the direction we are exploring for
**Top Frame 2**, the next generation expected in early 2027 — still tiny (about 20 MB idle for the
core), local-first, opt-in and GPL-3.0. **These are rough concept prototypes drawn for the concept,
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

**[Read the full vision and all eight prototypes → docs/TOP-FRAME-2.md](docs/TOP-FRAME-2.md)** ·
[see it on the website](https://top-frame.github.io/top-frame/#top-frame-2) ·
[the build plan — 25 prototypes, 62 more ideas, 36 mockups (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf) ·
[tell us what to build](https://github.com/top-frame/top-frame/discussions).

---

## What's new in 2.7

**2.7.0 rolls every build from 2.3 to 2.6 into the one version to install** and adds no features of
its own: the **VPN** as a menu bar stat and a dashboard card, the full **battery** account in
Settings, **plugins** that describe and place themselves, the **hide-icons** fixes, a tidied
**Settings**, and a **new website** built from the app's own front end ([release notes](CHANGELOG.md#270)).
Everything before it — instant icon hiding, the reliability backlog and the Windows and Linux
previews — is in [the changelog](CHANGELOG.md).

## Folders, modes and the local MCP bridge (since 1.0)

Create menu bar folders and display-triggered layout snapshots under **Settings → Hide Icons**.
Use **Tools → Modes** or `topframe mode` for temporary monitoring and power presets. **Settings › Plugins**
opens with a store of **verified** plugins that ship with the app — checked by `scripts/plugin-lint.sh`
in CI, run under the app's sandbox, tested with each other, **+0 MB to Top Frame** and one click to
install or remove — and also manages [locally installed plugins and app bridges](docs/PLUGINS.md)
(those you add yourself are not verified). **Settings › System history**
shows recorded system history once you turn it on.

The local bridge is available through `topframe mcp`. The default five tools read machine status
over stdio. Optional writes require the Settings toggle, a token from `topframe mcp token` provided
in `TOPFRAME_MCP_TOKEN`, and a confirmation on the Mac for every write. See [Modes](docs/MODES.md)
and [the release notes](CHANGELOG.md#100).

## Why Top Frame

- **One app instead of four.** The calm menu bar of Dimble, the network and DNS view of PingBar and the system monitor of Stats, plus keep-awake, a charge limit and a lid action.
- **Tiny by design.** About **19–22 MB** of memory while idle, no web view until you open the dashboard, and the dashboard is a separate process that exits when you close it.
- **Private.** No account, no telemetry. Settings and recorded history stay on your Mac; the app's outbound requests are listed under [Privacy & security](#privacy--security).
- **Free and open.** GPL-3.0-or-later. It reimplements ideas from other open-source apps in Rust — see [Credits](#license--credits).

---

## Screenshots

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-light.png" width="380" alt="Top Frame Overview in light mode: Activity Rings, CPU and memory cards">
      <br><sub><b>Dashboard · Light</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/overview-dark.png" width="380" alt="Top Frame Overview in dark mode: Activity Rings, CPU and memory cards">
      <br><sub><b>Dashboard · Dark</b></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/command-palette-dark.png" width="380" alt="Top Frame command palette (⌘K) searching for keep awake">
      <br><sub><b>Command palette (⌘K)</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/network-dark.png" width="380" alt="Top Frame Network tab: ping latency, packet loss, jitter and DNS latency">
      <br><sub><b>Network tab</b></sub>
    </td>
  </tr>
</table>

<table align="center">
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-light.png" width="380" alt="Top Frame Settings in light mode, with line icons and an accent-tinted selection in the sidebar">
      <br><sub><b>Settings · Light</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-dark.png" width="380" alt="Top Frame Settings in dark mode">
      <br><sub><b>Settings · Dark</b></sub>
    </td>
  </tr>
</table>

### The menu bar, up close

<p align="center">
  <img src="docs/screenshots/menubar-real.png" width="720" alt="A real macOS menu bar with Top Frame running: the chevron that reveals hidden icons, live CPU, memory and ping readings, the battery and Wi-Fi icons, and the clock">
  <br><sub><b>A real menu bar capture</b> — the chevron, live CPU / memory / ping readings and the clock, with Top Frame running.</sub>
</p>

<p align="center"><em>Screenshots use sample data. The bar's own look follows your wallpaper and system theme.</em></p>

---

## Small by design

Top Frame is deliberately small. The menu bar process never loads a web view; it is Rust plus AppKit status items. Clicking an item starts a **second, short-lived process** for the dashboard, which exits — with its WebKit helpers and every byte they held — when you close the window.

| | Measured on an M3 Max, macOS 27.2 |
|---|---|
| **Tray process, idle** | **19–22 MB**, 9 threads |
| **Web views at idle** | **0** |
| **Dashboard** | separate process, about 23 MB while open, gone when closed |
| **CPU** | about 2% of one core with three live graph items; about 0.3% with one text item |

- **Sampling is selective.** Sensors, Wi-Fi, Bluetooth and process data are sampled when a dashboard, menu module, alert or recording requests them. History lives in fixed-size ring buffers, and the heap is trimmed back to the OS after start-up and every close.
- **Graphs are plain Rust.** Status items are 36 px template images drawn without a font, image or chart library, redrawn at most every 6 s.

Details and the measurement method: [docs/RAM.md](docs/RAM.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

## Core modules

Five pillars. Each one is a click away in the dashboard, and every value can live in the menu bar.

### 1. System & Sensor Monitor

- **CPU**: total, user / system / idle, per-core grouped into efficiency and performance cores, load average, uptime and temperature.
- **Memory**: App / Wired / Compressed / Cached / Free exactly as Activity Monitor counts them, swap, pressure level.
- **GPU**: utilization (and temperature where the Mac exposes a GPU sensor). **Disks**: usage, read/write speed, SMART health, top disk processes.
- **Network**: download/upload with history and today's usage, interface addresses, optional public IP, and Wi-Fi signal, noise, link speed, channel and band.
- **Battery**: level, state, time left, draw, charger wattage, maximum capacity, cycles and temperature, with a **cycle-care** estimate of the cycles avoided by running from the adapter.
- **Sensors**: grouped temperatures, **Bluetooth** peripheral batteries, and **Clocks** for any time zones. Plus **Power & fans** (fan speeds, whole-Mac power, voltages, currents, cluster and GPU clocks).
- **Widgets per module**: history bars, history line, bar, ring, pie or number only, and a global **Numbers only** switch. One item per module or one combined item.
- **Dashboard**: a **Simple** view of large or compact number tiles (click one for its card) and a **Detailed** view of cards; pick which in Settings › Dashboard.

### 2. Ping, DNS & Network

- ICMP latency to up to four hosts, **no root needed**, with optional `tcp:host:443` probes for hosts that drop ping.
- Packet loss (passive or active), jitter, min / avg / max, a quality grade and a sparkline with loss marks.
- **DNS**: when resolver probing is on, latency checks go to the system resolver and the built-in public resolvers 1.1.1.1, 8.8.8.8 and 9.9.9.9. DNS settings also offer one-click presets (Cloudflare, Google, Quad9, 114DNS, **dnscrypt-proxy**), custom servers and cache flush.
- **Captive portal** detection with an "Open login" button and optional DNS auto-revert; an **outage log** that survives restarts.
- **Status dot** (PingBar-style): centre colour is latency, ring is packet loss, with amber and red loss thresholds.
- **Speed test** (`networkQuality`): download/upload, latency under load, a bufferbloat grade and a verdict (Wi-Fi link vs internet line). **Per-app data usage** for today / 7 / 30 days, with CSV or JSON export.
- **Network tools**: port check, DNS lookup, Wake-on-LAN, plus the router and an active VPN.

### 3. Smart Keep Awake

- Sessions of any length up to 24 h, until a clock time (type `18:30`) or open-ended — from the dashboard, the menu, `topframe awake 30` or `topframe://awake?minutes=30`. Optionally let the display sleep.
- **Triggers**: on the power adapter, above a battery level, while the CPU is busy, while chosen apps run, on chosen Wi-Fi networks, with an external display, during a download, on a call, while audio plays, or on a weekly schedule.
- **AI agents**: stays awake while Claude Code, OpenCode, Kilo Code, Codex, Gemini CLI or Aider is working, then lets the Mac sleep once it is done — with a notification. Agents can keep working with the lid closed.
- **Keep awake with the lid closed** uses macOS's built-in, process-scoped sleep assertion, not an administrator helper. Closed-lid operation requires AC power and a Mac in its supported clamshell setup (external display and input devices); otherwise macOS can still put the Mac to sleep. The assertion ends with the session, including when its timer expires.
- **Power bank mode**: charge a phone from a Mac sitting lid-closed in a bag. Keeps the ports powered, sleeps the screen, turns on Low Power Mode, quiets Top Frame and stops on a battery floor or a CPU-temperature limit.

### 4. Menu Bar Manager

- **Hide icons** (macOS 27, experimental): pick the apps to hide; everything else stays. **Visible / Hidden / Always hidden** sections per app, like Dimble, and for the clock, Control Center and the other system items, or switch off **Keep other apps visible** to hide every app not in Visible.
- Reveal with the **chevron** (click toggles, double-click reveals everything), **⌥⌘,**, **⌃⌥⌘,**, **hover**, middle click, or the menu. Hide again after a delay or when you click elsewhere.
- **Nine chevron styles** (line, circle, grid, panel, two dots…) and a one-click **icon spacing** choice (Tight / Compact / Roomy / macOS default).
- **Layout editor** with app icons and drag-and-drop; per-app `topframe move`. Extras: app launchers, Shortcut buttons, separators, AirDrop and Lock screen items.
- **Date**, **Today**, **Load average** and a **Privacy** indicator (● CAM / ● MIC only while the camera or microphone is in use).

### 5. Power & Lid Utilities

- **Charge limit**: stop charging at 80 / 85 / 90 / 95% (macOS 26.4+ uses macOS's own limit, so it holds while asleep and needs no password), or charge to 100% once before a trip.
- **Lid action**: closing the lid powers off, restarts, or does a hard shut down / restart — with a countdown (opening the lid cancels), conditions (battery/adapter/external display), presets and a dry run. **Armed at every launch once the power helper is installed** (turn off *Arm again every time Top Frame starts* to keep it off after a restart). An optional **hook script** runs as you, never as admin.
- The optional **root helper** is installed only when you explicitly arm the lid action or turn on power bank mode; it runs only allow-listed commands. See [docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md).
- **Mac toolbox**: toggle Dark Mode, desktop icons and hidden files; restart Finder or the Dock; screen saver; mute the mic; eject external disks; Time Machine status. **Sleep display** / **Sleep Mac**.

---

## Install

Top Frame is ad-hoc signed, not notarized, so macOS may warn about a downloaded app. Homebrew and the one-command script clear that for you — you will not see the "Top Frame is damaged" dialog.

### Install Top Frame with Homebrew (recommended)

```bash
brew tap top-frame/top-frame https://github.com/top-frame/top-frame
brew trust top-frame/top-frame          # once; Homebrew 7 requires it for a third-party tap
brew install --cask top-frame/top-frame/top-frame
```

The cask clears the download quarantine in a postflight step, so there is no "Open Anyway" detour. Updates keep working after the one-time `brew trust`.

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

Windows and Linux builds ship from the release that adds them, next to the dmg. They run a smaller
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

macOS 26 and later ask you to allow every app's menu bar items under **System Settings › Menu Bar**. If nothing appears, that is the reason — Settings › Top Frame has a shortcut button. A full menu bar also hides the newest items.

</details>

<details>
<summary><b>Optional <code>topframe</code> command, auto-updates and moving the app</b></summary>

Set up the `topframe` command:

```bash
ln -sf "/Applications/Top Frame.app/Contents/MacOS/barwatch" /opt/homebrew/bin/topframe
```

If you move the app manually, toggle **Launch at login** off and back on to refresh its path.

</details>

---

## How it compares to Bartender, Ice and iStat Menus

Top Frame is a free alternative to Bartender, Ice, iStat Menus, Stats, Amphetamine and AlDente in one native app.

| | Bartender + iStat + Amphetamine + AlDente | Top Frame |
|---|---|---|
| **Cost** | ~$35+ in licences | **Free, GPL-3.0 open source** |
| **Memory** | ~250+ MB across four apps | **About 19–22 MB idle** |
| **Privacy** | Separate accounts and telemetry settings | **Zero telemetry, no account** |
| **Menu bar hiding** | Mature, animated | Experimental (macOS 27), per app |

Feature-by-feature tables against **Dimble, PingBar, Stats, iStat Menus, Amphetamine and AlDente** are in **[docs/COMPARISON.md](docs/COMPARISON.md)**.

---

## Deep dives

<details>
<summary><b>Command line and <code>topframe://</code> URLs</b></summary>

Everything is scriptable for Shortcuts, Raycast or BetterTouchTool:

```bash
topframe toggle | hide | reveal | reveal-all | open | settings
topframe awake on | off          topframe timer 25 | stop | status | pause | resume
topframe charge 80 | off | full  (battery charge limit)
topframe pause | resume | status | stats | quit
topframe pomodoro [work [break [rounds]]] | off
topframe powerbank on | off      topframe lid on | off | 60 | skip | cancel | status
topframe search <text>           topframe separator add | remove
topframe layout [set JSON|FILE]  topframe move <app> visible|hidden|always-hidden|forget
open "topframe://toggle"         open "topframe://timer?minutes=25"
```

`topframe status` prints JSON — the current modes plus a compact system snapshot (`cpu`, `mem_*`, `disk_*`, `net_*`, `battery`, `wifi`, `vpn`, thermal) and the first ping target. It is the `system_snapshot` primitive the local MCP bridge exposes.

Any web page can open a `topframe://` link, so links cannot arm the lid action or change the charge limit (disarming, skipping and cancelling work); use the menu or the command line for those.

</details>

<details>
<summary><b>The 40 themes</b></summary>

Settings › Appearance ships **40 themes** — fifteen in its theme grid (System, Graphite, High Contrast, Midnight, Nord, Dracula, Solarized Light, Solarized Dark, Catppuccin Latte, Catppuccin Mocha, Tokyo Night, Gruvbox, Rosé Pine, Monokai, Ocean) and the other twenty-five behind its **More themes** button, with the theme in use always shown in the grid. All forty: System, Graphite, High Contrast, Midnight, Nord, Dracula, Solarized Light, Solarized Dark, Catppuccin Latte, Catppuccin Mocha, Tokyo Night, Gruvbox, Rosé Pine, Monokai, Ocean, Forest, Sunset, Paper, Candy Cane, Snowfall, Evergreen, Midnight Gold, String Lights, Nord Light, Gruvbox Light, Synthwave ’84, Kanagawa, Everforest, Ayu Mirage, Solar Flare, OLED Pure Black, Matcha, Blueprint, Bubbly, Sunrise, Sakura, Aurora, Cocoa, Gingerbread and Frosted. Each recolours the dashboard and settings (cards, rings, graphs and chips), and each has a `Theme: …` command in the palette.

There is also an accent colour (nine swatches or any colour), text size (90–125%), a compact density, custom themes you export/edit/apply as JSON, **Christmas lights** — a switchable string of twinkling bulbs across the top of the window — and **Snow** — a switchable, compositor-only snowfall across the window; both off by default.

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

Install Top Frame, open Settings › Hide icons, switch hiding on and drag the apps you want gone into Hidden or Always hidden — the rest stay visible. Reveal with the chevron, ⌥⌘, or the command palette (⌘K). Needs macOS 27 (hiding uses a private macOS 27 API, so it is experimental).

### Is Top Frame a Bartender or Ice alternative?

Yes for hiding icons, though that part is still experimental while Bartender's is mature. It also replaces a system monitor (Stats / iStat Menus), a ping and DNS monitor (PingBar), a keep-awake app (Amphetamine) and a charge limiter (AlDente).

### How much memory and battery does it use?

About 19–22 MB with the dashboard closed in the release-candidate measurements. The dashboard is a separate process that exits when you close it. See [docs/RAM.md](docs/RAM.md).

### Does it work on Apple Silicon and Intel?

Yes, every release is a universal app. Monitoring works on macOS 12 and later, including macOS 26; hiding icons needs macOS 27. On macOS 26 and later, allow Top Frame under System Settings › Menu Bar or nothing appears. Release builds have only been tested on arm64.

### Does it collect data?

No. No telemetry and no account. The only traffic is the probes and checks listed under [Privacy & security](#privacy--security).

### Is there a free alternative to iStat Menus or Stats?

Yes. Top Frame shows CPU, GPU, memory, disk, network, battery and temperatures in the menu bar, with per-module graphs. See [docs/COMPARISON.md](docs/COMPARISON.md).

### Top Frame's icons do not appear in the menu bar

On macOS 26 and later, allow Top Frame under System Settings › Menu Bar; Settings › Top Frame has a shortcut button. A full menu bar also hides the newest items, so show fewer modules.

---

## Privacy & security

Settings and recorded history stay on your Mac. Top Frame has no telemetry or account; these are the network requests it makes:

- ICMP / TCP probes to the targets you configure;
- DNS latency checks to your system resolver and the built-in public resolvers `1.1.1.1`, `8.8.8.8` and `9.9.9.9`, every 20 seconds while **Probe DNS resolvers** is on (on by default). This fixed probe list is not the same as the DNS servers configured for macOS;
- an HTTP request to `captive.apple.com` once a minute for portal detection (switch off in Settings);
- `api.ipify.org` over HTTPS every 10 minutes **only if** you turn on "Show public IP";
- `ipinfo.io` for the VPN exit IP and approximate city/country every 15 minutes while a VPN is connected and VPN location is enabled (on by default; switch it off in Settings);
- `api.github.com` every 6 hours while automatic update checks are enabled (on by default), and when you check for updates manually. Turn off automatic checks in Settings to stop the scheduled requests; `github.com` serves a release download only when you choose to install an available update.
- `raw.githubusercontent.com` when you open the plugin gallery or install an item from it; gallery entries are checksum-pinned, not verified. The plugins in the store ship with the app and are verified: checked, sandboxed, tested with each other, and they add 0 MB to Top Frame.
- your own **alert webhook** (https only, off by default): each notice Top Frame shows is posted there as JSON with its title, text and time. The address is passed to `curl` on stdin, never on the command line.
- A plugin whose manifest grants `permissions.network` can make network requests while it runs; enabled plugins run at their configured interval, even when the dashboard is closed. Plugins have no network access by default.

Changing DNS or flushing the cache goes through macOS's own administrator dialog. Top Frame never stores a password. The tray and UI processes talk over a Unix socket (mode 0600) in the temp folder; Linux includes your UID in the socket filename to keep separate users isolated. The optional root helper is installed only when you explicitly enable Lid Action or Power Bank mode, and is never required for monitoring, ping or icon hiding.

How the pieces fit together, and what each process is allowed to do: **[docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md)**. To report a vulnerability privately, see [SECURITY.md](SECURITY.md).

---

## Transparency and limits

- **Icon hiding is experimental.** It uses a private macOS 27 API (`MenuBarClientCore` assessment mode, the same mechanism Dimble relies on). The call is accepted on macOS 27.2.1 and the Hidden / Revealed / All switching works, but the visual result — including whether Top Frame's own items stay visible while others are hidden — is **not fully verified** by the author (no screen-recording or accessibility access while developing). Hotkeys, `topframe reveal` and `topframe://reveal-all` always work even if the icons are gone. Apple may change the API in any point release. Hiding can only work per app, as in Dimble, and running from an unbundled dev binary has no bundle id and hides its own items too.
- **Not notarized.** The build is ad-hoc signed; see the Gatekeeper note above.
- **Apple silicon first.** Release builds are universal but have only been tested on arm64.
- **macOS first; Windows and Linux are previews.** Since 2.0 each release ships a Windows installer (`setup.exe`, `msi`) and Linux packages (`deb`, `AppImage`). They are built and tested in CI but not yet tried by hand, and they have one tray icon, no sensors, no icon hiding, no charge control and no plugins. `topframe platform` prints what the build in front of you can actually do. See [docs/PLATFORMS.md](docs/PLATFORMS.md).
- **Some Control Center extras** (AirDrop, Focus, a running timer) are removed by macOS itself while hiding is active and return when it ends.
- **Notifications** are delivered with `osascript`, so macOS attributes them to *Script Editor*.
- **Wi-Fi network names** need a one-time Location Services permission (macOS rule); Top Frame never reads your location. Fan control is not offered.
- **Menu bar space is finite**: macOS silently drops items that do not fit. Show fewer modules or use Hide.

Found a visual problem with icon hiding, or a fix? **We want to hear it** — open the [macOS 27 visual feedback form](https://github.com/top-frame/top-frame/issues/new?template=macos27_visual_feedback.yml) or the [bug report](https://github.com/top-frame/top-frame/issues/new?template=bug_report.yml).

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
| [docs/COMPARISON.md](docs/COMPARISON.md) | Feature-by-feature parity with the apps it replaces |
| [docs/THEMES.md](docs/THEMES.md) | All 40 themes, palette by palette |
| [docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md) | Privilege model, IPC socket and the root helper |
| [docs/PLATFORMS.md](docs/PLATFORMS.md) | macOS, Windows and Linux: what is portable, the boundary contract, and the state of the port |
| [docs/PLUGINS.md](docs/PLUGINS.md) | The plugin format, and installing one by pasting JSON |
| [docs/COMPATIBLE-APPS.md](docs/COMPATIBLE-APPS.md) | Apps that work with Top Frame, and the one-word code to install each |
| [docs/TOP-BAR-COMPATIBLE.md](docs/TOP-BAR-COMPATIBLE.md) | The one-page contract for a top-bar-compatible app |
| [docs/MAKING-YOUR-APP-COMPATIBLE.md](docs/MAKING-YOUR-APP-COMPATIBLE.md) | Developer guide: make your own app show up in the menu bar — a `state` command and a URL scheme (`topframe guide`) |
| [docs/MODES.md](docs/MODES.md) | The runtime modes (Gaming, Work, Meeting, Battery Saver, Cooldown) |
| [docs/1.0-BRIEF.md](docs/1.0-BRIEF.md) | The platform build brief and prompt: folders, plugins, agent bridge |
| [docs/KNOWN-BUGS.md](docs/KNOWN-BUGS.md) | The audited bug backlog and what it cost |
| [docs/LAUNCH.md](docs/LAUNCH.md) | Launch kit: verified facts, channel rules, ready-to-paste copy and owner-only steps |
| [docs/TOP-FRAME-2.md](docs/TOP-FRAME-2.md) | Top Frame 2 vision: eight concept prototypes for the next generation (not shipping software) |
| [Top Frame 2 — The prototype plan (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf) | How Top Frame 2 would be built: 25 small prototypes in a few weeks on the existing Rust + Tauri 2 code, a long list of 62 more ideas and 36 mockups (a plan with estimates, not a commitment) |

---

## License & credits

GPL-3.0-or-later — see [LICENSE](LICENSE). Copyright © 2026 OLLAMA123 and Sollama123. Top Frame contains no code from Dimble (GPL-3.0), PingBar (MIT) or Stats (MIT); it reimplements their ideas in Rust. Thanks to their authors.
