# Security architecture

Top Frame can hide menu bar icons, change DNS, keep a Mac awake with the lid closed, and shut it down
when the lid closes. This document says exactly which process does each of those, with what
privileges, and what an attacker would need to abuse it. It is written so a reviewer can check the
claims against the code.

## Principles

1. **The menu bar process is unprivileged.** It runs as you, with no root and no helper, and does the
   monitoring, ping, DNS probing, icon hiding and process-scoped keep-awake assertions.
2. **Nothing asks for a password unless you use a feature that needs it**: a keep-awake session that also
   covers a closed lid, power bank mode, the lid action, scheduled power, or a DNS change. Monitoring,
   ping and icon hiding never do.
3. **Privilege is one small helper with a fixed allow-list**, installed once, and it can only run a
   handful of commands.
4. **Every input that reaches a shell is validated first.** No user string is interpolated into a
   command without a check.
5. **Fail closed.** A missing helper, a refused dialog or a bad reply turns the feature off rather than
   leaving the Mac in a weaker state.

## The three processes

| Process | Runs as | Can do | Cannot do |
|---|---|---|---|
| **Tray** (`topframe`, the menu bar process) | you | sample stats, ping, DNS reads, hide/reveal icons, process-scoped `caffeinate` assertions, talk to the UI over the socket, request allow-listed `pmset` actions through the helper | ask for a password, write root files, read your location |
| **UI** (`topframe --ui popover` / `settings`) | you | draw the dashboard and settings, send requests to the tray over the socket | touch the system on its own; it only asks the tray |
| **Power helper** (root LaunchDaemon) | root | run a short allow-list of commands (switch sleep off and on, Low Power Mode, shut down or restart) | anything else; it does not accept arbitrary shell |

The UI is **short-lived**: it is created when you open the dashboard or Settings and exits when the
window closes. It is not the source of truth for anything — it asks the tray.

## IPC: a Unix socket in the temp folder

- The tray listens on a Unix domain socket created with mode **0600**. macOS uses its per-user
  temp directory; Linux includes your UID in the socket filename (`topframe-<uid>.sock`) because
  its default temp directory may be shared. Only your user account can connect. Windows has no such
  socket: there the tray listens on `127.0.0.1` and every connection must first send a random token from
  a file in your own temp folder.
- Messages are **JSON, one line per request and per answer**. Every request names the protocol version, and
  the tray refuses any other.
- **Any process running as you can talk to it.** That is the same trust boundary as a user-level
  daemon: a malicious program already running as you can ask for monitoring data or trigger the same
  actions you could from the menu. It cannot, however, use the socket to gain root.
- **Actions that need a password are not on the socket's fast path.** For example, a `topframe://`
  link (which any web page can open) cannot arm the lid action, switch on power bank mode, change the
  charge limit, choose an energy profile or install the power helper; those are refused and the menu or
  the command line are the only ways in. Disarming, skipping and cancelling are allowed because they
  only reduce risk.
- The **command line** (`topframe …`) is a thin client that uses the same socket.
- The **actions in the Shortcuts app** (`src-tauri/actions`) are another one: a small extension that macOS starts when
  a shortcut runs one of them. It is sandboxed, and the one thing it may reach outside is this socket. It offers
  only actions about menu bar icons.

## The power helper

Installing the helper switches nothing on. The *lid action* is off by default, and it arms itself at launch
only if you switch on *Arm again every time Top Frame starts*.

The helper is a small LaunchDaemon that runs as root. It is installed **only** after you enter your
password for something that needs it: the lid action, scheduled power, power bank mode, Low Power Mode,
or a keep-awake session that should also last with the lid closed.

**Keep awake and the closed lid.** Every session holds a `caffeinate -s` assertion as your own user. macOS
honours it with a closed lid only on AC power with an external display. To cover battery and a Mac without
a display, a session you start yourself also asks the helper to switch sleep off
(`pmset disablesleep`), if *Also with the lid closed* is on, which it is at first. The first such
session therefore shows one password dialog. If you decline, the option is switched off and keep awake
goes on without it. Sessions that start by themselves, or from a `topframe://` link, never show the dialog. Normal sleep returns when the
session ends, when Top Frame quits or crashes, and at every start of the helper.

