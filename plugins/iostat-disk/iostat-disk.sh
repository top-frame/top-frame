#!/bin/sh
# Live disk throughput for the boot disk, from iostat. Read-only, no root, no network.
#
# iostat's first report is the average since boot, so two reports one second apart are taken and
# the second (the live one) is shown. A plugin is one short run, so this is a spot reading, not a
# trend; the row says which second it covers implicitly by being the last of the two.
set -u

IOST=/usr/sbin/iostat
[ -x "$IOST" ] || IOST=$(command -v iostat 2>/dev/null || true)
if [ -z "$IOST" ]; then
  printf 'Disk n/a\n'
  printf -- '---\n'
  printf 'iostat is not available on this Mac\n'
  exit 0
fi

# The boot disk is almost always disk0; if that name is wrong, iostat prints every disk instead.
sample() { "$IOST" -d -c 2 -w 1 "$@" 2>/dev/null | /usr/bin/tail -1; }
line=$(sample disk0)
# A data row starts with a number; the header or an error does not, and then every disk is sampled.
case "$(printf '%s' "$line" | awk '{print $1}')" in ''|*[!0-9.]*) line=$(sample) ;; esac

kbt=$(printf '%s\n' "$line" | awk '{print $1}')
tps=$(printf '%s\n' "$line" | awk '{print $2}')
mbs=$(printf '%s\n' "$line" | awk '{print $3}')
case "$mbs" in ''|*[!0-9.]*) mbs='' ;; esac
case "$tps" in ''|*[!0-9]*) tps='' ;; esac
case "$kbt" in ''|*[!0-9.]*) kbt='' ;; esac

# The bar is the throughput of the last sample; the header row of iostat is never a data row.
if [ -n "$mbs" ]; then
  printf 'Disk %s MB/s\n' "$(awk -v n="$mbs" 'BEGIN{printf "%.1f", n}')"
else
  printf 'Disk n/a\n'
fi
printf -- '---\n'
if [ -n "$mbs" ]; then printf 'Throughput: %s MB/s (last of two 1 s samples)\n' "$(awk -v n="$mbs" 'BEGIN{printf "%.1f", n}')"; else printf 'Throughput: not reported - iostat printed no data row\n'; fi
if [ -n "$tps" ]; then printf 'Transfers: %s/s\n' "$tps"; else printf 'Transfers: not reported\n'; fi
if [ -n "$kbt" ]; then printf 'Average transfer: %s KB\n' "$(awk -v n="$kbt" 'BEGIN{printf "%.1f", n}')"; else printf 'Average transfer: not reported\n'; fi
printf 'Source: iostat, one-second sample\n'
exit 0
