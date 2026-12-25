#!/bin/sh
# Sunrise, sunset and the daylight left today for one place.
# Needs "permissions": {"network": true} to look the city up once at Open-Meteo (no key). The answer is
# kept in the plugin's cache, and the sun is worked out on this Mac from then on.
# All times are the local times of that place.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Daylight ?' 'jq is missing. On macOS 14 and older run: brew install jq'

place=$(printf '%s' "${DAYLIGHT_LOCATION:-}" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
[ -n "$place" ] || say 'Set up Daylight' 'Enter a city in Settings › Plugins'

cache="${TOPFRAME_CACHE:-$HOME}/place.json"
at=$(jq -c --arg q "$place" 'select(.q == $q and .tz != null)' "$cache" 2>/dev/null)
if [ -z "$at" ]; then
  # "Paris, Texas": the service looks for the name alone; what follows a comma picks one of its answers.
  found=$(/usr/bin/curl -q -sS -f --connect-timeout 3 --max-time 7 -G --data-urlencode "name=${place%%,*}" --data 'count=20&language=en&format=json' \
    https://geocoding-api.open-meteo.com/v1/search 2>/dev/null) || found=""
  # jq exits successfully for empty input, so an empty answer is looked for first.
  case "$found" in *[![:space:]]*) ;; *) say 'Daylight offline' 'Open-Meteo did not answer' ;; esac
  at=$(printf '%s' "$found" | jq -c --arg q "$place" '
    ($q | ascii_downcase | split(",") | map(gsub("^\\s+|\\s+$"; ""))[1:] | map(select(. != ""))) as $in
    | [.results[]? | select(.timezone != null)
        | . as $r | select(all($in[]; . as $w | any($r.admin1, $r.admin2, $r.country, $r.country_code; (. // "" | ascii_downcase) == $w)))][0] // empty
    | {q: $q, lat: .latitude, lon: .longitude, tz: .timezone,
       name: ([.name, (if ($in | length) > 0 and .admin1 != .name then .admin1 else null end), .country] | map(select(.)) | join(", ") | gsub("[[:cntrl:]|]"; " "))}' 2>/dev/null)
  [ -n "$at" ] || say 'Daylight ?' 'No place found. Try the city in English, or with its country: Paris, France'
  printf '%s\n' "$at" > "$cache" 2>/dev/null
fi

now=$(/bin/date +%s)
tz=$(printf '%s' "$at" | jq -r .tz)
off=$(TZ="$tz" /bin/date -r "$now" +%z)
# Solar time after Meeus, as NOAA's calculator does it: right to about a minute away from the poles.
set -- $(printf '%s' "$at" | jq -r '"\(.lat) \(.lon)"' | awk -v now="$now" -v off="$off" '
  function rad(d) { return d * 0.017453292519943295 }
  function asin(x) { return atan2(x, sqrt(1 - x * x)) }
  function acos(x) { return atan2(sqrt(1 - x * x), x) }
  # Sets `decl` (degrees) and `eqt` (minutes the sundial is ahead of the clock) for a time in seconds.
  function sun(t,   c, l, m, e, center, seen, tilt, y) {
    c = (t / 86400 - 10957.5) / 36525
    l = 280.46646 + c * (36000.76983 + c * 0.0003032); l -= 360 * int(l / 360)
    m = 357.52911 + c * (35999.05029 - 0.0001537 * c)
    e = 0.016708634 - c * 0.000042037
    center = sin(rad(m)) * (1.914602 - c * 0.004817) + sin(rad(2 * m)) * 0.019993 + sin(rad(3 * m)) * 0.000289
    seen = l + center - 0.00569 - 0.00478 * sin(rad(125.04 - 1934.136 * c))
    tilt = 23.439291 - 0.0130042 * c + 0.00256 * cos(rad(125.04 - 1934.136 * c))
    decl = asin(sin(rad(tilt)) * sin(rad(seen))) / rad(1)
    y = sin(rad(tilt / 2)) / cos(rad(tilt / 2)); y *= y
    eqt = 4 / rad(1) * (y * sin(2 * rad(l)) - 2 * e * sin(rad(m)) + 4 * e * y * sin(rad(m)) * cos(2 * rad(l)) - 0.5 * y * y * sin(4 * rad(l)) - 1.25 * e * e * sin(2 * rad(m)))
  }
  # The time the upper edge of the sun crosses the horizon: `side` -1 in the morning, 1 in the evening.
  # "up" and "down" when it stays there all day.
  function crossing(noon, side,   t, i, h) {
    t = noon
    for (i = 0; i < 4; i++) {
      sun(t)
      h = (cos(rad(90.833)) - sin(rad(lat)) * sin(rad(decl))) / (cos(rad(lat)) * cos(rad(decl)))
      if (h > 1) return "down"
      if (h < -1) return "up"
      t = noon + (first - eqt) * 60 + side * acos(h) / rad(1) * 240
    }
    return int(t / 60 + 0.5) * 60   # the nearest minute, as almanacs print it
  }
  {
    lat = $1; lon = $2
    if (lat > 89.8) lat = 89.8; if (lat < -89.8) lat = -89.8
    shift = (substr(off, 2, 2) * 60 + substr(off, 4, 2)) * 60; if (off ~ /^-/) shift = -shift
    # Noon by the clock of the place, and the solar noon next to it.
    noon = int((now + shift) / 86400) * 86400 + 43200 - shift
    solar = int(now / 86400) * 86400 + (720 - 4 * lon) * 60
    while (solar - noon > 43200) solar -= 86400
    while (noon - solar > 43200) solar += 86400
    sun(solar); first = eqt
    solar -= eqt * 60
    print crossing(solar, -1), crossing(solar, 1), crossing(solar + 86400, -1)
  }')
up=${1:-} down=${2:-} next=${3:-}
clock() { TZ="$tz" /bin/date -r "$1" +%H:%M; }
hm() { if [ "$1" -lt 3600 ]; then printf '%sm' "$(($1 / 60))"; else printf '%sh %sm' "$(($1 / 3600))" "$(($1 % 3600 / 60))"; fi; }
name=$(printf '%s' "$at" | jq -r .name)

case "$up$down" in
  '') say 'Daylight ?' 'The sun could not be worked out for this place' ;;
  *up*) say 'Light all day' "$name" 'The sun does not set today' ;;
  *down*) say 'No daylight' "$name" 'The sun does not rise today' ;;
esac
if [ "$now" -lt "$up" ]; then printf 'Sunrise %s\n' "$(clock "$up")"
elif [ "$now" -lt "$down" ]; then printf '%s of light\n' "$(hm $((down - now)))"
else
  case "$next" in up|down) printf 'After sunset\n' ;; *) printf 'Sunrise %s\n' "$(clock "$next")" ;; esac
fi
printf -- '---\n%s\nSunrise %s · sunset %s\nDay length: %s\n' "$name" "$(clock "$up")" "$(clock "$down")" "$(hm $((down - up)))"
exit 0
