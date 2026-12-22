<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src-tauri/icons/128x128@2x.png">
    <img src="src-tauri/icons/dock-light.png" width="112" alt="Top Frame app icon">
  </picture>
</p>

<h1 align="center">Top Frame</h1>

<p align="center">
  <b>One small, free app for the Mac menu bar.</b><br>
  Hide the icons you never use, watch your Mac and your network, and keep it awake when it matters.
</p>

<p align="center">
  <a href="https://github.com/top-frame/top-frame/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/top-frame/top-frame?label=download&color=0a84ff"></a>
  <img alt="macOS 12 or later, Apple silicon and Intel" src="https://img.shields.io/badge/macOS-12%2B%20%C2%B7%20Apple%20silicon%20and%20Intel-blue">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-green"></a>
  <a href="https://github.com/top-frame/top-frame/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/top-frame/top-frame/actions/workflows/ci.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="https://top-frame.github.io/top-frame/"><b>Website</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#set-up-in-two-minutes">Set up</a> ·
  <a href="#what-it-does">Features</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="web/static/shots/menubar.webp" width="720" alt="A Mac menu bar with Top Frame running: the chevron for hidden icons, then live CPU, memory and ping readings">
</p>
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="web/static/shots/overview-dark.webp">
    <img src="web/static/shots/overview-light.webp" width="380" alt="The Top Frame dashboard: what needs attention, four switches, and tiles for CPU, memory, network, ping, disk, battery, temperature and Wi-Fi">
  </picture><br>
  <sub>The dashboard of the 5.0 beta, with sample data. 2.9 does the same jobs with an older design.</sub>
</p>

Top Frame does the everyday jobs of four menu bar apps: hiding icons, showing system and network readings, keeping the
Mac awake, and looking after the battery. It has no account, no telemetry and no price.