- **Installed once, with one administrator password.** After that, these features need no password.
- **Only you can talk to it.** It reads commands from a pipe that belongs to the user who installed it
  (mode 0600).
- **Allow-listed commands only.** The helper does not take a shell string. It accepts `nosleep <pid>`,
  `sleep`, `lowpowermode 0` or `1`, `poweroff`, `reboot`, `hard`, `hard-restart`, `nuke` and `quit`, and ignores
  everything else. The three hard variants power off or restart without waiting for apps.
- **No arbitrary scripts as root.** The optional *hook script* runs **as you, never as root**, with a
  1–30 s limit that stops its whole process group, and checks before every run that the file belongs
  to you and that nobody else can change or swap it.
- **Installer files travel inside the administrator command.** The helper's files are written from
  inside the `osascript … with administrator privileges` command rather than copied from your temp
  folder while the dialog waits, so another process running as you cannot swap them mid-install.
- **Removable.** Settings › General can remove the helper; normal sleep comes back when nothing
  needs it, when Top Frame quits, or if it crashes.
- **It fails closed**: a missing or unloadable helper disables the feature and says so, rather than
  leaving the Mac unable to sleep.

## Privileged or private operations, and how they are contained

- **DNS changes and cache flushes** run through macOS's own `osascript … with administrator
  privileges` dialog. Service names and server addresses are validated before they reach a command
  string, and a bad value is refused.
- **Hiding the icon of an app** flips that app's own switch under System Settings › Menu Bar. macOS keeps
  those switches in the preferences of Control Center's group and lets Top Frame at them only after you clicked
  Allow in macOS's own file panel, which Top Frame opens at that folder when a pick needs it. Full Disk Access
  covers it as well, but Top Frame does not ask for that. It reaches the switches through three
  private `CFPreferences` calls, looked up by name. It changes `isAllowed` of the apps you picked, and when macOS
  has lost the icon of such an app, it adds that icon to `menuItemLocations` of an entry that is there already. It
  adds and removes no entries, and a list that looks different than expected is left alone. Which apps it switched off is kept in
  `menu-bar-off.json`, so they are switched on again when it quits, or when it starts after a crash.
- **Hiding macOS's own items**, every app that is not in Visible, or an app that has no switch of its own uses a
  **private macOS 27 API**
  (`MenuBarClientCore` assessment mode) loaded with `dlopen` through the Objective-C runtime. Every selector
  is checked before it is sent. The assertion belongs to the tray process, so it ends with it.
- **Opening an icon's menu, moving an icon and Notification Center** need **Accessibility**, which Top Frame asks for the
  first time you use one of them. With it Top Frame reads where the icons are and clicks or ⌘-drags one icon at a time.
  A `topframe://` link cannot open an icon, because a click can do anything that icon's app does.
- **Live Activities** are noticed by reading one kind of message of one macOS process in its log, only while one of
  macOS's own items is hidden and the setting is on. Nothing of it is kept.
- **Charge limit** loads a private framework in a **short-lived child process**, never in the menu bar
  process, and only when you change the limit.
- **The password is never stored.** Top Frame does not keep your password anywhere, and never types
  one for you.

## Outbound traffic

The network traffic is what the [Privacy section of the README](../README.md#privacy)
lists: ICMP/TCP probes to configured targets; DNS latency probes to the system resolver and the
built-in public resolvers `1.1.1.1`, `8.8.8.8` and `9.9.9.9` while that feature is on; `captive.apple.com`
once a minute while captive-portal detection is on; `api.ipify.org` (HTTPS) every 10 minutes only when
"Show public IP" is on; `ipinfo.io` every 15 minutes while a VPN is connected and VPN location is
enabled; and `api.github.com` every six hours when automatic update checks are on, or when a user
checks manually. With a weather place set (5.0), `open-meteo.com` gets that place and later its
coordinates; it also answers air quality when that is on. The plugin gallery is read from
`raw.githubusercontent.com` when you open it. Webhooks are connections you set up yourself: each
`https://` address in the list gets the events you chose as JSON, nothing else. A plugin connects only if
its manifest asks for the network. No telemetry, no account, no analytics.

## Reporting a vulnerability

Please report privately through **GitHub's "Report a vulnerability" button on the Security tab** — see
[SECURITY.md](../SECURITY.md). Do not open a public issue for a vulnerability.
