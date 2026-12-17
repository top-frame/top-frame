#!/bin/sh
# Swap file usage, and the cumulative swap-in/out counters. Read-only, no root, no network.
#
# `sysctl vm.swapusage` is the only non-root source of the swap file's total/used/free figures, and
# it already reports whether the file is encrypted. vm_stat adds the counts since boot.
set -u

sw=$(/usr/sbin/sysctl -n vm.swapusage 2>/dev/null || true)
# total = 1024.00M  used = 242.31M  free = 781.69M  (encrypted)
total=$(printf '%s\n' "$sw" | sed -n 's/.*total = \([0-9.]*[MG]\).*/\1/p')
used=$(printf '%s\n' "$sw" | sed -n 's/.*used = \([0-9.]*[MG]\).*/\1/p')
freev=$(printf '%s\n' "$sw" | sed -n 's/.*free = \([0-9.]*[MG]\).*/\1/p')
enc=$(printf '%s\n' "$sw" | sed -n 's/.*(\(encrypted\)).*/yes/p')

# Normalise the M/G suffix to whole megabytes, so the rows can be compared.
mb() { awk -v v="$1" 'BEGIN{ if (v=="") exit; u=substr(v,length(v),1); n=v+0; if (u=="G") n*=1024; printf "%d", n }'; }
total_mb=$(mb "$total"); used_mb=$(mb "$used"); free_mb=$(mb "$freev")

vm=$(/usr/bin/vm_stat 2>/dev/null || true)
swin=$(printf '%s\n' "$vm" | sed -n 's/^Swapins:[[:space:]]*\([0-9][0-9]*\).*/\1/p' | head -1)
swout=$(printf '%s\n' "$vm" | sed -n 's/^Swapouts:[[:space:]]*\([0-9][0-9]*\).*/\1/p' | head -1)

human() { awk -v m="${1:-0}" 'BEGIN{ if (m >= 1024) printf "%.1f GB", m/1024; else printf "%d MB", m }'; }

if [ -n "$used_mb" ] && [ -n "$total_mb" ]; then
  printf 'Swap %s of %s\n' "$(human "$used_mb")" "$(human "$total_mb")"
else
  printf 'Swap n/a\n'
fi
printf -- '---\n'
if [ -n "$used_mb" ]; then printf 'Used: %s\n' "$(human "$used_mb")"; else printf 'Used: not reported\n'; fi
if [ -n "$total_mb" ]; then printf 'Total: %s\n' "$(human "$total_mb")"; else printf 'Total: not reported\n'; fi
if [ -n "$free_mb" ]; then printf 'Free: %s\n' "$(human "$free_mb")"; else printf 'Free: not reported\n'; fi
if [ -n "$enc" ]; then printf 'Encrypted: %s\n' "$enc"; else printf 'Encrypted: not reported\n'; fi
if [ -n "$swin" ]; then printf 'Swap-ins since boot: %s\n' "$swin"; else printf 'Swap-ins since boot: not reported\n'; fi
if [ -n "$swout" ]; then printf 'Swap-outs since boot: %s\n' "$swout"; else printf 'Swap-outs since boot: not reported\n'; fi
exit 0
