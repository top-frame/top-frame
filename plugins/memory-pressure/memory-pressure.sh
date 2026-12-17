#!/bin/sh
# Memory free percentage, with wired, compressed and app memory. Read-only, no root, no network.
#
# The free figure comes from `memory_pressure -Q`, which reports the system-wide free percentage
# that already accounts for purgeable and compressed memory - the honest pressure number, not just
# free pages over total. vm_stat supplies the breakdown, hw.memsize the total.
set -u

mp=$(/usr/bin/memory_pressure -Q 2>/dev/null || true)
free=$(printf '%s\n' "$mp" | sed -n 's/.*memory free percentage: *\([0-9][0-9]*\)%.*/\1/p' | head -1)

vm=$(/usr/bin/vm_stat 2>/dev/null || true)
page=$(printf '%s\n' "$vm" | sed -n 's/.*page size of \([0-9][0-9]*\) bytes.*/\1/p' | head -1)
pfree=$(printf '%s\n' "$vm" | sed -n 's/^Pages free:[[:space:]]*\([0-9][0-9]*\)\..*/\1/p' | head -1)
wired=$(printf '%s\n' "$vm" | sed -n 's/^Pages wired down:[[:space:]]*\([0-9][0-9]*\)\..*/\1/p' | head -1)
comp=$(printf '%s\n' "$vm" | sed -n 's/^Pages occupied by compressor:[[:space:]]*\([0-9][0-9]*\)\..*/\1/p' | head -1)
anon=$(printf '%s\n' "$vm" | sed -n 's/^Anonymous pages:[[:space:]]*\([0-9][0-9]*\)\..*/\1/p' | head -1)
total=$(/usr/sbin/sysctl -n hw.memsize 2>/dev/null || true)

# Fallback: free pages over total RAM, when memory_pressure is unavailable.
if [ -z "$free" ] && [ -n "$page" ] && [ -n "$pfree" ] && [ -n "$total" ] && [ "$total" -gt 0 ]; then
  free=$(awk -v p="$pfree" -v ps="$page" -v t="$total" 'BEGIN{printf "%d", 100*p*ps/t}')
fi

# Bytes as "16.0 GB" or "512 MB" (binary units, the way macOS reports RAM).
gb() { awk -v b="${1:-0}" 'BEGIN{ if (b >= 1073741824) printf "%.1f GB\n", b/1073741824; else printf "%.0f MB\n", b/1048576 }'; }

if [ -n "$free" ]; then
  printf 'Mem %s%% free\n' "$free"
else
  printf 'Mem n/a\n'
fi
printf -- '---\n'
if [ -n "$free" ]; then
  printf 'Free: %s%%\n' "$free"
else
  printf 'Free: not reported - memory_pressure and vm_stat both failed\n'
fi
if [ -n "$total" ] && [ "$total" -gt 0 ]; then
  printf 'Total: %s\n' "$(gb "$total")"
else
  printf 'Total: not reported\n'
fi
if [ -n "$page" ] && [ -n "$wired" ]; then printf 'Wired: %s\n' "$(gb "$((wired * page))")"; else printf 'Wired: not reported\n'; fi
if [ -n "$page" ] && [ -n "$comp" ]; then printf 'Compressed: %s\n' "$(gb "$((comp * page))")"; else printf 'Compressed: not reported\n'; fi
if [ -n "$page" ] && [ -n "$anon" ]; then printf 'App memory: %s\n' "$(gb "$((anon * page))")"; else printf 'App memory: not reported\n'; fi
exit 0
