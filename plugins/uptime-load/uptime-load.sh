#!/bin/sh
# Time since the last restart, and the load average per CPU core. Read-only, no root, no network.
set -u

boot=$(/usr/sbin/sysctl -n kern.boottime 2>/dev/null | sed -n 's/^{ sec = \([0-9]*\),.*/\1/p')
load=$(/usr/sbin/sysctl -n vm.loadavg 2>/dev/null | tr -d '{}')
cores=$(/usr/sbin/sysctl -n hw.ncpu 2>/dev/null)
set -- $load

if [ -n "$boot" ]; then
  up=$(( $(/bin/date +%s) - boot ))
  if [ "$up" -ge 86400 ]; then text="$((up / 86400))d $((up % 86400 / 3600))h"
  elif [ "$up" -ge 3600 ]; then text="$((up / 3600))h $((up % 3600 / 60))m"
  else text="$((up / 60))m"; fi
  printf 'Up %s\n---\n' "$text"
  printf 'Last restart: %s\n' "$(/bin/date -r "$boot" '+%a %d %b, %H:%M')"
else
  printf 'Up ?\n---\nThe start time is not reported\n'
fi
if [ $# -ge 3 ]; then
  printf 'Load average: %s · %s · %s (1, 5, 15 min)\n' "$1" "$2" "$3"
  [ -n "$cores" ] && awk -v l="$1" -v n="$cores" 'BEGIN { printf "That is %.0f%% of %d cores\n", 100 * l / n, n }'
else
  printf 'Load average: not reported\n'
fi
exit 0
