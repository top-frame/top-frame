# Plugin pack: dev

Four small Top Frame script plugins for the things a developer checks all day: the Hacker News
front page, an RSS/Atom feed, whether a host is up, and unread GitHub notifications. Each one is a
folder under `plugins/`, with a `plugin.json`, an executable entry script and a short `README.md`.
They are ordinary folder plugins — install them by path:

```console
$ topframe plugin install plugins/hackernews
$ topframe plugin enable hackernews
```

Install from a **folder**, not from `gallery:` or pasted JSON: the paste and gallery paths refuse
`permissions: { "network": true }`, and all four of these need it. `refreshSeconds` has to be 15–86400
and `timeoutSeconds` 1–30, which every manifest below satisfies.

## What is in the pack

| id | what it shows | refresh | permissions | env keys | what it cannot do |
| --- | --- | --- | --- | --- | --- |
| `hackernews` | top Hacker News story: its score in the bar, the top five with points and comments below | 600 s | `network: true` | none | show a story below the fifth; rank by points itself (Hacker News ranks its own front page, so the top story is not always the highest-scoring one); read anything offline |
| `rss-unread` | item count for one RSS 2.0 or Atom feed, plus the latest eight titles and dates | 900 s | `network: true` | `RSS_URL`, `RSS_COUNT_REGEX` (optional) | show a true unread count — almost no feed publishes one, so it says "recent items"; authenticate, or count items the feed itself truncates away; work without `/usr/bin/perl` |
| `port-check` | whether `host:port` accepts a TCP connect, with latency and the last three probes | 60 s | `network: true` | `CHECK_HOST` (default `1.1.1.1`), `CHECK_PORT` (default `443`) | prove a service is *healthy* — a connect that succeeds is all it sees; check UDP; check a name that will not resolve; keep a history across runs |
| `github-notifications` | unread GitHub notification count for the token's account | 300 s | `network: true` | `GITHUB_TOKEN` | list or open a notification, or mark one read; work without a token that has the `notifications` scope |

Every plugin is `render: "both"`: the first line of stdout is the menu-bar text, `---` starts the
dropdown rows. None of them asks for `permissions.data`, so none can read your recordings.

## Install lines

```console
$ topframe plugin install plugins/hackernews
$ topframe plugin install plugins/rss-unread
$ topframe plugin install plugins/port-check
$ topframe plugin install plugins/github-notifications
```

Then set `RSS_URL` (rss-unread), `CHECK_HOST` / `CHECK_PORT` (port-check) and `GITHUB_TOKEN`
(github-notifications) in **Settings → Plugins**, and press **Enable** on each one you want scheduled.
`hackernews` needs no settings at all.

## Honest failure, by design

Nothing here invents a value. When a source cannot answer, the plugin says so in a row and still
exits 0:

| situation | what you see |
| --- | --- |
| offline (`hackernews`) | `HN offline`, `Hacker News did not answer (offline, or DNS blocked)` |
| no `jq` (`hackernews`) | `HN ?`, `jq is missing, so the API response cannot be read` |
| no `RSS_URL` (`rss-unread`) | `Feed ?`, `set RSS_URL in plugin settings` |
| the address is not a feed (`rss-unread`) | `Feed ?`, `That address did not return an RSS or Atom feed` |
| malformed XML with a feed opening tag (`rss-unread`) | `Feed ?`, `The feed has items the parser could not read (malformed XML?)` |
| a name that will not resolve, or a refused port (`port-check`) | `down`, `Recent (this run): down · down · down` |
| a black-holed address (`port-check`) | same `down` row, inside 6.4 s (see below) |
| no token (`github-notifications`) | `GH ?`, `set GITHUB_TOKEN in plugin settings` |
| bad token or missing scope (`github-notifications`) | `GH ?`, `GitHub answered 401: the token is invalid, or it lacks the notifications scope` |

`GITHUB_TOKEN` is a declared environment key, so Top Frame stores it at mode `0600`, shows it as a
password field and redacts it from output. The script only ever puts it in an `Authorization` header,
and no plugin writes a token to the cache or prints one.

## Four things the sandbox decides, not the plugin

1. **A plugin can write `$TOPFRAME_CACHE` but not read it back.** The read allowlist covers the
   plugin folder, `/usr`, `/bin`, `/private/etc/ssl` and friends; the cache appears only in the write
   rule. Verified directly: `hackernews` writes a 4501-byte id list that is visible from outside and
   returns `read DENIED - the cache is write-only` from inside. So `hackernews` refetches its ranked
   list every run rather than serving a stale one, and `port-check`'s streak is the three probes of
   the current run rather than a made-up history file.
2. **A heredoc is not usable.** bash backs a heredoc with a temp file, and the sandbox lets a plugin
   write only its cache, so a heredoc fails with `cannot create temp file for here document`. That is
   why `rss-unread`'s perl parser is a plain single-quoted string inside the script. Note this is a
   failure the linter does *not* catch: with `RSS_URL` unset the script exits before reaching the
   parser, so the bug only shows when the env keys are set.
3. **`nc` works under the sandbox, and `-G` bounds the connect on its own.** That makes `port-check`
   safe without a watchdog — there is no `(allow signal)` in the profile, so `kill` is denied anyway.
   Measured: a black-holed address (`10.255.255.1:443`) returns `down` in 6.4 s under the app's
   sandbox and 6.3 s without it, inside the 8 s `timeoutSeconds` and far inside the 10 s ceiling.

4. **`/bin/date` cannot see the local timezone.** Neither `/private/etc/localtime` nor
   `/var/db/timezone` is in the read allowlist, so inside the sandbox `date` reports UTC while looking
   exactly like a local time. `port-check` prints the zone abbreviation (`Last check: 19:30:41 UTC`)
   so the row cannot be read as the wrong time.

`curl` is always called with `--max-time` well under `timeoutSeconds`: 4 s and 5 s for `hackernews`
(two calls, worst case 9 s), 6 s for `rss-unread`, 8 s for `github-notifications`.

## Verification

All four were run with `HOME`/`TOPFRAME_CACHE` set to a temp dir and the app's fixed `PATH`, and
again under a hand-written `sandbox-exec` profile mirroring the app's allowlist. `sh scripts/plugin-lint.sh plugins/<id>`
prints `OK` for all four (`hackernews`, `rss-unread`, `port-check`, `github-notifications`). The
degraded paths above were each reproduced; `hackernews` and `github-notifications` need the live
network for their happy path, and the GitHub count was read with a real token while checking that the
token never appears on stdout, in the stderr stream, or in the cache directory.
