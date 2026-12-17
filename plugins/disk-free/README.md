# Disk free space

Menu-bar item showing free space on the boot volume and the disk SMART status, with detail rows on
the dashboard. `render` is `both`.

## Install

```console
$ topframe plugin install plugins/disk-free
$ topframe plugin enable disk-free
```

## What it reads

- `/bin/df -k /` for free space on the boot volume.
- `/usr/sbin/diskutil info /` for `SMART Status`.

Both are read-only; no root and no network.

## The below-10% row

When the boot volume drops under 10% free, the dropdown carries a plain row:

```
Boot volume is below 10% free space (7% free) - free up space soon
```

## What it cannot show

- **SMART status is not available in the plugin sandbox.** `diskutil` needs the DiskManagement
  framework, which the sandbox denies, and no other non-root source exposes the SMART status. The
  plugin prints `SMART status: not available in the plugin sandbox` instead of guessing.
- Boot volume only — other mounted volumes are not inspected.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 8 s, no network, no data access.
- `disk-free.sh` — the entry script.
