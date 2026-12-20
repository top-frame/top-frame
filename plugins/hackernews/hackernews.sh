#!/bin/sh
# Top Hacker News story: its score in the menu bar, the top five in the dropdown.
# Needs "permissions": {"network": true}. No key and no auth: the Firebase API is public.
# Offline is a normal outcome and always prints an honest row, never a placeholder score.
#
# The ranked id list is briefly cached under $TOPFRAME_CACHE. The sandbox allows the write but its
# read allowlist does not cover the cache, so the read normally fails and the list is refetched;
# the write is kept so the TTL starts paying off unchanged if that read rule ever widens.
set -u

api=https://hacker-news.firebaseio.com/v0
cache=${TOPFRAME_CACHE:-}
ids_file=${cache:+$cache/hackernews-ids}
ids_ttl=300

if [ ! -x /usr/bin/jq ]; then
  printf 'HN ?\n'
  printf -- '---\n'
  printf 'jq is missing, so the API response cannot be read\n'
  exit 0
fi

ids=""
if [ -n "$ids_file" ] && [ -f "$ids_file" ]; then
  age=$(( $(/bin/date +%s) - $(/usr/bin/stat -f %m "$ids_file" 2>/dev/null || printf 0) ))
  if [ "$age" -ge 0 ] && [ "$age" -lt "$ids_ttl" ]; then
    ids=$(/bin/cat "$ids_file" 2>/dev/null) || ids=""
  fi
fi

case "$ids" in
  \[*) ;;
  *)
    ids=$(/usr/bin/curl -q -sS --connect-timeout 3 --max-time 4 "$api/topstories.json" 2>/dev/null) || ids=""
    case "$ids" in
      \[*) [ -n "$ids_file" ] && printf '%s' "$ids" > "$ids_file" 2>/dev/null ;;
      *) ids="" ;;
    esac
    ;;
esac

if [ -z "$ids" ]; then
  printf 'HN offline\n'
  printf -- '---\n'
  printf 'Hacker News did not answer (offline, or DNS blocked)\n'
  exit 0
fi

# The top five ids, then one curl call for all five items so the whole run fits in the timeout:
# the items are concatenated JSON objects, which jq reads as a stream in a single pass.
top=$(printf '%s' "$ids" | /usr/bin/jq -r '.[0:5][]' 2>/dev/null) || top=""
urls=""
for id in $top; do
  case "$id" in ''|*[!0-9]*) continue ;; esac
  urls="$urls $api/item/$id.json"
done

if [ -z "$urls" ]; then
  printf 'HN ?\n'
  printf -- '---\n'
  printf 'The ranked story list could not be read\n'
  exit 0
fi

# --max-time applies per transfer, so a single curl with five URLs could take five times the
# budget. Give the whole fetch one deadline and each request only what is left (Astra F33).
raw=""
deadline=$(( $(/bin/date +%s) + 5 ))
for u in $urls; do
  left=$(( deadline - $(/bin/date +%s) ))
  [ "$left" -le 0 ] && break
  part=$(/usr/bin/curl -q -sS --connect-timeout 2 --max-time "$left" "$u" 2>/dev/null) || part=""
  raw="$raw$part"
done

printf '%s' "$raw" | /usr/bin/jq -r 'select(type == "object") | [
  ((.id // 0) | tostring), ((.score // 0) | tostring), ((.descendants // 0) | tostring),
  ((.type // "") | tostring), ((.title // "") | tostring), ((.url // "") | tostring)
] | @tsv' 2>/dev/null | /usr/bin/awk -F '\t' '
  {
    title = $5
    gsub(/\r|\n|\t/, " ", title)
    gsub(/[[:cntrl:]]/, "", title)
    gsub(/ \| /, " · ", title)     # a literal " | " would split the row into two fields
    gsub(/^[[:space:]]+|[[:space:]]+$/, "", title)
    if (title == "") next
    n++
    id[n] = $1; score[n] = int($2); cmts[n] = int($3); type[n] = $4; url[n] = $6; tt[n] = title
  }
  END {
    if (n == 0) {
      print "HN ?"
      print "---"
      print "The top stories could not be read (offline, or the API did not answer)"
      exit
    }
    printf "HN %d\n", score[1]
    print "---"
    if (type[1] == "story")
      printf "Top story · %d points · %d comments\n", score[1], cmts[1]
    else
      printf "Top item (%s) · %d points\n", type[1], score[1]
    for (i = 1; i <= n; i++) {
      href = url[i]
      if (href !~ /^https?:\/\//) href = "https://news.ycombinator.com/item?id=" id[i]
      printf "%s · %d pts · %d comments | href=%s\n", tt[i], score[i], cmts[i], href
    }
  }
'
exit 0
