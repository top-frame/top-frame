# Pi-hole blocked queries

Queries blocked today on a Pi-hole, in the menu bar and on the dashboard, with the blocked share and
whether blocking is currently on.

## What it shows

```text
Blocked 910
---
Blocked today: 910
Blocked: 16.0%
Total queries: 5678
Blocking: enabled
```

- Menu-bar title is `Blocked <n>`, `<n>` being queries blocked today.
- `Blocked:` is the share of all queries that were blocked.
- `Total queries:` is all DNS queries handled today.
- `Blocking:` is only printed when the API reports it (`enabled` / `disabled` / `failed` / `unknown`).

## Which Pi-hole version

The plugin speaks both API generations and picks by whether a token is set:

- **No `PIHOLE_TOKEN`** — Pi-hole **v5**, token-less: `GET $PIHOLE_URL/admin/api.php?summary`. This is
  the default, and it needs nothing but the URL.
- **`PIHOLE_TOKEN` set** — Pi-hole **v6**: `POST $PIHOLE_URL/api/auth` with the token for a session id,
  then `GET /api/stats/summary` and `GET /api/dns/blocking` with the `X-FTL-SID` header. The token
  may be the API password or an application password.

So a v6 box with no token, or a v5 box with a token set, will not read — and each case says so in its
own words instead of printing a number.

**The v6 request shape was confirmed against the official Pi-hole/FTL OpenAPI specs, not against a
live Pi-hole.** The v5 shape is the long-standing token-less `summary` reply. If you run v6, set
`PIHOLE_TOKEN`; if the rows stay unspecific, the daemon's reply is in the health inspector.

## Permissions and settings

- `"permissions": { "network": true }` — required; both versions are HTTP calls.
- `PIHOLE_URL` — required, e.g. `http://pi.hole` or `https://pihole.lan`. Must start with
  `http://` or `https://`; a trailing slash is fine.
- `PIHOLE_TOKEN` — optional. Leave empty for a v5 (or password-less v6) box.
- Refresh 300 s, timeout 10 s. Each run makes one request on v5, three on v6.

## What it cannot do

- It never prints or caches the token. The token is sent in the v6 auth body only, and the session id
  is never printed either.
- It cannot show a Pi-hole v6 that requires a password when no token is set, or one whose password is
  wrong: you get `Pi-hole <url>` and the HTTP status, never a made-up count.
- It does not log out of the v6 session it opens. Pi-hole expires idle sessions on its own; opening
  one per refresh at 300 s stays well inside the session limit.
- It shows *today* only. Historic and top-domain breakdowns are not read.
