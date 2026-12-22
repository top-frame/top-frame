#!/bin/sh
# Free space on the startup disk. Read-only, no root, no network.
# df counts what is free right now. Finder adds space macOS can purge on demand, so it shows more.
set -u

# The data volume holds your files; / is the small sealed system volume in the same container.
line=$(/bin/df -k /System/Volumes/Data 2>/dev/null | sed -n '2p')
[ -n "$line" ] || line=$(/bin/df -k / 2>/dev/null | sed -n '2p')
printf '%s\n' "$line" | awk '
  function size(k,   g) { g = k * 1024 / 1e9; return g >= 1000 ? sprintf("%.2f TB", g / 1000) : g >= 100 ? sprintf("%.0f GB", g) : sprintf("%.1f GB", g) }
  $2 !~ /^[0-9]+$/ || $2 == 0 { print "Disk ?\n---\nFree space is not reported"; exit }
  {
    pct = $4 * 100 / $2
    printf "%s free\n---\n", size($4)
    printf "%s of %s free (%d%%)\n", size($4), size($2), pct
    if (pct < 10) print "Under 10% free: macOS slows down when the disk is nearly full | color=red"
  }'
exit 0
