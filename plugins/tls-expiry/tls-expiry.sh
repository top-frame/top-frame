#!/bin/sh
# Days until the certificates of up to five servers expire, read from a live connection to each.
# Needs "permissions": {"network": true}. TLS_HOST lists them: a host name, with :port if it is not 443.
# The date is kept in the plugin's cache: it still holds while the server or the network is away.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

# A pasted web address will do: only its host and port are used.
hosts=$(printf '%s' "${TLS_HOST:-github.com}" | tr ', \t\r' '\n\n\n\n' | sed 's#^[A-Za-z]*://##; s#[/?].*##' | awk 'NF && !seen[$0]++ && n++ < 5')
[ -n "$hosts" ] || say 'Cert ?' 'Servers must be host names, for example example.com'
for at in $hosts; do
  host=${at%:*} port=443
  case "$at" in *:*) port=${at##*:} ;; esac
  case "$host" in *[!A-Za-z0-9.-]* | .* | *. | -* | *..* | '') say 'Cert ?' 'Servers must be host names, for example example.com' ;; esac
  case "$port" in ''|*[!0-9]*|??????*) say 'Cert ?' 'The port must be a number, for example example.com:8443' ;; esac
done

cd "${TOPFRAME_CACHE:-$HOME}" || exit 1
check() { # host port file
  # openssl has no timeout of its own, so a perl alarm ends a connection that hangs.
  end=$(/usr/bin/perl -e 'alarm shift; exec @ARGV' 6 \
    /usr/bin/openssl s_client -servername "$1" -connect "$1:$2" </dev/null 2>/dev/null |
    /usr/bin/openssl x509 -noout -enddate 2>/dev/null | tr -s ' ')
  at=$(LC_ALL=C /bin/date -u -j -f 'notAfter=%b %d %H:%M:%S %Y %Z' "$end" +%s 2>/dev/null)
  if [ -n "$at" ]; then printf '%s\n' "$at" > "$3"; : > "$3.now"; fi
}
rm -f cert-*.now
for at in $hosts; do
  port=443
  case "$at" in *:*) port=${at##*:} ;; esac
  check "${at%:*}" "$port" "cert-${at%:*}-$port" &   # all at once, so one that hangs does not hold up the rest
done
wait

now=$(/bin/date +%s)
# "seconds-left name date note", the first to expire on top.
rows=$(for at in $hosts; do
  port=443
  case "$at" in (*:*) port=${at##*:} ;; esac
  file="cert-${at%:*}-$port"
  end=$(cat "$file" 2>/dev/null)
  case "$end" in (''|*[!0-9]*) printf '99999999999 %s none\n' "$at"; continue ;; esac
  seen=''
  [ -e "$file.now" ] || seen=" (no answer now, seen $(/bin/date -r "$file" '+%d %b'))"
  printf '%s %s %s%s\n' "$((end - now))" "$at" "$(/bin/date -r "$end" '+%d %b %Y')" "$seen"
done | sort -n)

printf '%s\n' "$rows" | awk '
  NR == 1 {
    if ($3 == "none") print "Cert offline"; else if ($1 < 0) print "Cert expired"; else print "Cert " int($1 / 86400) "d"
    print "---"
  }
  {
    left = $1; days = int(left / 86400); name = $2; note = ""
    if ($3 == "none") { print name " did not answer with a certificate"; next }
    on = $3 " " $4 " " $5
    if (NF > 5) { note = $0; sub(/^[^(]*/, " ", note) }
    if (left < 0) print name ": expired on " on note " | color=red"
    else if (days < 14) print name ": expires on " on ", in " days (days == 1 ? " day" : " days") note " | color=red"
    else print name ": valid until " on ", " days " days left" note
  }'
exit 0
