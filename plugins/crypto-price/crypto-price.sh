#!/bin/sh
# BTC and ETH price with their 24-hour change, from CoinGecko's keyless simple/price endpoint.
# Needs "permissions": {"network": true}.
#
# The last good reading is written to $TOPFRAME_CACHE and read back when the network fails, so an
# offline Mac still shows the price and how old it is. That read is best-effort: if the cache is
# not readable, or holds nothing usable, the run prints an honest "unavailable" row instead.
# It never invents a number, and it never prints a token (there is none to print here).
set -u

URL='https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum&vs_currencies=usd&include_24hr_change=true'
# The app always sets TOPFRAME_CACHE; the default keeps the script alive (no write, no cache read)
# for a plain shell that does not.
CACHE="${TOPFRAME_CACHE:-${HOME:-}}/crypto-price.json"
CURL=/usr/bin/curl
JQ=/usr/bin/jq

jqf() { printf '%s' "$1" | "$JQ" -r "$2" 2>/dev/null; }

# An empty string for anything that is not a number, so awk never turns junk into 0.
num() { case "$1" in ''|*[!0-9.eE+.-]*) printf ''; return;; esac; printf '%s' "$1" | /usr/bin/grep -q '[0-9]' || return; printf '%s' "$1"; }

# 46080.5 -> 46,080
group() {
  /usr/bin/awk -v n="$1" 'BEGIN {
    neg = (n < 0); if (neg) n = -n
    s = sprintf("%.0f", n); out = ""
    while (length(s) > 3) { out = "," substr(s, length(s) - 2) out; s = substr(s, 1, length(s) - 3) }
    printf "%s%s%s", (neg ? "-" : ""), s, out
  }'
}
pct() { /usr/bin/awk -v n="$1" 'BEGIN { printf "%+.1f%%", n }'; }
age_text() {
  s=$1
  if [ "$s" -lt 60 ]; then printf '%ss ago' "$s"
  elif [ "$s" -lt 3600 ]; then printf '%sm ago' $((s / 60))
  elif [ "$s" -lt 86400 ]; then printf '%sh %sm ago' $((s / 3600)) $(((s % 3600) / 60))
  else printf '%sd ago' $((s / 86400)); fi
}
coinrow() { # name price change
  if [ -z "$2" ]; then printf '%s: not reported\n' "$1"; return 0; fi
  if [ -z "$3" ]; then printf '%s: $%s\n' "$1" "$(group "$2")"; return 0; fi
  txt="$1: \$$(group "$2") · $(pct "$3")"
  case "$3" in -*) printf '%s | color=red\n' "$txt" ;; *) printf '%s\n' "$txt" ;; esac
}

# Which coin the bar shows; anything that is not BTC or ETH falls back to BTC (the default).
coin=$(printf '%s' "${CRYPTO_COIN:-BTC}" | /usr/bin/tr '[:lower:]' '[:upper:]')
coin_note=''
case "$coin" in
  BTC | ETH) ;;
  *) coin=BTC; coin_note=1 ;;
esac

body=''
stale=0
if [ -x "$JQ" ]; then
  resp=$("$CURL" -q -sS -A 'top-frame-plugin/1.0' --connect-timeout 3 --max-time 8 -w '\n%{http_code}' "$URL" 2>/dev/null) || resp=''
  code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
  fresh=$(printf '%s' "$resp" | /usr/bin/sed '$d')
  if [ "$code" = 200 ] && [ -n "$(jqf "$fresh" '.bitcoin.usd // empty')" ]; then
    body=$fresh
    printf '%s' "$body" > "$CACHE" 2>/dev/null || true
  else
    cached=$(/bin/cat "$CACHE" 2>/dev/null) || cached=''
    if [ -n "$cached" ] && [ -n "$(jqf "$cached" '.bitcoin.usd // empty')" ]; then
      body=$cached
      stale=1
    fi
  fi
fi

if [ -z "$body" ]; then
  printf 'Crypto n/a\n'
  printf -- '---\n'
  if [ ! -x "$JQ" ]; then
    printf 'jq is missing, so the API response cannot be read\n'
  else
    printf 'Price unavailable (CoinGecko did not answer; no usable cached reading)\n'
  fi
  exit 0
fi

btc_p=$(num "$(jqf "$body" '.bitcoin.usd // empty')")
btc_c=$(num "$(jqf "$body" '.bitcoin.usd_24h_change // empty')")
eth_p=$(num "$(jqf "$body" '.ethereum.usd // empty')")
eth_c=$(num "$(jqf "$body" '.ethereum.usd_24h_change // empty')")

case "$coin" in
  ETH) sym=ETH; name=Ethereum; price=$eth_p; chg=$eth_c; page=https://www.coingecko.com/en/coins/ethereum ;;
  *)   sym=BTC; name=Bitcoin;  price=$btc_p; chg=$btc_c; page=https://www.coingecko.com/en/coins/bitcoin ;;
esac

# Line 1: the menu-bar title.
if [ -n "$price" ] && [ -n "$chg" ]; then
  printf '%s %s\n' "$sym" "$(pct "$chg")"
elif [ -n "$price" ]; then
  printf '%s $%s\n' "$sym" "$(group "$price")"
else
  printf 'Crypto n/a\n'
fi

printf -- '---\n'
coinrow Bitcoin "$btc_p" "$btc_c"
coinrow Ethereum "$eth_p" "$eth_c"
[ -n "$coin_note" ] && printf 'CRYPTO_COIN must be BTC or ETH; showing BTC (the default) | color=red\n'

if [ "$stale" = 1 ]; then
  mtime=$(/bin/date -r "$CACHE" +%s 2>/dev/null) || mtime=''
  if [ -n "$mtime" ] && [ "$mtime" -le "$(/bin/date +%s)" ]; then
    printf 'Reading: %s UTC · cached %s | color=red\n' "$(/bin/date -u -r "$mtime" '+%b %d %H:%M')" "$(age_text $(( $(/bin/date +%s) - mtime )))"
  else
    printf 'Reading: a cached reading of unknown age | color=red\n'
  fi
else
  # UTC on purpose: inside the sandbox the Mac's local timezone is not readable, so a local
  # clock would silently drift to UTC anyway. Labelled beats wrong.
  printf 'Reading: %s UTC\n' "$(/bin/date -u '+%b %d %H:%M')"
fi
printf 'CoinGecko · %s | href=%s\n' "$name" "$page"
exit 0
