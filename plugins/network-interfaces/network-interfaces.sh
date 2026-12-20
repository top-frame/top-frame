#!/bin/sh
# Local interface addresses and the default gateway. Read-only, no root, no network sockets.
#
# `ifconfig` and `netstat -rn` read kernel interface and routing state without opening a socket, so
# this works with "network": false and never touches the internet. The bar shows the first active
# Ethernet/Wi-Fi port; tunnels (utun*) are listed but ranked below the physical ports.
set -u

IFC=/sbin/ifconfig
[ -x "$IFC" ] || IFC=$(command -v ifconfig 2>/dev/null || true)
[ -n "$IFC" ] || { printf 'Net n/a\n---\n'; printf 'ifconfig is not available on this Mac\n'; exit 0; }

# One interface's first usable address: IPv4 if it has one, else the first non-link-local IPv6.
emit() {
  dev=$1
  info=$("$IFC" "$dev" 2>/dev/null) || return 0
  case "$info" in *"<UP"*) ;; *) return 0 ;; esac
  case "$info" in *RUNNING*) ;; *) return 0 ;; esac
  ipv4=$(printf '%s\n' "$info" | awk '/inet /{print $2; exit}')
  ipv6=''
  [ -n "$ipv4" ] || ipv6=$(printf '%s\n' "$info" | sed -n 's/.*inet6 \([0-9a-fA-F:][0-9a-fA-F:]*\) .*/\1/p' | grep -v '^fe80' | head -1)
  addr=${ipv4:-$ipv6}
  [ -n "$addr" ] || return 0
  printf '%s · %s\n' "$dev" "$addr"
}

devs=$("$IFC" -l 2>/dev/null || true)
primary=''
rows=''

# Physical ports first, so the bar gets the address a person recognises.
for dev in $devs; do
  case "$dev" in en[0-9]*) ;; *) continue ;; esac
  line=$(emit "$dev")
  [ -n "$line" ] || continue
  rows="$rows$line
"
  [ -n "$primary" ] || primary=$line
done
# Then any other active interface with an address, tunnels included.
for dev in $devs; do
  case "$dev" in en[0-9]*|lo0|gif0|stf0|awdl*|llw*|bridge*|ap1|nan*) continue ;; esac
  line=$(emit "$dev")
  [ -n "$line" ] || continue
  rows="$rows$line
"
done

# The default gateway is the default route whose gateway is a real address, not a link-layer hop.
gw=$(/usr/sbin/netstat -rn -f inet 2>/dev/null | awk '$1=="default" && $2 !~ /^link#/ {print $2 " via " $4; exit}')

if [ -n "$primary" ]; then
  printf 'Net %s\n' "$primary"
elif [ -n "$rows" ]; then
  printf 'Net up\n'
else
  printf 'Net none\n'
fi

printf -- '---\n'
printed=$(printf '%s' "$rows" | awk 'NF{c++} END{print c+0}')
if [ "$printed" -gt 0 ]; then
  printf '%s\n' "$rows" | awk 'NF'
else
  printf 'No active interface has an address\n'
fi
if [ -n "$gw" ]; then
  printf 'Default gateway: %s\n' "$gw"
else
  printf 'Default gateway: not reported\n'
fi
exit 0
