#!/bin/bash
# Which actions does the Shortcuts app list: those of Top Frame's extension, those of an app that has them itself?
work=$(mktemp -d); pics=$PWD/pictures; mkdir -p "$pics"; here=$PWD/.github/shortcuts-probe
reg=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
curl -sSfL --retry 3 -o "$work/app.zip" "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k "$work/app.zip" "$work"; app="/Applications/Top Frame.app"; ditto "$work/Barwatch.app" "$app"
scripts/make-actions.sh "$app" || exit 1

control="/Applications/Control Probe.app"; mkdir -p "$control/Contents/MacOS" "$control/Contents/Resources"
sdk=$(xcrun --sdk macosx --show-sdk-path); chain=$(dirname "$(dirname "$(dirname "$(xcrun -f swiftc)")")"); triple="$(uname -m)-apple-macos14.0"
echo '["AppIntent","AppEntity","AppEnum","EntityQuery","AppShortcutsProvider"]' > "$work/protocols.json"
swiftc -O -wmo -parse-as-library -module-name Control -target "$triple" -sdk "$sdk" -emit-const-values-path "$work/c.values" \
  -Xfrontend -const-gather-protocols-file -Xfrontend "$work/protocols.json" -o "$control/Contents/MacOS/Control" "$here/Control.swift"
echo "$here/Control.swift" > "$work/c.sources"; echo "$work/c.values" > "$work/c.list"
xcrun appintentsmetadataprocessor --output "$control/Contents/Resources" --toolchain-dir "$chain" --module-name Control --sdk-root "$sdk" \
  --xcode-version "$(xcodebuild -version | awk '/Build version/{print $3}')" --platform-family macOS --deployment-target 14.0 \
  --target-triple "$triple" --source-file-list "$work/c.sources" --swift-const-vals-list "$work/c.list" --force > /dev/null 2>&1
plutil -create xml1 "$control/Contents/Info.plist"
for kv in CFBundleIdentifier=io.github.topframe.controlprobe CFBundleExecutable=Control CFBundleName="Control Probe" CFBundlePackageType=APPL \
  CFBundleShortVersionString=1.0 CFBundleVersion=1 LSMinimumSystemVersion=14.0; do plutil -insert "${kv%%=*}" -string "${kv#*=}" "$control/Contents/Info.plist"; done
codesign -f -s - "$control"; ls "$control/Contents/Resources"

$reg -f "$app"; $reg -f "$control"; open "$app"; open "$control"; sleep 8
db() { sqlite3 "$(ls ~/Library/Shortcuts/ToolKit/*.sqlite | head -1)" "$1"; }
echo "== installed, not Apple's"; db "select id, teamId, origin from ContainerMetadata where origin != -1 and id not like 'com.apple.%'" | head -20
db "select origin, count(*) from ContainerMetadata group by origin"
look() { db "select id from Tools where id like '%barwatch%' or id like '%controlprobe%'"; }
open -a Shortcuts
for i in $(seq 16); do sleep 5; [ -n "$(look)" ] && break; done; echo "== after $((i * 5)) s"; look
if [ -z "$(look)" ]; then
  killall siriactionsd linkd Shortcuts 2>/dev/null; sleep 3; open "$app"; open -a Shortcuts
  for i in $(seq 16); do sleep 5; [ -n "$(look)" ] && break; done; echo "== after a fresh start and $((i * 5)) s"; look
fi
shot() { screencapture -x "$pics/$1.png"; }
key() { osascript -e "tell application \"System Events\" to $1"; sleep "${2:-1}"; }
key 'key code 53'; open "shortcuts://create-shortcut"; sleep 6
key 'keystroke "f" using {command down}' 1; key 'keystroke "Control Echo"' 4; shot 1-control
key 'keystroke "a" using {command down}' 1; key 'keystroke "Get Menu Bar Layout"' 4; shot 2-search
key 'key code 125'; key 'key code 36' 3; shot 3-added; key 'keystroke "r" using {command down}' 8; shot 4-ran
echo "== log"; log show --last 6m --style compact --info --predicate '(process == "linkd" OR process == "siriactionsd" OR process == "Actions" OR process == "Shortcuts") AND (eventMessage CONTAINS "barwatch" OR eventMessage CONTAINS "controlprobe" OR process == "Actions")' | grep "^2026" | cut -c1-420 | head -70
echo "== linkd"; log show --last 6m --style compact --info --predicate 'process == "linkd" AND messageType >= 16' | grep "^2026" | cut -c1-300 | tail -25
echo "== indexing"; log show --last 6m --style compact --info --predicate 'process == "siriactionsd" AND (eventMessage CONTAINS[c] "index" OR category CONTAINS[c] "index")' | grep "^2026" | cut -c1-260 | tail -40
