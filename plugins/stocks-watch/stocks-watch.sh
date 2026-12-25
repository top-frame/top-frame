#!/bin/sh
# Prices and today's change for up to eight ticker symbols, from Yahoo Finance's public chart data
# (no key). Needs "permissions": {"network": true}. STOCKS_TICKERS is a comma-separated list; the
# first one is shown in the menu bar.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Stocks ?' 'jq is missing. On macOS 14 and older run: brew install jq'

list=$(printf '%s' "${STOCKS_TICKERS:-AAPL,MSFT}" | tr ',' '\n' | tr -d ' \t\r' | tr '[:lower:]' '[:upper:]' | grep -E '^[A-Z0-9.^=-]+$' | /usr/bin/head -n 8)
[ -n "$list" ] || say 'Set up Stocks' 'Set STOCKS_TICKERS in Settings › Plugins, e.g. AAPL,BMW.DE'

# All at once. Yahoo refuses requests without a browser-like name (HTTP 429).
json=$(for t in $list; do
  printf 'url = "https://query1.finance.yahoo.com/v8/finance/chart/%s?range=1d&interval=1d"\n' "$(printf '%s' "$t" | sed 's/\^/%5E/g; s/=/%3D/g')"
done | /usr/bin/curl -q -sS -Z -A 'Mozilla/5.0' --connect-timeout 3 --max-time 7 -K - 2>/dev/null)

# An empty parallel transfer is not a list of unknown symbols: report the outage instead.
case "$json" in
  *[![:space:]]*) ;;
  *) say 'Stocks offline' 'Yahoo Finance did not answer (offline, or too many requests)' ;;
esac
printf '%s' "$json" | jq -rs --arg list "$list" '
  def two: (. * 100 | round | fabs) as $c | (if . < 0 then "-" else "" end) + "\($c / 100 | floor)." + ("0\($c % 100)" | .[-2:]);
  def signed: (if . >= 0 then "+" else "" end) + two + "%";
  def cur: {USD: "$", EUR: "€", GBP: "£", JPY: "¥"}[. // ""] // ((. // "") + " ");
  (map(.chart.result[0]?.meta // empty | {key: .symbol, value: .}) | from_entries) as $q
  | ($list | split("\n") | map({t: ., m: $q[.]} | .p = .m.regularMarketPrice
      | .c = (.m.regularMarketChangePercent // (if .p and (.m.chartPreviousClose // 0) > 0 then (.p / .m.chartPreviousClose - 1) * 100 else null end)))) as $r
  | ($r[0] | if .p == null then "\(.t) ?" elif .c == null then "\(.t) \(.p | two)" else "\(.t) \(.c | signed)" end), "---",
    ($r[] | if .p == null then "\(.t): no price (unknown symbol, or no answer)"
      else "\(.t): \(.m.currency | cur)\(.p | two)" + (if .c == null then "" else " · \(.c | signed)" + (if .c < 0 then " | color=red" else "" end) end) end)' 2>/dev/null ||
  say 'Stocks offline' 'Yahoo Finance did not answer (offline, or too many requests)'
printf 'Yahoo Finance, change since the previous close\n'
exit 0
