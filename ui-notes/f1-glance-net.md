# UI notes — F1 Weather, F2 Time Machine, F8 VPN detail, F9 Wi-Fi detail (+ air quality)

Backend only: everything below already runs in `src-tauri`. This file lists the settings rows, the
popover contents, the RPCs and their JSON, and the honest copy, so `ui/app.js` can be edited later
without touching Rust. Nothing here needs a build step.

The air-quality add-on is a built-in app feature inside the **`weather` module**
(`src-tauri/src/weather.rs`) — **not a plugin**.

Two new bar modules and two extended ones:

| module id | label | new? |
|-----------|-------|------|
| `weather` | `WX` | new, absent from the default bar |
| `timemachine` | `TM` | new, absent from the default bar |
| `vpn` | `VPN` | existing, widened (service list, session, bytes) |
| `wifi` | (signal) | existing, widened (BSSID, PHY, roaming log) |

Both new modules default **off**: they are not in the default `bar` list, and while absent from the
bar their sampler tick spawns no thread and runs no command. Adding the module to `bar` turns it on.

## Settings

`settings_get` / `settings_set` carry two new objects. All fields are plain settings, so the existing
save path stores them; only the rows below need new UI.

### `weather`

| field | type | default | validation |
|-------|------|---------|------------|
| `location` | string | `""` | trimmed; max 64 chars; a city name (`Berlin`, `Zürich`) or literal `lat,lon` (`52.52,13.41`). Control characters or a coordinate pair with a bad range are dropped to `""`, which shows "set a location" and makes **no request**. |
| `unit` | string | `"C"` | `"C"` or `"F"` only. |
| `refresh_min` | number | `15` | minutes, clamped 5–120. |
| `air_quality` | bool | `false` | off = no air-quality request at all (a separate API call, so it costs nothing when off). |
| `air_refresh_min` | number | `30` | minutes, clamped 5–120; only used while `air_quality` is on. |

### `timemachine`

| field | type | default | validation |
|-------|------|---------|------------|
| `stale_hours` | number | `24` | hours; capped at `24*365`. `0` never warns. |

Bar faces (`bar.rs`):

- `weather`: `<temp><unit> <condition>`, e.g. `7°C Overcast` (unit from `weather.unit`). No location
  yet → `—`. With `air_quality` on, the AQI rides along as a **second part** of the same item
  (`7°C Overcast  AQI 56`), the way `net` shows up/down; there is no second bar item.
- `timemachine`: last-backup age (`2h`, `3d`), a live `42%` while a backup runs, `Off` when no
  destinations are configured, or `⚠ 4d` past `stale_hours` when idle.

## RPCs

### `dash` (existing command, new keys)

The `dash` reply is the whole dashboard object. Four keys are new, two are widened.

| key | type | meaning |
|-----|------|---------|
| `weather` | `Reading \| null` | last good reading, kept on a failed refresh (never blanked) |
| `air` | `AirQuality \| null` | last good air reading, only present while `air_quality` is on |
| `weather_error` | `string \| null` | why the last **weather** attempt failed, e.g. `"set a location"` |
| `air_error` | `string \| null` | why the last **air-quality** attempt failed |
| `timemachine` | `Reading \| null` | last Time Machine reading |
| `timemachine_stale_hours` | `number` | the configured stale threshold, so the tile uses the same number |
| `vpn_detail` | `{services, session, bytes}` | see below |
| `wifi_roam` | `Roam[]` | SSID/BSSID changes, newest first |

`weather` — `weather::Reading`:

```json
{
  "place": "Berlin, DE",
  "time": "2026-12-17T20:15",
  "temp_c": 7.9,
  "apparent_c": 5.6,
  "code": 3,
  "condition": "Overcast",
  "precip_mm": 0.0,
  "high_c": 8.4,
  "low_c": 5.9,
  "hourly": [
    { "time": "2026-12-17T20:00", "temp_c": 8.0, "code": 3, "condition": "Overcast" }
  ],
  "fetched": 1765000000
}
```

`temp_c` is always Celsius; the display unit is applied from `weather.unit`. `high_c`/`low_c` are
today's range from the hourly list; when the reply carries no hourly list they fall back to
`temp_c` (the only temperature the reply actually gave) instead of a made-up range. `hourly` is the
next up-to-12 hours. `fetched` is Unix seconds, so the tile can show how old a stale reading is.

`air` — `weather::AirQuality`:

```json
{ "aqi": 56, "pm2_5": 16.6, "pm10": 21.1, "band": "Moderate", "time": "2026-12-17T20:00", "fetched": 1765000000 }
```

`timemachine` — `timemachine::Reading`:

```json
{
  "running": false,
  "phase": "",
  "percent": null,
  "last": 1765000000,
  "destinations": [
    { "name": "Backups", "kind": "Local", "id": "8F...", "mount": "/Volumes/Backups" }
  ],
  "off": false,
  "error": null,
  "checked": 1765000000
}
```

`percent` is 0–100 while running, else `null`. `last` is Unix seconds of the newest backup, or
`null` when `tmutil latestbackup` gave nothing (it can fail on a destination that will not mount, or
without Full Disk Access) — never an invented date. `off` means no destinations are configured.
`error` is set only when `tmutil` itself could not be read.

`vpn_detail`:

