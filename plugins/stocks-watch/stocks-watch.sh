#!/bin/sh
# A watchlist of tickers with price and day change, from Yahoo's keyless chart JSON.
# Needs "permissions": {"network": true}.
#
# Stooq's CSV endpoint was probed from this network first and answered with its "no such page"
# error, so Yahoo is the source. Yahoo needs a User-Agent (a minimal `Mozilla/5.0` is enough):
# with none, or with a long browser UA, its edge replies 429.
#
# One request per ticker, all bounded by a total deadline well inside the 10 s timeout, so a slow
# or dead network can never run the plugin past it. A ticker Yahoo does not know gets an honest
# row. No quote is ever invented.
set -u

CURL=/usr/bin/curl
JQ=/usr/bin/jq
UA='Mozilla/5.0'
DEADLINE_SECS=7
MAX_TICKERS=8

if [ ! -x "$JQ" ]; then
  printf 'Stocks ?\n'
  printf -- '---\n'
  printf 'jq is missing, so the API response cannot be read\n'
  exit 0
fi

# Result globals filled by fetch(): the response is kept in a pipe/shell variable, never a file.
price=''; chg=''; err=''; code=''
fetch() { # ticker
  price=''; chg=''; err=''; code=''
  r=$("$CURL" -q -sS -A "$UA" --connect-timeout 2 --max-time 3 -w '\n%{http_code}' \
    "https://query1.finance.yahoo.com/v8/finance/chart/$1?range=1d&interval=1d" 2>/dev/null) || r=''
  code=$(printf '%s' "$r" | /usr/bin/tail -n 1)
  case "$code" in ''|*[!0-9]*) code=000 ;; esac
  j=$(printf '%s' "$r" | /usr/bin/sed '$d')
  price=$(printf '%s' "$j" | "$JQ" -r '.chart.result[0].meta.regularMarketPrice // empty' 2>/dev/null)
  chg=$(printf '%s' "$j" | "$JQ" -r '.chart.result[0].meta.regularMarketChangePercent // empty' 2>/dev/null)
  prev=$(printf '%s' "$j" | "$JQ" -r '.chart.result[0].meta.chartPreviousClose // empty' 2>/dev/null)
  err=$(printf '%s' "$j" | "$JQ" -r '.chart.error.description // empty' 2>/dev/null)
  case "$price" in ''|*[!0-9.eE+.-]*) price='' ;; esac
  case "$chg" in ''|*[!0-9.eE+.-]*) chg='' ;; esac
  # Yahoo sometimes omits the percent; derive it from the previous close rather than dropping it.
  if [ -z "$chg" ] && [ -n "$price" ] && [ -n "$prev" ]; then
    chg=$(/usr/bin/awk -v p="$price" -v q="$prev" 'BEGIN { if (q != 0) printf "%.4f", (p - q) * 100 / q }')
  fi
}

row_for() { # ticker price change error http-code
  if [ -z "$2" ]; then
    if [ -n "$4" ]; then printf '%s: %s\n' "$1" "$4"
    elif [ "$5" = 000 ]; then printf '%s: no quote (Yahoo did not answer)\n' "$1"
    elif [ "$5" = 429 ]; then printf '%s: no quote (Yahoo rate-limited this request, HTTP 429)\n' "$1"
    else printf '%s: no quote (Yahoo replied HTTP %s)\n' "$1" "${5:-?}"; fi
    return 0
  fi
  pfmt=$(/usr/bin/awk -v n="$2" 'BEGIN { printf "%.2f", n }')
  if [ -n "$3" ]; then
    out="$1: \$$pfmt · $(/usr/bin/awk -v n="$3" 'BEGIN { printf "%+.2f%%", n }')"
    case "$3" in -*) printf '%s | color=red\n' "$out" ;; *) printf '%s\n' "$out" ;; esac
  else
    printf '%s: $%s\n' "$1" "$pfmt"
  fi
}

started=$(/bin/date +%s)
first_t=''; first_p=''; first_c=''
rows=''
i=0
for raw in $(printf '%s' "${STOCKS_TICKERS:-AAPL,MSFT}" | /usr/bin/tr ',' '\n'); do
  t=$(printf '%s' "$raw" | /usr/bin/tr -d '[:space:]' | /usr/bin/tr '[:lower:]' '[:upper:]')
  [ -n "$t" ] || continue
  i=$((i + 1))
  case "$t" in
    *[!A-Z0-9.^=-]*) rows="$rows
$t: skipped (not a plain ticker)"; continue ;;
  esac
  if [ "$i" -gt "$MAX_TICKERS" ]; then
    rows="$rows
$t: not checked (over the $MAX_TICKERS-ticker cap)"
    continue
  fi
  if [ "$(( $(/bin/date +%s) - started ))" -ge "$DEADLINE_SECS" ]; then
    rows="$rows
$t: not checked (run reached its ${DEADLINE_SECS}s network budget)"
    continue
  fi
  fetch "$t"
  rows="$rows
$(row_for "$t" "$price" "$chg" "$err" "$code")"
  if [ -z "$first_t" ]; then first_t=$t; first_p=$price; first_c=$chg; fi
done

# Line 1: the first ticker's day move, or its price when Yahoo gave no percent.
if [ -n "$first_p" ] && [ -n "$first_c" ]; then
  printf '%s %s\n' "$first_t" "$(/usr/bin/awk -v n="$first_c" 'BEGIN { printf "%+.1f%%", n }')"
elif [ -n "$first_p" ]; then
  printf '%s $%s\n' "$first_t" "$(/usr/bin/awk -v n="$first_p" 'BEGIN { printf "%.2f", n }')"
else
  printf 'Stocks ?\n'
fi

printf -- '---\n'
printf '%s\n' "$rows" | /usr/bin/awk 'NF'
printf 'Quotes: Yahoo Finance chart API\n'
exit 0
