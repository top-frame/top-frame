# Memory pressure

How much memory macOS can still hand out, and what uses the rest.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
Mem 62% free
---
Free: 62%
Total: 24.0 GB
Wired: 2.9 GB
Compressed: 1.1 GB
App memory: 9.8 GB
```

## Good to know

- The percentage is macOS's own figure. It counts files kept in memory as free, because macOS drops them when an app needs room.
- Wired memory cannot be moved. Compressed memory is macOS squeezing apps you are not using. A lot of it, together with swap, means the Mac is short of memory.
