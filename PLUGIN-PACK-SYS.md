# Plugin pack: system health (`feat/plugin-pack-sys`)

Five read-only macOS plugins: battery health, disk free space, thermal, uptime/load and fan speed.
Each is a local folder under `plugins/<id>/` with a `plugin.json`, an executable `sh` entry script
and a `README.md`.

None of them request the network and none request `"data": true`, so none can read the app's
recordings. Everything they read comes from `ioreg`, `sysctl`, `df`, `ps` and `diskutil` inside the
plugin sandbox allowlist.

## The pack

| id | What it shows | refresh | permissions | What it cannot show |
| --- | --- | --- | --- | --- |
| `battery-health` | Menu bar: battery health % and cycle count. Dropdown: health, cycles, charge %. | 60 s | `network: false` | On a Mac with no battery: `Batt n/a`. Battery condition and temperature are not exposed to the sandbox. |
| `disk-free` | Menu bar: free space on the boot volume + SMART status. Dropdown: free/total GB and %, SMART, plus a plain below-10 % row. | 60 s | `network: false` | **SMART status is not readable in the sandbox** — `diskutil` needs the DiskManagement framework, so it prints `not available in the plugin sandbox`. Boot volume only. |
| `thermal` | Menu bar: thermal pressure. Dropdown: thermal pressure and CPU temperature. | 60 s | `network: false` | **On Apple silicon both rows read `not reported`** — `pmset -g therm` is blocked by the sandbox and macOS exposes no CPU temperature without root. Never guesses a number. |
| `uptime-load` | Menu bar: 1-minute load average + uptime. Dropdown: uptime, full load triplet, busiest process by CPU. | 15 s | `network: false` | **The busiest-process row reads `not reported` in the sandbox** — `ps` and `top` are blocked (execution returns `Operation not permitted`). Load and uptime come from `sysctl`, so they are always real. |
| `fan-speed` | Menu bar: fan RPM when exposed. Dropdown: fan RPM, or an honest "fans are not exposed on this Mac" row. | 60 s | `network: false` | Fan RPM is behind the SMC user client, which needs root or a third-party tool, so most Macs get the honest row. Always exits 0. |

All five declare `"permissions": { "network": false }`, no `environment`, and `render: "both"`.
Timeouts are 5 s (8 s for `disk-free`), all within the documented 1–30 s range; refreshes are 15 s
and 60 s, within 15–86400 s.

## Install

Run each from the repository root:

```console
$ topframe plugin install plugins/battery-health
$ topframe plugin install plugins/disk-free
$ topframe plugin install plugins/thermal
$ topframe plugin install plugins/uptime-load
$ topframe plugin install plugins/fan-speed
```

Then enable the ones you want:

```console
$ topframe plugin enable battery-health
```

## Output format

Each script prints the menu-bar text first, then a `---` line, then one row per line — the format in
[docs/PLUGINS.md](docs/PLUGINS.md). Rows that name a value macOS or the sandbox will not expose say
`not reported` (or the honest equivalent) rather than showing a guess. Every script exits 0.

## Verified on

`Mac17,3` / `Apple M5`, macOS 26. Each script was checked with `sh -n`, each manifest with a JSON
parser, then run both directly with a sandbox-like environment and under `sandbox-exec` with a
hand-written profile mirroring the app's `(deny default)` allowlist. All five produce their
documented rows and exit 0 under the sandbox.
