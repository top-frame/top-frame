#!/bin/sh
# macOS application firewall state. Read-only query, no root, no network.
#
# `socketfilterfw` can read the global, stealth and block-all state without administrator rights
# (setting them does need root, which a plugin never has). Every field has its own honest row.
set -u

fw=/usr/libexec/ApplicationFirewall/socketfilterfw
if [ ! -x "$fw" ]; then
  printf 'Firewall n/a\n'
  printf -- '---\n'
  printf 'socketfilterfw is not available on this Mac\n'
  exit 0
fi

glob=$("$fw" --getglobalstate 2>/dev/null || true)
stealth=$("$fw" --getstealthmode 2>/dev/null || true)
block=$("$fw" --getblockall 2>/dev/null || true)

case "$glob" in
  *"State = 1"*|*"State = 2"*) state=on ;;
  *"State = 0"*) state=off ;;
  *) state='' ;;
esac
# The wording changed over the years: "Stealth mode enabled" became "Firewall stealth mode is on".
case "$stealth" in *" mode is on"*|*enabled*) st=on ;; *" mode is off"*|*disabled*) st=off ;; *) st='' ;; esac
case "$block" in *disabled*|*DISABLED*) bl=off ;; *enabled*|*ENABLED*|*"block all"*) bl=on ;; *) bl='' ;; esac
case "$glob" in *"State = 2"*) bl=on ;; esac   # on, and blocking everything that is not essential

if [ "$state" = on ]; then
  printf 'Firewall on\n'
elif [ "$state" = off ]; then
  printf 'Firewall off\n'
else
  printf 'Firewall n/a\n'
fi
printf -- '---\n'
if [ "$state" = on ]; then printf 'Firewall: on\n'; elif [ "$state" = off ]; then printf 'Firewall: off | color=red\nTurn it on in System Settings › Network › Firewall\n'; else printf 'Firewall: not reported\n'; fi
if [ "$st" = on ]; then printf 'Stealth mode: on\n'; elif [ "$st" = off ]; then printf 'Stealth mode: off\n'; else printf 'Stealth mode: not reported\n'; fi
if [ "$bl" = on ]; then printf 'Block all incoming: on\n'; elif [ "$bl" = off ]; then printf 'Block all incoming: off\n'; else printf 'Block all incoming: not reported\n'; fi
exit 0
