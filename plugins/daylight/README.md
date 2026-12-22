# Daylight

Sunrise, sunset and how much daylight is left today in your city.

Turn it on in **Settings › Plugins**. It refreshes every 15 minutes.

## Sample output

```text
3h 40m of light
---
Berlin, Germany
Sunrise 08:14 · sunset 15:54
Day length: 7h 39m
Open-Meteo | href=https://open-meteo.com/
```

## Settings

| Setting | What it does |
| --- | --- |
| `DAYLIGHT_LOCATION` | A city name, for example `Berlin` or `New York`. Required |

## Good to know

- Before sunrise and after sunset the menu bar shows the next sunrise.
- Network: `open-meteo.com` gets the city name once and its coordinates every 15 minutes. No key, no location permission.
- All times are the city's local times.
