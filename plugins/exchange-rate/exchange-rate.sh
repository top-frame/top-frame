#!/bin/sh
# What one unit of your currency is worth in up to eight others. From the reference rates of the European
# Central Bank, by way of frankfurter.dev (no key). Needs "permissions": {"network": true}.
# The rates change once per working day, so the last answer is kept and shown while offline.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Rate ?' 'jq is missing. On macOS 14 and older run: brew install jq'

from=$(printf '%s' "${RATE_FROM:-USD}" | tr '[:lower:]' '[:upper:]' | tr -d ' ')
case "$from" in [A-Z][A-Z][A-Z]) ;; *) say 'Rate ?' 'Your currency must be one code, for example USD' ;; esac
to=$(printf '%s' "${RATE_TO:-EUR,GBP,JPY}" | tr '[:lower:]' '[:upper:]' | tr -cs 'A-Z' '\n' | awk -v from="$from" 'length($0) == 3 && $0 != from && !seen[$0]++ && n++ < 8' | tr '\n' ',')
to=${to%,}
[ -n "$to" ] || say 'Rate ?' 'Enter other currencies by their codes, for example EUR,GBP,JPY'

cache="${TOPFRAME_CACHE:-$HOME}/rates.json"
# All the rates of the day, as the bank publishes them: per euro. Every pair follows from two of them.
resp=$(/usr/bin/curl -q -sS --connect-timeout 3 --max-time 8 -w '\n%{http_code}' "https://api.frankfurter.dev/v1/latest" 2>/dev/null) || resp=""
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
json=$(printf '%s' "$resp" | sed '$d')
note=''
if [ "$code" = 200 ] && [ -n "$json" ] && printf '%s' "$json" | jq -e '.rates | type == "object"' >/dev/null 2>&1; then
  printf '%s' "$json" > "$cache" 2>/dev/null
else
  json=$(/bin/cat "$cache" 2>/dev/null) || json=""
  [ -n "$json" ] || say 'Rate offline' 'frankfurter.dev did not answer'
  note=', offline now'
fi

printf '%s' "$json" | jq -r --arg from "$from" --arg to "$to" --arg note "$note" '
  # Five digits that count, the way rates are quoted: 0.93502, 1.0695, 157.24.
  def rate: ([[4 - (log10 | floor), 1] | max, 10] | min) as $d
    | (reduce range($d) as $i (1; . * 10)) as $k | (. * $k | round) as $n | ($n / $k | floor) as $whole
    | "\($whole)." + ("0000000000\($n - $whole * $k)" | .[-$d:]);
  (.rates + {EUR: 1}) as $euro | $euro[$from] as $base
  | if $base == null then "Rate ?", "---", "\($from): the European Central Bank has no rate for it" else
  ($euro | map_values(. / $base)) as $r | ($to | split(",")) as $list
  | ($list[0] | if $r[.] then "\($from) \($r[.] | rate) \(.)" else "\(.) ?" end), "---",
    ($list[] | if $r[.] then "1 \($from) = \($r[.] | rate) \(.) · 1 \(.) = \(1 / $r[.] | rate) \($from)" else "\(.): the European Central Bank has no rate for it" end),
    "Rates of \(.date | strptime("%Y-%m-%d") | mktime | strftime("%d %b %Y"))\($note)" end' 2>/dev/null ||
  say 'Rate ?' 'frankfurter.dev sent an answer this plugin does not understand'
printf 'European Central Bank | href=https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html\n'
exit 0
