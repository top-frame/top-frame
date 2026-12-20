#!/bin/sh
# Days until the certificate for $TLS_HOST expires, read from the live handshake.
# Needs "permissions": {"network": true}. Never invents a date: if the handshake fails, the row
# says so. Warns under 14 days.
#
# The certificate is piped straight from s_client into x509: a plugin may write $TOPFRAME_CACHE but
# the sandbox does not let it read the cache back, so a temp file would always fail here.
set -u

host=${TLS_HOST:-github.com}
case "$host" in
  ""|*[!A-Za-z0-9.-]*|.*|*.|-*|*-|*..*)
    printf 'TLS ?\n'
    printf -- '---\n'
    printf 'Host "%s" is not a plain hostname\n' "$host"
    exit 0
    ;;
esac

# openssl has no connect timeout, and kill is denied inside the sandbox, so a perl alarm bounds the
# handshake. Without perl this falls back to the plain pipeline and relies on the plugin timeout.
handshake() {
  if [ -x /usr/bin/perl ]; then
    printf '' | /usr/bin/perl -e 'alarm shift; exec @ARGV' 6 \
      /usr/bin/openssl s_client -servername "$1" -connect "$1:443" 2>/dev/null
  else
    printf '' | /usr/bin/openssl s_client -servername "$1" -connect "$1:443" 2>/dev/null
  fi
}

end=$({ handshake "$host" | /usr/bin/openssl x509 -noout -enddate 2>/dev/null; } 2>/dev/null) || end=""
val=${end#notAfter=}
if [ -z "$val" ]; then
  printf 'TLS ?\n'
  printf -- '---\n'
  printf 'Host: %s:443\n' "$host"
  printf 'Could not read the certificate (host unreachable, or TLS blocked)\n'
  exit 0
fi
val=$(printf '%s' "$val" | tr -s ' ')

epoch=$(/bin/date -u -j -f '%b %d %H:%M:%S %Y %Z' "$val" +%s 2>/dev/null) || epoch=""
if [ -z "$epoch" ]; then
  printf 'TLS ?\n'
  printf -- '---\n'
  printf 'Host: %s:443\n' "$host"
  printf 'Certificate says "%s", which this Mac cannot parse\n' "$val"
  exit 0
fi

now=$(/bin/date +%s)
seconds=$(( epoch - now ))
days=$(( seconds / 86400 ))
# Compare the timestamp itself: integer division truncates toward zero, so a certificate that
# expired an hour ago used to read as "0 days" instead of expired (Astra F32).
if [ "$seconds" -lt 0 ]; then
  printf 'TLS expired\n'
  printf -- '---\n'
  printf 'Host: %s:443\n' "$host"
  printf 'Certificate expired on %s | color=red\n' "$val"
elif [ "$days" -lt 14 ]; then
  printf 'TLS %sd\n' "$days"
  printf -- '---\n'
  printf 'Host: %s:443\n' "$host"
  printf 'Expires: %s (in %s days) | color=red\n' "$val" "$days"
else
  printf 'TLS %sd\n' "$days"
  printf -- '---\n'
  printf 'Host: %s:443\n' "$host"
  printf 'Expires: %s (in %s days)\n' "$val" "$days"
fi
exit 0
