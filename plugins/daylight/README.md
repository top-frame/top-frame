# Daylight

Sunrise, sunset and how much daylight is left today in your city.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
3h 40m of light
---
Berlin, Germany
Sunrise 08:14 · sunset 15:54
Day length: 7h 39m
```

## Settings

| Setting | What it does |
| --- | --- |
| City (`DAYLIGHT_LOCATION`) | A city name, for example `Berlin`, or `Paris, Texas` when there are several. Required |

## Good to know

- Before sunrise and after sunset the menu bar shows the next sunrise.
- Network: `open-meteo.com` gets the city name once, to find out where it is. After that the times are worked out on this Mac, right to about a minute, and it works offline. No key, no location permission.
- All times are the city's local times.
