#!/bin/bash
# Installs (or updates) the latest app release on this Mac:
#   curl -fsSL https://raw.githubusercontent.com/top-frame/top-frame/main/scripts/install.sh | bash
# Downloads the release zip, checks it against the release's SHA256SUMS.txt, replaces
# /Applications/Top Frame.app, clears the download quarantine (the build is ad-hoc signed, not
# notarized) and opens it. TOPFRAME_DEST=<folder> installs elsewhere; TOPFRAME_NO_OPEN=1 skips
# opening it. (The BARWATCH_* names from before the rename still work.)
set -euo pipefail
# The bundle id, the executable and the ZIP's Barwatch.app keep the pre-rename name on purpose:
# installed copies match on them to update themselves.
bundle_id=io.github.ollama123.barwatch
dest_env=${TOPFRAME_DEST:-${BARWATCH_DEST:-}}
# Update the copy that is already installed (also in ~/Applications), so the login item and
# permissions keep pointing at it.
dest=${dest_env:-/Applications}
if [ -z "$dest_env" ] && [ ! -d "/Applications/Top Frame.app" ] && [ ! -d /Applications/Barwatch.app ] &&
  { [ -d "$HOME/Applications/Top Frame.app" ] || [ -d "$HOME/Applications/Barwatch.app" ]; }; then
  dest="$HOME/Applications"
fi
# The project lives in the top-frame org now; the old OLLAMA123 paths still redirect here.
latest() { curl -fsSL -H "Accept: application/vnd.github+json" "https://api.github.com/repos/top-frame/top-frame/releases/latest"; }
api=$(latest)
asset() { printf '%s\n' "$api" | grep -o "\"browser_download_url\": *\"[^\"]*$1\"" | head -n 1 | sed 's/.*"\(https[^"]*\)"$/\1/'; }
zip_url=$(asset 'macOS.zip' || true); sums_url=$(asset 'SHA256SUMS.txt' || true)
[ -n "$zip_url" ] || { echo "topframe: no release zip found" >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"; [ -z "${staged:-}" ] || rm -rf "$staged"' EXIT
name=${zip_url##*/}
echo "Downloading $name"
curl -fL --progress-bar "$zip_url" -o "$tmp/$name"
[ -n "$sums_url" ] || { echo "topframe: release has no SHA256SUMS.txt, nothing installed" >&2; exit 1; }
curl -fsSL "$sums_url" -o "$tmp/SHA256SUMS.txt"
(cd "$tmp" && grep " $name\$" SHA256SUMS.txt | shasum -a 256 -c -) || { echo "topframe: checksum mismatch, nothing installed" >&2; exit 1; }
ditto -x -k "$tmp/$name" "$tmp/app"
source_app="$tmp/app/Barwatch.app"
plist_value() { /usr/bin/plutil -extract "$2" raw -o - "$1/Contents/Info.plist" 2>/dev/null; }
is_our_app() { [ "$(plist_value "$1" CFBundleIdentifier)" = "$bundle_id" ]; }
is_our_app "$source_app" || { echo "topframe: unexpected app bundle" >&2; exit 1; }
app_name=$(plist_value "$source_app" CFBundleName)
case "$app_name" in
  "Top Frame"|Barwatch) ;;
  *) echo "topframe: unexpected app name" >&2; exit 1 ;;
esac
target="$dest/$app_name.app"
legacy="$dest/Barwatch.app"
if { [ -e "$target" ] || [ -L "$target" ]; } && ! is_our_app "$target"; then
  echo "topframe: refusing to replace an unrelated app at $target" >&2
  exit 1
fi

mkdir -p "$dest"
staged=$(mktemp -d "$dest/.topframe-install.XXXXXXXX")
ditto "$source_app" "$staged/new.app"
xattr -dr com.apple.quarantine "$staged/new.app" 2>/dev/null || true
# A running copy (wherever it lives) would keep the old version alive and block the new one.
osascript -e "quit app id \"$bundle_id\"" >/dev/null 2>&1 || true
pkill -x barwatch >/dev/null 2>&1 || true
# It puts the hidden icons back before it ends. Opened before that, the new copy would only find the old one running.
for _ in {1..32}; do
  pgrep -x barwatch >/dev/null 2>&1 || break
  sleep 0.25
done
# Check the downloaded build actually runs before the installed copy is touched: a replacement
# that cannot start must never destroy the working installation (Astra F4).
if ! "$staged/new.app/Contents/MacOS/barwatch" --version >/dev/null 2>&1; then
  echo "topframe: the downloaded app does not start; nothing was changed" >&2
  exit 1
fi
if [ -e "$target" ] || [ -L "$target" ]; then
  mv "$target" "$staged/previous.app"
fi
if ! mv "$staged/new.app" "$target"; then
  if { [ -e "$staged/previous.app" ] || [ -L "$staged/previous.app" ]; } && ! mv "$staged/previous.app" "$target"; then
    echo "topframe: previous app preserved at $staged/previous.app" >&2
    staged=
  fi
  exit 1
fi
# Confirm the installed copy runs; if it does not, put the previous one back and fail.
if ! _installed_out=$("$target/Contents/MacOS/barwatch" --version 2>/dev/null); then
  if [ -e "$staged/previous.app" ] || [ -L "$staged/previous.app" ]; then
    rm -rf "$target"
    mv "$staged/previous.app" "$target"
    echo "topframe: the installed app did not start; restored the previous version" >&2
  fi
  exit 1
fi
if [ "$target" != "$legacy" ] && is_our_app "$legacy"; then
  login_agent="${HOME:-}/Library/LaunchAgents/Barwatch.plist"
  if [ "$dest" = /Applications ] && [ -f "$login_agent" ] && [ ! -L "$login_agent" ] &&
    [ "$(/usr/bin/plutil -extract ProgramArguments.0 raw -o - "$login_agent" 2>/dev/null)" = "$legacy/Contents/MacOS/barwatch" ] &&
    ! /usr/bin/plutil -replace ProgramArguments.0 -string "$target/Contents/MacOS/barwatch" "$login_agent"; then
    echo "topframe: kept the old app because its launch-at-login path could not be updated" >&2
  else
    rm -rf "$legacy"
  fi
fi
installed_version=${_installed_out#topframe }
echo "Installed $app_name ${installed_version#barwatch } in $dest"
[ "${TOPFRAME_NO_OPEN:-${BARWATCH_NO_OPEN:-0}}" = 1 ] || open "$target"
