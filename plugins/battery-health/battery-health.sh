#!/bin/sh
# Battery health and cycle count from the IO Registry. Read-only, no root, no network.
# Battery plus shows the same two numbers and more; this is the small version for the menu bar.
set -u

raw=$(/usr/sbin/ioreg -r -c AppleSmartBattery -d 1 2>/dev/null)
[ -n "$raw" ] || { printf 'No battery\n---\nThis Mac has no battery\n'; exit 0; }
# First number for a key. Newer Macs keep the raw capacities inside the nested "BatteryData".
num() { printf '%s\n' "$raw" | sed -n "s/.*\"$1\" *= *\([0-9][0-9]*\).*/\1/p" | /usr/bin/head -n 1; }

# "MaxCapacity" always reads 100 on Apple silicon, so health is what the pack holds now divided by
# what it was built to hold.
full=$(num AppleRawMaxCapacity)
[ -n "$full" ] || full=$(num FullChargeCapacity)
[ -n "$full" ] || full=$(num NominalChargeCapacity)
design=$(num DesignCapacity)
cycles=$(num CycleCount)

if [ -n "$full" ] && [ "${design:-0}" -gt 0 ]; then
  health=$(( (200 * full + design) / (2 * design) ))
  [ "$health" -le 100 ] || health=100   # a new battery can hold a little more; the app shows 100 as well
  printf 'Health %s%%\n---\n' "$health"
  if [ "$health" -lt 80 ]; then
    printf 'Holds %s%% of its original charge | color=red\nApple recommends a new battery below 80%%\n' "$health"
  else
    printf 'Holds %s%% of its original charge\n' "$health"
  fi
else
  printf 'Health ?\n---\nBattery health is not reported\n'
fi
[ -n "$cycles" ] && printf 'Charge cycles: %s\n' "$cycles"
exit 0
