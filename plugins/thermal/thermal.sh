#!/bin/sh
# CPU temperature and whether macOS is slowing the Mac down because of heat.
# The plugin sandbox cannot read the sensors, so the app passes its own last reading in
# $TOPFRAME_STATUS (one line of JSON, the same as `topframe status`). That needs "data": true.
set -u

s=${TOPFRAME_STATUS:-}
if [ -z "$s" ]; then
  printf 'Temp ?\n---\nNo reading yet. This plugin needs Top Frame 5.0 or later\n'
  exit 0
fi
num() { printf '%s' "$s" | sed -n "s/.*\"$1\": *\(-\{0,1\}[0-9][0-9.]*\).*/\1/p"; }

temp=$(num cpu_temp)
[ -n "$temp" ] && temp=$(printf '%.0f' "$temp")
# macOS reports 0 nominal, 1 fair, 2 serious, 3 critical.
case "$(num thermal)" in
  0) word='Normal'; row='Heat: normal, full speed' ;;
  1) word='Warm'; row='Heat: slightly raised, fans may be audible' ;;
  2) word='Hot'; row='Heat: high, macOS is slowing the Mac down | color=red' ;;
  3) word='Too hot'; row='Heat: critical, macOS is slowing the Mac down a lot | color=red' ;;
  *) word=''; row='Heat: not reported' ;;
esac
if [ -n "$temp" ]; then printf '%s °C\n---\nCPU: %s °C\n' "$temp" "$temp"
else printf '%s\n---\nCPU temperature: this Mac does not report one\n' "${word:-Temp ?}"; fi
printf '%s\n' "$row"
exit 0
