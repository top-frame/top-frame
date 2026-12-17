#!/bin/sh
# Age of the newest restic snapshot or rsync target.
#
#   BACKUP_TYPE        restic | rsync. Unset is inferred: RESTIC_REPOSITORY -> restic,
#                      RSYNC_TARGET -> rsync.
#   RESTIC_REPOSITORY  required for restic (a path, or sftp:/s3:/rest:/b2:/... for a remote repo)
#   RESTIC_PASSWORD    optional, passed to restic through the environment only, never printed
#   RSYNC_TARGET       required for rsync: the directory a backup is copied into
#
# "permissions": {"network": false}. Both tools are local; a REMOTE restic repository needs
# sockets, which this manifest does not grant, so a remote repo degrades to an honest row. To use
# one, change the manifest to "network": true and reinstall (see README).
#
# The sandbox reads only /System, /usr, /bin, /sbin, /dev, the Homebrew prefixes, the plugin folder
# and /private/etc/ssl, so a repository outside those is not readable and says so, honestly.
set -u

type=${BACKUP_TYPE:-}
repo=${RESTIC_REPOSITORY:-}
pass=${RESTIC_PASSWORD:-}
target=${RSYNC_TARGET:-}

if [ -z "$type" ]; then
  if [ -n "$repo" ]; then type=restic
  elif [ -n "$target" ]; then type=rsync
  fi
fi
type=$(printf '%s' "$type" | /usr/bin/tr 'A-Z' 'a-z')

honest() { # title  line1 [line2...]
  printf '%s\n---\n' "$1"
  shift
  for line in "$@"; do printf '%s\n' "$line"; done
  exit 0
}

now=$(/bin/date +%s)
fmt_age() { # seconds -> 3s / 4m / 3h / 2d
  s=$1
  [ "$s" -ge 0 ] || s=0
  if [ "$s" -lt 60 ]; then printf '%ss' "$s"
  elif [ "$s" -lt 3600 ]; then printf '%sm' "$((s / 60))"
  elif [ "$s" -lt 86400 ]; then printf '%sh' "$((s / 3600))"
  else printf '%sd' "$((s / 86400))"; fi
}

# A local path (no scheme) that the sandbox cannot read is the most common failure; name it.
# Remote repositories (sftp:/s3:/...) are left to restic, which needs network permission for them.
case "$type" in
  restic)
    [ -n "$repo" ] || honest 'Backup ?' 'set RESTIC_REPOSITORY (or BACKUP_TYPE + RSYNC_TARGET)' 'BACKUP_TYPE is "restic", so a repository is required'
    restic=$(command -v restic 2>/dev/null) || restic=""
    [ -n "$restic" ] || honest 'Backup ?' 'restic is not installed on the plugin PATH'
    [ -x /usr/bin/jq ] || honest 'Backup ?' 'jq is missing, so the snapshot list cannot be read'
    case "$repo" in
      *:*) : ;;   # remote: restic will try; it needs network permission
      *) [ -d "$repo" ] && [ -r "$repo" ] || honest 'Backup ?' "Repository: $repo" 'the plugin sandbox cannot read that path (only /System, /usr, /bin, /sbin, /dev, Homebrew, the plugin folder and /private/etc/ssl are readable)' ;;
    esac
    export RESTIC_REPOSITORY="$repo"
    [ -n "$pass" ] && export RESTIC_PASSWORD="$pass"
    # --no-cache: restic's cache lives in $HOME ($TOPFRAME_CACHE), which the sandbox lets a plugin
    # write but not read back, so restic must not try to. --no-lock: the repository is read-only.
    snaps=$("$restic" --no-cache snapshots --json --latest 1 --no-lock 2>/dev/null)
    rc=$?
    if [ "$rc" -ne 0 ]; then
      case "$repo" in
        *:*) honest 'Backup ?' "Repository: $repo" "restic snapshots exited $rc (a remote repository needs network permission; this plugin ships with network: false)" ;;
        *)   honest 'Backup ?' "Repository: $repo" "restic snapshots exited $rc (restic's own message is in the health inspector)" ;;
      esac
    fi
    t=$(printf '%s' "$snaps" | /usr/bin/jq -r 'if type == "array" and length > 0 then .[-1].time else empty end' 2>/dev/null)
    sid=$(printf '%s' "$snaps" | /usr/bin/jq -r 'if type == "array" and length > 0 then (.[-1].short_id // empty) else empty end' 2>/dev/null)
    if [ -z "$t" ]; then
      honest 'Backup none' "Repository: $repo" 'restic reported no snapshots'
    fi
    # RFC3339 -> epoch. Drop fractional seconds, turn Z into +0000, drop the colon in the offset.
    stamp=$(printf '%s' "$t" | /usr/bin/sed 's/\.[0-9]*//; s/Z$/+0000/; s/\([+-][0-9][0-9]\):\([0-9][0-9]\)$/\1\2/')
    epoch=$(/bin/date -j -f '%Y-%m-%dT%H:%M:%S%z' "$stamp" +%s 2>/dev/null) || epoch=""
    if [ -z "$epoch" ]; then
      honest 'Backup ?' "Repository: $repo" "Snapshot: ${sid:-unknown}" "restic reported the time $t, which this plugin could not read"
    fi
    age=$(fmt_age "$((now - epoch))")
    printf '%s\n' "$age"
    printf -- '---\n'
    printf 'Age: %s\n' "$age"
    [ -n "$sid" ] && printf 'Snapshot: %s\n' "$sid"
    printf 'Taken: %s\n' "$t"
    printf 'Repository: %s\n' "$repo"
    ;;

  rsync)
    [ -n "$target" ] || honest 'Backup ?' 'set RSYNC_TARGET (the directory a backup is copied into)' 'BACKUP_TYPE is "rsync", so a target is required'
    if [ ! -d "$target" ] || [ ! -r "$target" ]; then
      honest 'Backup ?' "Target: $target" 'not a readable local directory under the plugin sandbox (only /System, /usr, /bin, /sbin, /dev, Homebrew, the plugin folder and /private/etc/ssl are readable)'
    fi
    newest=$(/usr/bin/find "$target" -type f -exec /usr/bin/stat -f '%m' {} + 2>/dev/null | /usr/bin/sort -n | /usr/bin/tail -n 1)
    case "${newest:-x}" in
      *[!0-9]*|'') honest 'Backup none' "Target: $target" 'no readable file under that directory' ;;
    esac
    age=$(fmt_age "$((now - newest))")
    printf '%s\n' "$age"
    printf -- '---\n'
    printf 'Age: %s\n' "$age"
    printf 'Target: %s\n' "$target"
    printf 'Newest file: %s\n' "$(/bin/date -r "$newest" '+%Y-%m-%d %H:%M' 2>/dev/null)"
    ;;

  *)
    honest 'Backup ?' 'set BACKUP_TYPE to restic or rsync' 'or set RESTIC_REPOSITORY / RSYNC_TARGET and the type is inferred'
    ;;
esac
exit 0
