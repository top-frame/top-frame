# GPU load

The menu-bar item is the GPU's current utilisation (`GPU 8%`). The dropdown adds the GPU model and
core count and the renderer, tiler and in-use-memory figures. `render` is `both`.

## Why it is useful

GPU load is invisible in the stock menu bar. It is the quick answer to "is something using the GPU
right now?" — a video call, a render, a game, or a runaway Metal process — and on Apple silicon it is
readable without root from the IO Registry.

## Install

```console
$ topframe plugin install plugins/gpu-load
$ topframe plugin enable gpu-load
```

## Sample output

```text
GPU 8%
---
GPU: Apple M5 (10 cores)
Utilisation: 8%
Renderer: 8%
Tiler: 3%
In use memory: 347 MB
```

## What it reads

- `/usr/sbin/ioreg -r -c IOAccelerator -d 1` (falling back to `AGXAccelerator`) — the GPU's
  `PerformanceStatistics` dictionary. `Device Utilization %` is the bar; `Renderer Utilization %`,
  `Tiler Utilization %` and `In use system memory` are the detail rows. The `model` and
  `gpu-core-count` keys name the chip.

Read-only, no root, no network.

## What it cannot show

- **Per-process GPU use.** No sandboxed source attributes GPU time to a process.
- **Discrete/integrated switching or GPU frequency.** Not exposed by this node.
- On a Mac (or macOS version) that exposes no accelerator node, or one without the utilisation keys,
  the bar reads `GPU n/a` and the rows say *not reported* rather than inventing a percentage.
- The utilisation is a point sample at each refresh, not an average over the interval.

## Files

- `plugin.json` — manifest: refresh 30 s, timeout 5 s, no network, no data access.
- `gpu-load.sh` — the entry script.
