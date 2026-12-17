# Uptime and load

Menu-bar item showing the 1-minute load average and how long the Mac has been up, with the full
load triplet and the busiest process by CPU in the dropdown. `render` is `both`.

## Install

```console
$ topframe plugin install plugins/uptime-load
$ topframe plugin enable uptime-load
```

## What it reads

- `/usr/sbin/sysctl -n vm.loadavg` for the load average.
- `/usr/sbin/sysctl -n kern.boottime` and `/bin/date` for uptime.
- `/bin/ps -Ao pcpu,comm -r` for the busiest process by CPU.

Read-only, no root, no network. `refreshSeconds` is 15, the fastest the manifest allows.

## What it cannot show

**The busiest process is usually not reported.** macOS's `ps` (and `top`) are blocked inside the
plugin sandbox — executing them returns `Operation not permitted` even though the same profile
allows other binaries — so the row degrades to:

```
Busiest process: not reported - the plugin sandbox blocks ps and top
```

Load average and uptime come from `sysctl`, which is allowed, so those rows are always real.

## Files

- `plugin.json` — manifest: refresh 15 s, timeout 5 s, no network, no data access.
- `uptime-load.sh` — the entry script.
