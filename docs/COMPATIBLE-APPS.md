# Compatible apps

Top Frame shows a line in the menu bar for any app that follows a tiny convention. **You install the
app yourself — Top Frame never downloads it.** Then you type the app's *code* and Top Frame writes
the bridge for you, on your Mac.

## The list

| App | Code to type | Where to get it |
| --- | --- | --- |
| **Kiosk** | `kiosk` | the reference implementation — lock a Mac to one page |
| _your app_ | _its name_ | open a pull request to add a row |

Type the code in **Settings › Plugins** and press **Install**; it is added disabled. Enable it to
run the generated bridge every 30 seconds, even with the dashboard closed. **Run now** triggers an
immediate extra run. Nothing is fetched: the code is just the app's name, and Top Frame already
knows the shape of the bridge.

## Why there is nothing to download

The convention is fixed, so the bridge is generic:

- the app answers `<code> state` with one short line,
- the app registers a `<code>://` URL scheme,
- Top Frame writes a script that calls it and offers to open the app.

Because Top Frame generates that script itself, it never has to fetch a plugin, a binary or a list.
The app stays a normal standalone app that updates itself; Top Frame stays a thin bridge.

## Add your app

If your app answers `<name> state` with one line and registers a `<name>://` scheme, the code is just
its name — there is nothing to build. The [developer guide](MAKING-YOUR-APP-COMPATIBLE.md) walks
through both, and the one-page contract is [TOP-BAR-COMPATIBLE.md](TOP-BAR-COMPATIBLE.md).

To be listed here, open a pull request adding one row to the table above. That is the whole
submission: a name, a code, and where to get the app. No plugin to upload, no code to vet — the row
is documentation, not something Top Frame runs.

## Apps that need more than the generic bridge

The generated bridge shows one line and a single "Open *App*" row. An app that wants custom dropdown
rows installs a **full plugin** instead — a folder, or pasted JSON. See
[PLUGINS.md](PLUGINS.md). That path is the exception; most apps only need a code.
