# RSS unread

Item count for one RSS 2.0 or Atom feed: the count in the menu bar, the latest titles and dates in
the dropdown. `render` is `both`.

## What it shows

RSS 2.0 (`https://news.ycombinator.com/rss`):

```text
Feed 30
---
Recent items: 30 (this feed does not expose an unread count)
Mistral 5 Nano and Flash · 17 Dec 2026 | href=https://mistral.ai/news/mistral-5/
Bill C-22's passage is a generational mistake · 17 Dec 2026 | href=https://openmedia.org/press/item/bill-c-22s-passage-is-a-generational-mistake
OpenCode ditches Electron for native Rust: up to 100x faster, 40 MB RAM · 17 Dec 2026 | href=https://opencode.ai/changelog/v2.6.0
```

Atom (`https://github.com/rust-lang/rust/releases.atom`):

```text
Feed 10
---
Recent items: 10 (this feed does not expose an unread count)
Rust 1.100.1 · 2026-11-27 | href=https://github.com/rust-lang/rust/releases/tag/1.100.1
Rust 1.100.0 · 2026-11-12 | href=https://github.com/rust-lang/rust/releases/tag/1.100.0
```

## Install

```console
$ topframe plugin install plugins/rss-unread
$ topframe plugin enable rss-unread
```

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `RSS_URL` | the feed address, `http(s)` | unset |
| `RSS_COUNT_REGEX` | optional: a regex with one capture group; the first number in that group is shown as the count instead | unset |

Set both in **Settings → Plugins → RSS unread**.

**The count is the item count, not an unread count.** Almost no feed publishes how many entries you
have not read — a feed hands out recent entries, and the reader tracks what you have seen. So the row
says so rather than guessing. `RSS_COUNT_REGEX` is the way out for a feed that *does* embed a real
total: point it at that number, for example `Items: ([0-9]+)`, and the menu bar shows that number and
the row is labelled `read from RSS_COUNT_REGEX`.

## Permissions and limits

- `"permissions": { "network": true }` — required. One `curl -L --max-time 6` per run.
- Refresh 900 s, timeout 10 s.
- Parsing is `/usr/bin/perl`, which ships with macOS and is on the plugin PATH. A missing perl, or an
  address that returns something that is not a feed, prints an honest row instead of a number.
- It counts the entries the feed publishes, so a feed that truncates to 10 entries reads `10`. It
  cannot authenticate, cannot count items behind a login, and cannot show more than the latest eight
  titles.
- Order and dates come from the feed as written; a feed that lists entries out of order is repeated
  here in that same order.

## Files

- `plugin.json` — manifest: refresh 900 s, timeout 10 s, network, no data access.
- `rss-unread.sh` — the entry script (the perl parser is a string inside it, not a separate file,
  because a sandboxed plugin cannot write the temp file a heredoc would need).
