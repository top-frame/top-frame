#!/bin/bash
# Puts the actions into the published app, waits until the Shortcuts app lists them, then adds one and runs it.
work=$(mktemp -d); pics=$PWD/pictures; mkdir -p "$pics"
curl -sSfL --retry 3 -o "$work/app.zip" "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k "$work/app.zip" "$work"; app="/Applications/Top Frame.app"; mv "$work/Barwatch.app" "$work/Top Frame.app"
scripts/make-actions.sh "$work/Top Frame.app" || exit 1
ditto "$work/Top Frame.app" "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
mkdir -p "$work/config"; echo '{"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false}' > "$work/config/settings.json"
TOPFRAME_CONFIG_DIR=$work/config TOPFRAME_NO_WELCOME=1 "$app/Contents/MacOS/barwatch" > /dev/null 2>&1 & disown
sleep 4; "$app/Contents/MacOS/barwatch" status | head -c 120; echo
db() { sqlite3 "$(ls ~/Library/Shortcuts/ToolKit/*.sqlite | head -1)" "$1"; }
echo "== schema"; db ".schema Tools" | head -30; db ".schema ContainerMetadata" | head; db ".schema LinkState" | head; db ".schema LaunchServicesState"
echo "== containers"; db "select * from ContainerMetadata" | cut -c1-160 | head -60; db "select count(*) from Tools"
open -a Shortcuts
for i in $(seq 18); do sleep 5; n=$(db "select count(*) from Tools where id like '%barwatch%'"); [ "$n" != 0 ] && break; done; echo "== after $((i * 5)) s: $n tools"
db "select id from Tools where id like '%barwatch%'"; db "select * from ContainerMetadata where id like '%barwatch%'" 2>&1 | head -5; ls -la ~/Library/Shortcuts/ToolKit
shot() { screencapture -x "$pics/$1.png"; }
key() { osascript -e "tell application \"System Events\" to $1"; sleep "${2:-1}"; }
key 'key code 53'; open "shortcuts://create-shortcut"; sleep 6
key 'keystroke "f" using {command down}' 1; key 'keystroke "Get Menu Bar Layout"' 5; shot 3-search
key 'key code 125'; key 'key code 36' 3; shot 4-added; key 'keystroke "r" using {command down}' 8; shot 5-ran
echo "== log"; log show --last 4m --style compact --info --predicate 'eventMessage CONTAINS "barwatch" OR eventMessage CONTAINS "Top Frame" OR process == "Actions" OR (sender == "Sandbox" AND eventMessage CONTAINS "Actions")' | grep -v "AppKit\|runningboard\|launchservicesd\|tccd" | cut -c1-360 | tail -90
echo "== indexing"; log show --last 4m --style compact --info --predicate '(process == "siriactionsd" OR process == "Shortcuts" OR process == "linkd") AND (eventMessage CONTAINS[c] "index" OR eventMessage CONTAINS[c] "toolkit" OR eventMessage CONTAINS[c] "metadata")' | cut -c1-300 | tail -50
