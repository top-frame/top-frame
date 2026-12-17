# Tailscale

Whether Tailscale is up on this Mac, with the number of online peers and the tailnet name.

## What it shows

```text
TS up 4
---
Self: my-laptop
Peers: 4 online / 2 offline
Tailnet: example.com
Source: cli
```

- Menu bar is `TS up <n>` when the backend is running, `TS off` otherwise.
- `Self:` is this node's host name (its DNS name if there is no host name).
- `Peers:` counts the peers the daemon reports as online, out of all peers.
- `Tailnet:` is the tailnet name, when the reply carries one.
- `Backend:` appears in place of nothing when the backend is not running, e.g. `Backend: NeedsLogin`.
- `Source:` is `cli` (the `tailscale` binary answered) or `localapi` (the daemon's own HTTP API did).

## Where it reads

In order:

1. `tailscale status --json`, for a `tailscale` on the plugin `PATH` or, failing that, the binary at
   `/Applications/Tailscale.app/Contents/MacOS/Tailscale`.
2. The daemon's local API at `http://100.100.100.100/localapi/v0/status`.

**`/Applications` is not readable under the plugin sandbox.** `[ -x ]` may still say the app binary
exists, but a plugin cannot read or execute it, so on a machine where Tailscale is only present as
`Tailscale.app` and no `tailscale` is on `PATH`, the app binary is unreachable and the plugin relies on
the local API. If both fail you get an honest row, exit 0.

```text
TS ?
---
tailscale is not installed (nothing on PATH, no Tailscale.app binary)
```

## Permissions and settings

- `"permissions": { "network": true }` — required even for the local API: the sandbox denies sockets,
  loopback included, without it.
- No environment keys.
- Refresh 60 s, timeout 8 s. One `status` run or one HTTP request per run.

## What it cannot do

- It does not read `/Applications` (the sandbox forbids it), so it cannot show the app's own state
  when only the app bundle exists.
- It does not run `tailscale up` / `down` or change anything: rows are read-only.
- It shows counts, not peer names. The reply carries full peer details, but a row each would be noise
  and the key material in it must never be printed.
- No dropdown links to the admin console; add an `open` URL to the manifest if you want one.
