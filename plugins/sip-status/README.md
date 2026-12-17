# System integrity

The menu-bar item is the System Integrity Protection state (`SIP on`). The dropdown adds Gatekeeper.
`render` is `both`.

## Why it is useful

SIP and Gatekeeper are the Mac's two core security switches, and both are easy to have been turned
off — by a tool, by a guide you followed once, or by a machine you inherited. Keeping an eye on them
in the menu bar means a silent downgrade does not go unnoticed.

## Install

```console
$ topframe plugin install plugins/sip-status
$ topframe plugin enable sip-status
```

## Sample output

```text
SIP on
---
System Integrity Protection: on
Gatekeeper: on
```

## What it reads

- `/usr/bin/csrutil status` — `System Integrity Protection status: enabled.` (a non-standard setup
  reports `custom configuration`, and shows as `SIP custom`).
- `/usr/sbin/spctl --status` — `assessments enabled` / `assessments disabled` for Gatekeeper.

Read-only, no root, no network.

## What it cannot show

- **It cannot change them.** Turning SIP off needs recovery mode; nothing here writes.
- **It is not a security audit.** No XProtect version, no TCC permissions, no third-party agents.
- On a Mac where `csrutil` or `spctl` does not answer, the affected row reads *not reported* rather
  than assuming the safe value.

## Files

- `plugin.json` — manifest: refresh 3600 s, timeout 5 s, no network, no data access.
- `sip-status.sh` — the entry script.
