# macOS version

The menu-bar item is the running macOS version (`macOS 27.0.1`). The dropdown adds the build number
and the Darwin kernel version. `render` is `both`.

## Why it is useful

"Which macOS is this machine on, and which build?" is a question you answer constantly when testing,
filing bugs or checking whether an update landed. The build number (not just `27.0.1`) is what tells
a beta from a release and is what a support thread always asks for.

## Install

```console
$ topframe plugin install plugins/macos-version
$ topframe plugin enable macos-version
```

## Sample output

```text
macOS 27.0.1
---
macOS: macOS 27.0.1
Build: 26A434
Kernel: Darwin 27.0.0
```

## What it reads

- `/usr/bin/sw_vers -productName / -productVersion / -buildVersion`.
- `/usr/sbin/sysctl -n kern.osrelease` — the Darwin kernel version.

Read-only, no root, no network. The values change only at an update, so the refresh is hourly.

## What it cannot show

- **Pending updates.** `softwareupdate` and the Software Update XPC service are not reachable from
  the plugin sandbox, so there is no "update available" row — only what is installed.
- **Release notes or channel.** No beta/release-seed label beyond the build string itself.
- If `sw_vers` does not answer, the bar reads `macOS ?` and every row says *not reported*.

## Files

- `plugin.json` — manifest: refresh 3600 s, timeout 5 s, no network, no data access.
- `macos-version.sh` — the entry script.
