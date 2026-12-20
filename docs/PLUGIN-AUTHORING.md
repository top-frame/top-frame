# Writing a Top Frame plugin — a prompt for an AI agent

Paste everything below into a capable coding agent. It is self-contained: it carries the manifest
schema, the exact output grammar, the sandbox limits and the verification step. The reference plugin
is `plugins/ask-my-mac/`; the skeleton is `docs/plugin-template/`; the lint script is
`scripts/plugin-lint.sh`.

---

You are writing one **Top Frame plugin**: a folder that holds a `plugin.json` manifest and one
executable entry point that Top Frame runs on a timer and renders as a menu-bar item and a dropdown.

Read `docs/PLUGINS.md`, `docs/plugin-template/`, and `plugins/ask-my-mac/` before writing. Match
`src-tauri/src/plugins.rs`, not just the prose: where the doc and the code disagree, the code wins.

## Deliverable

A folder named after the plugin's `id`, containing:

- `plugin.json` — the manifest below.
- `<entry>.sh` (or `.py`, `.js`) — executable, `chmod +x`.

Nothing else unless the script needs a helper file beside it (no symlinks — refused at install).

## Hard constraints (the app enforces these)

- **Sandbox:** every run is `sandbox-exec` with `(deny default)`. Allowed reads: `/System`, `/usr`,
  `/bin`, `/sbin`, `/dev`, `/opt/homebrew/bin`, `/opt/homebrew/lib`, `/opt/homebrew/opt`,
  `/opt/homebrew/Cellar`, the plugin's own folder, `/private/etc/ssl`, the resolver/hosts files, and
  the timezone database. (`(subpath "/usr")` covers `/usr/local` too, so Intel-Homebrew tools on
  `PATH` work as well as Apple-silicon ones.) On Linux and Windows there is no `sandbox-exec`, so
  plugins refuse to run — no unsandboxed fallback.
- **Declared env values are redacted from your output.** Every string value of every key you declare
  in `environment` is replaced with `[redacted]` wherever it appears in stdout. Never echo a setting
  back as a row — it will read `[redacted]`. Print a derived or formatted value instead.
- **Writable:** only `$TOPFRAME_CACHE` and `/dev/null`. **Everything else is read-only**, including
  your home folder, `/tmp` and the plugin's own folder. `2>/dev/null` is fine.
- **`HOME` is the cache dir.** `TOPFRAME_CACHE`, `TMPDIR`, `TMP`, `TEMP`, `XDG_CACHE_HOME` all point
  there too. You cannot write to `/tmp`.
- **PATH is fixed:** `/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin`. If you need a
  tool, find it in one of those prefixes — not `~/.local/bin`, not an nvm shim. If it is absent,
  degrade honestly (see below) rather than failing.
- **Network:** sockets, including loopback, exist **only** if the manifest sets
  `"permissions": { "network": true }`. Otherwise they are denied and the script must not need them.
- **Data:** reading Top Frame's own recordings requires `"permissions": { "data": true }`, which is
  **read-only**; `$TOPFRAME_CONFIG_DIR` points at that directory when granted. A plugin can never
  rewrite the history the app shows.
- **No secrets on stdout or in the cache.** Output is stored in `.topframe-state.json` and shown in
  the app. The engine redacts *declared* env values from output, but do not rely on it: never print a
  token, key or password. Read secrets only from the declared `environment` vars.
- **Timeout:** the whole process group is killed at `timeoutSeconds`. A timeout or a fatal signal
  **pauses** the plugin. Keep one run short.
- **Refresh:** `refreshSeconds` (15–86400) is how often the app *may* run it while enabled. Do not
  sleep, loop or daemonize — one run, one print, exit.
- **Fail closed:** exit code 71 with `sandbox-exec:` on stderr means the sandbox blocked you; there is
  no retry without it.

## The manifest

