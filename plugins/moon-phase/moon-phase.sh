#!/bin/sh
# Moon phase, illumination and the next new/full moon dates. Pure local arithmetic, no network.
#
# The phase is the mean synodic cycle from a known new moon (2000-01-06 18:14 UTC). That is
# accurate to within a few hours over the years this runs; it is not an ephemeris. Times are the
# Mac's local time (the sandbox exposes the timezone database), so the next-moon dates match the
# calendar on the wall.
set -u

now=$(/bin/date +%s 2>/dev/null || true)
if [ -z "$now" ]; then
  printf 'Moon ?\n'
  printf -- '---\n'
  printf 'the clock is not readable\n'
  exit 0
fi

vals=$(/usr/bin/awk -v now="$now" 'BEGIN{
  e = 947182440; p = 29.530588853          # known new moon; mean synodic month in days
  cyc = (now - e) / 86400 / p
  age = (cyc - int(cyc)) * p
  if (age < 0) age += p
  illum = (1 - cos(6.283185307179586 * age / p)) / 2 * 100
  idx = int(age / p * 8 + 0.5) % 8          # nearest of eight named phases
  nn = e + (int(cyc) + 1) * p * 86400
  nf = e + (int(cyc - 0.5) + 1.5) * p * 86400
  if (nf <= now) nf += p * 86400
  printf "%.2f %.0f %d %d %d\n", age, illum, idx, nn, nf
}')
age=$(printf '%s' "$vals" | awk '{print $1}')
illum=$(printf '%s' "$vals" | awk '{print $2}')
idx=$(printf '%s' "$vals" | awk '{print $3}')
nextnew=$(printf '%s' "$vals" | awk '{print $4}')
nextfull=$(printf '%s' "$vals" | awk '{print $5}')

case "$idx" in
  0) emoji='🌑'; name='New moon' ;;
  1) emoji='🌒'; name='Waxing crescent' ;;
  2) emoji='🌓'; name='First quarter' ;;
  3) emoji='🌔'; name='Waxing gibbous' ;;
  4) emoji='🌕'; name='Full moon' ;;
  5) emoji='🌖'; name='Waning gibbous' ;;
  6) emoji='🌗'; name='Last quarter' ;;
  7) emoji='🌘'; name='Waning crescent' ;;
  *) emoji='🌙'; name='not reported' ;;
esac

printf '%s %s%%\n' "$emoji" "$illum"
printf -- '---\n'
printf 'Phase: %s\n' "$name"
printf 'Illumination: %s%%\n' "$illum"
printf 'Moon age: %s days\n' "$age"
printf 'Next new moon: %s\n' "$(/bin/date -r "$nextnew" '+%b %d, %Y' 2>/dev/null || printf 'not reported')"
printf 'Next full moon: %s\n' "$(/bin/date -r "$nextfull" '+%b %d, %Y' 2>/dev/null || printf 'not reported')"
exit 0
