#!/bin/sh
# Count outdated Homebrew formulae, with a 6-hour cache because `brew outdated` is slow.
# No network permission: HOMEBREW_NO_AUTO_UPDATE stops brew from trying to fetch anything.
set -u

ttl=21600
cache="${TOPFRAME_CACHE:-${HOME:-.}}/brew-outdated.txt"
now=$(/bin/date +%s)
count=""
age=""

# shortcut: the app's sandbox allows writing $TOPFRAME_CACHE but not reading it back (its read
# allowlist covers the plugin folder, not the cache). Where the read fails we re-measure instead of
# showing a stale number; the manifest refresh is 6h, the same cadence as the TTL.
if [ -f "$cache" ]; then
  at=$(cut -d' ' -f1 "$cache" 2>/dev/null)
  n=$(cut -d' ' -f2 "$cache" 2>/dev/null)
  case "${at:-x}${n:-x}" in
    *[!0-9]*) : ;;                    # absent, corrupted or half-written: re-measure
    *) if [ "$((now - at))" -lt "$ttl" ]; then
         count=$n
         age=$(( (now - at) / 3600 ))
       fi ;;
  esac
fi

why=""
if [ -z "$count" ]; then
  brew=$(command -v brew 2>/dev/null) || brew=""
  if [ -z "$brew" ]; then
    why="Homebrew is not installed"
  else
    out=$(HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 "$brew" outdated --quiet 2>/dev/null)
    rc=$?
    if [ "$rc" -eq 0 ]; then
      count=$(printf '%s\n' "$out" | grep -c .)
      printf '%s %s\n' "$now" "$count" > "$cache"
    else
      # A second, cheap run with stderr only, so the reason never mixes with a count.
      why=$(HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 "$brew" outdated --quiet 2>&1 >/dev/null | grep -m1 .)
      why=$(printf '%s' "$why" | cut -c1-140)
      [ -n "$why" ] || why="brew outdated exited $rc"
    fi
  fi
fi

if [ -n "$count" ]; then
  if [ "$count" = "0" ]; then
    printf 'Brew ok\n'
  else
    printf 'Brew %s\n' "$count"
  fi
  printf -- '---\n'
  printf 'Outdated formulae: %s\n' "$count"
  if [ -n "$age" ]; then
    printf 'Cached %sh ago (re-measured every 6h)\n' "$age"
  fi
else
  printf 'Brew ?\n'
  printf -- '---\n'
  printf 'Could not count outdated formulae\n'
  printf '%s\n' "$why"
fi
exit 0
