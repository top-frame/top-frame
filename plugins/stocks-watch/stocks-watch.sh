#!/bin/sh
# Prices and today's change for up to eight ticker symbols, from Yahoo Finance's public chart data
# (no key). Needs "permissions": {"network": true}. STOCKS_TICKERS is a comma-separated list; the
# first one is shown in the menu bar.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Stocks ?' 'jq is missing. On macOS 14 and older run: brew install jq'

list=$(printf '%s' "${STOCKS_TICKERS:-AAPL,MSFT}" | tr ',' '\n' | tr -d ' \t\r' | tr '[:lower:]' '[:upper:]' | grep -E '^[A-Z0-9.^=-]+$' | /usr/bin/head -n 8)
[ -n "$list" ] || say 'Set up Stocks' 'Enter symbols in Settings › Plugins, for example AAPL,BMW.DE'

# All at once. Yahoo refuses requests without a browser-like name (HTTP 429).
json=$(for t in $list; do
  printf 'url = "https://query1.finance.yahoo.com/v8/finance/chart/%s?range=1d&interval=1d"\n' "$(printf '%s' "$t" | sed 's/\^/%5E/g; s/=/%3D/g')"
done | /usr/bin/curl -q -sS -Z -A 'Mozilla/5.0' --connect-timeout 3 --max-time 7 -K - 2>/dev/null) # one symbol that fails must not lose the others, so the exit status is not looked at

# What is needed of each quote, by symbol. The last good answer is kept and shown, marked as old, while offline.
cache="${TOPFRAME_CACHE:-$HOME}/quotes.json"
old=""
quotes=$(printf '%s' "$json" | jq -cs 'map(.chart.result[0]?.meta // empty | select(.regularMarketPrice != null)
  | {key: .symbol, value: {currency, regularMarketPrice, regularMarketChangePercent, chartPreviousClose, priceHint}}) | from_entries' 2>/dev/null)
case "$quotes" in
  '' | '{}')
    # Yahoo says so when it does not know a symbol; that is an answer.
    if ! printf '%s' "$json" | jq -es 'any(.[]; .chart.error.code? == "Not Found")' >/dev/null 2>&1; then
      quotes=$(/bin/cat "$cache" 2>/dev/null) || quotes=""
      printf '%s' "$quotes" | jq -e --arg list "$list" '. as $q | $list | split("\n") | any(.[]; $q[.] != null)' >/dev/null 2>&1 && old=1
      [ -n "$old" ] || say 'Stocks offline' 'Yahoo Finance did not answer (offline, or too many requests)'
    fi ;;
  *) printf '%s' "$quotes" > "$cache" 2>/dev/null ;;
esac

printf '%s' "$quotes" | jq -r --arg list "$list" '
  def group: [while(length > 0; .[:([length - 3, 0] | max)])] | map(.[([length - 3, 0] | max):]) | reverse | join(",");
  def fixed($d): (reduce range($d) as $i (1; . * 10)) as $k | (. * $k | round | fabs) as $n | ($n / $k | floor) as $whole
    | (if . < 0 and $n > 0 then "-" else "" end) + ($whole | tostring | group) + "." + ("00000000\($n - $whole * $k)" | .[-$d:]);
  def signed: (if . >= 0 then "+" else "" end) + fixed(2) + "%";
  def cur: {USD: "$", EUR: "€", GBP: "£", JPY: "¥"}[. // ""] // ((. // "") + " ");
  . as $q
  | ($list | split("\n") | map({t: ., m: $q[.]} | .p = .m.regularMarketPrice
      # Two decimals, or the four and more of a currency pair or a penny stock.
      | .d = ([[.m.priceHint // 2, 2] | max, 6] | min)
      | .c = (.m.regularMarketChangePercent // (if .p and (.m.chartPreviousClose // 0) > 0 then (.p / .m.chartPreviousClose - 1) * 100 else null end)))) as $r
  | ($r[0] | if .p == null then "\(.t) ?" elif .c == null then "\(.t) \(.d as $d | .p | fixed($d))" else "\(.t) \(.c | signed)" end), "---",
    ($r[] | .d as $d | if .p == null then "\(.t): no price (unknown symbol, or no answer)"
      else "\(.t): \(.m.currency | cur)\(.p | fixed($d))" + (if .c == null then "" else " · \(.c | signed)" + (if .c < 0 then " | color=red" else "" end) end) end)' 2>/dev/null ||
  say 'Stocks ?' 'Yahoo Finance sent an answer this plugin does not understand'
if [ -n "$old" ]; then printf 'Offline. Prices from %s | color=red\n' "$(/bin/date -r "$cache" '+%d %b, %H:%M')"
else printf 'Yahoo Finance, change since the previous close\n'; fi
exit 0
