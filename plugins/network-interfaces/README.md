# Local addresses

The menu-bar item is the first active Ethernet/Wi-Fi address (`Net en0 · 172.20.10.2`). The dropdown
lists every active interface's address and the default gateway. `render` is `both`.

## Why it is useful

This is the "what is my IP on this network?" plugin — the *local* address, not the public one. It is
what you read out to pair a device, point a dev server, or check which interface a VPN put its own
address on. The default gateway row tells you which interface is actually carrying your traffic when
a VPN is up.

## Install

```console
$ topframe plugin install plugins/network-interfaces
$ topframe plugin enable network-interfaces
```

## Sample output

```text
Net en0 · 172.20.10.2
---
en0 · 172.20.10.2
utun4 · 10.2.0.2
Default gateway: 172.20.10.1 via en0
```

## What it reads

- `/sbin/ifconfig -l` and `/sbin/ifconfig <dev>` — the interface list and each interface's `inet` /
  `inet6` addresses. Only interfaces that are `UP`, `RUNNING` and have an address are listed.
- `/usr/sbin/netstat -rn -f inet` — the `default` route whose gateway is a real address (not a
  link-layer hop), giving the gateway and its interface.

Both read kernel state **without opening a socket**, so this needs no network permission and works
with `"network": false`.

## What it cannot show

- **The public IP.** That is `public-ip`'s job; this plugin never leaves the machine.
- **Wi-Fi SSID, signal or channel.** The `airport` tool is gone from current macOS and the readable
  sources are not exposed to the sandbox.
- **IPv6 addresses for every interface.** A link-local `fe80::` address is skipped, and only the
  first usable IPv6 address per interface is shown, to keep the list readable.
- When no interface is active the bar reads `Net none` with an honest row; on a Mac where `ifconfig`
  is unavailable the bar reads `Net n/a`.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 6 s, no network, no data access.
- `network-interfaces.sh` — the entry script.
