#!/bin/sh
# macOS version, build and Darwin kernel version. Read-only, no root, no network.
#
# sw_vers reports the marketing version and build; sysctl kern.osrelease is the Darwin kernel the
# app is running on. Both are static until an update, so the refresh is hourly.
set -u

name=$(/usr/bin/sw_vers -productName 2>/dev/null || true)
ver=$(/usr/bin/sw_vers -productVersion 2>/dev/null || true)
build=$(/usr/bin/sw_vers -buildVersion 2>/dev/null || true)
kern=$(/usr/sbin/sysctl -n kern.osrelease 2>/dev/null || true)

if [ -n "$ver" ]; then
  printf 'macOS %s\n' "$ver"
else
  printf 'macOS ?\n'
fi
printf -- '---\n'
if [ -n "$ver" ]; then
  printf 'macOS: %s %s\n' "${name:-macOS}" "$ver"
else
  printf 'macOS: not reported\n'
fi
if [ -n "$build" ]; then printf 'Build: %s\n' "$build"; else printf 'Build: not reported\n'; fi
if [ -n "$kern" ]; then printf 'Kernel: Darwin %s\n' "$kern"; else printf 'Kernel: not reported\n'; fi
exit 0
