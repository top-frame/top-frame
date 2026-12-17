#!/bin/sh
# Free space on the boot volume and disk health, read-only (no root, no network).
#
# `df -k /` gives the free space. `diskutil info /` gives the SMART status, but it needs the
# DiskManagement framework, which the plugin sandbox does not expose, so that reading degrades to
# an honest row rather than a guess.

df_line=$(/bin/df -k / 2>/dev/null | sed -n '2p')
total=$(printf '%s\n' "$df_line" | awk '{print $2}')
avail=$(printf '%s\n' "$df_line" | awk '{print $4}')

case "$total" in
  ''|*[!0-9]*) total=0 ;;
esac
case "$avail" in
  ''|*[!0-9]*) avail=0 ;;
esac

if [ "$total" -le 0 ]; then
  printf 'Disk n/a\n'
  printf -- '---\n'
  printf 'Free space on the boot volume is not reported\n'
  exit 0
fi

# df -k counts 1024-byte blocks; present GB in decimal so the figure matches the Finder.
free_pct=$(( avail * 100 / total ))
avail_gb=$(awk "BEGIN { printf \"%.0f\", $avail * 1024 / 1000000000 }")
avail_gb1=$(awk "BEGIN { printf \"%.1f\", $avail * 1024 / 1000000000 }")
total_gb1=$(awk "BEGIN { printf \"%.1f\", $total * 1024 / 1000000000 }")

smart=$(/usr/sbin/diskutil info / 2>/dev/null | sed -n 's/.*SMART Status: *\(.*\)/\1/p' | head -1)

if [ -n "$smart" ]; then
  smart_row="SMART status: $smart"
  case "$smart" in
    Verified) smart_short='OK' ;;
    Failing|Failed) smart_short='FAIL' ;;
    *) smart_short="$smart" ;;
  esac
else
  smart_row='SMART status: not available in the plugin sandbox'
  smart_short='n/a'
fi

printf 'Free %s GB - SMART %s\n' "$avail_gb" "$smart_short"
printf -- '---\n'
printf 'Free space: %s GB of %s GB (%s%% free)\n' "$avail_gb1" "$total_gb1" "$free_pct"
printf '%s\n' "$smart_row"
if [ "$free_pct" -lt 10 ]; then
  printf 'Boot volume is below 10%% free space (%s%% free) - free up space soon\n' "$free_pct"
fi
