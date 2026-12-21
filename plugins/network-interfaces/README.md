# Local IP address

This Mac's address on the local network, for SSH, file sharing or a test server.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
192.168.1.24
---
en0 · 192.168.1.24
utun4 · 100.101.102.103 (tunnel)
Router: 192.168.1.1
```

## Good to know

- The first row is the connection your traffic uses. VPN tunnels are marked.
- No network request: macOS already knows the addresses.
