# Memory pressure

The menu-bar item is the **system-wide memory free percentage** (`Mem 49% free`). The dropdown breaks
the same reading down into wired, compressed and app memory. `render` is `both`, so the rows also
appear on the dashboard.

## Why it is useful

A single "free RAM" number is misleading on macOS: the OS caches aggressively, so the interesting
figure is the *pressure* figure that already accounts for purgeable and compressed pages. That is the
number this plugin puts in the bar, so a glance tells you whether the Mac is genuinely tight on
memory rather than just holding a large cache.

## Install

```console
$ topframe plugin install plugins/memory-pressure
$ topframe plugin enable memory-pressure
```

## Sample output

```text
Mem 49% free
---
Free: 49%
Total: 16.0 GB
Wired: 2.4 GB
Compressed: 5.7 GB
App memory: 5.6 GB
```

## What it reads

- `/usr/bin/memory_pressure -Q` — the system-wide free percentage (`System-wide memory free
  percentage: 49%`). This is the primary reading.
- `/usr/bin/vm_stat` — page size, free/wired pages, pages occupied by the compressor, and anonymous
  pages, used for the byte breakdown.
- `/usr/sbin/sysctl -n hw.memsize` — installed RAM, the denominator.

All read-only, no root, no network.

## What it cannot show

- **Swap.** Swap has its own figures and its own plugin (`swap-used`); mixing them in here would
  double-count.
- **Per-process memory.** `ps` and `top` are blocked by the plugin sandbox, so there is no "top
  memory hog" row; the honest set of counters `vm_stat` exposes is what you get.
- If `memory_pressure` is ever unavailable, the free percentage falls back to free pages over total
  RAM, and only if neither source works does the bar read `Mem n/a` with a reason row.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 5 s, no network, no data access.
- `memory-pressure.sh` — the entry script.
