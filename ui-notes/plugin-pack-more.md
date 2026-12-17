# Plugin pack — more system & security plugins (`plugin-pack-more`)

Ten new local plugins under `plugins/<id>/`, all **menu-bar + dashboard** (`render: "both"`), all with
`permissions: { "network": false, "data": false }`, none requiring any `environment` value. They add
to the existing 23; nothing here duplicates an existing plugin.

**No `ui/app.js` change is needed.** The plugin store already lists every installed plugin from the
manifest it reads (`id`, `name`, `description`, `render`, `refreshSeconds`, permissions). These ten
are ordinary folder plugins with no new fields, no `urlScheme`, no `open`, no `guide`. Installing the
folder is all the store needs — the table below is the metadata it will display.

## The pack

| id | name | render | refresh | env / config | description (manifest `description`) |
|----|------|--------|---------|--------------|--------------------------------------|
| `memory-pressure` | Memory pressure | both | 60 s | none | System-wide memory free percentage from memory_pressure, with wired, compressed and app memory from vm_stat. |
| `swap-used` | Swap used | both | 60 s | none | Swap file usage from sysctl, with cumulative swap-in and swap-out counters from vm_stat. |
| `iostat-disk` | Disk throughput | both | 30 s | none | Live read/write throughput for the boot disk, sampled over one second with iostat. |
| `gpu-load` | GPU load | both | 30 s | none | GPU utilisation, core count and in-use memory from the IO Registry, no root and no network. |
| `firewall-state` | Firewall state | both | 300 s | none | macOS application firewall state: global on/off, stealth mode and block-all, read without root. |
| `sip-status` | System integrity | both | 3600 s | none | System Integrity Protection and Gatekeeper state, read from csrutil and spctl without root. |
| `macos-version` | macOS version | both | 3600 s | none | The macOS version and build from sw_vers, plus the Darwin kernel version. |
| `cpu-arch` | Chip and cores | both | 3600 s | none | The Mac's chip, architecture, CPU core split and installed memory, read from sysctl and uname. |
| `network-interfaces` | Local addresses | both | 60 s | none | The Mac's local IPv4/IPv6 addresses per active interface, plus the default gateway and its interface. |
| `moon-phase` | Moon phase | both | 21600 s | none | Tonight's moon phase and illumination, and the dates of the next new and full moon, computed locally. |

## What the store should show for each

The existing store row (name, description, a menu-bar/dashboard badge from `render`, and an
enable/run control) is enough. Points worth surfacing, all already in the manifest:

- **No environment fields.** Every plugin has `"environment": []`, so the Settings → Plugins pane
  shows no input boxes. There is nothing to configure.
- **No permissions badges to warn about.** `network: false` and `data: false` for all ten, so a store
  that flags network/data access has nothing to flag.
- **Refresh cadence**, if the store shows it: 30 s (`iostat-disk`, `gpu-load`), 60 s
  (`memory-pressure`, `swap-used`, `network-interfaces`), 300 s (`firewall-state`), 3600 s
  (`sip-status`, `macos-version`, `cpu-arch`), 21600 s (`moon-phase`).
- **Sample menu-bar title** (the first output line, clipped at 24 by the app), if a preview is shown:

  | id | example bar title |
  |----|-------------------|
  | memory-pressure | `Mem 49% free` |
  | swap-used | `Swap 242 MB of 1.0 GB` |
  | iostat-disk | `Disk 85.5 MB/s` |
  | gpu-load | `GPU 8%` |
  | firewall-state | `Firewall off` |
  | sip-status | `SIP on` |
  | macos-version | `macOS 27.0.1` |
  | cpu-arch | `Apple M5` |
  | network-interfaces | `Net en0 · 172.20.10.2` |
  | moon-phase | `🌓 62%` |

## Verification status (honest)

- Every plugin runs `sh scripts/plugin-lint.sh plugins/<id>` to `OK <id>` on this Mac (macOS 27.0.1,
  Apple M5): manifest parses, entry is executable and passes `sh -n`, the stdout rows match
  `parse_output`'s grammar, no secret-looking output, and the entry also runs and parses **under the
  app's sandbox profile**.
- All ten were run under a hand-built profile mirroring the app's `(deny default)` allowlist and print
  real live data (values above are actual runs).
- `permissions.data` is never used here, so the lint's "cannot grant the data dir" caveat does not
  apply.

## Candidates evaluated and dropped

These were checked in the sandbox and rejected because the app's sandbox blocks the source, so a
plugin would have to guess or show a false reading — not shipped:

- `dns-servers` (`scutil --dns` returns "No DNS configuration available"; `/etc/resolv.conf` is a
  symlink to `/private/var/run/resolv.conf`, outside the read allowlist).
- `proxy-status` (`scutil --proxy` returns an empty dictionary).
- `vpn-connections` (`scutil --nc list` returns no services).
- `caffeine-state` (`pmset -g assertions` is reduced to "No assertions." inside the sandbox even when
  assertions exist — a wrong reading, not a degraded one).
- `low-power-mode` (`pmset -g custom` exposes only the AC Power section under the sandbox, so the
  battery-side setting is unreadable).
- `filevault-status` (`fdesetup status` fails: "Unknown volume or device specifier").
- `ssh-keys-loaded` (`ssh-add -l` returns "No user exists for uid"), `xcodebuild`/`git` (broken xcrun
  shim), `system_profiler` (blocked), `softwareupdate` (blocked), `tmutil latestbackup` (XPC blocked;
  only `tmutil status` works and it carries no last-backup date).
