#!/bin/sh
# Sunrise, sunset and the daylight still ahead for one place, from Open-Meteo (no key).
# Needs "permissions": {"network": true}.
#
# The bar is the daylight remaining today, as `Xh Ym`; before sunrise it is the whole day's
# daylight, and after sunset the bar reads `Sun down`. Sunrise/sunset strings are the place's local
# wall-clock times ("timezone=auto"), so the countdown uses the response's own utc_offset_seconds
# rather than the Mac's timezone.
#
# Nothing is invented: an unset location, an unknown place, or a dead network each get an honest
# row. Open-Meteo publishes no golden-hour field, so the row says so.
set -u

CURL=/usr/bin/curl
JQ=/usr/bin/jq
loc=${DAYLIGHT_LOCATION:-}
# Trim the edges only: "New York" must keep its inner space, but a stray space should not be sent.
loc=$(printf '%s' "$loc" | /usr/bin/sed 's/^[[:space:]]*//; s/[[:space:]]*$//')

jqf() { printf '%s' "$1" | "$JQ" -r "$2" 2>/dev/null; }
http_get() { "$CURL" -q -sS --connect-timeout 3 --max-time 4 -w '\n%{http_code}' "$@" 2>/dev/null; }
hm() { m=$1; [ "$m" -lt 0 ] && m=0; if [ "$m" -lt 60 ]; then printf '%dm' "$m"; else printf '%dh %dm' $((m / 60)) $((m % 60)); fi; }
clock() { printf '%s' "$1" | /usr/bin/sed 's/.*T//'; }
parse_iso() {
  /bin/date -j -u -f '%Y-%m-%dT%H:%M' "$1" +%s 2>/dev/null && return 0
  /bin/date -j -u -f '%Y-%m-%dT%H:%M:%S' "$1" +%s 2>/dev/null && return 0
  return 1
}

if [ ! -x "$JQ" ]; then
  printf 'Daylight ?\n'
  printf -- '---\n'
  printf 'jq is missing, so the API response cannot be read\n'
  exit 0
fi

if [ -z "$loc" ]; then
  printf 'Daylight ?\n'
  printf -- '---\n'
  printf 'Set DAYLIGHT_LOCATION (a city name) in Settings -> Plugins\n'
  exit 0
fi

# --- geocode the name (curl encodes the query, so spaces are safe) ---------------------------
geo=$(http_get -G --data-urlencode "name=$loc" --data count=1 --data language=en --data format=json \
  'https://geocoding-api.open-meteo.com/v1/search') || geo=''
gcode=$(printf '%s' "$geo" | /usr/bin/tail -n 1)
gjson=$(printf '%s' "$geo" | /usr/bin/sed '$d')
lat=$(jqf "$gjson" '.results[0].latitude // empty')
lon=$(jqf "$gjson" '.results[0].longitude // empty')
place=$(jqf "$gjson" '.results[0].name // empty')
country=$(jqf "$gjson" '.results[0].country // empty')

if [ -n "$place" ] && [ -n "$country" ]; then label="$place · $country"
elif [ -n "$place" ]; then label=$place
else label='not reported'; fi

if [ "$gcode" != 200 ] || [ -z "$lat" ] || [ -z "$lon" ]; then
  printf 'Daylight ?\n'
  printf -- '---\n'
  if [ -z "$gjson" ]; then
    printf 'Open-Meteo geocoding did not answer (offline, or DNS blocked)\n'
  else
    printf 'No place matched that name (Open-Meteo geocoding)\n'
  fi
  exit 0
fi

# --- today's sun -------------------------------------------------------------------------------
fc=$(http_get "https://api.open-meteo.com/v1/forecast?latitude=$lat&longitude=$lon&daily=sunrise,sunset&timezone=auto&forecast_days=1") || fc=''
fcode=$(printf '%s' "$fc" | /usr/bin/tail -n 1)
fjson=$(printf '%s' "$fc" | /usr/bin/sed '$d')
sunrise=$(jqf "$fjson" '.daily.sunrise[0] // empty')
sunset=$(jqf "$fjson" '.daily.sunset[0] // empty')
offset=$(jqf "$fjson" '.utc_offset_seconds // empty')

if [ "$fcode" != 200 ] || [ -z "$sunrise" ] || [ -z "$sunset" ] || [ -z "$offset" ]; then
  printf 'Daylight ?\n'
  printf -- '---\n'
  printf 'Location: %s\n' "$label"
  printf 'Open-Meteo forecast did not answer (offline, or DNS blocked)\n'
  exit 0
fi

sun_epoch=$(parse_iso "$sunrise") || sun_epoch=''
set_epoch=$(parse_iso "$sunset") || set_epoch=''
if [ -z "$sun_epoch" ] || [ -z "$set_epoch" ]; then
  printf 'Daylight ?\n'
  printf -- '---\n'
  printf 'Location: %s\n' "$label"
  printf 'Sunrise/sunset is "%s" / "%s", which this Mac cannot parse\n' "$sunrise" "$sunset"
  exit 0
fi

now_local=$(( $(/bin/date -u +%s) + offset ))
if [ "$now_local" -lt "$sun_epoch" ]; then
  left_m=$(( (set_epoch - sun_epoch) / 60 ))   # before sunrise: the whole day is ahead
elif [ "$now_local" -lt "$set_epoch" ]; then
  left_m=$(( (set_epoch - now_local) / 60 ))
else
  left_m=0
fi
daylight_m=$(( (set_epoch - sun_epoch) / 60 ))

# Line 1: the menu-bar title.
if [ "$left_m" -gt 0 ]; then
  printf '%s\n' "$(hm "$left_m")"
else
  printf 'Sun down\n'
fi

printf -- '---\n'
printf 'Location: %s\n' "$label"
printf 'Sunrise: %s\n' "$(clock "$sunrise")"
printf 'Sunset: %s\n' "$(clock "$sunset")"
printf 'Daylight: %s\n' "$(hm "$daylight_m")"
if [ "$left_m" -gt 0 ]; then
  printf 'Daylight left: %s\n' "$(hm "$left_m")"
else
  printf 'Daylight left: none today (the sun is already down)\n'
fi
printf 'Golden hour: Open-Meteo does not publish it\n'
printf 'Open-Meteo | href=https://open-meteo.com/\n'
exit 0
