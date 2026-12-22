# UI notes — the 5.0 bug-fix and hardening pack (B1 B3 B4 B5 B6 B7 B9 B10 B11 B13 B17)

Backend mostly. What each fix adds to the contract the UI already reads:

## Dash (new keys)

- `power_helper`: `{ "backend": "smappservice" | "launchdaemon", "installed": bool, "current": bool }`
  (#B5). `backend` is the install path this copy uses; `installed` = something is on that path;
  `current` = installed and this build's helper version (an older LaunchDaemon lacks newer actions).
  The value is cached 10 s on the tray side. Show it in Settings › About / the Keep-awake section as
  one line, e.g. "Power helper: LaunchDaemon · installed · current" or
  "Power helper: SMAppService (not installed)". Do not offer to switch backends; the build picks it.
- `settings_bad`: `string | null` (#B9). Non-null right after a load that reset bad values or used
  defaults because `settings.json` would not parse. Show it as a dismissible banner on the
  dashboard (and at the top of Settings › General):
  `btn("Dismiss", () => call("settings_clear_bad"))` then hide. The `.bad` copy of the file is kept
  on disk either way. The notice also goes away by itself the next time settings are saved.

## Settings row

- `dvr_keep_days`: number 1–30, default 2 (#B6). "Keep recordings for N days" in the Timeline/DVR
  settings group. `2` is the old fixed 48 h. Also show the bytes used:
  `call("dvr_usage")` → a plain number of bytes (segments `dvr-*.jsonl` only) → e.g.
  "Using 3.1 MB — recordings older than N days are deleted once a day".

## RPC

- `bar_fit` (#B13) → `{ "items": [{ "module": "cpu", "width_px": 32.4, "unplaced": false }],
  "unplaced": ["ping"], "screen_width": 1512.0, "usable_width": 982.8, "total_width": 540.1,
  "estimated_fit": 20, "estimated_dropped": 7 }`. `items` is in bar order, left to right; widths are
  the rendered face widths (a drawing estimate, not a measured frame). `unplaced` = modules macOS
  actually left off the bar (same list the doctor now names). `estimated_*` assume the app menu and
  system items take 35 % of the screen, so they warn a little early. Say so if you show them.
- `plugin_clear_cache` `{ "id": "…" }` (#B7) → `{ "id": "…", "cleared_bytes": 12345 }`; error when
  the plugin is missing, running, or its cache path is not a regular directory. CLI:
  `topframe plugin clear-cache <id>`.
- `settings_clear_bad` (#B9) → `null`; removes the notice (the `.bad` file stays).
- `dvr_usage` (#B6) → integer bytes.

## Plugin list (`plugin_list` / the store)

- Every record now carries `cacheBytes` (#B7). The cache is capped at 16 MiB: before each run the
  oldest files are dropped until the folder is back under the cap. In the store, under each plugin's
  row, show "Cache: 1.2 MB" with a `btn("Clear cache", …, "mini")` that calls
  `plugin_clear_cache { id }` and toasts `Cleared 1.2 MB`.
- A plugin folder whose `plugin.json` or entry script will not load is **no longer skipped** (#B17):
  it appears in the list as `{ "id": "<folder>", "name": "<folder>", "broken": true, "error": "…",
  "enabled": false, "output": null, "items": [], "cacheBytes": n }`. Render it dimmed with the error
  text and only a Remove button (the existing `plugin_remove { id }` now accepts its folder name).
  Keep it out of the bar/dashboard renderers (they already require `items` / valid records).

## Other facts the copy may use

- `energy` report adds `estimated: true` (always, when a session exists), `estimate_note`
  ("estimated from CPU share; GPU, disk and wakeups are not counted") and `gpu_pct` (whole-machine
  GPU at the last sample, omitted when unknown) (#B4). Under the energy table print
  `estimate_note`; when `gpu_pct >= 40` add "GPU was at N% — GPU work is not attributed to apps, so a
  GPU-heavy app may sit lower than it deserves".
- `netmon` report adds `monitor_only: true` and `blocking: false` (#B3): there is no per-app network
  blocker (it needs a Network Extension). The per-app network list must say "Monitor only" and must
  not offer a block button.
- Quitting with a profile applied now restores every knob it changed before exit (#B1) — no UI.
- `topframe doctor` now lists modules macOS left off the bar and includes `power_helper` and
  `bar` (the `bar_fit` reply) in its JSON.
