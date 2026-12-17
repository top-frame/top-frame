# UI notes — the 4.0 automation pack (F39 webhooks)

Backend: `src-tauri/src/webhook.rs`. Outgoing webhooks: Top Frame POSTs a small JSON body to URLs
the user adds, signed with HMAC-SHA256 when a secret is set. Nothing is sent until a URL is added,
and nothing is ever sent anywhere else.

## Settings

Nested array in `Settings`: `webhooks: [{ "url": "https://…", "enabled": true, "secret": "",
"events": [] }]`. Edit with the normal `settings_get` → `settings_set` round-trip.

- At most **8** hooks; entries whose URL is not `http://`/`https://` + host are dropped by the
  backend sanitize. Characters `" ' \ < > ` { } | ^ $ ( ) ; & ! *` and spaces are refused — a URL
  with them never saves as valid.
- `events`: any of `alert`, `rule`, `battery_low`, `mode`; an **empty list means all of them**.
- `secret`: optional shared secret; with one set, every request carries `X-TopFrame-Timestamp: <unix>`
  and `X-TopFrame-Signature: sha256=<hex>` where hex is HMAC-SHA256(secret, `<unix>.<body>`).
  Empty = unsigned.

Settings UI: a **"Webhooks"** group (Alerts section). One row per hook: URL text input, "Enabled"
switch, "Signing secret" password input, event chips (Alert / Rule / Battery low / Mode — none
ticked = all), a **Test** button, a **Remove** button. Below: **Add webhook** (adds a blank row;
8 is the max) and the note: *"Top Frame POSTs JSON to these URLs when an alert, a rule, a low
battery or a mode change happens. Signed with HMAC-SHA256 when a secret is set."*

## RPC

- `webhook_list` → `[{ "url": "…", "enabled": true, "events": [], "has_secret": true,
  "last": null | { "ok": true, "status": 200, "error": null, "at": 1766000000, "attempts": 1 } }]`
  (secrets are never echoed; a delivery that failed shows `ok: false`, `error`, `attempts`).
- `webhook_test { "url": "…", "secret": "…", "events": [...], "enabled": true }` → the delivery
  result `{ ok, status, error, at, attempts }`. Sends one synchronous POST with event `"test"`
  (3 attempts: 1 s then 2 s backoff, 10 s curl timeout each). Show the outcome inline ("Test
  delivered — HTTP 200" / "Test failed: could not resolve host").

## Delivery (for the honest copy)

- Body: `{"event":"alert|rule|battery_low|mode|test","time":<unix>,"data":{…}}`.
  - `alert`: `{key,title,body}`; `battery_low`: same shape for the low-battery alert only.
  - `rule`: `{id,name,action,arg,body,allowed}`.
  - `mode`: `{from,to}` (lowercase mode names: gaming, work, meeting, batterysaver, cooldown).
- Delivery runs on one background thread with a 64-item queue; when the queue is full a delivery is
  dropped rather than buffered. Each delivery is tried 3 times (1 s, 2 s backoff).

## Mock

`webhook_list` → one hook with `has_secret: true` and `last: null`; `webhook_test` → `{ok: true,
status: 200, error: null, at: now, attempts: 1}`.
