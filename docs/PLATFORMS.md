# Platforms

Top Frame is a macOS app first. The same Rust core also builds and runs on Windows and Linux, with
a smaller feature set. This page is the honest state of each platform: what works, what is a
stand-in, and what is not there at all.

The status below is what the code and the CI workflows show. The Windows and Linux builds are
compiled, linted and unit-tested on GitHub's runners (`Platforms` workflow). They have not been
exercised by hand on a desktop session, so treat the runtime column as "expected to work, verify on
your machine" until you have run it.

## Status

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Builds, lints and passes its tests (CI) | yes | yes | yes |
| Installers | dmg | NSIS `setup.exe`, `msi` | `deb`, `AppImage` |
| Tray item | menu bar, one item per module | one tray icon, tooltip shows the bar; a click opens the dashboard next to it | one tray icon (needs a tray host); a click opens its menu, with the readings and "Open Dashboard" |
| Dashboard, settings, history, alerts, CLI, MCP | yes | yes | yes |
| CPU, memory, disk, network totals and rates | yes | yes (sysinfo) | yes (sysinfo) |
| Default gateway, interface addresses, VPN tunnel | yes | yes (`route print`, sysinfo addresses). A VPN shows when traffic leaves by an adapter whose name starts with `wg`, `tun`, `tap` or `ppp` | yes (`/proc/net/route`, sysinfo addresses), VPN as on Windows |
| Battery and power source | yes | yes (`GetSystemPowerStatus`; health, design capacity, cycles and voltage are Windows-only figures from `root\wmi`, read once per launch and left empty when the driver does not report them) | yes (`/sys/class/power_supply`; two packs count as one battery, a wireless mouse does not) |
| Notifications | yes (`osascript`) | yes (a toast, sent through PowerShell) | yes (`notify-send`, from libnotify) |
| Copy buttons | yes | yes (`clip`) | yes, with `wl-copy`, `xclip` or `xsel` installed |
| Keep awake | yes (`caffeinate`) | yes (`SetThreadExecutionState`) | yes (`systemd-inhibit`, needs systemd; with "keep the display on" and GNOME, `gnome-session-inhibit` instead, which also stops the screensaver) |
| Ping and DNS probes | yes | yes (ICMP, with TCP 443 fallback) | yes (ICMP, with TCP 443 fallback) |
| Keep-awake triggers: a running app, an AI agent at work | yes | yes; an agent counts as working by its processor use only, because Windows does not say when a console got output | yes (`/proc`, and the time of the last terminal output) |
| Keep-awake trigger: external display | yes | yes (`QueryDisplayConfig`) | yes (`/sys/class/drm`) |
| Keep-awake trigger: during calls | yes | yes, from the list behind Windows' own microphone and camera icons | microphone only (`/proc/asound`); Bluetooth headsets are not seen |
| Keep-awake trigger: while audio plays | yes | yes, from the default output's level meter; it holds for 30 seconds of silence | yes (`/proc/asound`); Bluetooth headphones are not seen |
| Keep-awake trigger: full-screen app | yes | yes (`SHQueryUserNotificationState`) | no; the trigger is not offered |
| Bluetooth devices: keep-awake trigger and battery levels | yes | no; the trigger is not offered | yes: names from `bluetoothctl`, levels from `/sys/class/power_supply` for the devices that report one there |
| Idle time (breaks reset after idle) | yes | yes (`GetLastInputInfo`) | yes where logind reports `IdleHint` (GNOME, KDE and most desktops); otherwise 0, so breaks need a manual reset |
| Wi-Fi name, signal, channel, nearby networks | yes | yes (WLAN API; the name through WinRT). No access point address, link speed or generation: Windows gives those only to apps allowed under Location. No on/off switch | yes with `iw` or NetworkManager installed. Scanning and the on/off switch need NetworkManager (`nmcli`) |
| Per-app network | yes | no | no |
| Temperatures and fans | yes | no (no hwmon-style reader yet) | yes, from `/sys/class/hwmon`; the card stays empty when the kernel exposes none |
| Power rails and clocks | yes | no | no |
| Hide and reveal menu bar icons | yes | not applicable | not applicable |
| Charge limit, lid action, scheduled power, power helper | yes | no | no |
| Menu bar folders, layouts | yes | no | no |
| App icons for launchers | yes | no (needs the shell icon API; not done) | yes, for an id that names an installed desktop entry (`org.gnome.Calculator` for `org.gnome.Calculator.desktop`); the PNG from the icon theme, so SVG-only icons show none |
| Plugins | yes (in `sandbox-exec`) | no: plugins refuse to run without the macOS sandbox | no, same reason |
| Dashboard shows only what the platform can do | yes | yes (the "Portable build" note lists the rest) | yes |

`topframe platform` prints the same contract: the `capabilities()` values the dashboard reads.

## What the Windows and Linux builds do not have yet

- **No menu bar.** Windows and Linux get one tray icon. On Windows its tooltip carries the same text the macOS
  bar shows, and a click opens the dashboard. On Linux the same readings stand as a
  label beside the icon where the desktop shows one (GNOME with AppIndicator support; KDE leaves it out). The tray
  protocol there reports no clicks to Top Frame: a click opens the menu. Settings › Menu bar › Tray icon puts the CPU
  load, the memory in use or the battery level into the icon itself on both. Starting Top Frame again opens the dashboard on both. Per-module tray items, folders and icon hiding are
  macOS features.
