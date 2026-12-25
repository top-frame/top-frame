#!/bin/sh
# Bitcoin and Ether in US dollars with the 24-hour change, from CoinGecko (no key).
# Needs "permissions": {"network": true}. CRYPTO_COIN (BTC or ETH) picks the one in the menu bar.
# The last good answer is kept in the plugin's cache and shown, marked as old, while offline.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Crypto ?' 'jq is missing. On macOS 14 and older run: brew install jq'

url='https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum&vs_currencies=usd&include_24hr_change=true'
cache="${TOPFRAME_CACHE:-$HOME}/crypto-price.json"
# `-s` so an empty reply is [] and fails the check on every jq: jq 1.6 returns success for `-e` with no input,
# which once printed "Change over 24 hours" as a menu bar title with no rows under it.
good() { jq -se 'length > 0 and .[0].bitcoin.usd and .[0].ethereum.usd' >/dev/null 2>&1; }

old=""
json=$(/usr/bin/curl -q -sS -f -A 'top-frame-plugin' --connect-timeout 3 --max-time 8 "$url" 2>/dev/null) || json=""
if printf '%s' "$json" | good; then
  printf '%s' "$json" > "$cache" 2>/dev/null
else
  json=$(/bin/cat "$cache" 2>/dev/null) || json=""
  printf '%s' "$json" | good || say 'Crypto ?' 'CoinGecko did not answer (offline, or too many requests)'
  old=1
fi

case "${CRYPTO_COIN:-BTC}" in [Ee][Tt][Hh]) coin=ETH ;; *) coin=BTC ;; esac
printf '%s' "$json" | jq -r --arg coin "$coin" '
  def move: if . == null then "" else (. * 10 | round / 10) as $m | (if $m >= 0 then "+" else "" end) + "\($m)%" end;
  def money: (if . < 10 then . * 100 | round / 100 else round end | tostring) | split(".")
    | (.[0] | [while(length > 0; .[:-3])] | map(.[-3:]) | reverse | join(",")) + (if .[1] then "." + .[1] else "" end);
  def row($name): "\($name): $\(.usd | money)" + (if .usd_24h_change == null then "" else " · \(.usd_24h_change | move)" end) + (if (.usd_24h_change // 0) < 0 then " | color=red" else "" end);
  "\($coin) \((if $coin == "ETH" then .ethereum else .bitcoin end).usd_24h_change | move)", "---",
  (.bitcoin | row("Bitcoin")), (.ethereum | row("Ether"))'
if [ -n "$old" ]; then printf 'Offline. Prices from %s | color=red\n' "$(/bin/date -r "$cache" '+%d %b, %H:%M')"
else printf 'Change over 24 hours, as of %s\n' "$(/bin/date '+%H:%M')"; fi
printf 'CoinGecko | href=https://www.coingecko.com/en/coins/%s\n' "$([ "$coin" = ETH ] && printf ethereum || printf bitcoin)"
exit 0
