#!/usr/bin/env bash
# Fails on an app bundle that installed copies can no longer update themselves from.
#
# Three values keep their pre-rename spelling on purpose: 2.5.x updaters look for `Barwatch.app`
# inside the update ZIP, refuse a bundle whose CFBundleIdentifier differs from their own, and
# launch-at-login items and CLI symlinks point at Contents/MacOS/barwatch. 2.6.0 renamed all three
# and every installed copy silently stopped updating, so scripts/make-dmg.sh runs this before it
# packages anything and the release workflow runs it on the unzipped artifact.
# Usage: scripts/check-frozen-identity.sh <app bundle> [expected version]
set -euo pipefail

app="${1:?usage: check-frozen-identity.sh <app bundle> [expected version]}"
want_version="${2:-}"
plist="$app/Contents/Info.plist"
bundle_id=io.github.ollama123.barwatch
executable=barwatch
bad=0

plist_value() { /usr/bin/plutil -extract "$1" raw -o - "$plist" 2>/dev/null || true; }

check() { # <label> <actual> <expected>
  if [ "$2" = "$3" ]; then
    printf '  %-28s %s\n' "$1" "$2"
  else
    printf '  %-28s %s — must be %s\n' "$1" "${2:-<missing>}" "$3" >&2
    bad=1
  fi
}

[ -f "$plist" ] || { echo "not an app bundle: $app" >&2; exit 1; }

echo "Frozen identity of $app"
check CFBundleIdentifier "$(plist_value CFBundleIdentifier)" "$bundle_id"
check CFBundleExecutable "$(plist_value CFBundleExecutable)" "$executable"
if [ -n "$want_version" ]; then
  check CFBundleShortVersionString "$(plist_value CFBundleShortVersionString)" "$want_version"
fi
if [ -x "$app/Contents/MacOS/$executable" ]; then
  printf '  %-28s %s\n' "Contents/MacOS/$executable" ok
else
  echo "  Contents/MacOS/$executable    missing or not executable" >&2
  bad=1
fi
if /usr/bin/codesign --verify --deep --strict "$app" 2>/dev/null; then
  printf '  %-28s %s\n' "code signature" ok
else
  echo "  code signature               failed" >&2
  bad=1
fi

if [ "$bad" != 0 ]; then
  echo "This build would strand every installed copy; the header of scripts/check-frozen-identity.sh explains why." >&2
  exit 1
fi
echo "  intact"
