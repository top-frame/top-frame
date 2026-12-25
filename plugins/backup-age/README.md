# Backup age

Shows how long ago your last backup ran, so you notice when it stops.

Turn it on in **Settings › Plugins**. It refreshes every 1 hour.

## Sample output

```text
Backup 5h ago
---
Last change: Mon 21 Dec, 17:02
Read from the snapshots folder of the restic repository
```

## Settings

| Setting | What it does |
| --- | --- |
| Restic repository (`RESTIC_REPOSITORY`) | Path of a local restic repository, for example `/Volumes/Backup/restic` |
| Or any file or folder (`RSYNC_TARGET`) | Or: any file or folder your backup writes to, for example `~/.last-backup` |

## Good to know

- It reads only the modification time, never the contents, so it needs no password and no restic.
- For restic it uses the `snapshots` folder, which changes with every backup (and when you prune old ones).
- A log or stamp file is more exact than a large folder: a folder's time changes only when something directly inside it is added or removed. The easy way is to end your backup script with `touch ~/.last-backup` and set `RSYNC_TARGET` to that file.
- Remote repositories (`sftp:`, `s3:`, `rest:`) have no local time to read. Use a stamp file for them.
- For Time Machine, use the built-in Time Machine module instead.
- The row turns red after 7 days.
