#!/bin/sh
# Unread GitHub notifications, with the latest ones. Needs "permissions": {"network": true}.
# GITHUB_TOKEN must be a classic token with the "notifications" scope: GitHub does not offer this
# list to fine-grained tokens. It is only sent to api.github.com, on standard input so it never
# shows up in the process list.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'GitHub ?' 'jq is missing. On macOS 14 and older run: brew install jq'

[ -n "${GITHUB_TOKEN:-}" ] || say 'Set up GitHub' 'Set GITHUB_TOKEN in Settings › Plugins' \
  'It needs a classic token with the notifications scope | href=https://github.com/settings/tokens'

# @json quotes the token for curl's config parser; a token cannot add another request option.
auth=$(jq -r -n --arg t "$GITHUB_TOKEN" '$t | gsub("[\\r\\n]"; " ") | "Authorization: Bearer " + . | @json | "header = " + .' 2>/dev/null) ||
  say 'GitHub ?' 'GITHUB_TOKEN could not be encoded safely'
resp=$(printf '%s\n' "$auth" |
  /usr/bin/curl -q -sS --connect-timeout 3 --max-time 8 -w '\n%{http_code}' -A top-frame-plugin \
    -H 'Accept: application/vnd.github+json' -H 'X-GitHub-Api-Version: 2022-11-28' -K - \
    'https://api.github.com/notifications?per_page=50' 2>/dev/null)
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
case "$code" in
  200) ;;
  401) say 'GitHub ?' 'GitHub refused GITHUB_TOKEN' ;;
  403 | 404 | 429) say 'GitHub ?' 'The token may not read this, or made too many requests' 'Use a classic token with the notifications scope' ;;
  '' | 000) say 'GitHub offline' 'GitHub did not answer' ;;
  *) say 'GitHub ?' "GitHub answered with error $code" ;;
esac
body=$(printf '%s' "$resp" | sed '$d')
case "$body" in
  *[![:space:]]*) ;;
  *) say 'GitHub offline' 'GitHub did not answer' ;;
esac
printf '%s' "$body" | jq -r '
  def flat: tostring | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " · ");
  if type != "array" then error("expected array")
  elif length == 0 then "GitHub 0", "---", "Nothing unread"
  else "GitHub \(length)\(if length == 50 then "+" else "" end)", "---",
    (.[:10][] | "\(.subject.title | flat | if length > 80 then .[:79] + "…" else . end) · \(.repository.name | flat)") end' 2>/dev/null ||
  say 'GitHub ?' 'GitHub sent an answer this plugin does not understand'
printf 'Open notifications | href=https://github.com/notifications\n'
exit 0
