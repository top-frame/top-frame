#!/bin/sh
# Swap: memory macOS moved to the disk because RAM was full. Read-only, no root, no network.
set -u

sw=$(/usr/sbin/sysctl -n vm.swapusage 2>/dev/null)   # total = 1024.00M  used = 242.31M  free = ...
outs=$(/usr/bin/vm_stat 2>/dev/null | sed -n 's/^Swapouts:[[:space:]]*\([0-9]*\).*/\1/p')
printf '%s\n' "$sw" | awk -v outs="$outs" '
  function mb(v) { return v ~ /G$/ ? v * 1024 : v + 0 }
  function size(m) { return m >= 1024 ? sprintf("%.1f GB", m / 1024) : sprintf("%.0f MB", m) }
  $1 != "total" { print "Swap ?\n---\nSwap use is not reported"; exit }
  {
    total = mb($3); used = mb($6)
    print (used < 1 ? "No swap" : "Swap " size(used))
    print "---"
    if (total < 1) print "macOS has not needed a swap file since the last restart"
    else printf "%s used of %s set aside on disk\n", size(used), size(total)
    if (outs > 0) printf "Written to swap since the last restart: %d pages\n", outs
  }'
exit 0
