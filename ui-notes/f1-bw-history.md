# F32 — Per-app network bandwidth history

The Network tab can look back at which apps moved how much data, not just the live rate.

## Settings row

Settings › Network, directly under **Data usage per app**:

| UI label | Key | Type | Default |
| --- | --- | --- | --- |
| Per-app bandwidth history | `net_apps_history` | toggle (bool) | off |

Copy (one line, honest about the cost and the coupling):

> Keep 7 days of per-app bandwidth, one sample a minute while the network monitor runs.
> Nothing is stored until this is on.

The history is tied to the live **Network by app** monitor: a sample is only written when that
monitor reports (the Network tab polls `net_mon` every 2 s while it is open), downsampled to one a
minute. With this setting off nothing is written and no file is created; the setting is independent
of the DVR and of Timeline replay.

## Network tab card

Card title: **App bandwidth history**.

- **Top apps** list for the selected period, biggest by total bytes first, each row `name` and
  `down / up` (received / sent). Up to 8 apps; everything smaller is one row named **other**.
- **Period selector** with `1 hour`, `6 hours`, `24 hours`, `7 days`. It sets the RPC's `hours`
  argument (`1`, `6`, `24`, `168`); 7 days is the most there is.
- **Totals** for the period: total down and up across all apps.
- **Hourly bars / sparkline** from the per-hour buckets (down + up per hour). One bar per hour.
- When the feature is off, or nothing has been recorded yet, show honest empty copy instead of a
  chart:
  > No history yet. Per-app bandwidth history is off; turn it on in Settings › Network, then open
  > the Network tab to start recording.

Sampling granularity (copy shown as a small note under the card, verbatim):

> One sample a minute, taken only while the network monitor is reporting. A minute with no traffic
> is left out, and anything past the top 8 apps that minute is grouped as other. An app nettop
> could not name is grouped as unknown.

Retention (copy shown beside the period selector, verbatim):

> The last 7 days are kept. Older samples are deleted automatically.

## RPC

`net_apps_history` with `{ "hours": 24 }` (`hours` optional, default 24, clamped to `1..=168`).
Off or empty returns an empty result, never an error, and reads no file while off.

```json
{
  "enabled": true,
  "hours": 24,
  "from": 1766000000,
  "to": 1766086400,
  "apps": [
    { "name": "Google Chrome", "sent": 1048576, "received": 20971520 },
    { "name": "other", "sent": 20480, "received": 40960 }
  ],
  "sent": 1069056,
  "received": 21012480,
  "buckets": [
    {
      "ts": 1766080800,
      "sent": 1048576,
      "received": 20971520,
      "apps": [
        { "name": "Google Chrome", "sent": 1048576, "received": 20971520 }
      ]
    }
  ]
}
```

- `apps` — totals over the whole window, top 8 by `sent + received`, tail collapsed into `other`.
- `buckets` — one entry per hour that has data, `ts` is the hour start (unix seconds), ascending.
  Omitted when there is no data.
- `sent` / `received` — the window's totals, bytes (not rates).

The same JSON is what `ui/mock.js` should mirror so the card renders with no backend.
