#!/bin/sh
# Public IP + tunnel state. Needs "permissions": {"network": true} for api.ipify.org.
# Offline is a normal outcome here: every failure path prints a row, never a blank menu bar.
set -u

ip=""
body=$(/usr/bin/curl -q -sS --max-time 5 https://api.ipify.org 2>/dev/null) || body=""
case "$body" in
  "") ;;                              # no reply: offline, DNS down, or blocked
  *[!0-9a-fA-F:.]*) ;;                # anything that is not an address is not an address
  *) ip=$body ;;
esac

# A tunnel interface is only evidence of a VPN when it carries an IPv4 address; every modern Mac
# has utun0..n up for iCloud Private Relay and AirPlay even with no VPN configured.
tunnels=""
tunnel_ip=""
for dev in $(/sbin/ifconfig -l 2>/dev/null); do
  case "$dev" in utun*|ipsec*|ppp*|tun*|tap*) ;; *) continue ;; esac
  info=$(/sbin/ifconfig "$dev" 2>/dev/null) || continue
  case "$info" in *"<UP"*) ;; *) continue ;; esac
  tunnels="$tunnels $dev"
  case "$info" in *"inet "*) tunnel_ip=$dev ;; esac
done

if [ -n "$ip" ]; then
  printf 'IP %s\n' "$ip"
else
  printf 'IP offline\n'
fi
printf -- '---\n'
if [ -n "$ip" ]; then
  printf 'Public IP: %s\n' "$ip"
else
  printf 'Public IP: offline (api.ipify.org did not answer)\n'
fi
if [ -n "$tunnel_ip" ]; then
  printf 'VPN: %s is up\n' "$tunnel_ip"
elif [ -n "$tunnels" ]; then
  printf 'Tunnel interfaces up:%s (no VPN address)\n' "$tunnels"
else
  printf 'VPN: no tunnel interface is up\n'
fi
exit 0