**Two versions.** The download is the stable **2.9**. **5.0** is in [beta](https://github.com/top-frame/top-frame/releases)
and adds weather, meetings, automation rules and 34 plugins. What needs 5.0 is marked below.

## Install

**With [Homebrew](https://brew.sh)** (recommended, no security warning):

```bash
brew tap top-frame/top-frame https://github.com/top-frame/top-frame
brew install --cask top-frame/top-frame/top-frame
```

**With one command.** It downloads the latest release, checks its SHA-256 and puts it in Applications:

```bash
curl -fsSL https://raw.githubusercontent.com/top-frame/top-frame/main/scripts/install.sh | bash
```

**By hand.** Get the `.dmg` from the [latest release](https://github.com/top-frame/top-frame/releases/latest) and drag
Top Frame to Applications. macOS will then block the first start, because the project does not pay for Apple's
notarization. [Here is how to open it](#macos-says-the-app-is-damaged-or-cannot-be-opened).

After that, Top Frame updates itself (Settings › General). Windows and Linux have a smaller
[preview build](docs/PLATFORMS.md).

## Set up in two minutes

1. **Start Top Frame.** Nothing in the menu bar? On macOS 26 and later, allow it once under
   **System Settings › Menu Bar**.
2. **Click a reading** to open the dashboard. Right-click it for the menu, Settings and Quit.
3. **Choose what you see.** Settings › Menu bar lists every reading. CPU, memory and ping are on at first.
4. **Hide icons** (macOS 27). Settings › Hide icons: switch it on and drag apps to **Hidden** or **Always hidden**.
   The chevron or <kbd>⌥⌘,</kbd> shows them again.
5. **Start at login.** Settings › General.

Everything else is off until you want it.

## What it does

### Hide menu bar icons

- Sort apps into **Shown**, **Hidden** and **Always hidden**. New apps stay visible until you move them.
- Show hidden icons with the chevron, the shortcut <kbd>⌥⌘,</kbd> or a middle click, or by resting the pointer in the menu bar.
- System icons such as the clock and Control Center can be hidden too.
- It needs **macOS 27** and uses a private Apple interface, so a macOS update can break it. See [Limits](#limits).

### Watch your Mac

- Processor, graphics, memory, disks, network, battery, temperatures and fans, as numbers or small graphs.
- The dashboard adds top processes, per-app network use, Wi-Fi quality, disk health and battery wear.
- Alerts when something crosses a limit you set. Optional history recording shows what happened earlier.
- *5.0:* weather, next meeting, reminders, Time Machine, Bluetooth batteries and countdowns in the menu bar.

### Watch your network

- Ping up to four hosts with loss, jitter and a quality grade. No administrator rights needed.
- DNS response times, one-click DNS servers, captive portal warning and a log of outages.
- Speed test with delay under load, so you can tell a slow line from bad Wi-Fi.

### Keep the Mac awake

- For a set time, until a clock time, or until you stop it. Also with the lid closed, on battery or power.
- Automatically: while an app runs, during calls or downloads, on a schedule, or while an AI coding agent such as
  Claude Code or Codex is working.
- **Power bank mode** charges a phone from a closed Mac and stops before the battery is empty or the Mac is hot.

### Look after the battery

- Stop charging at 80, 85, 90 or 95% (macOS 26.4 or later, using macOS's own limit), and top up to be full by a time.
- Health, charge cycles, charger power and what drains the battery.

### Shut down and automate

- Shut down or restart when the lid closes, or at a set time, with a countdown you can cancel. Both are off until you
  turn them on.
- **Modes** for gaming, work, meetings and saving battery change several things at once. [More about modes](docs/MODES.md)
- Everything works from the [command line](https://top-frame.github.io/top-frame/cli/) and `topframe://` links, so it
  fits Shortcuts and Raycast. The `topframe` command [has to be set up once](https://top-frame.github.io/top-frame/cli/). A local [MCP](https://modelcontextprotocol.io) server lets AI tools read the status.
- *5.0:* rules ("when the CPU stays above 90%, notify me"), webhooks, and 34 [plugins](docs/PLUGINS.md) such as Docker,
  GitHub, Pi-hole and stocks. Plugins run in a sandbox.

## Troubleshooting

### macOS says the app is "damaged" or cannot be opened

The download is fine. macOS shows this for apps that Apple has not notarized. Move Top Frame to Applications, then
either install [with Homebrew](#install), or run this once in Terminal and open the app again:

```bash
xattr -dr com.apple.quarantine "/Applications/Top Frame.app"
```

It removes the "downloaded from the internet" mark from this one app. To be sure you have the original file first,
compare its checksum with `SHA256SUMS.txt` on the release page: `shasum -a 256 ~/Downloads/Top-Frame-*.dmg`.

### Nothing appears in the menu bar

- macOS 26 and later: allow Top Frame under **System Settings › Menu Bar**.
- The menu bar may be full. macOS leaves out what does not fit, without a word. Choose fewer readings in
  Settings › Menu bar. Opening Top Frame again from Applications brings up the dashboard.

### Hidden icons do not come back, or hover does nothing

- <kbd>⌃⌥⌘,</kbd> or `topframe reveal-all` shows every icon. So does quitting Top Frame.
- Hover, middle click and "hide when I click elsewhere" need **Input Monitoring**. The shortcuts and the chevron do not.

### Something else

`topframe doctor` prints a diagnosis. [Report a problem](https://github.com/top-frame/top-frame/issues/new/choose) with
its output, your Mac model and macOS version. More answers are on the
[help page](https://top-frame.github.io/top-frame/help/).

## Permissions

Top Frame works without any of these. macOS asks when you turn on the feature that needs one.

| Permission | What needs it |
| --- | --- |
| Menu Bar (macOS 26 and later) | Showing anything in the menu bar |
| Input Monitoring | Showing hidden icons on hover or middle click, hiding them when you click elsewhere |
| Location Services | The name of your Wi-Fi network. macOS ties the two together; your location is never read |
| Calendars, Reminders *(5.0)* | The Next meeting and Reminders readings. Read only |
| Full Disk Access *(5.0)* | Only the Focus reading |
| Your password, once | Installing the **power helper**: closed lid, shutting down, Low Power Mode. Changing DNS asks every time |

The power helper is a small background service that runs as administrator and accepts only a
[fixed list of commands](docs/SECURITY_ARCHITECTURE.md). Remove it in Settings › Shut down.

## Privacy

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
it on. [How the app is built and what each part may do](docs/SECURITY_ARCHITECTURE.md) ·
[Report a vulnerability](SECURITY.md)

## Limits

- **Hiding icons is experimental.** It works per app, needs macOS 27, and relies on a private interface that Apple can
  change. A few Control Center items disappear while icons are hidden and return afterwards.
- **Not notarized.** See [above](#macos-says-the-app-is-damaged-or-cannot-be-opened).
- **Tested on Apple silicon.** The app also contains an Intel version, which has not been tried on real hardware.
- **Windows and Linux are previews**: one tray icon, fewer readings, no plugins, tested only by automated checks.
- Notifications appear as "Script Editor". Fan speed is shown, never changed.

## How it compares

Top Frame covers the main jobs of Bartender or Ice, Stats or iStat Menus, Amphetamine and AlDente. Each of them goes
deeper in its own field. The [comparison](docs/COMPARISON.md) lists what is missing here.

It is small because the menu bar part is native Rust without a browser inside. The dashboard is a separate process
that ends when you close it. The idle app uses about 20 MB of memory: [measurements](docs/RAM.md).

## Documentation

| | |
| --- | --- |
| **Use it** | [Guides](https://top-frame.github.io/top-frame/guides/) · [Command line](https://top-frame.github.io/top-frame/cli/) · [Modes](docs/MODES.md) · [Themes](docs/THEMES.md) · [Ask My Mac](ASK-MY-MAC.md) |
| **Extend it** | [Plugins](docs/PLUGINS.md) · [Write a plugin](docs/PLUGIN-AUTHORING.md) · [Connect your own app](docs/MAKING-YOUR-APP-COMPATIBLE.md) · [Apps that work](docs/COMPATIBLE-APPS.md) |
| **Understand it** | [Architecture](docs/ARCHITECTURE.md) · [Security](docs/SECURITY_ARCHITECTURE.md) · [Memory and CPU](docs/RAM.md) · [Windows and Linux](docs/PLATFORMS.md) |
| **Take part** | [Contributing](CONTRIBUTING.md) · [Roadmap](ROADMAP.md) · [Ideas for Top Frame 2](docs/TOP-FRAME-2.md) · [Discussions](https://github.com/top-frame/top-frame/discussions) |

Build it yourself (needs [Rust](https://rustup.rs), Node and the Xcode command line tools):

```bash
git clone https://github.com/top-frame/top-frame && cd top-frame
npm install && npm run tauri build
```

## License and credits

GPL-3.0-or-later, see [LICENSE](LICENSE). Copyright © 2026 [OLLAMA123](https://github.com/OLLAMA123) and
[Sollama123](https://github.com/Sollama123). Top Frame contains no code from Dimble (GPL-3.0), PingBar (MIT) or Stats
(MIT). It implements their ideas anew in Rust. Thanks to their authors.