```json
{
  "services": [ { "name": "ProtonVPN", "kind": "VPN", "connected": true, "enabled": true } ],
  "session": { "name": "ProtonVPN", "status": "Connected", "interface": "utun4", "since": 1765000000 },
  "bytes": [1867677284, 609536370]
}
```

`session` is non-null only when `scutil --nc status <name>` itself says `Connected` — the UI must
never claim a connection macOS does not confirm. `interface` and `since` come from that same reply
and may be `null`. `bytes` is `[received, sent]` on the tunnel interface (`netstat -ib`), or `null`.

`wifi_roam` — `wifi::Roam[]`, newest first, at most 20, in memory only:

```json
{ "ssid": "Cafe", "bssid": "aa:bb:cc:dd:ee:ff", "ts": 1765000000, "event": "roamed" }
```

`event` is `"joined"` (first seen), `"roamed"` (same name, new access point) or `"changed"` (new
name). `ssid`/`bssid` are `null` when macOS withholds them.

The existing `snap.wifi` object gains `bssid`, `channel`, `phy`, `tx_rate` and `noise` alongside the
fields already sent (`on`, `ssid`, `rssi`, `band`). `phy` is the active mode word (`802.11ax`, …),
empty when not associated.

### `vpn_set` (new)

Connect or disconnect one configured service.

- args: `{ "name": "ProtonVPN", "connect": true }`
- reply: `null` on success; the command's own refusal (e.g. `"No service"`) as an **error string**.

`set_active` runs `scutil --nc start|stop <name>` and surfaces the tool's stderr, so a refused
connect/disconnect is shown rather than swallowed.

## Popover contents

### Weather (`WX`)

- Current: `Berlin, DE — 8°C, Overcast` (unit from settings), apparent temperature, precipitation.
- Today: high / low.
- Next hours: up to 12 rows of time, temperature, condition.
- Air quality section, only while `weather.air_quality` is on: US AQI, PM2.5, PM10, and the band
  word. Include this note: **"U.S. EPA Air Quality Index."**
- Degradation: `weather_error` when the last attempt failed and no reading is cached yet; the last
  good reading stays on screen otherwise, with a "stale" age when older than three refresh intervals
  (never under 30 min). `air_error` is shown the same way for the air section.
- No location: the bar reads `—` and the popover says **"Set a location in Settings › Menu bar."**

### Time Machine (`TM`)

- Running: phase and percent (`Copying — 42%`).
- Last backup: age (`2h ago`) and the date, or **"last backup unknown"** when `last` is `null`.
- Destinations: name, kind, mount point; **"Time Machine off"** when `off` is true.
- Warning when idle and the last backup is older than `timemachine_stale_hours`.
- `error` is shown verbatim when `tmutil` could not be read (it names Full Disk Access).

### VPN (`VPN`)

- Services: one row per `vpn_detail.services` entry with a connect/disconnect control; a refusal from
  `vpn_set` is shown next to the row.
- Active session (only when `session` is non-null): name, interface, how long it has been up
  (`since`), and bytes received / sent.
- Exit location (`vpn_geo`), public IP (`vpn_ip`) and MTU (`vpn_mtu`) stay as they are.

### Wi-Fi

- SSID, BSSID, RSSI, noise, channel, band, PHY mode, Tx rate.
- **"not reported"** for any value macOS withholds (RSSI 0, channel 0, band 0, empty `phy`, null
  `ssid`/`bssid`) — never a guessed number.
- Roaming log: `wifi_roam`, newest first, with a relative time per entry.

## Air quality — the API, the band table, and no key

- Endpoint (no API key, same as the rest of the weather module):
  `https://air-quality-api.open-meteo.com/v1/air-quality?latitude=<lat>&longitude=<lon>&current=us_aqi,pm2_5,pm10&timezone=auto`
- It reuses the **same** geocoded coordinates and the **same** configured `weather.location`; there
  is no second location setting.
- `air_quality` defaults to **off**, and while off no request is made at all.
- The band word comes from `weather::aqi_band`, the one place the US EPA cutoffs live:

| US AQI | band word |
|--------|-----------|
| 0–50 | Good |
| 51–100 | Moderate |
| 101–150 | Unhealthy for Sensitive Groups |
| 151–200 | Unhealthy |
| 201–300 | Very Unhealthy |
| 301+ | Hazardous |

Unit-tested at the boundaries 0/50/51/100/101/150/151/200/201/300/301.

Real air-quality reply captured on this Mac (2026-12-17) and used as the parser's test fixture:

```json
{"latitude":52.5,"longitude":13.400002,"generationtime_ms":0.38886070251464844,"utc_offset_seconds":3600,"timezone":"Europe/Berlin","timezone_abbreviation":"GMT+1","elevation":46.0,"current_units":{"time":"iso8601","interval":"seconds","us_aqi":"USAQI","pm2_5":"μg/m³","pm10":"μg/m³"},"current":{"time":"2026-12-17T20:00","interval":3600,"us_aqi":56,"pm2_5":16.6,"pm10":21.1}}
```

Parsed: `aqi 56`, `pm2_5 16.6`, `pm10 21.1`, band `Moderate`.

## Copy rules

- Never blank a face once a reading exists: keep the last good value and mark it stale instead.
- Say "unavailable" / "not reported" / "last backup unknown" rather than showing a guessed number.
- Air-quality bands are labelled **U.S. EPA** so the scale is not mistaken for another country's.
- "Not reported" is used for any Wi-Fi value macOS hides; the honest label is the value.
