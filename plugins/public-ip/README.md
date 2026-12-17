# Public IP

Shows your public IP address in the menu bar and on the dashboard, plus whether a VPN or tunnel
interface is up.

## What it shows

```text
IP 203.0.113.5
---
Public IP: 203.0.113.5
VPN: utun3 is up
```

- The address comes from `curl -s --max-time 5 https://api.ipify.org`.
- A tunnel (`utun*`, `ipsec*`, `ppp*`, `tun*`, `tap*`) only counts as a VPN when it is up **and**
  holds an IPv4 address. Plain `utun0` on a Mac with no VPN configured is normal and is reported as
  "no VPN address".
- Offline is a normal result, not an error: you get `IP offline` and a row saying the service did
  not answer.

## Permissions and settings

- `"permissions": { "network": true }` — required, for `api.ipify.org`.
- No environment keys.
- Refresh 300 s, timeout 10 s. Each run makes exactly one request.

## What it cannot do

- It cannot tell you *which* VPN it is: the interface name is all `ifconfig` gives.
- It cannot reach ipify without network permission, and a sandboxed plugin cannot read any local
  VPN client's config, so there is no fallback address source.
