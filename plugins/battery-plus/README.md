# Battery plus

Charge, health, cycles, temperature and charger watts in one place, plus how much the battery lost last night.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
64% ↓ 31°
---
Charge: 64% (on battery)
Health: 84%
Cycles: 520 of 1000
Battery temperature: 30.8 °C
Charger: no adapter
On battery today: 3h 12m
```

## Good to know

- The title shows the charge, `↑` while charging, `↓` on battery, and the battery temperature.
- On battery today, At 95% or more today, Overnight drain and Busiest app then come from Top Frame's own recordings. They need *Record local system history* (Settings › System history) and stay empty until something was recorded.
- Overnight means 23:00 to 07:00; "none" means the charge did not drop, for example on the charger. Without recordings from that time, the longest stretch on battery since yesterday is used.
- It may read Top Frame's own data folder on this Mac (`data` permission). Nothing is sent anywhere.
