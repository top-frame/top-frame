# Backup age

How old the newest backup is, from a restic snapshot or the newest file in an rsync target.

## What it shows

restic:

```text
3h
---
Age: 3h
Snapshot: 4f2a9c1e
Taken: 2026-12-17T09:41:12.329182+00:00
Repository: /Volumes/Backup/restic
```

rsync:

```text
2d
---
Age: 2d
Target: /Volumes/Backup/mirror
Newest file: 2026-12-15 04:00
```

The menu bar is just the age: `45s`, `12m`, `3h`, `2d`.

## The env keys

- `BACKUP_TYPE` — `restic` or `rsync`. Optional: if unset it is inferred — `RESTIC_REPOSITORY` set
  means restic, else `RSYNC_TARGET` set means rsync.
- `RESTIC_REPOSITORY` — required for restic. A local path, or a remote repo string such as
  `sftp:user@host:/srv/restic`, `s3:...`, `rest:https://...`, `b2:...`, `rclone:...`.
- `RESTIC_PASSWORD` — optional. Passed to restic through `RESTIC_PASSWORD` in the child environment
  only. It is never printed and never cached.
- `RSYNC_TARGET` — required for rsync: the local directory the backup is copied into. The plugin uses
  the newest file mtime under it.

## restic details

`restic --no-cache snapshots --json --latest 1 --no-lock` is run with `RESTIC_REPOSITORY` (and
`RESTIC_PASSWORD` when set) in the environment. `--no-cache` is deliberate: restic's cache lives in
`$HOME`, which under the sandbox is `$TOPFRAME_CACHE` — writable but not readable back — so restic
must be told not to use it. `--no-lock` avoids writing a lock into a repository the plugin can only
read. The newest snapshot's `time` is converted from RFC 3339 to a local age.

**Total size is not shown.** `restic snapshots --json` does not report snapshot size; that needs a
separate `restic stats` pass over the repository, which is too slow to run every hour. Snapshot id and
time are shown instead.

## Permissions and the sandbox's read allowlist

`"permissions": { "network": false }`. Both tools are local, and restic is local for a local
repository. **A remote restic repository needs sockets**, which this manifest does not grant, so a
remote repo degrades to an honest row. To use one, change the manifest to
`"permissions": { "network": true }` and reinstall the folder.

The plugin sandbox reads only `/System`, `/usr`, `/bin`, `/sbin`, `/dev`, the Homebrew prefixes, the
plugin folder and `/private/etc/ssl`. A repository or target outside those — anywhere in your home
folder, `/Volumes`, `/tmp`, an external disk — is **not readable**, and the plugin says exactly that
rather than reporting a stale age:

```text
Backup ?
---
Repository: /Volumes/Backup/restic
the plugin sandbox cannot read that path (only /System, /usr, /bin, /sbin, /dev, Homebrew, the plugin folder and /private/etc/ssl are readable)
```

## Degraded rows

Every missing piece has its own row in `/README` style, never a placeholder that looks like a real
age: unset type, missing repository/target, restic not installed, unreadable path, restic non-zero
exit (with the network hint when the repo is remote), no snapshots, an unparsable time, and no files
under an rsync target. All exit 0.

## Permissions and settings

- Refresh 3600 s, timeout 15 s.
- `RESTIC_PASSWORD` is declared so it can be set in Settings → Plugins, and is only ever handed to
  the restic child process.

## What it cannot do

- No size, as above.
- No remote repository without editing the manifest to `network: true`.
- No local path outside the sandbox's read allowlist.
- rsync mode reports the newest file, not a snapshot set; a half-finished copy that has one new file
  will look fresh. Point it at a completed mirror, or at `date`-stamped directories.
