#!/bin/sh
# Is Tailscale connected, and how many devices are online?
#
# The open-source client (brew install tailscale) answers `tailscale status --json` over its socket,
# which needs "permissions": {"network": true}. The Mac app keeps its command inside /Applications,
# which the sandbox cannot read, so for it the state comes from the tunnel address instead:
# Tailscale always gives this Mac one in 100.64.0.0/10.
set -u

json=""
if command -v tailscale >/dev/null 2>&1 && command -v jq >/dev/null 2>&1; then
  json=$(tailscale status --json 2>/dev/null) || json=""
  case "$json" in {*) ;; *) json="" ;; esac
fi

if [ -n "$json" ]; then
  printf '%s' "$json" | jq -r '
    ([.Peer // {} | .[]] | {all: length, on: (map(select(.Online)) | length)}) as $p
    | if .BackendState == "Running" then "Tailscale \($p.on) online" else "Tailscale off" end,
      "---",
      (if .BackendState != "Running" then "State: \(.BackendState // "unknown")" else empty end),
      "This Mac: \(.Self.HostName // "?") · \(.Self.TailscaleIPs[0] // "no address")",
      "Other devices: \($p.on) online, \($p.all - $p.on) offline",
      (if .CurrentTailnet.Name then "Tailnet: \(.CurrentTailnet.Name)" else empty end)' 2>/dev/null && exit 0
fi

ip=$(/sbin/ifconfig 2>/dev/null | awk '
  /^[a-z0-9]+: / { t = /^utun/ }
  t && $1 == "inet" { split($2, o, "."); if (o[1] == 100 && o[2] >= 64 && o[2] <= 127) { print $2; exit } }')
if [ -n "$ip" ]; then
  printf 'Tailscale on\n---\nThis Mac: %s\n' "$ip"
  printf 'To count devices online, also run: brew install tailscale\n'
elif [ -d /Applications/Tailscale.app ] || command -v tailscale >/dev/null 2>&1; then
  printf 'Tailscale off\n---\nInstalled, but not connected\n'
else
  printf 'No Tailscale\n---\nTailscale is not installed\n'
fi
exit 0
