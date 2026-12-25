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
cost() { ps -axo pid,state,rss,cputime,comm | grep "[A]ctions.appex" || echo "  no helper"; }
for a in "Show Hidden Icons" "Hide Icons"; do make "$a"; key 'keystroke "w" using {command down}' 3; done; killall Shortcuts; sleep 3
try() { # name, how
  from=$(date +%s); bash -c "$2" > "$work/said" 2>&1 & r=$!; ( sleep 15; pkill -f "shortcuts run" ) 2>/dev/null & k=$!; wait $r 2>/dev/null; code=$?; kill $k 2>/dev/null
  echo "$([ $code = 0 ] && echo PASS || echo FAIL) $1: exit $code after $(($(date +%s) - from)) s, said '$(head -c 300 "$work/said" | tr '\n' ' ')'"; state; cost
}
state; cost
try "show" "shortcuts run 'Show Hidden Icons'"
try "hide" "shortcuts run 'Hide Icons'"
for t in 5 40 90; do sleep $t; echo "$t s later"; cost; done
try "show after a long pause" "shortcuts run 'Show Hidden Icons'"
try "hide after a long pause" "shortcuts run 'Hide Icons'"
pkill -9 -f Actions.appex; sleep 5; echo "as if macOS had taken its memory:"; cost
try "show with a new helper" "shortcuts run 'Show Hidden Icons'"
try "hide with a new helper" "shortcuts run 'Hide Icons'"
"$tf" quit >/dev/null 2>&1 || pkill -x barwatch; sleep 4; pgrep -x barwatch && echo "still open"
echo "Top Frame closed, so this has to say so:"; shortcuts run 'Show Hidden Icons' 2>&1 | head -3
