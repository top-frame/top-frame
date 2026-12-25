#!/bin/sh
# Prices of up to eight coins with the 24-hour change, from CoinGecko (no key).
# Needs "permissions": {"network": true}. CRYPTO_COIN lists the coins, the first one is in the menu
# bar; CRYPTO_CURRENCY is what they are priced in.
# The last good answer is kept in the plugin's cache and shown, marked as old, while offline.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Crypto ?' 'jq is missing. On macOS 14 and older run: brew install jq'

coins=$(printf '%s' "${CRYPTO_COIN:-BTC}" | tr '[:upper:]' '[:lower:]' | tr -cs 'a-z0-9' '\n' | awk 'NF && !seen[$0]++ && n++ < 8')
[ -n "$coins" ] || say 'Crypto ?' 'Enter coins by their symbols, for example BTC,ETH,SOL'
# One of the two big ones on its own also shows the other.
case "$coins" in btc) coins=$(printf 'btc\neth') ;; eth) coins=$(printf 'eth\nbtc') ;; esac
coins=$(printf '%s' "$coins" | tr '\n' ',')
in=$(printf '%s' "${CRYPTO_CURRENCY:-USD}" | tr '[:upper:]' '[:lower:]' | tr -d ' ')
case "$in" in ''|*[!a-z]*) say 'Crypto ?' 'The currency must be a code, for example USD or EUR' ;; esac

url="https://api.coingecko.com/api/v3/simple/price?symbols=$coins&vs_currencies=$in&include_24hr_change=true"
cache="${TOPFRAME_CACHE:-$HOME}/prices-$in.json"
# At least one of the coins has a price. jq -e exits 0 when it was given nothing to read at all, so an
# empty answer is looked for first.
good() { [ -n "$json" ] && printf '%s' "$json" | jq -e --arg coins "$coins" --arg in "$in" '. as $all | $coins | split(",") | any(.[]; $all[.][$in]? != null)' >/dev/null 2>&1; }

old=""
json=$(/usr/bin/curl -q -sS -f -A 'top-frame-plugin' --connect-timeout 3 --max-time 8 "$url" 2>/dev/null) || json=""
if good; then
  printf '%s' "$json" > "$cache" 2>/dev/null
elif [ -n "$json" ] && printf '%s' "$json" | jq -e 'type == "object" and all(.[]; . == {})' >/dev/null 2>&1; then
  say 'Crypto ?' 'CoinGecko has no price for these. Check the symbols and the currency'
else
  json=$(/bin/cat "$cache" 2>/dev/null) || json=""
  good || say 'Crypto ?' 'CoinGecko did not answer (offline, or too many requests)'
  old=1
fi

printf '%s' "$json" | jq -r --arg coins "$coins" --arg in "$in" '
  def move: if . == null then "" else (. * 10 | round / 10) as $m | (if $m >= 0 then "+" else "" end) + "\($m)%" end;
  def group: [while(length > 0; .[:([length - 3, 0] | max)])] | map(.[([length - 3, 0] | max):]) | reverse | join(",");
  # Three digits that say something for a coin worth less than 1.
  def places: if . >= 1000 then 0 elif . >= 1 or . <= 0 then 2 else [2 - (log10 | floor), 12] | min end;
  def money: places as $d | (reduce range($d) as $i (1; . * 10)) as $k | (. * $k | round) as $n | ($n / $k | floor) as $whole
    | ($whole | tostring | group) + (if $d == 0 then "" else "." + ("000000000000\($n - $whole * $k)" | .[-$d:]) end);
  {usd: "$", eur: "€", gbp: "£", jpy: "¥"}[$in] as $sign
  | . as $all | $coins | split(",")
  | map({t: ascii_upcase, name: ({btc: "Bitcoin", eth: "Ether"}[.] // ascii_upcase), p: $all[.][$in]?, c: $all[.][$in + "_24h_change"]?})
  | (.[0] | if .p == null then "\(.t) ?" elif .c == null then "\(.t) \(.p | money)" else "\(.t) \(.c | move)" end), "---",
    (.[] | if .p == null then "\(.name): no price (unknown symbol?)"
      else "\(.name): " + ($sign // "") + (.p | money) + (if $sign then "" else " " + ($in | ascii_upcase) end)
        + (if .c == null then "" else " · \(.c | move)" end) + (if (.c // 0) < 0 then " | color=red" else "" end) end)' 2>/dev/null ||
  say 'Crypto ?' 'CoinGecko sent an answer this plugin does not understand'
if [ -n "$old" ]; then printf 'Offline. Prices from %s | color=red\n' "$(/bin/date -r "$cache" '+%d %b, %H:%M')"
else printf 'Change over 24 hours, as of %s\n' "$(/bin/date '+%H:%M')"; fi
case "$coins" in btc*) page=en/coins/bitcoin ;; eth*) page=en/coins/ethereum ;; *) page="" ;; esac
printf 'CoinGecko | href=https://www.coingecko.com/%s\n' "$page"
exit 0
