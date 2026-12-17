# Daylight

Sunrise, sunset and the daylight left today for one city, from Open-Meteo (no key). The bar is the
**daylight remaining today**, written `Xh Ym`. `render` is `both`, so the same rows appear on the
dashboard.

## Install

```console
$ topframe plugin install plugins/daylight
$ topframe plugin enable daylight
```

## What it shows

```text
2h 1m
---
Location: New York · United States
Sunrise: 07:14
Sunset: 16:30
Daylight: 9h 16m
Daylight left: 2h 1m
Golden hour: Open-Meteo does not publish it
Open-Meteo | href=https://open-meteo.com/
```

The bar metric is **the daylight still ahead**: the time from now until sunset. Before sunrise it
counts the whole day's daylight, and after sunset the bar reads `Sun down`:

```text
Sun down
---
Location: Berlin · Germany
Sunrise: 08:12
Sunset: 15:52
Daylight: 7h 40m
Daylight left: none today (the sun is already down)
```

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `DAYLIGHT_LOCATION` | a city name, e.g. `Berlin`, `New York`, `Kyoto` | *(unset)* |

Set it in **Settings → Plugins → Daylight**. With nothing set the plugin prints an honest prompt
rather than assuming a place:

```text
Daylight ?
---
Set DAYLIGHT_LOCATION (a city name) in Settings -> Plugins
```

## Where the numbers come from

1. `https://geocoding-api.open-meteo.com/v1/search?name=<city>` turns the name into lat/lon.
2. `https://api.open-meteo.com/v1/forecast?latitude=..&longitude=..&daily=sunrise,sunset&timezone=auto`
   gives today's sunrise and sunset.

`timezone=auto` returns the place's own wall-clock times, so the countdown is computed with the
response's `utc_offset_seconds` — not the Mac's timezone. Watching Berlin from New York still gives
Berlin's sunrise and sunset.

## Permissions and limits

- `"permissions": { "network": true }` — two requests per run (geocode, then forecast).
- Refresh 3600 s, timeout 10 s. Each request is bounded (`curl --max-time 4`), so a dead network
  cannot run past the timeout; it prints `... did not answer (offline, or DNS blocked)` and exits 0.
- An unknown or blank city gets `No place matched that name`, never a guessed location.
- No cache and no token; nothing secret is printed.

## What it cannot do

- **No golden hour.** Open-Meteo publishes no golden-hour field, so the row says exactly that. (It
  would have to be computed from the solar position, which this plugin does not do.)
- One place only, and only *today's* sun — no next week, no second location, no moon phase or
  twilight bands.
- It cannot find a place the geocoder does not know; an ambiguous name takes the first match.

## Files

- `plugin.json` — manifest: refresh 3600 s, timeout 10 s, network, `DAYLIGHT_LOCATION`.
- `daylight.sh` — the entry script.
