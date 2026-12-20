+++
title = "What's new in Top Frame 5.0 — every feature in the biggest update yet"
description = "Everything Top Frame 5.0 adds: new menu bar modules, battery and system insight packs, the rules engine with webhooks, 33 verified plugins with a store, Overview drag-and-drop, 40 themes, and more."
updated = 2026-12-19
template = "page.html"
[extra]
kind = "release"
short = "What's new in 5.0"
blurb = "Everything Top Frame 5.0 adds, with the live demo of it."
h1 = "Everything new in Top Frame 5.0"
llms_title = "What's new in Top Frame 5.0"
llms_blurb = "every feature 5.0 adds: modules, insight packs, rules, webhooks, the plugin store, themes, and the live demo"
llms_order = 13
+++

Top Frame 5.0 is the biggest update yet — 4.0 was skipped on purpose, so all of it lands at once. Everything stays local-first and opt-in: nothing starts sampling, notifying or sending until you switch it on.

<p><a class="button button-dark" href="../app/index.html#mock">Open the live 5.0 demo</a> — the real dashboard, running in your browser on sample data. No install, no account. The same demo is embedded on the <a href="../">home page</a>.</p>

<iframe src="../app/index.html#mock" title="Top Frame 5.0's dashboard, live in your browser, on sample data" loading="lazy" style="width:100%;height:640px;border:1px solid var(--line);border-radius:1rem;background:var(--surface)"></iframe>

## Menu bar and its dropdown

- **Weather and air quality** in the bar and popover (Open-Meteo, no key): temperature, condition, an hourly forecast, and PM2.5 / AQI when air quality is on.
- **Time Machine** in the bar and popover: last backup, live progress, and a "stale" warning.
- **VPN session detail**: interface, address, exit location, MTU, connected time and session bytes, with the services list.
- **Wi-Fi detail**: signal, noise, link speed, channel, band and PHY, plus a roaming log (joined / roamed).
- **Bluetooth battery levels** for AirPods, mice and keyboards, and an **audio output** module with the current device and volume.
- **Next meeting, Reminders and Focus** modules — opt-in, each asking for its own macOS permission.
- **Clipboard history** (opt-in, with pin, search and clear on quit), **scratchpad** (a local note file), and **custom countdowns** ("days until" items).
- **Icon designer**: pick an SF Symbol or an emoji and a width per menu bar module.
- **Overflow**: low-priority modules collapse behind a chevron.
- **Per-app bandwidth history** (7 days, opt-in) and the **App bandwidth history** dashboard card, on top of the per-app network monitor.
- **Per-display menu bar layouts**: choose which modules each display shows.
- **Dashboard panels** wired for everything above.

## Automation

- **Rules engine**: if a metric (CPU, memory, temperature, disk, battery, ping) crosses a threshold for a sustained stretch, it can notify, run a shell command or Shortcut (double opt-in), set a charge limit or switch DNS.
- **Rules v2 conditions**: weekdays, a local time window (wraps midnight), on battery or on the charger, the joined Wi-Fi network (SSID — "at the office" rules), and an external display. **Eight starter templates** are included.
- **Outgoing webhooks**: POST JSON for alerts, rule fires, low battery and mode changes to up to eight URLs, with an event filter, optional HMAC-SHA256 signing, three attempts with backoff, a bounded queue and a Test button. Nothing is ever sent until you add a URL.
- **CLI and `topframe://` verbs** for the new pieces (`topframe insights`, `topframe battery-insights`, `topframe rules`, `topframe webhooks`, `topframe bar-rects`, `topframe plugin … clear-cache`), and the documented CLI commands that were missing are now registered.

## Battery

- **Battery insights card and pack**: charger wattage and a slow-charger warning, a live charge-rate graph (W in/out, kWh per session), sleep/wake diagnostics (why it woke, top wake reasons), an overnight drain report, and an aging forecast (projected health at 12/24 months).
- **Smart charging**: hold at the charge limit and add one top-up so the pack is full by a time you set; pauses a hot pack above 35 °C.
- **Calibration log and reminder**: a calibration entry with dates and capacity, and a quiet reminder on the cadence you choose.
- **"Let it drain" nudge and battery advice**: a plain recommendation from time-at-high-charge and heat, tailored to whether this Mac can hold a charge limit.
- **Battery health history keeps accruing** without the full DVR.
- Settings › Battery grows a full account of the pack: charge rate, watt-hours to fill, cycles left, measured AC time, and the savings estimate opened out.

## System insight

- **System insights card and pack**: disk fill forecast ("full in N days") and the biggest growers, a plain-words SMART verdict, thermal history (throttle events), a memory leak hunter (monotonic RSS growth), a crash digest from DiagnosticReports, and a listening-ports list with "new port opened" events.
- **Energy attribution**: which apps are draining the battery, with estimated watts and GPU use.
- **Per-app network monitor**: live bytes per app and per-connection "Other".
- **Focus / energy profiles**: one-click Performance / Silent / Battery profiles that change Spotlight, Time Machine and other knobs and put back what they changed (also on quit).
- **Timeline replay**, opt-in and off by default: scrub recorded history back and forth.
- **Power helper via SMAppService**, with the LaunchDaemon fallback; the dashboard shows its backend and whether it is current.

## Plugins and the verified plugin store

