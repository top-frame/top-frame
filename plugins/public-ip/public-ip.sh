#!/bin/sh
# Your public IPv4 address from api.ipify.org, and whether a VPN tunnel is up.
# Needs "permissions": {"network": true}. Offline is a normal outcome and prints a row.
set -u

ip=$(/usr/bin/curl -q -sS --connect-timeout 3 --max-time 6 https://api.ipify.org 2>/dev/null) || ip=""
case "$ip" in *[!0-9a-fA-F:.]*) ip="" ;; esac

# A tunnel only counts as a VPN when it carries an IPv4 address: every Mac keeps a few utun
# interfaces up for iCloud and AirDrop without one.
vpn=$(/sbin/ifconfig 2>/dev/null | awk '
  /^[a-z0-9]+: / { dev = $1; sub(/:$/, "", dev); t = dev ~ /^(utun|ipsec|ppp|tun|tap)/ && /<UP/ }
  t && $1 == "inet" { print dev; exit }')

if [ -n "$ip" ]; then printf '%s\n---\nPublic IP: %s\n' "$ip" "$ip"
else printf 'IP offline\n---\napi.ipify.org did not answer\n'; fi
if [ -n "$vpn" ]; then printf 'VPN: on (%s)\n' "$vpn"; else printf 'VPN: off\n'; fi
exit 0
