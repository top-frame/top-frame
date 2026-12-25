#!/bin/bash
# Runs Top Frame's actions in the real Shortcuts app.
work=$(mktemp -d); pics=$PWD/pictures; mkdir -p "$pics"; sw_vers
reg=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
curl -sSfL --retry 3 -o "$work/app.zip" "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k "$work/app.zip" "$work"; app="/Applications/Top Frame.app"; ditto "$work/Barwatch.app" "$app"
cp src-tauri/target/release/barwatch "$app/Contents/MacOS/barwatch"; plutil -replace CFBundleShortVersionString -string 5.1.0 "$app/Contents/Info.plist"
scripts/make-actions.sh "$app" > "$work/make.txt" 2>&1 || { tail -20 "$work/make.txt"; exit 1; }
codesign -d -r- "$app/Contents/Extensions/Actions.appex" 2>&1 | tail -1
mkdir -p "$work/config"; echo '{"schema":5,"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false,"bar":["cpu","mem"],"hide":{"enabled":true,"system_items":[0,1,2,3,4,5,6,7],"auto_rehide_s":0,"click_away":false}}' > "$work/config/settings.json"
$reg -f "$app"; open --env TOPFRAME_CONFIG_DIR="$work/config" --env TOPFRAME_NO_WELCOME=1 "$app"; sleep 10; tf="$app/Contents/MacOS/barwatch"; "$tf" --version; "$tf" status | head -c 100; echo
look() { sqlite3 "$(ls ~/Library/Shortcuts/ToolKit/*.sqlite | head -1)" "select id from Tools where id like '%barwatch%'"; }
open -a Shortcuts; for i in $(seq 12); do sleep 5; [ -n "$(look)" ] && break; done; echo "actions listed after $((i * 5)) s: $(look | wc -l)"
key() { osascript -e "tell application \"System Events\" to $1"; sleep "${2:-1}"; }
key 'key code 53'
fails=0
run() { # title: makes a shortcut of this one action and runs it
  open "shortcuts://create-shortcut"; sleep 6; key 'keystroke "f" using {command down}' 1; key 'keystroke "a" using {command down}'; key "keystroke \"$1\"" 4; key 'key code 36' 3
  screencapture -x "$pics/${1// /-}.png"; key 'keystroke "w" using {command down}' 3; again "$1"
}
again() {
  rm -f "$work/out"; from=$(date +%s); shortcuts run "$1" --output-path "$work/out" > "$work/said" 2>&1 & r=$!; ( sleep 25; kill $r 2>/dev/null ) 2>/dev/null & wait $r; code=$?
  [ $code = 0 ] || fails=$((fails + 1)); echo "$([ $code = 0 ] && echo PASS || echo FAIL) $1: exit $code after $(($(date +%s) - from)) s, said '$(head -c 200 "$work/said")', gave '$(head -c 300 "$work/out" 2>/dev/null | tr '\n' ' ')'"
}
state() { "$tf" status | python3 -c 'import json,sys; print("  Top Frame says hide =", json.load(sys.stdin)["hide"])'; }
helper() { pgrep -f Actions.appex || echo gone; }
make() { open "shortcuts://create-shortcut"; sleep 6; key 'keystroke "f" using {command down}' 1; key 'keystroke "a" using {command down}'; key "keystroke \"$1\"" 4; key 'key code 36' 3; }
make "Get Menu Bar Layout"; key 'keystroke "r" using {command down}' 8; screencapture -x "$pics/ran-in-the-app.png"; key 'keystroke "w" using {command down}' 3
make "Are Icons Shown"; key 'keystroke "r" using {command down}' 8; screencapture -x "$pics/ran-in-the-app-2.png"; key 'keystroke "w" using {command down}' 3
make "Current Date"; screencapture -x "$pics/date.png"; key 'keystroke "w" using {command down}' 3
make "Show Hidden Icons"; key 'keystroke "w" using {command down}' 3; shortcuts list
try() { # name, how
  rm -f "$work"/out*; from=$(date +%s); bash -c "$2" > "$work/said" 2>&1 & r=$!; ( sleep 8; screencapture -x "$pics/${1// /-}.png"; sleep 7; pkill -f "shortcuts run" ) 2>/dev/null & k=$!; wait $r 2>/dev/null; code=$?; kill $k 2>/dev/null
  echo "$([ $code = 0 ] && echo PASS || echo FAIL) $1: exit $code after $(($(date +%s) - from)) s, said '$(head -c 300 "$work/said" | tr '\n' ' ')', gave '$(cat "$work"/out* 2>/dev/null | head -c 300 | tr '\n' ' ')'"
}
state; try "show" "shortcuts run 'Show Hidden Icons'"; state
date=$(shortcuts list | grep -i date | head -1)
try "apples own to a file" "shortcuts run '$date' --output-path '$work/out.txt'"
try "apples own to a pipe" "shortcuts run '$date' | cat"
try "layout to a pipe" "shortcuts run 'Get Menu Bar Layout' | cat"
try "layout to a text file" "shortcuts run 'Get Menu Bar Layout' --output-path '$work/out.txt'"
try "layout as plain text" "shortcuts run 'Get Menu Bar Layout' --output-path '$work/out.txt' --output-type public.plain-text"
try "layout without output" "shortcuts run 'Get Menu Bar Layout' > /dev/null < /dev/null"
try "are icons shown to a pipe" "shortcuts run 'Are Icons Shown' | cat"
echo "helper right after: $(helper)"; sleep 40; echo "helper 40 s later: $(helper)"
try "again after the helper left" "shortcuts run 'Show Hidden Icons'"; state; killall Shortcuts; sleep 40; echo "helper 40 s later: $(helper)"
try "again without the Shortcuts app" "shortcuts run 'Show Hidden Icons'"
log show --last 6m --style compact --info --predicate '(process == "Actions" OR process == "linkd" OR process CONTAINS "Shortcuts" OR process == "shortcuts" OR process == "siriactionsd") AND (messageType >= 16 OR eventMessage CONTAINS[c] "privacy" OR eventMessage CONTAINS[c] "prompt" OR eventMessage CONTAINS[c] "exfiltration")' | grep "^2026" | cut -c1-330 | tail -60
