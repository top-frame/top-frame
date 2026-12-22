# Top-bar compatible apps

Top Frame shows a line in the menu bar and a small dropdown per plugin. That is enough to **drive a
separate app**: the bridge is five lines, the app does the work. This page is the one-page contract
for that. The full walkthrough is
[MAKING-YOUR-APP-COMPATIBLE.md](MAKING-YOUR-APP-COMPATIBLE.md); the list of apps that work is
[COMPATIBLE-APPS.md](COMPATIBLE-APPS.md).

It is not a way to embed another app. A plugin is a sandboxed script with no window and no network;
it cannot create a window or take over the screen. It can run a command and print lines, so the app
it wraps must expose a command-line interface.

**Top Frame never downloads an app.** The app is standalone; Top Frame only shows one line and opens
it on click.

## The contract

An app is **top-bar compatible** if it ships a binary that answers two questions and registers a URL
scheme:

| Command | Must print | Example |
| --- | --- | --- |
| `app state` | exactly one short line for the menu bar (ASCII or one emoji) | `Kiosk idle` |
| `app state --json` | one JSON object | `{"locked":false}` |
| `app://open` | opens the app | `kiosk://open` |

Rules that make a good citizen:

- **Name the binary after the app** (`kiosk`) and put it in `/usr/local/bin` or
  `/opt/homebrew/bin`, which is where the bridge looks.
- **Keep the plain state line short** (about 24 characters). It sits next to the clock.
- **Exit 0 with a line even when idle.** A blank first line makes the menu bar item look empty.
- **Never print a password or a secret.** The line is visible next to the clock.
- **Be fast.** The bridge's `timeoutSeconds` kills a slow command, so the state call should read a
  cached value, not start the app.
- **Keep that cached value outside the home folder**, for example in `/usr/local/var/app/`. Your command
  runs inside the plugin sandbox, which can read `/usr/local` but not the home folder, and has no network.
- **Make `app://open` harmless.** A URL scheme is world-callable; anything that changes state must be
  confirmed inside the app, with the app's own authentication.

## Just type the code

That is the whole install. The user has your app, opens **Settings › Plugins** in Top Frame, and
types your app's name:

```
kiosk
```

Top Frame writes this bridge itself, locally — **nothing is downloaded, nothing is fetched**. The install dialog shows the exact script before anything is written:

```sh
#!/bin/sh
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

The generated bridge already sets `render: "menu-bar"`, `refreshSeconds: 30`, `timeoutSeconds: 8`,
and `urlScheme` = your code. There is no file for you to write and no code for a user to trust,
because Top Frame generates the script, not you.

If you ship your own plugin instead (below), you can also add a `description`, a `guide` link to your
README, and an `open` target — Settings then shows your app's name with a one-line blurb, a **Guide**
button, and an **Open** button. See [PLUGINS.md](PLUGINS.md).

## Getting listed

`docs/COMPATIBLE-APPS.md` in this repository is the public list. Add one row — name, code, where to
get it — and open a pull request. That is the whole submission.

## If you need custom dropdown rows

The generated bridge is generic: one line and a single "Open *App*" row. An app that wants a richer
menu installs a **full plugin** — a folder with `plugin.json` and an executable entry point, or a
pasted JSON blob — and supplies its own script. See [PLUGINS.md](PLUGINS.md). Most apps never need
this, and even then Top Frame still does not download anything on the code path.

## Checklist

- [ ] `app state` prints one short line, exit 0, no secrets.
- [ ] `app state --json` prints one object.
- [ ] `app://open` opens the app and does nothing else.
- [ ] The binary is named after the app and is in one of the two places the bridge looks.
- [ ] `app state` reads a cached value and returns in well under the timeout.
- [ ] Before a user installs by code, Top Frame shows the bridge script (Copy script, then Install). Check that it only finds `app`, prints `app state` and opens `app://open`.
- [ ] A row is added to [COMPATIBLE-APPS.md](COMPATIBLE-APPS.md).
