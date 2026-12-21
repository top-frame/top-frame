# Disk activity

How much the startup disk reads and writes right now.

Turn it on in **Settings › Plugins**. It refreshes every 30 seconds.

## Sample output

```text
Disk 24.6 MB/s
---
Throughput: 24.6 MB/s (last of two 1 s samples)
Transfers: 310/s
Average transfer: 81.2 KB
```

## Good to know

- It measures for one second, every 30 seconds, so short bursts in between are missed.
- Reading and writing are added together: the macOS tool behind it does not split them.
