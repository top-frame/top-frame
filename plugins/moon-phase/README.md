# Moon phase

The menu-bar item is tonight's moon: an emoji and the illumination percentage (`🌓 62%`). The
dropdown names the phase and gives the dates of the next new and full moon. `render` is `both`.

## Why it is useful

Night-sky photographers, hikers, stargazers, fishermen and anyone who tracks tides wants the moon
phase at a glance, and it is one of the few genuinely nice things to keep in the menu bar. It is
computed entirely on the machine — no API, no key, no network.

## Install

```console
$ topframe plugin install plugins/moon-phase
$ topframe plugin enable moon-phase
```

## Sample output

```text
🌓 62%
---
Phase: First quarter
Illumination: 62%
Moon age: 8.50 days
Next new moon: Jan 07, 2027
Next full moon: Dec 24, 2026
```

## How it is computed

The phase is the mean synodic cycle counted from a known new moon (2000-01-06 18:14 UTC), with a
synodic month of 29.530588853 days. `illumination` is the lit fraction of the disc for that age, and
the phase name is the nearest of the eight standard phases. Dates are formatted with `date -r` in
the Mac's local timezone (the sandbox exposes the timezone database), so they match the wall
calendar.

## What it cannot show

- **Moonrise, moonset, altitude or azimuth.** Those need the observer's location and a real
  ephemeris; this plugin computes phase only, for the whole planet.
- **Second-precision timing.** The mean-cycle approximation can be a few hours off the true new/full
  moon instant, so the dates are right but should not be used as an exact timestamp.
- **An eight-phase name is approximate.** The label is the nearest named phase, so a moon a little
  past first quarter still reads `First quarter`; the illumination percentage is the precise part.
- If the clock is unreadable the bar reads `Moon ?` with a reason row.

## Files

- `plugin.json` — manifest: refresh 21600 s (6 h), timeout 5 s, no network, no data access.
- `moon-phase.sh` — the entry script.
