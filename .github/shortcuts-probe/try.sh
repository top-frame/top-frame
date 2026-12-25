#!/bin/bash
# Which actions does the Shortcuts app list: those of Top Frame's extension, those of an app that has them itself?
work=$(mktemp -d); pics=$PWD/pictures; mkdir -p "$pics"; here=$PWD/.github/shortcuts-probe
reg=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
curl -sSfL --retry 3 -o "$work/app.zip" "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k "$work/app.zip" "$work"; app="/Applications/Top Frame.app"; ditto "$work/Barwatch.app" "$app"
scripts/make-actions.sh "$app" || exit 1

mkdir -p "$work/config"; echo '{"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false}' > "$work/config/settings.json"
$reg -f "$app"; open --env TOPFRAME_CONFIG_DIR="$work/config" --env TOPFRAME_NO_WELCOME=1 "$app"; sleep 8; "$app/Contents/MacOS/barwatch" status | head -c 80; echo
db() { sqlite3 "$(ls ~/Library/Shortcuts/ToolKit/*.sqlite | head -1)" "$1"; }
look() { db "select id from Tools where id like '%barwatch%'"; }
open -a Shortcuts
for i in $(seq 12); do sleep 5; [ -n "$(look)" ] && break; done; echo "== after $((i * 5)) s"; look | wc -l
shot() { screencapture -x "$pics/$1.png"; }
key() { osascript -e "tell application \"System Events\" to $1"; sleep "${2:-1}"; }
key 'key code 53'; open "shortcuts://create-shortcut"; sleep 6
key 'keystroke "f" using {command down}' 1; key 'keystroke "Get Menu Bar Layout"' 4; key 'key code 36' 3; shot 1-added
key 'keystroke "r" using {command down}' 8; shot 2-ran; key 'key code 36' 1; key 'keystroke "w" using {command down}' 3
shortcuts list; name=$(shortcuts list | head -1)
ext="$app/Contents/Extensions/Actions.appex"
sign() { # name, entitlements inside the dict
  printf '<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict>%s</dict></plist>' "$2" > "$work/e.plist"
  codesign -f -s - --entitlements "$work/e.plist" "$ext" 2>/dev/null; codesign -f -s - --preserve-metadata=entitlements,flags "$app" 2>/dev/null; $reg -f "$app"; sleep 6; run "$1"
}
run() {
  echo "== $1"; rm -f "$work/out"; date '+%H:%M:%S'
  shortcuts run "$name" --output-path "$work/out" 2>&1 & r=$!; ( sleep 25; kill $r 2>/dev/null ) & wait $r; echo "exit $?"; head -c 200 "$work/out" 2>/dev/null; echo
}
box='<key>com.apple.security.app-sandbox</key><true/>'
run "as released"
sign "sandbox alone" "$box"
sign "sandbox, network" "$box<key>com.apple.security.network.client</key><true/>"
sign "sandbox, files" "$box<key>com.apple.security.network.client</key><true/><key>com.apple.security.temporary-exception.files.absolute-path.read-write</key><array><string>/private/var/folders/</string></array>"
sign "nothing" ""
echo "== crashes"; for f in $(ls -t ~/Library/Logs/DiagnosticReports/Actions* /Library/Logs/DiagnosticReports/Actions* 2>/dev/null | head -2); do echo "$f"; head -c 3500 "$f"; echo; done
echo "== log"; log show --last 5m --style compact --info --predicate '(process == "kernel" OR process == "amfid" OR process == "launchd" OR process == "Actions" OR process == "runningboardd" OR process == "linkd" OR process == "extensionkitservice" OR process == "secinitd" OR process == "containermanagerd") AND (eventMessage CONTAINS "Actions.appex" OR eventMessage CONTAINS "barwatch.actions" OR eventMessage CONTAINS "topframe.sock" OR eventMessage CONTAINS "AMFI" OR process == "Actions")' | grep "^2026" | cut -c1-380 | tail -130
