#!/bin/sh
# Tonight's moon, computed on this Mac from the mean lunar month. No network.
# Dates can be off by up to about half a day: this is the average cycle, not an ephemeris.
set -u

now=$(/bin/date +%s)
set -- $(awk -v now="$now" 'BEGIN {
  month = 29.530588853 * 86400
  new = 947182440                              # the new moon of 2000-01-06 18:14 UTC
  pos = (now - new) / month; pos -= int(pos)   # 0 = new, 0.5 = full
  lit = (1 - cos(2 * 3.14159265358979 * pos)) / 2 * 100
  printf "%d %.0f %d %d", int(pos * 8 + 0.5) % 8, lit, now + (1 - pos) * month, now + (pos < 0.5 ? 0.5 - pos : 1.5 - pos) * month
}')
case "$1" in
  0) name='New moon' ;; 1) name='Waxing crescent' ;; 2) name='First quarter' ;; 3) name='Waxing gibbous' ;;
  4) name='Full moon' ;; 5) name='Waning gibbous' ;; 6) name='Last quarter' ;; *) name='Waning crescent' ;;
esac
printf '%s\n---\n' "$name"
printf '%s%% lit\n' "$2"
printf 'Next full moon: %s\n' "$(/bin/date -r "$4" '+%a %d %b')"
printf 'Next new moon: %s\n' "$(/bin/date -r "$3" '+%a %d %b')"
exit 0
