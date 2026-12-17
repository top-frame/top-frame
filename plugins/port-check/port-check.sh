#!/bin/sh
# Is host:port reachable, and how long did the connect take? Needs "permissions": {"network": true}.
#
# Three bounded probes per run, back to back: the menu bar shows the last one, the dropdown shows
# the streak. The streak lives in this process only. A plugin is one run that exits, so a "history
# file" would be a lie about what was actually measured; a write to $TOPFRAME_CACHE also cannot be
# read back (the sandbox has a write rule for the cache but no read rule), so it could not work.
#
# The connect is bounded twice: `nc -z -G 2` bounds itself, and with no nc the perl fallback is
# bounded by alarm. Worst case is 3 x 2 s, comfortably inside timeoutSeconds 8 - it never hangs.
set -u

host=${CHECK_HOST:-1.1.1.1}
port=${CHECK_PORT:-443}
connect_timeout=2
probes=3

case "$host" in
  ""|*[!A-Za-z0-9.:_-]*|.*|*-)
    printf 'Port ?\n'
    printf -- '---\n'
    printf 'CHECK_HOST "%s" is not a plain hostname or address\n' "$host"
    exit 0
    ;;
esac
case "$port" in
  ""|*[!0-9]*)
    printf 'Port ?\n'
    printf -- '---\n'
    printf 'CHECK_PORT "%s" is not a port number\n' "$port"
    exit 0
    ;;
esac
if [ "$port" -lt 1 ] || [ "$port" -gt 65535 ]; then
  printf 'Port ?\n'
  printf -- '---\n'
  printf 'CHECK_PORT %s is outside 1-65535\n' "$port"
  exit 0
fi

nc=""
[ -x /usr/bin/nc ] && nc=/usr/bin/nc
if [ -z "$nc" ] && [ ! -x /usr/bin/perl ]; then
  printf 'Port ?\n'
  printf -- '---\n'
  printf 'neither nc nor perl is available, so no connect can be made\n'
  exit 0
fi

# perl's Time::HiRes because a macOS `date` has no sub-second field; without perl the fallback is
# whole seconds, which is all `date +%s` gives.
now_ms() {
  if [ -x /usr/bin/perl ]; then
    /usr/bin/perl -MTime::HiRes=time -e 'printf "%.0f", time*1000' 2>/dev/null
  else
    printf '%s000' "$(/bin/date +%s 2>/dev/null)"
  fi
}

rc=1
ms=""
probe() {
  t0=$(now_ms)
  if [ -n "$nc" ]; then
    "$nc" -z -G "$connect_timeout" -w "$connect_timeout" "$host" "$port" >/dev/null 2>&1
  else
    /usr/bin/perl -e 'alarm shift; use IO::Socket::INET; exit(IO::Socket::INET->new(PeerAddr => $ARGV[0], PeerPort => $ARGV[1], Proto => "tcp") ? 0 : 1);' \
      "$connect_timeout" "$host" "$port" >/dev/null 2>&1
  fi
  rc=$?
  t1=$(now_ms)
  if [ -n "$t0" ] && [ -n "$t1" ] && [ "$t1" -ge "$t0" ]; then ms=$(( t1 - t0 )); else ms=""; fi
}

streak=""
last=""
last_ms=""
k=1
while [ "$k" -le "$probes" ]; do
  probe
  if [ "$rc" -eq 0 ]; then
    streak="$streak up"
    last=up
    last_ms=$ms
  else
    streak="$streak down"
    last=down
    last_ms=""
  fi
  k=$((k + 1))
done

streak=$(printf '%s' "$streak" | /usr/bin/sed 's/^ //; s/ / · /g')

if [ "$last" = "up" ] && [ -n "$last_ms" ]; then
  printf 'up %sms\n' "$last_ms"
elif [ "$last" = "up" ]; then
  printf 'up\n'
else
  printf 'down\n'
fi
printf -- '---\n'
printf 'Host: %s\n' "$host"
printf 'Port: %s\n' "$port"
if [ "$last" = "up" ]; then
  if [ -n "$last_ms" ]; then
    printf 'Latency: %s ms (last of %s checks) | color=green\n' "$last_ms" "$probes"
  else
    printf 'Latency: not reported (perl is missing, so no timer) | color=green\n'
  fi
else
  printf 'Latency: not reported (the connect did not complete)\n'
fi
# The zone suffix is printed because the sandbox cannot read the timezone database: inside it,
# /bin/date falls back to UTC. The row says so rather than passing UTC off as local time.
printf 'Last check: %s\n' "$(/bin/date '+%H:%M:%S %Z' 2>/dev/null || printf 'not reported')"
printf 'Recent (this run): %s\n' "$streak"
exit 0
