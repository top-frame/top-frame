#!/bin/sh
# Tailscale up/down plus online peer count. Needs "permissions": {"network": true} for the local API.
#
# Order: `tailscale status --json` (on the fixed PATH, or the app binary), then the daemon's own
# local API at http://100.100.100.100/localapi/v0/status. If neither answers, an honest row, exit 0.
#
# /Applications is NOT readable under the plugin sandbox, so a `tailscale` that only lives inside
# Tailscale.app cannot be read or executed from a plugin, even though `[ -x ]` may still say yes.
set -u

json=""
src=""
note=""

ts_bin=""
if command -v tailscale >/dev/null 2>&1; then
  ts_bin=$(command -v tailscale)
elif [ -x /Applications/Tailscale.app/Contents/MacOS/Tailscale ]; then
  ts_bin=/Applications/Tailscale.app/Contents/MacOS/Tailscale
fi

if [ -n "$ts_bin" ]; then
  out=$("$ts_bin" status --json 2>/dev/null) || out=""
  case "$out" in
    "{"*) json=$out; src=cli ;;
    *) [ "$ts_bin" = /Applications/Tailscale.app/Contents/MacOS/Tailscale ] && \
         note='the Tailscale.app binary is not readable here (the plugin sandbox blocks /Applications)' ;;
  esac
fi

if [ -z "$json" ]; then
  out=$(/usr/bin/curl -q -sS --connect-timeout 2 --max-time 5 http://100.100.100.100/localapi/v0/status 2>/dev/null) || out=""
  case "$out" in
    "{"*) json=$out; src=localapi ;;
  esac
fi

if [ -z "$json" ] || [ ! -x /usr/bin/jq ]; then
  printf 'TS ?\n'
  printf -- '---\n'
  if [ ! -x /usr/bin/jq ]; then
    printf 'jq is missing, so the Tailscale reply cannot be read\n'
  elif [ -n "$ts_bin" ]; then
    printf 'Tailscale is installed but did not report a status (is the daemon running?)\n'
    [ -n "$note" ] && printf '%s\n' "$note"
  else
    printf 'tailscale is not installed (nothing on PATH, no Tailscale.app binary)\n'
  fi
  exit 0
fi

state=$(printf '%s' "$json" | /usr/bin/jq -r '.BackendState // empty' 2>/dev/null)
self_name=$(printf '%s' "$json" | /usr/bin/jq -r '.Self.HostName // .Self.DNSName // empty' 2>/dev/null)
online=$(printf '%s' "$json" | /usr/bin/jq -r '[.Peer // {} | to_entries[].value | select(.Online == true)] | length' 2>/dev/null)
peers=$(printf '%s' "$json" | /usr/bin/jq -r '(.Peer // {}) | length' 2>/dev/null)
tailnet=$(printf '%s' "$json" | /usr/bin/jq -r '.CurrentTailnet.Name // .TailnetName // empty' 2>/dev/null)

case "${online:-x}${peers:-x}" in
  *[!0-9]*) online=""; peers="" ;;
esac

if [ -z "$state" ]; then
  printf 'TS ?\n'
  printf -- '---\n'
  printf 'the Tailscale status reply had no BackendState field (source: %s)\n' "${src:-none}"
  exit 0
fi

if [ "$state" = "Running" ]; then
  printf 'TS up %s\n' "${online:-0}"
else
  printf 'TS off\n'
fi
printf -- '---\n'
[ -n "$self_name" ] && printf 'Self: %s\n' "$self_name"
if [ -n "$peers" ]; then
  printf 'Peers: %s online / %s offline\n' "$online" "$((peers - online))"
else
  printf 'Peers: not reported\n'
fi
[ -n "$tailnet" ] && printf 'Tailnet: %s\n' "$tailnet"
[ "$state" != "Running" ] && printf 'Backend: %s\n' "$state"
printf 'Source: %s\n' "$src"
exit 0
