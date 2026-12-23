#!/bin/sh
# Homebrew formulae you installed that have a newer version. Needs "permissions": {"network": true}.
#
# `brew` itself cannot run in the plugin sandbox (its Library folder is not readable), so this reads
# the installed versions from the Cellar and the current ones from Homebrew's public JSON API.
# Only formulae installed on request are checked; dependencies update together with them.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

command -v jq >/dev/null 2>&1 || say 'Brew ?' 'jq is missing. On macOS 14 and older run: brew install jq'
prefix=""
for p in /opt/homebrew /usr/local; do [ -d "$p/Cellar" ] && prefix=$p && break; done
[ -n "$prefix" ] || say 'No Homebrew' 'Homebrew is not installed'

# "name version" for every linked formula whose receipt says it was installed on request.
installed=$(cd "$prefix/opt" && for f in *; do
  target=$(/usr/bin/readlink "$f") || continue
  # opt also links aliases (python3 -> python@3.13); the real name is the Cellar folder.
  name=${target%/*}; name=${name##*/}; ver=${target##*/}
  receipt="$prefix/Cellar/$name/$ver/INSTALL_RECEIPT.json"
  /usr/bin/grep -Eqs '"installed_on_request": *true' "$receipt" || continue
  /usr/bin/grep -Eqs '"tap": *"homebrew/core"' "$receipt" || continue
  printf '%s %s\n' "$name" "$ver"
done | /usr/bin/sort -u)
[ -n "$installed" ] || say 'Brew ok' 'No formulae from homebrew/core are installed on request'

# One curl for all of them, eight at a time: the app allows a plugin 32 open files, and with more
# transfers than that none succeeds. Each answer overwrites its own small file in the cache, so when
# the network is down the last answers still stand. One "200" is printed per answer that arrived.
# The perl alarm ends the round after 20 seconds, whatever the number of formulae.
cd "${TOPFRAME_CACHE:-$HOME}" || exit 1
answers=$(printf '%s\n' "$installed" | while read -r name _; do
  printf 'url = "https://formulae.brew.sh/api/formula/%s.json"\noutput = "%s.json"\n' "$name" "$name"
done | /usr/bin/perl -e 'alarm shift; exec @ARGV' 20 \
  /usr/bin/curl -q -sS -f -Z --parallel-max 8 --connect-timeout 4 --max-time 8 -w '%{http_code}\n' -K - 2>/dev/null | grep -c '^200')

rows=$(printf '%s\n' "$installed" | while read -r name have; do
  want=""
  [ -s "$name.json" ] && want=$(jq -r '(.versions.stable // "") + (if (.revision // 0) > 0 then "_\(.revision)" else "" end)' "$name.json" 2>/dev/null)
  case "$have" in
    ("$want" | HEAD*) printf 'current\n' ;;
    (*) if [ -n "$want" ]; then printf 'old %s %s → %s\n' "$name" "$have" "$want"; else printf 'unknown\n'; fi ;;
  esac
done)
count() { printf '%s\n' "$rows" | grep -c "^$1"; }
old=$(count old)
known=$(( old + $(count current) ))
[ "$known" -gt 0 ] || say 'Brew offline' 'formulae.brew.sh did not answer'

if [ "$old" = 0 ]; then
  printf 'Brew ok\n---\nAll %s formulae you installed are up to date\n' "$known"
else
  printf 'Brew %s\n---\n%s of %s formulae have an update\n' "$old" "$old" "$known"
  printf '%s\n' "$rows" | sed -n 's/^old //p' | /usr/bin/head -n 15
  printf 'Update them in Terminal with: brew upgrade\n'
fi
[ "$answers" = 0 ] && printf 'Offline: compared with the last answers from formulae.brew.sh\n'
printf 'Casks and pinned formulae are not checked\n'
exit 0
