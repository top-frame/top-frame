#!/bin/sh
# Running Docker containers, read from the Docker API socket. Needs "permissions": {"network": true}:
# a Unix socket counts as network in the plugin sandbox.
#
# The docker CLI is not used: Docker Desktop and OrbStack install it as a link into /Applications,
# which the sandbox cannot read. curl and the socket are enough, and only GET requests are sent.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

command -v jq >/dev/null 2>&1 || say 'Docker ?' 'jq is missing. On macOS 14 and older run: brew install jq'

# $HOME is the plugin cache here, so the real home is the part before /Library/.
home=${TOPFRAME_CACHE:-$HOME}
home=${home%%/Library/*}
found=""
json=""
set_by_user=${DOCKER_SOCKET:-}
for sock in "${set_by_user#unix://}" "$home/.docker/run/docker.sock" "$home/.orbstack/run/docker.sock" \
  "$home/.colima/default/docker.sock" "$home/.rd/docker.sock" /var/run/docker.sock; do
  [ -n "$sock" ] && [ -S "$sock" ] || continue
  found=$sock
  json=$(/usr/bin/curl -q -sS --max-time 3 --unix-socket "$sock" http://localhost/containers/json 2>/dev/null) || json=""
  case "$json" in \[*) break ;; *) json="" ;; esac
done

if [ -z "$json" ]; then
  [ -n "$found" ] && say 'Docker off' 'Docker is installed but not running'
  say 'No Docker' 'Docker is not installed, or uses a socket this plugin cannot find' \
    'Set its path as DOCKER_SOCKET in Settings › Plugins'
fi

count=$(printf '%s' "$json" | jq -e 'if type == "array" then length else error("not array") end' 2>/dev/null) || count=""
case "$count" in ''|*[!0-9]*) say 'Docker ?' 'Docker sent an answer this plugin does not understand' ;; esac
printf 'Docker %s\n---\n' "$count"
[ "$count" = 0 ] && printf 'No containers are running\n'
printf '%s' "$json" | jq -r '.[:12][] | "\(.Names[0] // "?" | ltrimstr("/")) · \(.Status // "running")" | gsub(" [|] "; " · ") | gsub("[[:cntrl:]]"; " ")'
[ "$count" -gt 12 ] && printf 'and %s more\n' "$((count - 12))"
exit 0
