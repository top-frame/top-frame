# Security architecture

Top Frame can hide menu bar icons, change DNS, keep a Mac awake with the lid shut in macOS clamshell
mode and act on lid close. This document says exactly which process does each of those, with what
privileges, and what an attacker would need to abuse it. It is written so a reviewer can check the
claims against the code.

## Principles

1. **The menu bar process is unprivileged.** It runs as you, with no root and no helper, and does the
   monitoring, ping, DNS probing, icon hiding and process-scoped keep-awake assertions.
2. **Nothing asks for a password unless you switch on a feature that needs it** (the lid action, power
   bank mode, or a DNS change). Monitoring, ping and icon hiding never do.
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
| **Power helper** (root LaunchDaemon) | root | run a short allow-list of commands (`pmset` sleep/wake settings, the configured lid action) | anything else; it does not accept arbitrary shell |

The UI is **short-lived**: it is created when you open the dashboard or Settings and exits when the
window closes. It is not the source of truth for anything — it asks the tray.

## IPC: a Unix socket in the temp folder

- The tray listens on a Unix domain socket created with mode **0600**. macOS uses its per-user
  temp directory; Linux includes your UID in the socket filename (`topframe-<uid>.sock`) because
  its default temp directory may be shared. Only your user account can connect.
- Messages are **JSON, one request per connection**. The tray answers and closes the connection.
- **Any process running as you can talk to it.** That is the same trust boundary as a user-level
  daemon: a malicious program already running as you can ask for monitoring data or trigger the same
  actions you could from the menu. It cannot, however, use the socket to gain root.
- **Actions that need a password are not on the socket's fast path.** For example, a `topframe://`
  link (which any web page can open) cannot arm the lid action or change the charge limit; those are
  refused and the menu or the command line are the only ways in. Disarming, skipping and cancelling
  are allowed because they only reduce risk.
- The **command line** (`topframe …`) is a thin client that uses the same socket.

## The root helper

The helper is a small LaunchDaemon installed **only** when you explicitly enable **Lid Action** or
**Power Bank mode**. It exists to change sleep settings (`pmset`) and to run the lid action, which
must work while the menu bar app is not running and the lid is shut. Regular keep-awake sessions do
not use the helper: they hold a `caffeinate -s` assertion as the logged-in user, and macOS only honors
that assertion for closed-lid operation in its supported clamshell setup (AC power, an external
display and input devices).

- **Installed once, with one administrator password.** After that, arming the lid action at launch
  needs no password.
- **Allow-listed commands only.** The helper does not take a shell string; it takes a named action
  from a fixed list and the small set of validated arguments that action needs.
- **No arbitrary scripts as root.** The optional *hook script* runs **as you, never as root**, with a
  1–30 s limit that stops its whole process group, and checks before every run that the file belongs
  to you and that nobody else can change or swap it.
- **Installer files travel inside the administrator command.** The helper's files are written from
  inside the `osascript … with administrator privileges` command rather than copied from your temp
  folder while the dialog waits, so another process running as you cannot swap them mid-install.
- **Removable.** Settings › Lid action can remove the helper; normal sleep comes back when nothing
  needs it, when Top Frame quits, or if it crashes.
- **It fails closed**: a missing or unloadable helper disables the feature and says so, rather than
  leaving the Mac unable to sleep.

## Privileged or private operations, and how they are contained

- **DNS changes and cache flushes** run through macOS's own `osascript … with administrator
  privileges` dialog. Service names and server addresses are validated before they reach a command
  string, and a bad value is refused.
- **Hiding menu bar icons** uses a **private macOS 27 API** (`MenuBarClientCore` assessment mode)
  loaded with `dlopen` through the Objective-C runtime. Every selector is checked before it is sent.
  The assertion belongs to the tray process, so quitting or crashing never leaves the bar hidden.
- **Charge limit** loads a private framework in a **short-lived child process**, never in the menu bar
  process, and only when you change the limit.
- **The password is never stored.** Top Frame does not keep your password anywhere, and never types
  one for you.

## Outbound traffic

The network traffic is what the [Privacy section of the README](../README.md#privacy--security)
lists: ICMP/TCP probes to configured targets; DNS latency probes to the system resolver and the
built-in public resolvers `1.1.1.1`, `8.8.8.8` and `9.9.9.9` while that feature is on; `captive.apple.com`
once a minute while captive-portal detection is on; `api.ipify.org` (HTTPS) every 10 minutes only when
"Show public IP" is on; `ipinfo.io` every 15 minutes while a VPN is connected and VPN location is
enabled; and `api.github.com` every six hours when automatic update checks are on, or when a user
checks manually. The alert webhook is the one optional outbound connection you set up yourself: when
you enter an `https://` address under Alerts, each shown notice is POSTed to it as JSON (`title`,
`text`, `time`), and nothing else is sent. No telemetry, no account, no analytics.

## Reporting a vulnerability

Please report privately through **GitHub's "Report a vulnerability" button on the Security tab** — see
[SECURITY.md](../SECURITY.md). Do not open a public issue for a vulnerability.