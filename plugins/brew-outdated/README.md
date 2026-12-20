# Outdated Homebrew formulae

Shows how many Homebrew formulae are behind, in the menu bar and on the dashboard.

## What it shows

```text
Brew 3
---
Outdated formulae: 3
```

The count comes from `brew outdated --quiet`, counted line by line. `Brew ok` means zero.

## Why it caches

`brew outdated` thinks for several seconds. The result is written to
`$TOPFRAME_CACHE/brew-outdated.txt` and served from there for **6 hours**. A cached run adds
`Cached 2h ago`. Only a successful count is cached, so a failed run never poisons the next one.

**Under the current sandbox the cache cannot be read back.** The app's profile lets a plugin write
its cache but its read allowlist covers the plugin folder, not the cache, so a re-read fails and the
plugin simply re-measures. The `refreshSeconds` is 21600 s (6 h) — the same cadence as the TTL — so
the cache is a shortcut for the day the allowlist includes it, not a promise. A stale number is
never shown.

`HOMEBREW_NO_AUTO_UPDATE=1` is set: without it brew tries to fetch from GitHub, which this plugin
has no permission for.

## Permissions and limits

- `"permissions": { "network": false }` — deliberately. With auto-update off, the count is local.
- No environment keys. Refresh 21600 s, timeout 15 s.
- **The plugin sandbox can block brew itself.** The allowlist covers `/opt/homebrew/bin`,
  `/opt/homebrew/lib`, `/opt/homebrew/opt` and `/opt/homebrew/Cellar`, but Homebrew's own scripts
  live in `/opt/homebrew/Library`, which is not readable. When that happens the rows read
  `Could not count outdated formulae` and brew's own first line of stderr — never a made-up number,
  and never a zero.
- If `brew` is not in the fixed `PATH`, the row says Homebrew is not installed.
