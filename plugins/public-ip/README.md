# Public IP address

The address the internet sees, and whether a VPN is on.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
203.0.113.7
---
Public IP: 203.0.113.7
VPN: on (utun4)
```

## Good to know

- Network: `api.ipify.org` every 5 minutes. It sees your address, as every website does.
- A VPN counts as on when a tunnel has an IPv4 address. It does not prove that all traffic goes through it.
- While this is visible, so is your address: turn it off before you share your screen.
