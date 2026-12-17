#!/bin/sh
# GPU utilisation and cores from the IO Registry. Read-only, no root, no network.
#
# `ioreg -r -c IOAccelerator` exposes a PerformanceStatistics dictionary with the device, renderer
# and tiler utilisation percentages, plus the GPU model, core count and in-use memory. On a Mac
# that exposes no such node the rows degrade honestly rather than guessing a number.
set -u

raw=$(/usr/sbin/ioreg -r -c IOAccelerator -d 1 2>/dev/null || true)
[ -n "$raw" ] || raw=$(/usr/sbin/ioreg -r -c AGXAccelerator -d 1 2>/dev/null || true)

# First quoted value for a key (model, cores) and first integer for a key (percentages, bytes).
q() { printf '%s\n' "$raw" | sed -n "s/.*\"$1\" *= *\"\([^\"]*\)\".*/\1/p" | head -1; }
n() { printf '%s\n' "$raw" | sed -n "s/.*\"$1\" *= *\([0-9][0-9]*\).*/\1/p" | head -1; }

model=$(q model)
cores=$(n gpu-core-count)
util=$(n 'Device Utilization %')
rend=$(n 'Renderer Utilization %')
tiler=$(n 'Tiler Utilization %')
mem=$(n 'In use system memory')

gb() { awk -v b="${1:-0}" 'BEGIN{ if (b >= 1073741824) printf "%.1f GB", b/1073741824; else printf "%.0f MB", b/1048576 }'; }

if [ -n "$util" ]; then
  printf 'GPU %s%%\n' "$util"
else
  printf 'GPU n/a\n'
fi
printf -- '---\n'
if [ -n "$model" ]; then
  if [ -n "$cores" ]; then printf 'GPU: %s (%s cores)\n' "$model" "$cores"; else printf 'GPU: %s\n' "$model"; fi
else
  printf 'GPU: not reported - the IO Registry exposes no accelerator node\n'
fi
if [ -n "$util" ]; then printf 'Utilisation: %s%%\n' "$util"; else printf 'Utilisation: not reported\n'; fi
if [ -n "$rend" ]; then printf 'Renderer: %s%%\n' "$rend"; else printf 'Renderer: not reported\n'; fi
if [ -n "$tiler" ]; then printf 'Tiler: %s%%\n' "$tiler"; else printf 'Tiler: not reported\n'; fi
if [ -n "$mem" ]; then printf 'In use memory: %s\n' "$(gb "$mem")"; else printf 'In use memory: not reported\n'; fi
exit 0
