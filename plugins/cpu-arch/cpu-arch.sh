#!/bin/sh
# Chip, architecture, CPU cores and installed memory. Read-only, no root, no network.
#
# machdep.cpu.brand_string is the chip's marketing name ("Apple M5"), uname -m the ABI, and the two
# perflevel sysctls split the cores into performance and efficiency groups. On a Mac that exposes no
# brand string the architecture is used instead, and any missing key degrades to "not reported".
set -u

arch=$(/usr/bin/uname -m 2>/dev/null || true)
chip=$(/usr/sbin/sysctl -n machdep.cpu.brand_string 2>/dev/null || true)
model=$(/usr/sbin/sysctl -n hw.model 2>/dev/null || true)
ncpu=$(/usr/sbin/sysctl -n hw.ncpu 2>/dev/null || true)
np=$(/usr/sbin/sysctl -n hw.perflevel0.physicalcpu 2>/dev/null || true)
ne=$(/usr/sbin/sysctl -n hw.perflevel1.physicalcpu 2>/dev/null || true)
mem=$(/usr/sbin/sysctl -n hw.memsize 2>/dev/null || true)

if [ -n "$chip" ]; then
  printf '%s\n' "$chip"
elif [ -n "$arch" ]; then
  printf '%s\n' "$arch"
else
  printf 'CPU ?\n'
fi
printf -- '---\n'
if [ -n "$chip" ]; then printf 'Chip: %s\n' "$chip"; else printf 'Chip: not reported\n'; fi
if [ -n "$arch" ]; then printf 'Architecture: %s\n' "$arch"; else printf 'Architecture: not reported\n'; fi
if [ -n "$ncpu" ]; then
  if [ -n "$np" ] && [ -n "$ne" ]; then
    printf 'CPU cores: %s (%s performance, %s efficiency)\n' "$ncpu" "$np" "$ne"
  else
    printf 'CPU cores: %s\n' "$ncpu"
  fi
else
  printf 'CPU cores: not reported\n'
fi
if [ -n "$mem" ]; then
  printf 'Memory: %s\n' "$(awk -v b="$mem" 'BEGIN{printf "%.1f GB", b/1073741824}')"
else
  printf 'Memory: not reported\n'
fi
if [ -n "$model" ]; then printf 'Model: %s\n' "$model"; else printf 'Model: not reported\n'; fi
exit 0
