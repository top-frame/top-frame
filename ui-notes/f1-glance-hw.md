# UI notes — F6 Bluetooth batteries (`btbatt`) and F7 Audio output (`audio`)

Backend is done in `src-tauri`: settings, sampling, the bar faces and RPC. This file lists exactly
what the settings page and the popovers have to show. Nothing here edits `ui/**`; it is the
contract for whoever does. Both modules are **off by default** and read nothing until they are put
in the bar.

## Module ids

Both ids are in `MODULES` (`settings.rs`), so they can be toggled into `bar` like any other:

| id | suggested label | what the bar item shows |
|----|-----------------|-------------------------|
| `btbatt` | Bluetooth batteries | battery glyph + the lowest connected device's % (or the chosen device's %) |
| `audio` | Audio output | the output device's short name over its volume %, or a mute glyph |

Bar faces (already drawn in `bar.rs`, nothing to do in the UI):

- `btbatt`: `42%` with a battery glyph; `off` while the radio is off; `—` with the tip
  "No battery reported" / "No Bluetooth devices" / "Bluetooth unavailable".
- `audio`: `Speakers` over `42%`, or `🔇` when muted; `—` when there is no output device.

## New settings keys (top level of `Settings`)

| key | type | default | meaning |
|-----|------|---------|---------|
| `bt_device` | string | `""` | Device to show in the bar. Empty = the lowest connected device that reports a level. An unknown name also falls back to the lowest. |
| `bt_interval_s` | number | `60` | How often `btbatt` re-reads the device list, seconds. Clamped 15–3600. |
| `audio_interval_s` | number | `5` | How often `audio` re-reads the device and volume, seconds. Clamped 1–3600. |

`bt_device` belongs with the "Reset section" fields of whatever section these rows land in.

## Snapshot keys (inside `dash` → `snap`)

The bar item is drawn from the sampler, so the dashboard already receives:

- `snap.btbatt`: `null` while the module is off, else
  `{ on: bool, devices: [{ name, percent: number|null, connected: bool }] }`
- `snap.audio`: `null` while the module is off, else
  `{ name, volume: number|null, muted: bool, devices: [string] }`

`percent` is `null` for a device that reports no battery — show "no battery", never `0%`.
`volume` is `null` for a device with no software volume — show "no volume control", never `0%`.

## RPC (in `app.rs`)

The popovers should read fresh data on open rather than only the sampler's copy.

- `bt_batteries` (no args) → `{ available: bool, on: bool, devices: [{ name, percent: number|null, connected: bool }] }`
  - `available: false` means the probe could not run at all (not "Bluetooth off"). Say
    "Could not read Bluetooth devices", do **not** claim Bluetooth is off.
  - `on: false, devices: []` means the radio is off or there are no devices — an honest empty row.
  - `percent: null` → show "no battery".
- `audio_output` (no args) → `{ available: bool, name?, volume: number|null, muted: bool, devices: [string] }`
  - `available: false` (and no `name`) means there is no output device.
  - `volume: null` → "no volume control". `muted` is the mute state.
  - `devices` are the switchable output devices, in CoreAudio's order.
- `audio_set_output` `{ name: string }` → `{ name }` (the device it switched to).
  - On error the reply is a plain error string. Show it and offer Sound Settings (below); do not
    pretend the switch worked.
- `audio_set_mute` `{ muted: boolean }` → `{ muted }`.
- `open_sound_settings` (no args) → opens System Settings › Sound. The fallback when
  `audio_set_output` fails, and for any device row you decide not to make switchable.

## Popover content

**Bluetooth batteries** — one row per device: name, level (`42%` or "no battery"), and whether it
is connected. Connected devices first. A Bluetooth-off / no-devices state is one honest row, not an
error. If a row is chosen, set `bt_device` to the device name; an empty `bt_device` means "Lowest
connected".

Copy for the empty states:

- "Bluetooth is off" (radio off)
- "No Bluetooth devices paired" (radio on, none)
- "No battery reading" (device present, reports no level)
- "Could not read Bluetooth devices" (`available: false`)

**Audio output** — the current device (full name), its volume and a mute toggle (both mandatory),
then the list of output devices to switch to. Short names are only for the menu bar; use the full
`name` here.

- Mute toggle: `audio_set_mute`.
- Device row: `audio_set_output`; on failure show the error and a "Open Sound Settings" action
  (`open_sound_settings`).
- No output: "No audio output device".

## Honest degradation

- Never show `0%` for a missing battery or `0` for a missing volume: use the words above.
- `available: false` is a read failure, not a device state — keep the two apart.
- Nothing is sampled while a module is off; a disabled module cannot leave a stale number in the
  snapshot.
