#!/usr/bin/env bash
# Builds a DMG, a compatible update ZIP, and SHA256SUMS.txt from the built app.
# Needs: dmgbuild (pip install dmgbuild), swift, jq. No Finder session, so it works on CI.
# Usage: scripts/make-dmg.sh <path/to/app> <output dir> [folder dmg-background.swift already drew into]
set -euo pipefail

app="${1:?usage: make-dmg.sh <app bundle> <output dir>}"
out="${2:?usage: make-dmg.sh <app bundle> <output dir>}"
background="${3:-}"
root="$(cd "$(dirname "$0")/.." && pwd)"
config="$root/src-tauri/tauri.conf.json"
version="$(jq -r .version "$config")"
name="$(jq -r .productName "$config")"
file_name="${name// /-}"
[ -d "$app" ] || { echo "not an app bundle: $app" >&2; exit 1; }
# Refuses to package a build that installed copies cannot update themselves from.
"$root/scripts/check-frozen-identity.sh" "$app" "$version"

mkdir -p "$out"
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT

if [ -z "$background" ]; then
  background="$work"
  swift "$root/scripts/dmg-background.swift" "$background"
fi
# One TIFF with 1x and 2x so the background is sharp on Retina displays.
tiffutil -cathidpicheck "$background/dmg-bg.png" "$background/dmg-bg@2x.png" -out "$work/dmg-bg.tiff"

dmg="$out/$file_name-$version-macOS.dmg"
rm -f "$dmg"
dmgbuild -s "$root/scripts/dmg-settings.py" \
  -D app="$app" -D background="$work/dmg-bg.tiff" -D volicon="$root/src-tauri/icons/icon.icns" \
  "$name" "$dmg"

zip="$out/$file_name-$version-macOS.zip"
rm -f "$zip"
# Existing auto-updaters look for Barwatch.app inside the ZIP.
ditto "$app" "$work/Barwatch.app"
ditto -c -k --keepParent "$work/Barwatch.app" "$zip"
# The entry name is part of the update contract: assert it on the finished artifact.
/usr/bin/unzip -Z1 "$zip" > "$work/zip-entries.txt"
entry="$(head -n 1 "$work/zip-entries.txt")"
tops="$(cut -d/ -f1 "$work/zip-entries.txt" | sort -u)"
if [ "$entry" != "Barwatch.app/" ] || [ "$tops" != "Barwatch.app" ]; then
  echo "the update ZIP must hold Barwatch.app, not $tops" >&2
  exit 1
fi

(cd "$out" && shasum -a 256 "$(basename "$dmg")" "$(basename "$zip")" > SHA256SUMS.txt)
echo "built $dmg"
