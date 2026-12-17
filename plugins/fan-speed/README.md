# Fan speed

Menu-bar item showing fan RPM when this Mac exposes it without root. When a Mac does not expose it,
the plugin prints an honest row and still exits 0 — it never invents a number.

## Install

```console
$ topframe plugin install plugins/fan-speed
$ topframe plugin enable fan-speed
```

## What it reads

- `/usr/sbin/ioreg -r -c IOHWSensor -d 1` for an `IOHWSensor` of type `fans` (some Intel Macs).
- `/usr/sbin/ioreg -r -c AppleSMC -d 1` for an `F0Ac` fan key, when present.

Read-only, no root, no network.

## What it cannot show

On Apple-silicon Macs (and most current hardware) fan speed is behind the SMC user client, which
needs root or a third-party tool (`smc`, iStats), so the plugin honestly reports:

```
Fan n/a
---
Fans are not exposed on this Mac
No fan RPM is readable without root; macOS keeps fan speed behind the SMC user client, which needs a tool like smc or iStats, or root.
```

It still exits 0.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 5 s, no network, no data access.
- `fan-speed.sh` — the entry script.
