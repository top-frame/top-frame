# News feed (RSS)

How many new items a news feed had in the last 24 hours, with the latest titles.

Turn it on in **Settings › Plugins**. It refreshes every 15 minutes.

## Sample output

```text
3 new
---
Top Frame releases
3 in the last 24 hours
Version 5.0.0 · 21 Dec | href=https://github.com/top-frame/top-frame/releases
```

## Settings

| Setting | What it does |
| --- | --- |
| Feed address (`RSS_URL`) | Address of the RSS or Atom feed. Required |
| Number to look for (`RSS_COUNT_REGEX`) | Optional, for feeds that carry their own number: a Perl regular expression. The first number it matches is shown instead |

## Good to know

- Feeds do not know what you have read, so it counts new items, not unread ones.
- Network: only the address you set, every 15 minutes.
- Feeds that need a sign-in do not work.