`plugin.json`, all fields except the last four are required. `refreshSeconds` defaults to 60,
`timeoutSeconds` to 10, `render` to `both`; they are validated at install:
`refreshSeconds` 15–86400, `timeoutSeconds` 1–30, `name` non-blank and ≤120 chars, `description` ≤280
chars and single-line, `entry` a relative path with no `..`, `environment` at most 32 safe uppercase
names, `render` one of `menu-bar`/`dashboard`/`both`, `id` ≤64 chars of `[A-Za-z0-9_-]` and equal to
the folder name.

```json
{
  "id": "build-status",
  "name": "Build status",
  "description": "Latest CI status for the main branch",
  "entry": "status.sh",
  "refreshSeconds": 60,
  "timeoutSeconds": 5,
  "environment": ["BUILD_LABEL"],
  "permissions": { "network": false, "data": false },
  "render": "both",
  "urlScheme": "buildstatus",
  "open": "https://ci.example.com/builds",
  "guide": "https://example.com/build-status/readme"
}
```

Optional: `description`, `guide` (`http(s)` link), `open` (`http(s)` or the declared `urlScheme`),
`urlScheme` (one custom scheme, 2–32 chars, lowercase; `http`, `https`, `file`, `data`, `javascript`,
`blob`, `topframe` are refused). Pasted JSON and gallery installs may not ask for `network` or
`data`; install a folder if you need either.

## The output grammar — exact

The script's **stdout** is the whole interface. `src-tauri/src/plugins.rs::parse_output`:

- The **first line is the menu-bar title**, drawn as-is and **clipped at 24 characters**.
- A line that is **exactly** `---` starts the dropdown.
- Every other line is a **row**: `Title | key=value | key=value`.
- Fields split on the literal ` | ` (space-pipe-space). A row is split at every ` | `, so a bare
  ` | ` inside a title breaks it — use ` · ` in text.
- Known keys: `color font size href bash refresh terminal alternate dropdown trim sfimage image
  length ansi`, and `paramN`. Anything else is dropped. `href` must be `http(s)://`, or the one
  scheme declared in `urlScheme`; anything else is a dead row.
- Titles are trimmed; control characters are stripped; empty titles are skipped.
- At most 500 lines are read and at most 250 rows drawn. **stderr is kept for the health inspector,
  never rendered.**

Worked example — title `Build 42` (clipped to 24), a dropdown with a separator and a clickable row:

```
Build 42 ✓
---
main branch · passed · 3m ago
Open build | href=https://ci.example.com/builds/42
```

## What a plugin cannot do

No GUI or windows. No long-running daemon or background process — the group is killed at the timeout
and nothing survives it. No writing outside `$TOPFRAME_CACHE`. No reading the app's recordings
without `permissions.data`. No network without `permissions.network`. No opening anything but
`http(s)` and one declared scheme. No `stdout` channel other than the rows above; no ANSI-free
rich text beyond the listed keys.

## Rules for what you print

- **Degrade honestly.** If a value is unreadable, print `not reported` (or a short reason) — never a
  placeholder that looks like a real reading. A missing data source is a row, not a crash.
- **Exit 0** whenever you printed rows, even if a source was unavailable. Non-zero looks like a crash.
- Keep secrets out of output. Read them from declared `environment` vars only.
- One run, one print, exit. Do not sleep.

## Self-verify before you hand it back

1. `chmod +x` the entry. `sh -n <entry>` (or `node --check`, or `python3 -c compile`) — it must parse.
2. Run `scripts/plugin-lint.sh <your-plugin-dir>`. It checks the manifest the way the app parses it,
   re-runs the entry with the app's fixed `PATH` and cache-shaped `HOME`, checks every row against the
   grammar, fails on secret-shaped output, and re-runs under a sandbox profile that mirrors the app's
   allowlist. It must print `OK <id>`.
3. Report exactly what the lint printed, plus anything it could not check (e.g. a `data` permission,
   which the lint cannot grant). Do not claim a check you did not run.
