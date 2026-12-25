#!/bin/sh
# Ads and trackers a Pi-hole blocked today. Needs "permissions": {"network": true}.
#   PIHOLE_URL    for example http://pi.hole
#   PIHOLE_TOKEN  the password or app password (Pi-hole 6), or the API token (Pi-hole 5)
# Pi-hole 6 is tried first, then version 5. The password is only sent to that address, on standard
# input so it never shows up in the process list, and each session is closed again: a Pi-hole allows
# only a few at a time.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Pi-hole ?' 'jq is missing. On macOS 14 and older run: brew install jq'

# Quote values for curl's config parser, and flatten values before they enter plugin rows. jq gets them in
# its environment: arguments show up in the process list, and these can hold the password.
quote() { VALUE="$1" jq -r -n 'env.VALUE | gsub("[\\r\\n]"; " ") | @json' 2>/dev/null; }
flat() { VALUE="$1" jq -r -n 'env.VALUE | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " / ")' 2>/dev/null || printf '(unprintable value)'; }

url=${PIHOLE_URL:-}
token=${PIHOLE_TOKEN:-}
[ -n "$url" ] || say 'Set up Pi-hole' 'Enter its address in Settings › Plugins, for example http://pi.hole'
case "$url" in http://* | https://*) ;; *) say 'Pi-hole ?' 'The address must start with http:// or https://' ;; esac
url=${url%/}
url=${url%/admin}
url_out=$(flat "$url")
api() { /usr/bin/curl -q -g -sS --connect-timeout 2 --max-time 3 "$@" 2>/dev/null; }

sid=""
auth=""
[ -n "$token" ] && auth=$(TOKEN="$token" jq -n '{password: env.TOKEN}' | api -H 'Content-Type: application/json' --data-binary @- "$url/api/auth")
[ -n "$auth" ] && sid=$(printf '%s' "$auth" | jq -r '.session.sid // empty' 2>/dev/null)
sid_header=""
if [ -n "$sid" ]; then
  sid_header=$(SID="$sid" jq -r -n 'env.SID | gsub("[\\r\\n]"; " ") | "X-FTL-SID: " + . | @json | "header = " + .' 2>/dev/null) ||
    say 'Pi-hole ?' 'Pi-hole sent an unsafe session identifier'
fi
get() { if [ -n "$sid_header" ]; then printf '%s\n' "$sid_header" | api -K - "$@"; else api "$@"; fi; }

stats=$(get "$url/api/stats/summary")
row=$(printf '%s' "$stats" | jq -r '.queries | select(.blocked != null) | "\(.blocked) \(.total) \(.percent_blocked)"' 2>/dev/null)
if [ -n "$row" ]; then
  state=$(get "$url/api/dns/blocking" | jq -r '.blocking // empty' 2>/dev/null)
  [ -n "$sid" ] && get -X DELETE "$url/api/auth" >/dev/null
else
  old_token=$(printf '%s' "$token" | tr -cd 'A-Za-z0-9')
  old_url=$(quote "$url/admin/api.php?summaryRaw&auth=$old_token") || say 'Pi-hole ?' 'The address could not be encoded safely'
  old=$(printf 'url = %s\n' "$old_url" | api -K -)
  row=$(printf '%s' "$old" | jq -r 'select(.ads_blocked_today != null) | "\(.ads_blocked_today) \(.dns_queries_today) \(.ads_percentage_today)"' 2>/dev/null)
  state=$(printf '%s' "$old" | jq -r '.status? // empty' 2>/dev/null)
fi
if [ -z "$row" ]; then
  [ -z "$stats$auth$old" ] && say 'Pi-hole offline' "No answer from $url_out"
  [ -n "$token" ] && say 'Pi-hole ?' 'Pi-hole refused the password' 'Pi-hole 6: your password or an app password' 'Pi-hole 5: the API token'
  say 'Pi-hole ?' 'It needs a password: enter it in Settings › Plugins'
fi

set -- $row
printf 'Blocked %s\n---\n' "$1"
awk -v b="$1" -v t="$2" -v p="$3" 'BEGIN { printf "%d of %d requests blocked today (%.1f%%)\n", b, t, p }'
case "$state" in
  enabled | true) printf 'Blocking is on\n' ;;
  '') ;;
  *) printf 'Blocking is off | color=red\n' ;;
esac
printf 'Open Pi-hole | href=%s/admin/\n' "$url_out"
exit 0