- **33 bundled plugins**, all local and sandboxed, all listed in the new **plugin store in Settings** with search, install, enable, run, remove and clear-cache: system and hardware monitors (battery, battery-plus, disk-free, fan-speed, thermal, uptime-load, cpu-arch, gpu-load, memory-pressure, swap-used, iostat-disk, macos-version), security (sip-status, firewall-state), network (public-ip, tls-expiry, docker-ps, port-check, tailscale-status, pihole-stats, network-interfaces), developer (github-ci, github-notifications, hackernews, rss-unread, brew-outdated, json-api, crypto-price, stocks-watch, daylight, moon-phase, backup-age), and **ask-my-mac** (your history in plain language).
- A declared, read-only **`data` permission** for the app data directory, refused for pasted blobs and the gallery.
- **Plugin authoring kit**: an authoring prompt, a starter template and a lint script to check a plugin folder before sharing it.
- **Every plugin in the store is verified**: each one ships with Top Frame, passes the plugin lint in CI (manifest rules, sandboxed run, output rows, no secret-looking output, store metadata: quality, RAM, category, icon and a README) and is tested with the other store plugins. Plugins you install from outside the store stay your own responsibility.
- Store cards and the detail page say so: a **✓ Verified** badge, and **+0 MB RAM** — a plugin is a short script that runs and exits, so Top Frame's own memory does not change.
- **Remove from the store detail page**, so a plugin can be installed, reinstalled and removed in one click each from where you found it.

## Overview: arrange, customize, more stats

- **Rearrange the Overview by dragging.** Drag a card by its header (or its grip) and drag any tile left, right, up or down — tiles sit in a wrapping grid. The item moves live under the pointer and the order is saved on this Mac. With a card's grip or a tile focused, the **arrow keys** move it too.
- **Customize without leaving the Overview.** The **Customize** button opens a panel under the view bar: every tile and card as a chip (changes apply at once), a line on how arranging works, and **Reset layout**. **Open Dashboard settings** is still one click away.
- The **Calendar & Focus** card joins the reorderable cards.
- **More stats on a click.** Click a tile, or double-click a card's header, and its figures spring out in a sheet over the Overview — CPU user / system / idle, load, cores, temperature and uptime; memory used / app / wired / compressed / cached / free and swap; every volume for disk; each ping target's average, min, max, jitter and loss; Wi-Fi link rate, noise, channel and roaming; the battery's health, cycles, temperature, adapter and power flow; weather hourly, air quality and more. Escape, a click outside or **Close** puts it away, and focus returns to where it was.
- **Find a card** (⌘F on the Overview, or the palette): type a name, press Enter, and that card's stats open straight away. **Layout presets** in the Customize panel save the view, tiles, cards and both orders under a name (Travel, Desk…) and bring the arrangement back in one click, or remove it.
- **Pin palette commands** — the star on any command keeps it at the top of an empty palette and ranks it higher in a search. Pins are kept on this Mac.
- **What's new** in Settings › About: the bundled changelog opens right in the window.

## Themes, snow and Christmas

- **Five more themes**, 38 built in (40 with the two winter ones below): **Bubbly** (candy-bright light), **Sunrise** (warm morning light), **Sakura** (blossom pink), **Aurora** (northern-lights dark) and **Cocoa** (warm winter dark). Each has its own `Theme: …` command in the palette.
- **Two winter themes, 40 built in**: **Gingerbread** (warm cookie-light) and **Frosted** (icy light blue).
- **A shorter theme grid**: Settings › Appearance now shows fifteen featured themes (System, Graphite, High Contrast, Midnight, Nord, Dracula, Solarized Light, Solarized Dark, Catppuccin Latte, Catppuccin Mocha, Tokyo Night, Gruvbox, Rosé Pine, Monokai, Ocean) and a **More themes (25)** button that opens a sheet with the other twenty-five. The theme in use always stays visible in the grid, and all forty keep their `Theme: …` palette commands.
- **Theme during a Focus**: pick a theme in Settings › Appearance and the whole window switches to it while any Focus (Work, Sleep…) is running on the Mac, then returns to your own theme when it ends.
- **Appearance on a schedule**: besides Follow the Mac, Light and Dark, Appearance can flip by itself — dark from 20:00 until 07:00 by default, with two time fields to pick both times. It is re-checked every 20 seconds, so an open window switches over on its own.
- **Snow**: a switch in Settings › Appearance (and the palette) that drifts a few dozen flakes down the window using transform and opacity only, so the compositor does the work. Off by default and hidden under Reduce Motion.
- **Festive mode** in the command palette: one command turns Snow and the Christmas lights on together (and the same command turns both off).

## Accessibility, polish and fixes

- **VoiceOver and keyboard pass** across the dashboard, including the full WAI-ARIA tabs pattern, and accessible names on every control.
- **Reduce Motion and Increase Contrast** are honoured, and text size goes up to 200% (90–200%).
- Resetting a settings section now says what it reset and redraws the section at once; the dashboard says when the power helper is installed but not the current backend, and when the network monitor is monitor-only.
- The plugin sandbox now reads the timezone database when the app runs it, so dates are local rather than UTC.
- **An independent two-batch source review** of the 5.0 snapshot (Rust backend + UI, plugins, scripts and docs) found and fixed more bugs before release: safer lid dry-run tests, scheduled-power cancel/repeat handling, staged plugin reinstall, per-app history accuracy, boot-volume disk forecast, rule measurement requests, and a long list of UI, installer and plugin-script fixes.
- Documentation: a plugin authoring kit, launch kit, outreach runbook, and an updated roadmap.

## Get Top Frame 5.0

Top Frame is free and open source (GPL-3.0-or-later), with no account and no telemetry. Download the macOS app from the [latest release](https://github.com/top-frame/top-frame/releases/latest) or the button on the [home page](../), or install with Homebrew. The **full changelog** is in [CHANGELOG.md](https://github.com/top-frame/top-frame/blob/main/CHANGELOG.md).
