#!/bin/sh
# Sunrise, sunset and the daylight left today for one place, from Open-Meteo (no key).
# Needs "permissions": {"network": true}. The city is looked up once and kept in the plugin's cache.
# All times are the local times of that place.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Daylight ?' 'jq is missing. On macOS 14 and older run: brew install jq'

place=$(printf '%s' "${DAYLIGHT_LOCATION:-}" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
[ -n "$place" ] || say 'Set up Daylight' 'Set DAYLIGHT_LOCATION to a city in Settings › Plugins'
get() { /usr/bin/curl -q -sS -f --connect-timeout 3 --max-time 4 "$@" 2>/dev/null; }

cache="${TOPFRAME_CACHE:-$HOME}/place.json"
at=$(jq -c --arg q "$place" 'select(.q == $q)' "$cache" 2>/dev/null)
if [ -z "$at" ]; then
  found=$(get -G --data-urlencode "name=$place" --data 'count=1&language=en&format=json' https://geocoding-api.open-meteo.com/v1/search) ||
    say 'Daylight offline' 'Open-Meteo did not answer'
  at=$(printf '%s' "$found" | jq -c --arg q "$place" '.results[0]? // empty | {q: $q, lat: .latitude, lon: .longitude, name: ([.name, .country] | map(select(.)) | join(", "))}' 2>/dev/null)
  [ -n "$at" ] || say 'Daylight ?' 'No place found. Try the city name alone, in English'
  printf '%s\n' "$at" > "$cache" 2>/dev/null
fi

sun=$(get "https://api.open-meteo.com/v1/forecast?$(printf '%s' "$at" | jq -r '"latitude=\(.lat)&longitude=\(.lon)"')&daily=sunrise,sunset&timezone=auto&timeformat=unixtime&forecast_days=2") ||
  say 'Daylight offline' 'Open-Meteo did not answer'
# jq exits successfully for empty input; do not let that turn into a link-only plugin row.
case "$sun" in
  *[![:space:]]*) ;;
  *) say 'Daylight offline' 'Open-Meteo did not answer' ;;
esac
printf '%s' "$sun" | jq -r --argjson at "$at" '
  def hm: (. / 60 | floor) as $m | if $m < 60 then "\($m)m" else "\($m / 60 | floor)h \($m % 60)m" end;
  .utc_offset_seconds as $off | .daily.sunrise as $up | .daily.sunset as $down
  | def clock: . + $off | strftime("%H:%M");
    ($down[0] - $up[0]) as $day
  | (if $day <= 0 then "No daylight" elif $day >= 86400 then "Light all day"
     elif now < $up[0] then "Sunrise \($up[0] | clock)" elif now < $down[0] then "\($down[0] - now | hm) of light"
     else "Sunrise \($up[1] | clock)" end), "---", $at.name,
    (if $day > 0 and $day < 86400 then "Sunrise \($up[0] | clock) · sunset \($down[0] | clock)", "Day length: \($day | hm)" else empty end)' 2>/dev/null ||
  say 'Daylight ?' 'Open-Meteo sent an answer this plugin does not understand'
printf 'Open-Meteo | href=https://open-meteo.com/\n'
exit 0
