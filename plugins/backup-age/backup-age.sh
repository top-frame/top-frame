#!/bin/sh
# How long ago a backup last ran, from the modification time of a file or folder it writes.
#
#   RESTIC_REPOSITORY  a local restic repository. restic adds a file to <repo>/snapshots for every
#                      snapshot, so that folder's time is the time of the last backup (or prune).
#   RSYNC_TARGET       any file or folder your backup touches: a log, a stamp file, the target folder.
#
# The sandbox hides file contents outside a few system folders but allows reading file times, so no
# password and no restic binary are needed. Remote repositories (sftp:, s3:, rest:) have no local
# time to read: have the backup job `touch` a file when it finishes and set RSYNC_TARGET to it.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

repo=${RESTIC_REPOSITORY:-}
path=${RSYNC_TARGET:-}
# "~" is the home folder. $HOME is the plugin's cache here, so the real one is the part before /Library/.
home=${TOPFRAME_CACHE:-$HOME}
home=${home%%/Library/*}
case "$repo" in '~/'*) repo="$home/${repo#??}" ;; esac
case "$path" in '~/'*) path="$home/${path#??}" ;; esac
if [ -n "$repo" ]; then
  case "$repo" in
    /*) path="${repo%/}/snapshots" ;;
    '~'*) path=$repo ;;   # another user's: told below to use the full path
    *) say 'Backup ?' 'A remote restic repository has no local time to read' \
         'Let the job touch a file when done, and enter that file instead' ;;
  esac
fi
[ -n "$path" ] || say 'Set up Backup age' 'Enter a restic repository, or any file or folder' 'your backup writes to, in Settings › Plugins'
case "$path" in /*) ;; *) say 'Backup ?' 'Use the full path, starting with / or ~/' ;; esac

at=$(/usr/bin/stat -f %m "$path" 2>/dev/null) || at=""
[ -n "$at" ] || say 'Backup ?' 'File or folder not found. Is the backup disk connected?'

s=$(( $(/bin/date +%s) - at ))
[ "$s" -ge 0 ] || s=0
if [ "$s" -lt 3600 ]; then age="$((s / 60))m"
elif [ "$s" -lt 172800 ]; then age="$((s / 3600))h"
else age="$((s / 86400))d"; fi

printf 'Backup %s ago\n---\n' "$age"
printf 'Last change: %s%s\n' "$(/bin/date -r "$at" '+%a %d %b, %H:%M')" "$([ "$s" -ge 604800 ] && printf ' | color=red')"
if [ -n "$repo" ]; then printf 'Read from the snapshots folder of the restic repository\n'
elif [ -d "$path" ]; then printf 'Read from the folder itself; a log or stamp file is more exact\n'
else printf 'Read from the file you set\n'; fi
exit 0
