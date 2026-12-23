# Making your app compatible with Top Frame

Top Frame lives in the menu bar. Your app does not have to. Give your app a small command-line face
and a URL scheme, and Top Frame will show your app's state in the menu bar and hand clicks back to
you — **without you writing a plugin, and without Top Frame downloading anything.**

This is the developer guide. For the one-page contract, read
[TOP-BAR-COMPATIBLE.md](TOP-BAR-COMPATIBLE.md). For the list of apps that already work, read
[COMPATIBLE-APPS.md](COMPATIBLE-APPS.md). Run `topframe guide` at any time to print this document.

## Contents

1. [The whole idea](#1-the-whole-idea)
2. [The menu bar surface](#2-the-menu-bar-surface)
3. [Step 1 — add a `state` command](#3-step-1--add-a-state-command)
4. [Step 2 — register a URL scheme](#4-step-2--register-a-url-scheme)
5. [Step 3 — install it: type your code](#5-step-3--install-it-type-your-code)
6. [Step 4 — test](#6-step-4--test)
7. [Step 5 — get listed](#7-step-5--get-listed)
8. [Reference](#8-reference)
9. [Worked example: a kiosk app](#9-worked-example-a-kiosk-app)
10. [Checklist](#10-checklist)
11. [Troubleshooting](#11-troubleshooting)

## 1. The whole idea

Top Frame **never downloads your app.** You ship a normal, standalone app; users install it however
they like. Top Frame's only job is to show one line of its output in the menu bar and offer to open
it.

There are two ways to wire that up, and you almost always want the first:

| | **A code** (the normal path) | **A full plugin** (the exception) |
| --- | --- | --- |
| What the user does | installs your app, types **one word** in Top Frame | installs your app, pastes a JSON blob |
| Who writes the bridge | **Top Frame**, from the fixed convention | you, in the blob |
| Best for | every app that prints a line | an app that needs **custom dropdown rows** |
| Downloads | none | none |

A **code** is just your app's name (`kiosk`). Because the convention is fixed, Top Frame writes the
bridge itself — locally. There is nothing to host, nothing to fetch, and nothing for a user to trust.
The rest of this guide makes your app work with a code.

## 2. The menu bar surface

Top Frame renders output the way [xbar](https://xbarapp.com) does:

```
Kiosk idle               ← first line: the menu bar text (keep it ≤ 24 characters)
---                      ← a line that is exactly three dashes is a separator
Open Kiosk | href=kiosk://open
```

Rules of the surface:

- **The first line is the menu bar text.** It is drawn into a small image and clipped at 24
  characters. Emoji and ASCII only — no colour, no font, no size.
- **`---` is a separator**, between header rows and actions.
- **Every other line is a dropdown row**, `Title | key=value | key=value`.
- Rows with an `href` are clickable; rows without one are greyed out.

Only `href` affects the native menu bar and dropdown. Other attributes (`color`, `size`, `sfimage`,
`image`, `font`, `refresh`, …) are accepted and kept for the dashboard preview, but ignored by the
menu bar itself.

## 3. Step 1 — add a `state` command

Teach your binary to answer two questions and exit:

```console
$ yourapp state            # one short line, exit 0
Kiosk idle
$ yourapp state --json     # one JSON object, exit 0
{"locked":false,"page":"news"}
```

Rules that keep you a good citizen:

- **Read a cached value; never start the GUI.** The bridge's `timeoutSeconds` kills a slow call
  (8 s by default). The state call must read a small file, not launch the app.
- **Keep that file where the sandbox can read it.** Top Frame runs your command inside a plugin's
  sandbox. It cannot read the home folder, `HOME` points somewhere else, and there is no network, not
  even to your own local service. `/usr/local/var/yourapp/` works; `~/.yourapp/` does not.
- **Print a line even when idle.** A blank first line makes the menu bar item look empty.
- **Exit 0.** Non-zero output still shows, but the plugin card flags the run in red.
- **Never print a password, token or secret.** The line is visible next to the clock, and it sits in
  the menu bar where anyone at the machine can read it.

### Example, POSIX shell

```sh
#!/bin/sh
# yourapp state [--json]
case "$1" in
  state)
    locked=$(cat /usr/local/var/yourapp/locked 2>/dev/null || echo false)
    page=$(cat /usr/local/var/yourapp/page 2>/dev/null || echo none)
    if [ "$2" = "--json" ]; then
      printf '{"locked":%s,"page":"%s"}\n' "$locked" "$page"
    elif [ "$locked" = "true" ]; then
      printf 'Locked: %s\n' "$page"
    else
      printf 'Idle\n'
    fi
    ;;
esac
```

### Example, Swift

Check for the `state` verb **before** the GUI starts:

```swift
import Foundation

// Answer the command line first, so `yourapp state` never opens a window.
if CommandLine.arguments.dropFirst().first == "state" {
    let asJSON = CommandLine.arguments.contains("--json")
    let state = AppState.loadCached()   // reads /usr/local/var/yourapp/*.json — no UI, fast
    print(asJSON ? state.json : state.shortLine)
    exit(0)
}

// ... otherwise start the app as usual ...
```

Your installer creates `/usr/local/var/yourapp` and makes it belong to the user. Keep the file small and
readable only by its owner (`chmod 600`). Write it whenever the state
changes; read it in the state command.

## 4. Step 2 — register a URL scheme

A dropdown row can only *open* a URL, so give your app a scheme it answers to.

> **The open verb must be harmless.** `yourapp://open` brings the app forward and does nothing else.
> Anything that changes state (locking, clearing, deleting) must be confirmed **inside** the app,
> with the app's own authentication — a URL scheme is world-callable by any page or process.

Use your app's name as the scheme, so the code the user types matches it. Keep it lowercase.

### macOS — `Info.plist`

```xml
<key>CFBundleURLTypes</key>
<array>
  <dict>
    <key>CFBundleURLName</key>
    <string>com.example.yourapp</string>
    <key>CFBundleURLSchemes</key>
    <array><string>yourapp</string></array>
  </dict>
</array>
```

```swift
func application(_ app: NSApplication, open urls: [URL]) {
    for url in urls where url.scheme == "yourapp" {
        NSApp.activate(ignoringOtherApps: true)
        // do nothing else — opening is the whole contract
    }
}
```

### Windows — registry

```
HKEY_CLASSES_ROOT\yourapp
  (Default) = "URL:yourapp protocol"
  "URL Protocol" = ""
HKEY_CLASSES_ROOT\yourapp\shell\open\command
  (Default) = "\"C:\Path\to\yourapp.exe\" \"%1\""
```

### Linux — desktop entry

```ini
[Desktop Entry]
Exec=yourapp %u
MimeType=x-scheme-handler/yourapp;
```

Top Frame refuses to let a plugin declare `http`, `https`, `file`, `data`, `javascript`, `blob`,
`topframe`, `topframe-lid` or `barwatch`, so pick a real name.

## 5. Step 3 — install it: type your code

That is the entire integration. There is **no plugin file to write, host, or ship.** When a user has
your app, they open **Settings › Plugins** in Top Frame and type your app's name:

```
kiosk
```

Top Frame writes this bridge locally — **nothing is downloaded** (the manifest around it is fixed
at refresh 30 s, timeout 8 s, `render: menu-bar`, and `urlScheme` set to your code):

```sh
#!/bin/sh
# Top Frame bridge for "kiosk", written on your Mac — nothing was downloaded.
BIN=""
for p in /usr/local/bin/kiosk /opt/homebrew/bin/kiosk; do
  [ -x "$p" ] && BIN="$p" && break
done
if [ -z "$BIN" ]; then
  printf '%s\n' 'Kiosk not installed'
else
  line=$("$BIN" state 2>/dev/null | awk 'NF{print; exit}')
  printf '%s\n' "${line:-Kiosk unavailable}"
fi
printf -- '---\n'
printf 'Open Kiosk | href=kiosk://open\n'
```

From the CLI it is the same code path:

```console
$ topframe plugin install kiosk
$ topframe plugin enable kiosk
$ topframe plugin run kiosk
```

Two things make this work: **name your binary after the code** (`kiosk`), and put it where the
bridge looks: `/usr/local/bin` or `/opt/homebrew/bin`. A plugin cannot see `~/.local/bin`.

## 6. Step 4 — test

After typing the code, enable it on the card; it will run automatically every 30 seconds, including
with the dashboard closed. Press **Run now** to trigger an immediate extra run. What to look for:

- `exitCode` is `0`, and the first dropdown line is your `state` output.
- The `Open <App>` row has an `href`. If it is greyed out, the scheme is missing — see Step 2.
- `durationMs` is well under `timeoutSeconds`. If it is not, the state command is doing too much.

The card shows the exit code, the elapsed time and the **last stderr** under a disclosure.
`topframe plugin list` prints the same record as JSON.

If your app is not installed, the bridge prints `<Name> not installed` — that is expected and is how
the row tells the user what to do.

## 7. Step 5 — get listed

`docs/COMPATIBLE-APPS.md` in this repository is the public list. Add one row — your app's name, the
code, and where to get it:

```markdown
| **Your App** | `yourapp` | yourapp.example.com |
```

That is the whole submission. There is no plugin to upload and no code for anyone to vet, because
Top Frame generates the bridge itself. Your app keeps updating itself; Top Frame never touches it.

## 8. Reference

### The convention

| # | Your app must … | Because |
| --- | --- | --- |
| 1 | print one short line for `state` | it becomes the menu bar text |
| 2 | print one JSON object for `state --json` | scripts and the dashboard read it |
| 3 | register a URL scheme named after the app | a dropdown click opens your app |
| 4 | install its binary as that name in `/usr/local/bin` or `/opt/homebrew/bin` | the generated bridge looks in those two places |

### Output format

```
menu bar line
---
Row title | href=https://example.com
Another row | href=yourapp://open
```

- Up to 500 lines; the dropdown shows up to 250 non-separator rows.
- A line that is exactly `---` is a separator.
- Rows are `Title | key=value | key=value`; only `href` is acted on by the menu bar.
- `http` and `https` always work; a custom scheme works only if the manifest declares it in
  `urlScheme` (the generated bridge sets `urlScheme` to your code).

The first row that carries an `href` also becomes the plugin's **Open** target in Top Frame's
Settings, so a linked menu gets an Open button without any extra manifest field. A manifest can name
its own `open` target instead, and add a `description` line and a `guide` link — see
[PLUGINS.md](PLUGINS.md).

### If you need custom rows

The generic bridge shows one line and a single "Open *App*" row. An app that wants a richer menu
installs a **full plugin** instead: a folder with `plugin.json` and an executable entry point, or a
pasted JSON blob. The app supplies its own script, and the drop-down can then list whatever it likes.
See [PLUGINS.md](PLUGINS.md). Most apps never need this.

## 9. Worked example: a kiosk app

A kiosk app locks a Mac to one web page. It ships a `kiosk` binary with `kiosk start`, `kiosk stop`
and `kiosk state`, registers `kiosk://`, and installs to `/usr/local/bin/kiosk`.

The state command — all Top Frame needs from the app:

```sh
#!/bin/sh
# kiosk state [--json]
case "$1" in
  state)
    locked=$(cat /usr/local/var/kiosk/state 2>/dev/null || echo idle)
    if [ "$2" = "--json" ]; then
      printf '{"locked":%s,"mode":"%s"}\n' \
        "$([ "$locked" = idle ] && echo false || echo true)" "$locked"
    elif [ "$locked" = idle ]; then
      printf 'Kiosk idle\n'
    else
      printf 'Kiosk: %s\n' "$locked"
    fi
    ;;
esac
```

Then the user types `kiosk` and Top Frame writes the bridge. Installed and run, it produces:

```
Kiosk idle
---
Open Kiosk            (opens kiosk://open)
```

The app owns start/stop and its own confirmation; Top Frame owns the one line and the click.

## 10. Checklist

- [ ] `yourapp state` prints one short line (≤ 24 chars), exits 0, prints nothing secret.
- [ ] `yourapp state --json` prints one JSON object.
- [ ] The state call reads a cache file and returns in well under the timeout.
- [ ] `yourapp://open` brings the app forward and does nothing else.
- [ ] The binary is named `yourapp` and installed where the bridge looks.
- [ ] Typing `yourapp` installs, and **Run now** shows `exitCode: 0` and the `Open` row.
- [ ] A row in `docs/COMPATIBLE-APPS.md` points at your app.

## 11. Troubleshooting

**The menu bar item is empty.** The first line was blank. Print a line even when idle.

**The row says "*Your App* not installed".** The bridge could not find your binary — check the name
and that it is on `PATH` (`/usr/local/bin` or `/opt/homebrew/bin`).

**It always says idle.** Your `state` command reads a file the sandbox does not allow, usually in the
home folder. See Step 1.

**The `Open` row is greyed out.** Your app did not register its URL scheme, or the scheme name does
not match the code. See Step 2.

**`exitCode` is not 0 / the card is red.** The script failed or was killed. Check "Last stderr" on
the card, and that the binary runs from a plain shell.

**The run times out.** The state command is starting the GUI or doing slow I/O. Read a cache file;
the generated bridge allows 8 s.

**Nothing runs at all.** Plugins install **disabled**. Enable it to schedule runs at the configured
interval; press **Run now** if you need to test immediately.

---

Printed from Top Frame with `topframe guide`. The one-page contract is
[TOP-BAR-COMPATIBLE.md](TOP-BAR-COMPATIBLE.md); the plugin format is [PLUGINS.md](PLUGINS.md); the
list of compatible apps is [COMPATIBLE-APPS.md](COMPATIBLE-APPS.md).
