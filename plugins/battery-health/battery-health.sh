#!/bin/sh
# Battery health % and cycle count, read-only from the IO Registry (no root, no network).
#
# On Apple silicon the top-level `MaxCapacity` is the health percentage macOS itself reports.
# On older Intel Macs that same key is a raw mAh figure, so a value above 100 is treated as a
# capacity and divided by `DesignCapacity` instead.

raw=$(/usr/sbin/ioreg -r -c AppleSmartBattery -d 1 2>/dev/null || true)

if [ -z "$raw" ]; then
  # A Mac with no battery: a desktop, or a laptop whose pack is not installed.
  printf 'Batt n/a\n'
  printf -- '---\n'
  printf 'No battery on this Mac\n'
  exit 0
fi

# First integer for a key; matches both `"K" = 1` and `"K"=1`.
num() {
  printf '%s\n' "$raw" | sed -n "s/.*\"$1\" *= *\([0-9][0-9]*\).*/\1/p" | head -1
}

cycles=$(num CycleCount)
charge=$(num CurrentCapacity)
max=$(num MaxCapacity)
design=$(num DesignCapacity)
full=$(num FullChargeCapacity)

# Health is the pack's full-charge capacity over its design capacity, the same rule Battery Plus
# documents: a top-level MaxCapacity of 100 can still be a 94% pack. Only when the capacities are
# missing does a 1-100 MaxCapacity stand in (Astra F12).
health=''
if [ -n "$full" ] && [ -n "$design" ] && [ "$design" -gt 0 ]; then
  health=$(( full * 100 / design ))
elif [ -n "$max" ] && [ "$max" -ge 1 ] && [ "$max" -le 100 ]; then
  health=$max
fi

if [ -n "$health" ] && [ -n "$cycles" ]; then
  printf 'Batt %s%% - %s cyc\n' "$health" "$cycles"
elif [ -n "$health" ]; then
  printf 'Batt %s%%\n' "$health"
elif [ -n "$cycles" ]; then
  printf 'Batt - %s cyc\n' "$cycles"
else
  printf 'Batt n/a\n'
fi

printf -- '---\n'
if [ -n "$health" ]; then
  printf 'Battery health: %s%%\n' "$health"
else
  printf 'Battery health: not reported\n'
fi
if [ -n "$cycles" ]; then
  printf 'Cycle count: %s\n' "$cycles"
else
  printf 'Cycle count: not reported\n'
fi
if [ -n "$charge" ]; then
  # Raw mAh counters (MaxCapacity above 100) become a percentage of the full-charge capacity.
  if [ -n "$full" ] && [ "$full" -gt 0 ] && [ "$charge" -gt 100 ]; then
    charge=$(( charge * 100 / full ))
  fi
  printf 'Charge: %s%%\n' "$charge"
fi
