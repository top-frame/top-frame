# Thermal

Shows thermal pressure and CPU temperature from whatever macOS exposes **without root**. When a
sensor is not exposed the plugin prints `not reported` — it never guesses a number.

## Install

```console
$ topframe plugin install plugins/thermal
$ topframe plugin enable thermal
```

## What it reads

- Thermal pressure: `/usr/sbin/sysctl -n kern.thermal_pressure` when the kernel offers it, else
  `/usr/bin/pmset -g therm` (`CPU_Speed_Limit`, or `No thermal warning level has been recorded`).
- CPU temperature: Apple-silicon Macs expose none without root; some Intel Macs expose
  `machdep.xcpm.cpu_thermal_level`, which is a level, not degrees, and is labelled as such.

Read-only, no network.

## What it cannot show

On a modern Apple-silicon Mac this plugin will honestly print:

```
Thermal: not reported
---
Thermal pressure: not reported - pmset cannot read it inside the plugin sandbox
CPU temperature: not reported - macOS exposes no CPU temperature without root
```

`pmset -g therm` needs the `com.apple.system.power.*` notification services, which the plugin
sandbox denies, and the SMC temperature sensors need root or a third-party tool
(`powermetrics`, `smc`, iStats). None of that is available to a sandboxed plugin, so the honest
answer is `not reported`.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 5 s, no network, no data access.
- `thermal.sh` — the entry script.
