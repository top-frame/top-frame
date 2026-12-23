#!/bin/sh
# Chip, architecture, CPU cores and installed memory. Read-only, no root, no network.
#
# machdep.cpu.brand_string is the chip's marketing name ("Apple M5"), uname -m the ABI, and the
# perflevel sysctls split the cores into two groups with the names macOS gives them: performance and
# efficiency, or super and performance on the M5 Pro and Max. On a Mac that exposes no brand string the
# architecture is used instead, and any missing key degrades to "not reported".
set -u

arch=$(/usr/bin/uname -m 2>/dev/null || true)
chip=$(/usr/sbin/sysctl -n machdep.cpu.brand_string 2>/dev/null || true)
model=$(/usr/sbin/sysctl -n hw.model 2>/dev/null || true)
ncpu=$(/usr/sbin/sysctl -n hw.ncpu 2>/dev/null || true)
np=$(/usr/sbin/sysctl -n hw.perflevel0.physicalcpu 2>/dev/null || true)
ne=$(/usr/sbin/sysctl -n hw.perflevel1.physicalcpu 2>/dev/null || true)
fast=$(/usr/sbin/sysctl -n hw.perflevel0.name 2>/dev/null | tr '[:upper:]' '[:lower:]')
slow=$(/usr/sbin/sysctl -n hw.perflevel1.name 2>/dev/null | tr '[:upper:]' '[:lower:]')
mem=$(/usr/sbin/sysctl -n hw.memsize 2>/dev/null || true)

if [ -n "$chip" ]; then
  # "Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz" is too long for the menu bar: Core i7-8700B.
  printf '%s\n' "$chip" | sed 's/([RTM]*)//g; s/^Intel //; s/ CPU//; s/ *@.*//'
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
    printf 'CPU cores: %s (%s %s, %s %s)\n' "$ncpu" "$np" "${fast:-performance}" "$ne" "${slow:-efficiency}"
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