- **Sensors, per-app network.** Power rails and clock speeds have no reader off macOS.
  Linux reads fans and temperatures from `/sys/class/hwmon`; Windows has no sensor reader yet. The
  per-app traffic table has no reader on these platforms yet. Those dashboard cards stay empty.
- **Power control.** The charge limit, the lid action, scheduled power and the power helper are macOS only.
- **Mac actions.** Dark mode, Finder toggles, Now Playing and Time Machine status are macOS only.
  The dashboard does not offer them on other platforms.
- **Plugins.** Plugin commands run only inside macOS's `sandbox-exec`. With no equivalent sandbox
  wired up yet, Windows and Linux refuse to run them instead of running them unconfined.

## The boundary

`src-tauri/src/platform/` owns the contract:

- `platform::capabilities()` returns a `Capabilities` struct: one boolean per platform-bound feature
  plus the OS id. It is compiled from the target triple, not detected at runtime, so a build cannot
  claim a feature it does not have.
- `platform::proc` holds the small operating system helpers (signals, process groups, resource
  limits, owner and mode checks, the home folder, random bytes). Each one says in its doc comment
  what it does on Windows.
- `platform::power` holds the battery reader and keep-awake on Windows and Linux.
- `platform/stubs/` holds the Windows and Linux stand-ins for macOS-only modules, so the shared code
  compiles unchanged. Each stub says what it returns instead of the real reading.
- `platform::unsupported_action()` maps a CLI action to the capability that gates it, and the CLI
  refuses it with a plain message rather than failing somewhere deeper.

A `Capabilities` field flips to `true` on a platform **after** that feature works there. Until then
the UI says so.

Note the difference between two kinds of "supported": `Capabilities` is per platform (macOS has
sensors, Windows does not yet), while runtime checks inside a module are per machine (macOS 27 for
icon hiding, macOS 26.4 on a laptop for the charge limit, a lid for the lid action). The dashboard
shows both.

## How the Windows and Linux pieces work

- **Where the dashboard opens.** Windows: above the tray icon when the taskbar is at the bottom, below it when it is
  at the top, and always inside the area the taskbar leaves free. Linux: where the window manager puts it, because
  the tray does not say where the icon is.

- **IPC.** macOS uses a Unix socket in its per-user temp folder (mode 0600); Linux uses a UID-scoped
  socket filename because `/tmp` is shared. Windows listens on `127.0.0.1` on a random port and
  writes the port and a random 256-bit token to an endpoint file in the per-user temp folder. Every
  connection must send the token first. See
  [SECURITY_ARCHITECTURE.md](SECURITY_ARCHITECTURE.md).
- **Keep awake.** On Windows the sleep block is held by a copy of the app started with
  `--keep-awake`, which ends when the app stops it. On Linux it is `systemd-inhibit` around `sleep`. Linux
  keeps the display on only when `gnome-session-inhibit` is on the PATH and a GNOME session manager is
  running (GNOME, and desktops that provide the same service); there the session is
  held by that one process instead, which blocks idle blanking but not a manual suspend. On other
  desktops the display may still sleep, and the status does not show the display block yet.
- **Wi-Fi.** Since Windows 11 24H2 the WLAN API shares network names and nearby networks only with apps allowed under
  Location, and the first such call makes Windows ask. The card uses the calls that need no permission; only the Scan
  button makes the others. A channel number that exists at 2.4 or 5 GHz and at 6 GHz (1, 5, 9, 13, 149 and up) is
  shown without a band. Linux runs `iw dev <interface> link`, at most every five seconds and only while something
  shows or uses Wi-Fi; `nmcli` stands in where `iw` is missing, with the signal worked out from its percentage.
- **Tray host (Linux).** The tray icon needs a StatusNotifier host on the session bus. KDE has one;
  GNOME needs the "AppIndicator and KStatusNotifierItem Support" extension. Top Frame asks
  the bus (`gdbus`, or `dbus-send` when `gdbus` is missing), and asks again half a minute after a no, because
  at login the app can start before the tray does. With no host it reports
  `tray_hosting: false` in `topframe platform`, opens the dashboard once, and the dashboard note names
  the extension. If neither tool exists it assumes a host.
- **MCP.** `topframe mcp` speaks over stdio everywhere. `topframe mcp --socket PATH` makes a Unix socket on macOS
  and Linux; on Windows it writes a loopback port and a token to that file, as the app's own endpoint does.
- **Build flags.** The Windows GUI build does not own a console. `topframe <command>` attaches to
  the terminal it was started from, so its output shows in `cmd` and PowerShell.

## Verifying a port

- `cargo check --target x86_64-pc-windows-msvc` and `--target x86_64-unknown-linux-gnu` compile the
  shared core. The `Platforms` workflow runs format, clippy with `-D warnings`, and the test suite
  on `windows-latest` and `ubuntu-latest`. It is a merge gate.
- The `Release` workflow builds the Windows and Linux installers and checks that they run
  `--version`. It publishes them next to the dmg.
- Locally, a Linux cross-check needs `pkg-config` to answer for the GTK and WebKit libraries. CI
  installs the real ones.

## Helping

Open an issue naming the feature and the platform. The next useful pieces are temperatures and fans on
Windows, and per-app network traffic on both.
