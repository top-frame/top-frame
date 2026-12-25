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
state; run "Get Menu Bar Layout"; run "Show Hidden Icons"; sleep 2; state; screencapture -x "$pics/shown.png"; run "Hide Icons"; sleep 2; state; screencapture -x "$pics/hidden.png"; run "Are Icons Shown"
shortcuts list; echo "cost of the helper:"; ps axo pid,rss,cputime,comm | grep "[A]ctions.appex"; footprint $(pgrep -f Actions.appex) | grep Footprint; killall Shortcuts; for t in 20 40 60 80; do sleep 20; echo "$t s after Shortcuts quit: $(pgrep -f Actions.appex || echo gone)"; done
again "Get Menu Bar Layout"; sleep 30; echo "30 s after a run without the Shortcuts app: $(pgrep -f Actions.appex || echo gone)"
ls ~/Library/Logs/DiagnosticReports | grep Actions
log show --last 3m --style compact --info --predicate 'eventMessage CONTAINS "topframe.sock" OR (process == "Actions" AND messageType >= 16)' | grep "^2026" | grep -v ReportCrash | cut -c1-300 | tail -20
echo "$fails wrong"; exit $((fails > 0))
# Second try.
