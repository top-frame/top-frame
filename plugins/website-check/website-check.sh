#!/bin/sh
# Whether up to eight websites answer, how fast, and since when one is down.
# Needs "permissions": {"network": true}. CHECK_SITES lists the addresses. Each gets one normal request per
# run, all at once. A server that answers with an error counts as down, which an open port alone cannot tell.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

sites=$(printf '%s' "${CHECK_SITES:-}" | tr ', \t\r' '\n\n\n\n' | awk 'NF && !seen[$0]++ && n++ < 8 { print ($0 ~ /^https?:\/\// ? "" : "https://") $0 }')
[ -n "$sites" ] || say 'Set up Website check' 'Enter your websites in Settings › Plugins'
printf '%s\n' "$sites" | grep -Eqv '^https?://[A-Za-z0-9.-]+(:[0-9]+)?([/?#][]A-Za-z0-9._~:/?#[@!$&()*+;=%-]*)?$' &&
  say 'Sites ?' 'Websites must be web addresses, separated by commas'

# One line per site: its number, the last status code (000: no answer) and the seconds it took.
answers=$(printf '%s\n' "$sites" | while read -r site; do printf 'url = "%s"\noutput = "/dev/null"\n' "$site"; done |
  /usr/bin/curl -q -g -sS -L --max-redirs 5 -Z -A 'Mozilla/5.0 (Top Frame website check)' --connect-timeout 4 --max-time 8 -w '%{urlnum} %{http_code} %{time_total}\n' -K - 2>/dev/null)

# "address time" for every site that is down, so the row can say since when.
state="${TOPFRAME_CACHE:-$HOME}/down"
now=$(/bin/date +%s)
report=$({ sed 's/^/was /' "$state" 2>/dev/null; printf '%s\n' "$answers" | sed 's/^/got /'; printf '%s\n' "$sites" | sed 's/^/site /'; } | LC_ALL=C awk -v now="$now" '
  $1 == "was" { was[$2] = $3; next }
  $1 == "got" { code[$2] = $3; took[$2] = $4; next }
  {
    i = n++; url = $2; c = code[i] + 0; since = 0
    # Asking for a sign-in, or for fewer requests, is a server at work.
    up = c >= 200 && c < 400 || c == 401 || c == 403 || c == 405 || c == 429
    if (!up) since = url in was ? was[url] : now
    print up, c, int(took[i] * 1000 + 0.5), since, url
  }')
if ! printf '%s\n' "$report" | awk '$2 { found = 1 } END { exit !found }'; then
  # No site answered at all. With several, or with no way out of this Mac, the sites are not to blame, so
  # nothing is noted as down.
  routes=$(/usr/sbin/netstat -rn 2>/dev/null)
  case "$routes" in '' | *default*) many=$(printf "%s\n" "$report" | awk "END { print NR }") ;; *) many=99 ;; esac
  [ "$many" -gt 1 ] && say 'Sites offline' 'No site answered. Is this Mac online?'
fi
printf '%s\n' "$report" | awk '!$1 { print $5, $4 }' > "$state" 2>/dev/null

printf '%s\n' "$report" | sort -n -k1,1 -s | while read -r up code ms since url; do
  name=${url#*://}; name=${name%/}
  if [ "$up" = 1 ]; then
    note=''
    [ "$code" -lt 400 ] || note=", asks for a sign-in or fewer requests ($code)"
    printf '%s: up, %s ms%s | href=%s\n' "$name" "$ms" "$note" "$url"
  else
    if [ "$code" = 0 ]; then why='no answer'; else why="error $code"; fi
    printf '%s: down since %s, %s | color=red | href=%s\n' "$name" "$(/bin/date -r "$since" '+%d %b, %H:%M')" "$why" "$url"
  fi
done | awk -v all="$(printf '%s\n' "$sites" | wc -l)" '
  { row[NR] = $0; if ($0 ~ /: down since /) down++ }
  END {
    # The name of one site, cut to what fits into the 24 characters of the menu bar.
    name = row[1]; sub(/: (up|down).*/, "", name); sub(/^www[.]/, "", name); sub(/\/.*/, "", name)
    if (length(name) > 18) name = substr(name, 1, 15) "..."
    if (down > 1 || down && all > 1 && length(name) > 18) print down " of " all + 0 " sites down"
    else if (down) print name " down"
    else if (all > 1) print "Sites up"
    else print name " up"
    print "---"
    for (i = 1; i <= NR; i++) print row[i]
  }'
exit 0
