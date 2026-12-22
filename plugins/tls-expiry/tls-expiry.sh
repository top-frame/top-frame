#!/bin/sh
# Days until a website's certificate expires, read from a live connection to port 443.
# Needs "permissions": {"network": true}. TLS_HOST is the host name to check.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

host=${TLS_HOST:-github.com}
case "$host" in *[!A-Za-z0-9.-]* | .* | *. | -* | *..*) say 'Cert ?' 'TLS_HOST must be a plain host name, for example example.com' ;; esac

# openssl has no timeout of its own, so a perl alarm ends a connection that hangs.
end=$(/usr/bin/perl -e 'alarm shift; exec @ARGV' 6 \
  /usr/bin/openssl s_client -servername "$host" -connect "$host:443" </dev/null 2>/dev/null |
  /usr/bin/openssl x509 -noout -enddate 2>/dev/null | tr -s ' ')
at=$(LC_ALL=C /bin/date -u -j -f 'notAfter=%b %d %H:%M:%S %Y %Z' "$end" +%s 2>/dev/null)
[ -n "$at" ] || say 'Cert offline' "$host did not answer with a certificate"

left=$(( at - $(/bin/date +%s) ))
days=$(( left / 86400 ))
on=$(/bin/date -r "$at" '+%d %b %Y')
if [ "$left" -lt 0 ]; then say 'Cert expired' "$host: expired on $on | color=red"; fi
printf 'Cert %sd\n---\n' "$days"
if [ "$days" -lt 14 ]; then printf '%s: expires on %s, in %s days | color=red\n' "$host" "$on" "$days"
else printf '%s: valid until %s, %s days left\n' "$host" "$on" "$days"; fi
exit 0
