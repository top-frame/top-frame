# CPU temperature

CPU temperature, and whether macOS slows the Mac down because of heat.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
54 °C
---
CPU: 54 °C
Heat: normal, full speed
```

## Good to know

- The readings come from Top Frame itself: plugins cannot read the sensors. That is why it has the `data` permission.
- On a Mac that reports no CPU temperature, the menu bar shows Normal, Warm, Hot or Too hot instead.
- Needs Top Frame 5.0 or later.
