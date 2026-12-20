# Plugin pack: lab

Four Top Frame folder plugins that read a homelab and a general-purpose JSON endpoint. Each is a
folder under `plugins/` with a `plugin.json`, an executable POSIX `sh` entry script and a `README.md`.
Install by path:

```console
$ topframe plugin install plugins/pihole-stats
$ topframe plugin enable pihole-stats
```

Install from a **folder**, never from `gallery:` or pasted JSON: both of those refuse
`permissions: { "network": true }`, and three of these need it. `refreshSeconds` is 15–86400 and
`timeoutSeconds` is 1–30 for all four. None asks for `permissions.data`.

## What is in the pack

| id | what it shows | refresh | permissions | env keys | what it cannot do |
| --- | --- | --- | --- | --- | --- |
| `pihole-stats` | queries blocked today from a Pi-hole, with the blocked share and blocking state | 300 s | `network: true` | `PIHOLE_URL` (required), `PIHOLE_TOKEN` (optional) | read a password-protected Pi-hole v6 without a token; read v6 with a wrong token; show anything but *today*. The v6 shape is confirmed from the official OpenAPI spec, not a live v6 box |
| `json-api` | the value at a dot-path in any JSON URL, with an optional unit | 120 s | `network: true` | `JSON_API_URL`, `JSON_API_PATH` (both required), `JSON_API_UNIT` (optional) | one value per install; no headers, auth, POST or query building; no JSONPath/wildcards; keys with a `.` in them |
| `tailscale-status` | Tailscale up/down plus online peer count, self node and tailnet | 60 s | `network: true` | none | read `/Applications` (the sandbox forbids it), so an app-bundle-only install is unreachable; change `up`/`down`; list peer names |
| `backup-age` | age of the newest restic snapshot or newest file under an rsync target | 3600 s | `network: false` | `BACKUP_TYPE` (`restic`/`rsync`, inferred), `RESTIC_REPOSITORY`, `RESTIC_PASSWORD` (optional), `RSYNC_TARGET` | reach a **remote** restic repo without editing the manifest to `network: true`; read a local repo/target outside the sandbox's read allowlist; show snapshot size (`restic snapshots --json` does not report it) |

## Install lines

```console
$ topframe plugin install plugins/pihole-stats
$ topframe plugin install plugins/json-api
$ topframe plugin install plugins/tailscale-status
$ topframe plugin install plugins/backup-age
```

Then set the env keys in **Settings → Plugins** (`PIHOLE_URL`, or `JSON_API_URL` + `JSON_API_PATH`,
or `RESTIC_REPOSITORY` / `RSYNC_TARGET`) and press **Enable** on each one you want scheduled.

## Sandbox facts this pack relies on

- **The read allowlist is the whole world for `backup-age`.** Only `/System`, `/usr`, `/bin`, `/sbin`,
  `/dev`, the Homebrew prefixes, the plugin's own folder and `/private/etc/ssl` are readable. A backup
  target in your home folder, `/Volumes` or `/tmp` is not, and the plugin says exactly that rather than
  reporting a stale age.
- **The cache is write-only.** The app's profile lets a plugin write `$TOPFRAME_CACHE` but not read it
  back. No plugin here depends on reading its cache.
- **`python3` is not usable inside the sandbox.** `/usr/bin/python3` is an xcrun shim whose first load
  is blocked; `node` is not on the plugin `PATH`. `jq` and `perl` work, and `json-api` parses with
  `jq`, the same tool the other networked plugins use.
- **`/Applications` is not readable.** `tailscale-status` tries `tailscale status --json` first, then
  the daemon's local API at `http://100.100.100.100/localapi/v0/status`; a Tailscale that exists only
  as `Tailscale.app` cannot be reached from a plugin.

## Secrets

`PIHOLE_TOKEN` and `RESTIC_PASSWORD` are declared environment keys, so Top Frame stores them at mode
`0600`, shows them as password fields and redacts them from output. The scripts never rely on that:
the token is only ever put in a v6 `/api/auth` request body, the password only in restic's own
environment, and neither is printed or written to the cache.

## Honest failure, by design

Nothing here invents a value. When a source cannot answer, the plugin prints a row and exits 0.

| situation | what you see |
| --- | --- |
| `PIHOLE_URL` unset (`pihole-stats`) | `Pi-hole ?`, `set PIHOLE_URL (for example http://pi.hole) in plugin settings` |
| Pi-hole unreachable / wrong token (`pihole-stats`) | `Pi-hole ?`, `… did not answer … (HTTP 000)` or `… rejected the token (v6 /api/auth, HTTP 401)` |
| `JSON_API_URL`/`JSON_API_PATH` unset (`json-api`) | `json-api ?`, `set JSON_API_URL …` / `set JSON_API_PATH …` |
| no value at the path (`json-api`) | `json-api ?`, `No value at that path in <url>` |
| URL unreachable / non-200 / not JSON (`json-api`) | `json-api ?`, `… did not answer …` / `… answered HTTP 500 …` / `… body is not JSON this jq can read` |
| tailscale absent (`tailscale-status`) | `TS ?`, `tailscale is not installed (nothing on PATH, no Tailscale.app binary)` |
| restic absent (`backup-age`) | `Backup ?`, `restic is not installed on the plugin PATH` |
| env unset (`backup-age`) | `Backup ?`, `set BACKUP_TYPE to restic or rsync` |
| repo/target unreadable (`backup-age`) | `Backup ?`, `the plugin sandbox cannot read that path (…)` |
| no snapshots (`backup-age`) | `Backup none`, `restic reported no snapshots` |
