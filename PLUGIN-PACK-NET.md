# Plugin pack: net

Five small Top Frame script plugins about the machine and the network around it. Each one is a
folder under `plugins/`, with a `plugin.json`, an executable entry script and a short `README.md`.
They are ordinary folder plugins — install them by path:

```console
$ topframe plugin install plugins/public-ip
$ topframe plugin enable public-ip
```

Install from a **folder**, not from `gallery:` or pasted JSON: the paste and gallery paths refuse
`permissions: { "network": true }`, and three of these need it. `refreshSeconds` has to be 15–86400
and `timeoutSeconds` 1–30, which every manifest below satisfies.

## What is in the pack

| id | what it shows | refresh | permissions | env keys | what it cannot do |
| --- | --- | --- | --- | --- | --- |
| `public-ip` | your public IP (ipify) and whether a tunnel/VPN interface is up | 300 s | `network: true` | none | name *which* VPN it is; find an address without the network; a plain `utun0` with no VPN address is reported as exactly that |
| `tls-expiry` | days until the TLS certificate for one host expires, warn under 14 | 21600 s | `network: true` | `TLS_HOST` (default `github.com`) | check a host needing a client certificate; check any port other than 443; report a date if the handshake fails |
| `brew-outdated` | count of outdated Homebrew formulae, 6-hour cache | 21600 s | `network: false` | none | count while Homebrew's own scripts are unreadable (the sandbox blocks `/opt/homebrew/Library`); read its own cache back inside the sandbox (see below) |
| `docker-ps` | running container count plus up to three names | 60 s | `network: false` | none | reach the Docker daemon socket — sockets need the network permission, which this plugin does not ask for, so it reports "not reachable" instead |
| `github-ci` | latest GitHub Actions run for one repo: status, conclusion, branch | 300 s | `network: true` | `GITHUB_TOKEN`, `GITHUB_REPO` (default `top-frame/top-frame`) | show older runs, logs, or a repo the token cannot read |

Every plugin is `render: "both"`: the first line of stdout is the menu-bar text, `---` starts the
dropdown rows. None of them asks for `permissions.data`, so none can read your recordings.

## Install lines

```console
$ topframe plugin install plugins/public-ip
$ topframe plugin install plugins/tls-expiry
$ topframe plugin install plugins/brew-outdated
$ topframe plugin install plugins/docker-ps
$ topframe plugin install plugins/github-ci
```

Then set `TLS_HOST` (tls-expiry) and `GITHUB_TOKEN` / `GITHUB_REPO` (github-ci) in
**Settings → Plugins**, and press **Enable** on each one you want scheduled.

## Honest failure, by design

Nothing here invents a value. When the machine or the network cannot answer, the plugin says so in a
row and still exits 0:

| situation | what you see |
| --- | --- |
| no network permission / offline (`public-ip`) | `IP offline`, `Public IP: offline (api.ipify.org did not answer)` |
| a plain `utun` with no address (`public-ip`) | `Tunnel interfaces up: utun0 … (no VPN address)` |
| host unreachable or TLS blocked (`tls-expiry`) | `TLS ?`, `Could not read the certificate (host unreachable, or TLS blocked)` |
| handshake hangs (`tls-expiry`) | same row, bounded to ~6 s by a perl alarm |
| Homebrew's scripts unreadable (`brew-outdated`) | `Brew ?`, `Could not count outdated formulae`, then brew's own first stderr line |
| no `docker` CLI (`docker-ps`) | `Docker ?`, `Docker CLI is not installed` |
| daemon down / socket blocked (`docker-ps`) | `Docker ?`, `Docker is not reachable: daemon down, or the plugin sandbox blocks its socket` |
| no token (`github-ci`) | `CI ?`, `set GITHUB_TOKEN in plugin settings` |
| bad token or rate limit (`github-ci`) | `CI ?`, `GitHub API answered 401 (check the token, the repo name, or your rate limit)` |

`GITHUB_TOKEN` is a declared environment key, so Top Frame stores it at mode `0600`, shows it as a
password field and redacts it from output. The scripts only ever put it in an `Authorization` header,
and the API body stays in a shell variable — no token is written to the cache or printed.

## Two limits worth knowing, both from the sandbox allowlist

1. **A plugin can write `$TOPFRAME_CACHE` but not read it back.** The app's read allowlist covers the
   plugin folder, `/usr`, `/bin`, `/private/etc/ssl` and friends — the cache appears only in the
   write rule. So `brew-outdated`'s 6-hour cache is re-measured rather than served: the read fails,
   the plugin falls back to running `brew` (its `refreshSeconds` is 6 h, the same cadence as the TTL),
   and it never shows a stale number. If the read rule ever includes the cache, the TTL starts paying
   off with no change to the plugin.
2. **Homebrew cannot run inside the sandbox.** `/opt/homebrew/bin`, `lib`, `opt` and `Cellar` are
   readable, but Homebrew's own scripts live in `/opt/homebrew/Library`, which is not. The plugin
   reports brew's own error line instead of a number. That is a real sandbox limit, not a bug in the
   plugin, and a plugin may not be given a way around it.

Two smaller notes: with `deny default` the sandbox has no `(allow signal)`, so `kill` is denied —
that is why `tls-expiry` bounds the handshake with a `perl` alarm instead of a watchdog, and why no
plugin relies on killing a child. And the fixed `PATH` is `/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin`;
if a tool is not in that list (a `docker` installed under a nix or colima prefix, for example), the
plugin says the tool is missing rather than guessing.
