#!/bin/sh
# Unread GitHub notification count. Needs "permissions": {"network": true}.
#
# One request: /notifications?per_page=1. With one item per page, the page number in the Link
# header's rel="last" entry *is* the unread count, so no pagination walk is needed. If GitHub sends
# no Link header (zero notifications) the returned array is counted instead.
#
# The token is only ever put in the Authorization header: never printed, never written anywhere.
# A missing token is a normal state that prints a row and exits 0.
set -u

token=${GITHUB_TOKEN:-}

if [ -z "$token" ]; then
  printf 'GH ?\n'
  printf -- '---\n'
  printf 'set GITHUB_TOKEN in plugin settings\n'
  exit 0
fi

raw=$(/usr/bin/curl -q -sS --connect-timeout 3 --max-time 8 -D - \
  -H "Authorization: Bearer $token" \
  -H 'Accept: application/vnd.github+json' \
  -H 'X-GitHub-Api-Version: 2022-11-28' \
  -A 'topframe-plugin' \
  'https://api.github.com/notifications?per_page=1' 2>/dev/null) || raw=""

raw=$(printf '%s' "$raw" | /usr/bin/tr -d '\r')
headers=$(printf '%s\n' "$raw" | /usr/bin/awk 'BEGIN{h=1} h && $0 == "" {h=0; next} h {print}')
body=$(printf '%s\n' "$raw" | /usr/bin/awk 'BEGIN{h=1} h && $0 == "" {h=0; next} !h {print}')
status=$(printf '%s' "$headers" | /usr/bin/awk 'NR == 1 {print $2}')
case "$status" in ''|*[!0-9]*) status=000 ;; esac

count=""
source=""
if [ "$status" = "200" ]; then
  last=$(printf '%s' "$headers" | /usr/bin/tr ',' '\n' | /usr/bin/grep 'rel="last"' \
    | /usr/bin/sed -n 's/.*[?&]page=\([0-9][0-9]*\).*/\1/p' | /usr/bin/head -n 1)
  case "$last" in ''|*[!0-9]*) last="" ;; esac
  if [ -n "$last" ]; then
    count=$last
    source='Link header rel="last"'
  elif [ -x /usr/bin/jq ]; then
    count=$(printf '%s' "$body" | /usr/bin/jq 'if type == "array" then length else empty end' 2>/dev/null)
    source='the returned array'
  else
    count=$(printf '%s' "$body" | /usr/bin/grep -o '"id"' | /usr/bin/grep -c .)
    source='the returned array'
  fi
  case "$count" in ''|*[!0-9]*) count="" ;; esac
fi

if [ "$status" = "200" ] && [ -n "$count" ]; then
  if [ "$count" = "0" ]; then
    printf 'GH none\n'
  else
    printf 'GH %s\n' "$count"
  fi
  printf -- '---\n'
  printf 'Unread notifications: %s\n' "$count"
  printf 'Read from %s (per_page=1)\n' "$source"
  printf 'Open notifications | href=https://github.com/notifications\n'
elif [ "$status" = "200" ]; then
  printf 'GH ?\n'
  printf -- '---\n'
  printf 'GitHub answered 200, but the count could not be read from it\n'
else
  printf 'GH ?\n'
  printf -- '---\n'
  case "$status" in
    000) printf 'GitHub API did not answer (offline, or DNS blocked)\n' ;;
    401) printf 'GitHub answered 401: the token is invalid, or it lacks the notifications scope\n' ;;
    403) printf 'GitHub answered 403: the token lacks notifications access, or the rate limit is spent\n' ;;
    *) printf 'GitHub API answered %s\n' "$status" ;;
  esac
fi
exit 0
