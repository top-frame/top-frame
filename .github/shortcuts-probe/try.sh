#!/bin/bash
# Puts the actions into the published app, then adds one in the Shortcuts app and runs it.
set -x
work=$(mktemp -d); pics=$PWD/pictures; mkdir -p "$pics"
curl -sSfL --retry 3 -o "$work/app.zip" "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k "$work/app.zip" "$work"; app="/Applications/Top Frame.app"; ditto "$work/Barwatch.app" "$app"; codesign -dv --verbose=2 "$app" 2>&1 | grep -i "flags\|runtime"
scripts/make-actions.sh "$app" || exit 1
codesign -dv --verbose=2 "$app" 2>&1 | grep -i "flags\|runtime"; lipo -archs "$app/Contents/Extensions/Actions.appex/Contents/MacOS/Actions"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
open "$app"; sleep 6; "$app/Contents/MacOS/barwatch" status | head -c 200
osascript -e 'tell application "Top Frame" to quit' 2>/dev/null; pgrep -lf barwatch
shot() { screencapture -x "$pics/$1.png"; }
key() { osascript -e "tell application \"System Events\" to $1"; sleep "${2:-1}"; }
open -a Shortcuts; sleep 14; shot 1-open; key 'key code 53'; key 'key code 53'
open "shortcuts://create-shortcut"; sleep 6; shot 2-new
db=$(ls ~/Library/Shortcuts/ToolKit/*.sqlite | head -1); sqlite3 "$db" "select id from Tools where id like '%barwatch%'"
key 'keystroke "f" using {command down}' 1; key 'keystroke "Get Menu Bar Layout"' 4; shot 3-search
key 'key code 125'; key 'key code 36' 3; shot 4-added; key 'keystroke "r" using {command down}' 6; shot 5-ran
osascript -e 'tell application "System Events" to tell process "Shortcuts" to get entire contents of window 1' 2>&1 | tr ',' '\n' | grep -i "static text\|button" | head -80 | cut -c1-200
log show --last 2m --style compact --predicate 'eventMessage CONTAINS "barwatch.actions" OR process == "Actions" OR (sender == "Sandbox" AND eventMessage CONTAINS "Actions")' | tail -60 | cut -c1-330
