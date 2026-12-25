#!/bin/sh
# The five top Hacker News stories, from the public API (no key).
# Needs "permissions": {"network": true}. Two small rounds: the ranking, then the five stories.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'HN ?' 'jq is missing. On macOS 14 and older run: brew install jq'

api=https://hacker-news.firebaseio.com/v0
# Story IDs are integers in the API. Never interpolate an arbitrary response string into curl config.
ids=$(/usr/bin/curl -q -sS --connect-timeout 3 --max-time 4 "$api/topstories.json" 2>/dev/null |
  jq -r '.[:5][]? | select(type == "number") | select(. >= 0 and . == floor) | tostring' 2>/dev/null)
[ -n "$ids" ] || say 'HN offline' 'Hacker News did not answer'

rows=$(for id in $ids; do printf 'url = "%s/item/%s.json"\n' "$api" "$id"; done |
  /usr/bin/curl -q -sS -Z --connect-timeout 3 --max-time 4 -K - 2>/dev/null |
  jq -rs --arg ids "$ids" '
    def flat: tostring | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " · ");
    ($ids | split("\n") | map(tonumber)) as $rank
    | map(select(type == "object") | select(.title != null) | select((.id | type) == "number") | select(.id == (.id | floor)))
    | sort_by(.id as $i | $rank | index($i))
    | if length == 0 then empty else "HN \(.[0].score // 0)", "---" end,
      (.[] | (.url // "" | if test("^https?://[^[:space:]|]+$") then . else null end) as $u
        | "\(.title | flat) · \(.score // 0) points · \(.descendants // 0) comments | href=\($u // "https://news.ycombinator.com/item?id=\(.id)")")' 2>/dev/null)
[ -n "$rows" ] || say 'HN offline' 'The stories could not be loaded'
printf '%s\nOpen Hacker News | href=https://news.ycombinator.com/\n' "$rows"
exit 0
