#!/bin/sh
# Does host:port accept a TCP connection, and how long does that take?
# Needs "permissions": {"network": true}. One connection per run; the last five results are kept in
# the plugin's own cache, so the dropdown shows when it was last up or down.
set -u

host=$(printf '%s' "${CHECK_HOST:-1.1.1.1}" | tr -d ' ')
port=$(printf '%s' "${CHECK_PORT:-}" | tr -d ' ')
# A pasted web address, or host:port, works as well. CHECK_PORT wins over the port in it.
usual=443
case "$host" in http://*) usual=80 ;; esac
host=${host#*://}
host=${host%%[/?#]*}
case "$host" in
  \[*\]*) after=${host##*\]}; host=${host#\[}; host=${host%%\]*}; port=${port:-${after#:}} ;;
  *:*:*) ;;   # a bare IPv6 address
  *:*) port=${port:-${host##*:}}; host=${host%:*} ;;
esac
port=${port:-$usual}
say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

case "$host" in ''|-*|*[!A-Za-z0-9.:_-]*) say 'Port ?' 'The server must be a host name or an address' ;; esac
case "$port" in ''|*[!0-9]*|??????*) say 'Port ?' 'The port must be a number from 1 to 65535' ;; esac
[ "$port" -ge 1 ] && [ "$port" -le 65535 ] || say 'Port ?' 'The port must be a number from 1 to 65535'

# Timed inside perl, so starting a process is not counted; perl tries IPv6 and IPv4 in turn. The alarm
# covers a name lookup or several addresses that all hang: a plugin over its time limit is paused.
if [ -x /usr/bin/perl ]; then
  ms=$(exec 2>/dev/null; /usr/bin/perl -MIO::Socket::IP -MTime::HiRes=time -e '
    alarm 6; my $t = time; IO::Socket::IP->new(PeerHost => $ARGV[0], PeerPort => $ARGV[1], Timeout => 3) or exit 1;
    printf "%d", (time - $t) * 1000 + 1' "$host" "$port")
else
  ms=$(/usr/bin/nc -z -G 4 "$host" "$port" 2>/dev/null && printf 'under 4000')
fi

log="${TOPFRAME_CACHE:-$HOME}/last-$port"
line="$(/bin/date '+%H:%M') · ${ms:+up, $ms ms}"
[ -n "$ms" ] || line="${line}down"
# The host is the first line: changing it starts a new list.
old=""
[ "$(sed -n 1p "$log" 2>/dev/null)" = "$host" ] && old=$(sed 1d "$log" | /usr/bin/head -n 4)
printf '%s\n%s\n%s\n' "$host" "$line" "$old" > "$log" 2>/dev/null

if [ -n "$ms" ]; then printf 'Up %s ms\n---\n' "$ms"; else printf 'Down\n---\n'; fi
if [ -n "$ms" ]; then printf '%s port %s answers\n' "$host" "$port"
else printf '%s port %s does not answer | color=red\n' "$host" "$port"; fi
printf '%s\n%s\n' "$line" "$old" | awk 'NF'
exit 0
