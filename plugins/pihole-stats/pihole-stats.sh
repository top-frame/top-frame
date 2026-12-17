#!/bin/sh
# Queries blocked today on a Pi-hole. Needs "permissions": {"network": true}.
#
# Two API generations, chosen by whether a token is set:
#   no token -> Pi-hole v5  GET $PIHOLE_URL/admin/api.php?summary        (token-less)
#   token    -> Pi-hole v6  POST $PIHOLE_URL/api/auth -> session id, then
#                           GET /api/stats/summary and /api/dns/blocking with X-FTL-SID
# A missing token on a v6 box, or a v5 box with a token set, both degrade to an honest row.
# The token is only ever sent, never printed.
set -u

url=${PIHOLE_URL:-}
token=${PIHOLE_TOKEN:-}

if [ -z "$url" ]; then
  printf 'Pi-hole ?\n---\nset PIHOLE_URL (for example http://pi.hole) in plugin settings\n'
  exit 0
fi
case "$url" in
  http://*|https://*) ;;
  *) printf 'Pi-hole ?\n---\nPIHOLE_URL must start with http:// or https://\n'; exit 0 ;;
esac
url=${url%/}
if [ ! -x /usr/bin/jq ]; then
  printf 'Pi-hole ?\n---\njq is missing, so the API reply cannot be read\n'
  exit 0
fi

blocked=""
total=""
pct=""
blocking=""
reason=""

# $1 = URL, rest = extra curl args; sets $body (reply) and $code (HTTP status).
fetch() {
  _u=$1; shift
  _resp=$(/usr/bin/curl -q -sS --connect-timeout 2 -w '\n%{http_code}' "$@" "$_u" 2>/dev/null) || _resp=""
  code=$(printf '%s' "$_resp" | /usr/bin/tail -n 1)
  body=$(printf '%s' "$_resp" | /usr/bin/sed '$d')
  case "$code" in ''|*[!0-9]*) code=000 ;; esac
}

if [ -z "$token" ]; then
  # --- Pi-hole v5: token-less summary ---------------------------------------
  fetch "$url/admin/api.php?summary" --max-time 8
  if [ "$code" != "200" ]; then
    reason=$(printf 'Pi-hole did not answer %s/admin/api.php?summary (HTTP %s)' "$url" "$code")
  else
    blocked=$(printf '%s' "$body" | /usr/bin/jq -r '.ads_blocked_today | if . == null then empty else tostring end' 2>/dev/null)
    total=$(printf '%s' "$body" | /usr/bin/jq -r '.dns_queries_today | if . == null then empty else tostring end' 2>/dev/null)
    pct=$(printf '%s' "$body" | /usr/bin/jq -r '.ads_percentage_today | select(type == "number") | tostring' 2>/dev/null)
    blocking=$(printf '%s' "$body" | /usr/bin/jq -r '.status // empty' 2>/dev/null)
    [ -n "$blocked" ] || reason='the Pi-hole reply had no ads_blocked_today field (not a v5 summary?)'
  fi
else
  # --- Pi-hole v6: session id, then summary + blocking -----------------------
  auth=$(/usr/bin/jq -n --arg p "$token" '{password:$p}' 2>/dev/null)
  fetch "$url/api/auth" --max-time 3 -X POST -H 'Content-Type: application/json' --data "$auth"
  sid=$(printf '%s' "$body" | /usr/bin/jq -r '.session.sid // empty' 2>/dev/null)
  if [ -z "$sid" ]; then
    case "$code" in
      401) reason=$(printf 'Pi-hole %s rejected the token (v6 /api/auth, HTTP 401)' "$url") ;;
      000) reason=$(printf 'Pi-hole %s did not answer /api/auth' "$url") ;;
      *)   reason=$(printf 'Pi-hole %s did not answer /api/auth (HTTP %s)' "$url" "$code") ;;
    esac
  else
    fetch "$url/api/stats/summary" --max-time 3 -H "X-FTL-SID: $sid"
    if [ "$code" = "200" ]; then
      blocked=$(printf '%s' "$body" | /usr/bin/jq -r '.queries.blocked | if . == null then empty else tostring end' 2>/dev/null)
      total=$(printf '%s' "$body" | /usr/bin/jq -r '.queries.total | if . == null then empty else tostring end' 2>/dev/null)
      pct=$(printf '%s' "$body" | /usr/bin/jq -r '.queries.percent_blocked | select(type == "number") | tostring' 2>/dev/null)
    else
      reason=$(printf 'Pi-hole %s answered /api/stats/summary with HTTP %s' "$url" "$code")
    fi
    fetch "$url/api/dns/blocking" --max-time 2 -H "X-FTL-SID: $sid"
    blocking=$(printf '%s' "$body" | /usr/bin/jq -r '.blocking // empty' 2>/dev/null)
    [ -n "$blocked" ] || [ -n "$reason" ] || reason='the Pi-hole reply had no queries.blocked field (not a v6 summary?)'
  fi
fi

if [ -n "$blocked" ]; then
  printf 'Blocked %s\n' "$blocked"
  printf -- '---\n'
  printf 'Blocked today: %s\n' "$blocked"
  [ -n "$pct" ] && printf 'Blocked: %s%%\n' "$pct"
  [ -n "$total" ] && printf 'Total queries: %s\n' "$total"
  [ -n "$blocking" ] && printf 'Blocking: %s\n' "$blocking"
else
  printf 'Pi-hole ?\n'
  printf -- '---\n'
  printf '%s\n' "${reason:-could not read a blocked-query count from the Pi-hole}"
fi
exit 0
