#!/bin/bash
# Starts the extension's program directly with different permissions and says why macOS ends it.
work=$(mktemp -d); here=$PWD/.github/shortcuts-probe; sw_vers
curl -sSfL --retry 3 -o "$work/app.zip" "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k "$work/app.zip" "$work"; app="/Applications/Top Frame.app"; ditto "$work/Barwatch.app" "$app"
scripts/make-actions.sh "$app" > "$work/make.txt" 2>&1 || { tail -20 "$work/make.txt"; exit 1; }
ext="$app/Contents/Extensions/Actions.appex"
plain="$work/Plain.app"; mkdir -p "$plain/Contents/MacOS"; echo 'import Foundation; print("alive", NSHomeDirectory()); sleep(3)' > "$work/plain.swift"; swiftc -o "$plain/Contents/MacOS/Plain" "$work/plain.swift"
plutil -create xml1 "$plain/Contents/Info.plist"; plutil -insert CFBundleIdentifier -string test.plain.box "$plain/Contents/Info.plist"; plutil -insert CFBundleExecutable -string Plain "$plain/Contents/Info.plist"; plutil -insert CFBundlePackageType -string APPL "$plain/Contents/Info.plist"
box='<key>com.apple.security.app-sandbox</key><true/>'
try() { # name bundle program entitlements [more for codesign]
  printf '<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict>%s</dict></plist>' "$4" > "$work/e.plist"
  echo "== $1"; codesign -f -s - --entitlements "$work/e.plist" "${@:5}" "$2" 2>&1 | grep -v replacing; from=$(date +%s)
  "$2/Contents/MacOS/$3" & p=$!; ( sleep 6; kill $p 2>/dev/null ) 2>/dev/null & wait $p; echo "  ended with $?"; sleep 5; python3 "$here/crash.py" "$from"
  log show --start "$(date -r $((from - 1)) '+%Y-%m-%d %H:%M:%S')" --style compact --info --predicate "(process == \"secinitd\" OR process == \"containermanagerd\" OR process == \"containermanagerd_system\" OR (process == \"kernel\" AND eventMessage CONTAINS \"$3\") OR process == \"$3\")" 2>/dev/null | grep "^2026" | grep -v ReportCrash | cut -c1-430 | head -${LINES_MAX:-22}
}
try "a plain sandboxed program" "$plain" Plain "$box"
try "the same signed again, as after an update" "$plain" Plain "$box<key>com.apple.security.network.client</key><true/>"
try "extension, sandbox alone" "$ext" Actions "$box"
try "extension, the rule for the socket" "$ext" Actions "$box<key>com.apple.security.temporary-exception.sbpl</key><array><string>(allow network-outbound (regex #\"/topframe\\.sock\$\"))</string></array>"
try "extension, a fixed name as its signature's requirement" "$ext" Actions "$box" -r='designated => identifier "io.github.ollama123.barwatch.actions"'
try "extension, no sandbox" "$ext" Actions ""
