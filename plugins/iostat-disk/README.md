# Disk throughput

The menu-bar item is the boot disk's live throughput (`Disk 85.5 MB/s`). The dropdown adds the
transfers per second and average transfer size. `render` is `both`.

## Why it is useful

It is the disk-activity light the modern Mac does not have. A steady climb while nothing is obviously
running points at indexing, a backup or a runaway log; a burst when you save a file confirms the
write landed.

## Install

```console
$ topframe plugin install plugins/iostat-disk
$ topframe plugin enable iostat-disk
```

## Sample output

```text
Disk 85.5 MB/s
---
Throughput: 85.5 MB/s (last of two 1 s samples)
Transfers: 4389/s
Average transfer: 19.9 KB
Source: iostat, one-second sample
```

## What it reads

- `/usr/sbin/iostat -d -c 2 -w 1 disk0` — two reports one second apart; the second is the live
  sample. `iostat`'s first report is the average since boot, which is why two are taken.

Read-only, no root, no network. The whole run takes about one second, well inside the timeout.

## What it cannot show

- **A trend or a peak.** A plugin is a single run, so this is a spot reading, not a graph; the row
  says it is the last of two one-second samples.
- **Per-process I/O.** `iotop` and `fs_usage` are not available to a sandboxed plugin.
- **Other disks.** It samples `disk0` (the boot disk). If that name does not exist, it falls back to
  `iostat`'s own default and reports whichever disk came last; an external volume is not broken out.
- If `iostat` is missing, or prints no data row, the bar reads `Disk n/a` with a reason row.

## Files

- `plugin.json` — manifest: refresh 30 s, timeout 8 s, no network, no data access.
- `iostat-disk.sh` — the entry script.
