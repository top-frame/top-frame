#!/bin/sh
# Fan RPM when this Mac exposes it without root. When it does not, the plugin prints an honest
# "fans are not exposed on this Mac" row and still exits 0. Read-only, no network.

rpm=''

# Intel Macs that publish fan speed as an IOHWSensor of type "fans".
hw=$(/usr/sbin/ioreg -r -c IOHWSensor -d 1 2>/dev/null || true)
if [ -n "$hw" ]; then
  rpm=$(printf '%s\n' "$hw" | awk '
    /"type" *= *"fans"/ { f = 1; next }
    f && match($0, /"current-value" *= *[0-9]+/) {
      s = substr($0, RSTART, RLENGTH); sub(/.*= */, "", s); print s; exit
    }')
fi

# Some Macs surface the SMC fan key through the IO Registry instead.
if [ -z "$rpm" ]; then
  smc=$(/usr/sbin/ioreg -r -c AppleSMC -d 1 2>/dev/null || true)
  if [ -n "$smc" ]; then
    rpm=$(printf '%s\n' "$smc" | sed -n 's/.*"F0Ac" *= *\([0-9][0-9]*\).*/\1/p' | head -1)
  fi
fi

if [ -n "$rpm" ] && [ "$rpm" -gt 0 ] 2>/dev/null; then
  printf 'Fan %s rpm\n' "$rpm"
  printf -- '---\n'
  printf 'Fan: %s rpm\n' "$rpm"
else
  printf 'Fan n/a\n'
  printf -- '---\n'
  printf 'Fans are not exposed on this Mac\n'
  printf 'No fan RPM is readable without root; macOS keeps fan speed behind the SMC user client, which needs a tool like smc or iStats, or root.\n'
fi
