# TLS expiry

Shows how many days are left on the TLS certificate of one host, read live from the handshake.

## What it shows

```text
TLS 41d
---
Host: github.com:443
Expires: Jan 27 23:59:59 2027 GMT (in 41 days)
```

Under 14 days the row turns red:

```text
TLS 9d
---
Host: example.com:443
Expires: Dec 26 12:00:00 2026 GMT (in 9 days) | color=red
```

`Host:` is the configured host with `:443` appended; `Expires:` is the exact `notAfter` string
`openssl` printed. Nothing is rounded, adjusted or invented.

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `TLS_HOST` | the hostname to check, without `:port` | `github.com` |

Set it in **Settings → Plugins → TLS expiry**.

## Permissions and limits

- `"permissions": { "network": true }` — the check opens a TCP connection to the host.
- Refresh 21600 s (6 h), timeout 10 s. A `perl` alarm bounds the handshake to ~6 s (inside the
  sandbox `kill` is denied, so a timeout by signal is not available); when it fires the row says the
  certificate could not be read.
- The certificate goes straight from `openssl s_client` into `openssl x509` through a pipe — a
  plugin cannot read a temp file back out of `$TOPFRAME_CACHE`.
- Port is always 443, and the URL path is irrelevant: this reads the certificate, not the page.
- It cannot check a host that needs a client certificate, and it cannot warn you about the
  intermediate chain — only the leaf's `notAfter`.
