# Tailscale

Whether Tailscale is connected, and how many of your devices are online.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
Tailscale 3 online
---
This Mac: studio · 100.101.102.103
Other devices: 3 online, 2 offline
Tailnet: example.ts.net
```

## Good to know

- The device count needs the command line version (`brew install tailscale`). With only the Mac app, it shows on or off and this Mac's address, because plugins cannot reach inside `/Applications`.
- The network permission is needed to talk to Tailscale on this Mac. The plugin contacts nothing else.
- The command line part was tested with a sample answer, not a live tailnet.
