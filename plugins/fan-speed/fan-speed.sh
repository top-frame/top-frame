#!/bin/sh
# Fan speed in revolutions per minute.
# The plugin sandbox cannot read the sensors, so the app passes its own last reading in
# $TOPFRAME_STATUS (one line of JSON, the same as `topframe status`). That needs "data": true.
set -u

s=${TOPFRAME_STATUS:-}
case "$s" in
  *'"fans":['*) ;;
  *) printf 'Fan ?\n---\nNo reading yet. This plugin needs Top Frame 5.0 or later\n'; exit 0 ;;
esac
printf '%s' "$s" | sed 's/.*"fans":\[\([^]]*\)\].*/\1/' | awk -F, '
  {
    for (i = 1; i <= NF; i++) if ($i != "") { n++; r[n] = int($i + 0.5); if (r[n] > top) top = r[n] }
    if (!n) { print "No fan\n---\nThis Mac has no fan, or does not report its speed"; exit }
    print (top ? "Fan " top " rpm" : "Fan off")
    print "---"
    for (i = 1; i <= n; i++) printf "%s: %s\n", (n > 1 ? "Fan " i : "Fan"), (r[i] ? r[i] " rpm" : "off")
  }
  END { if (!NR) print "No fan\n---\nThis Mac has no fan, or does not report its speed" }'
exit 0
