# Chip and cores

The menu-bar item is the Mac's chip (`Apple M5`). The dropdown adds the architecture, the CPU core
split and the installed RAM. `render` is `both`.

## Why it is useful

When you are comparing two Macs, sizing a build job, or just want to know what silicon is under the
lid without opening "About This Mac", this puts the chip, its 4+6 style core split, and the memory in
the menu bar. `hw.model` (`Mac17,3`) is the identifier support threads ask for.

## Install

```console
$ topframe plugin install plugins/cpu-arch
$ topframe plugin enable cpu-arch
```

## Sample output

```text
Apple M5
---
Chip: Apple M5
Architecture: arm64
CPU cores: 10 (4 performance, 6 efficiency)
Memory: 16.0 GB
Model: Mac17,3
```

## What it reads

- `/usr/bin/uname -m` — the architecture (`arm64` / `x86_64`).
- `/usr/sbin/sysctl -n machdep.cpu.brand_string` — the chip's marketing name.
- `hw.ncpu`, `hw.perflevel0.physicalcpu` / `hw.perflevel1.physicalcpu` — the total and the
  performance/efficiency split.
- `hw.memsize` — installed RAM; `hw.model` — the board identifier.

Read-only, no root, no network. The values are static, so the refresh is hourly.

## What it cannot show

- **Live CPU load.** That is `uptime-load`'s job; this plugin reports the hardware, not its use.
- **GPU core count.** That lives with the GPU plugin (`gpu-load`), which reads it from the same
  Registry node it already queries for utilisation.
- On a Mac whose `machdep.cpu.brand_string` is absent, the bar falls back to the architecture, and any
  missing sysctl key reads *not reported* rather than zero.

## Files

- `plugin.json` — manifest: refresh 3600 s, timeout 5 s, no network, no data access.
- `cpu-arch.sh` — the entry script.
