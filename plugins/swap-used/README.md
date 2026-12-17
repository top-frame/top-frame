# Swap used

The menu-bar item shows how much swap the Mac is using (`Swap 242 MB of 1.0 GB`). The dropdown adds
the total, free and encrypted state, and the swap-in/out counters since boot.

## Why it is useful

macOS hides swap behind the VM subsystem; `Activity Monitor` shows it, but nothing in the menu bar
does. Rising swap use is the clearest early sign that a workload has outgrown physical RAM, and the
swap-in/out counters say whether the system is actively paging.

## Install

```console
$ topframe plugin install plugins/swap-used
$ topframe plugin enable swap-used
```

## Sample output

```text
Swap 242 MB of 1.0 GB
---
Used: 242 MB
Total: 1.0 GB
Free: 781 MB
Encrypted: yes
Swap-ins since boot: 14204
Swap-outs since boot: 33484
```

## What it reads

- `/usr/sbin/sysctl -n vm.swapusage` — `total`, `used`, `free` and whether the swap file is
  encrypted. This is the only non-root source of the swap file's own totals.
- `/usr/bin/vm_stat` — the cumulative `Swapins` / `Swapouts` counters.

Read-only, no root, no network.

## What it cannot show

- **A live paging rate.** A plugin is one short run, so it can only report the counters as they stand
  now; the difference between runs is what the app's history shows, not this script.
- **Which process is swapping.** `ps` and `top` are blocked by the plugin sandbox.
- On a Mac whose swap file is absent, `sysctl` still reports zero totals and the rows read `0 MB`
  rather than a made-up value; if `sysctl` itself fails the bar reads `Swap n/a`.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 5 s, no network, no data access.
- `swap-used.sh` — the entry script.
