#!/bin/sh
# This Mac's addresses on the local network, and the router. Read-only, no root, no network request:
# ifconfig and netstat read the kernel's own interface and routing tables.
set -u

gw=$(/usr/sbin/netstat -rn -f inet 2>/dev/null | awk '$1 == "default" && $2 !~ /^link#/ { print $2, $4; exit }')

# One pass over ifconfig: the first IPv4 (or global IPv6) of every interface that is up. The
# interface that carries the default route comes first; VPN tunnels are listed after real ports.
/sbin/ifconfig 2>/dev/null | awk -v gw="$gw" '
  function flush() { if (dev != "" && up && (v4 != "" || v6 != "")) { n++; name[n] = dev; addr[n] = v4 != "" ? v4 : v6 } }
  /^[a-z0-9]+: / { flush(); dev = $1; sub(/:$/, "", dev); up = /<UP/ && /RUNNING/; v4 = v6 = "" }
  $1 == "inet" && v4 == "" { v4 = $2 }
  $1 == "inet6" && v6 == "" && $2 !~ /^fe80/ { v6 = $2; sub(/%.*/, "", v6) }
  END {
    flush()
    split(gw, g, " ")
    for (i = 1; i <= n; i++) {
      if (name[i] ~ /^(lo|gif|stf|awdl|llw|bridge|ap|nan|anpi)[0-9]*$/) continue
      row = name[i] " · " addr[i]
      if (name[i] == g[2]) { main = addr[i]; first = row }
      else if (name[i] ~ /^en/) { ports = ports row "\n"; if (alt == "") alt = addr[i] }
      else tunnels = tunnels row " (tunnel)\n"
    }
    if (main == "") main = alt
    print (main != "" ? main : "No network")
    print "---"
    if (first != "") print first
    printf "%s%s", ports, tunnels
    if (first == "" && ports == "" && tunnels == "") print "No interface has an address"
    print (g[1] != "" ? "Router: " g[1] : "Router: none")
  }'
exit 0
