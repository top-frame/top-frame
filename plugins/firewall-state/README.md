# Firewall state

The menu-bar item is the macOS application firewall's global state (`Firewall on` / `Firewall off`).
The dropdown adds stealth mode and block-all. `render` is `both`.

## Why it is useful

The firewall toggle is buried in System Settings, and the stealth and block-all options are more
buried still. A power user who flips between networks (or toggles the firewall for testing) wants the
current state one glance away, and an honest red flag when it is off.

## Install

```console
$ topframe plugin install plugins/firewall-state
$ topframe plugin enable firewall-state
```

## Sample output

```text
Firewall off
---
Firewall: off
Stealth mode: off
Block all incoming: off
```

## What it reads

- `/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate` (`Firewall is disabled. (State
  = 0)`), `--getstealthmode` and `--getblockall`.

These are read-only queries; changing the firewall needs administrator rights, which a plugin never
has. No root, no network.

## What it cannot show

- **It cannot change anything.** The plugin reports state only.
- **The per-application allow/block list** (`--listapps`) is not shown: it is unbounded in length and
  would flood the dropdown.
- If `socketfilterfw` ever fails to answer, each row reads *not reported* and the bar reads
  `Firewall n/a`; nothing is guessed.

## Files

- `plugin.json` — manifest: refresh 300 s, timeout 5 s, no network, no data access.
- `firewall-state.sh` — the entry script.
