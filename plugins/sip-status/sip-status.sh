#!/bin/sh
# System Integrity Protection and Gatekeeper state. Read-only, no root, no network.
#
# `csrutil status` and `spctl --status` both read without administrator rights. A Mac with a custom
# SIP configuration is reported as such rather than flattened into on/off.
set -u

sip=$(/usr/bin/csrutil status 2>/dev/null || true)
gk=$(/usr/sbin/spctl --status 2>/dev/null || true)

case "$sip" in
  *"status: enabled"*) sip_state=on ;;
  *"status: disabled"*) sip_state=off ;;
  *"status: unknown"*) sip_state=custom ;;
  *) sip_state='' ;;
esac
case "$gk" in *enabled*) gk_state=on ;; *disabled*) gk_state=off ;; *) gk_state='' ;; esac

if [ "$sip_state" = on ]; then
  printf 'SIP on\n'
elif [ "$sip_state" = off ]; then
  printf 'SIP off\n'
elif [ "$sip_state" = custom ]; then
  printf 'SIP custom\n'
else
  printf 'SIP n/a\n'
fi
printf -- '---\n'
if [ "$sip_state" = on ]; then
  printf 'System Integrity Protection: on\n'
elif [ "$sip_state" = off ]; then
  printf 'System Integrity Protection: off | color=red\nTo turn it on, run csrutil enable in macOS Recovery\n'
elif [ "$sip_state" = custom ]; then
  printf 'System Integrity Protection: custom configuration\n'
else
  printf 'System Integrity Protection: not reported\n'
fi
if [ "$gk_state" = on ]; then
  printf 'Gatekeeper: on\n'
elif [ "$gk_state" = off ]; then
  printf 'Gatekeeper: off | color=red\n'
else
  printf 'Gatekeeper: not reported\n'
fi
exit 0
