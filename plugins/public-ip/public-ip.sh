#!/bin/sh
# Your public IP address from ipify.org, and whether a VPN tunnel is up.
# Needs "permissions": {"network": true}. Offline is a normal outcome and prints a row.
set -u

# The first name answers over IPv4 only; the second one is for a network that has nothing but IPv6.
ip=$(/usr/bin/curl -q -sS -f --connect-timeout 3 --max-time 4 https://api.ipify.org 2>/dev/null) || ip=""
[ -n "$ip" ] || ip=$(/usr/bin/curl -q -sS -f --connect-timeout 3 --max-time 4 https://api64.ipify.org 2>/dev/null) || ip=""
case "$ip" in *[!0-9a-fA-F:.]*) ip="" ;; esac
# A full IPv6 address does not fit the 24 characters of the menu bar.
bar=$ip
[ "${#ip}" -le 24 ] || bar="$(printf '%s' "$ip" | cut -c1-23)…"

# A tunnel only counts as a VPN when it carries an IPv4 address: every Mac keeps a few utun
# interfaces up for iCloud and AirDrop without one.
vpn=$(/sbin/ifconfig 2>/dev/null | awk '
  /^[a-z0-9]+: / { dev = $1; sub(/:$/, "", dev); t = dev ~ /^(utun|ipsec|ppp|tun|tap)/ && /<UP/ }
  t && $1 == "inet" { print dev; exit }')

if [ -n "$ip" ]; then printf '%s\n---\nPublic IP: %s\n' "$bar" "$ip"
else printf 'IP offline\n---\nipify.org did not answer\n'; fi
if [ -n "$vpn" ]; then printf 'VPN: on (%s)\n' "$vpn"; else printf 'VPN: off\n'; fi
exit 0
