#!/bin/bash
# Where must an app run from for macOS 27 to honour its place on the allow-list, and what does macOS say about it?
. .github/hide-probe/setup.sh
cd "$W"
swiftc -O -o who "$TOP/who.swift" & clang -framework Cocoa -o dump "$TOP/dump.m" & wait
echo "== the private framework"; ./dump 2>&1 | head -150
AGENT=$(find /System/Library/CoreServices /System/Library/PrivateFrameworks -maxdepth 6 -name MenuBarAgent -type f 2> /dev/null | head -1); echo "== agent: $AGENT"
codesign -d --entitlements - "$AGENT" 2> /dev/null | tr -d '\0' | grep -aoE 'com\.apple[A-Za-z0-9.-]+' | sort -u | head -40
strings -a "$AGENT" | grep -iE 'restrict|allow|assess|applications|untrusted|launchservices|bundle ?id' | sort -u | cut -c1-220 | head -120
L=("$HOME/Applications" "/Library/Application Support/Probe" /Users/Shared/Probe /Applications/Suite "$W/real" "$W/copy2")
for d in "${L[@]}"; do sudo mkdir -p "$d"; sudo chown "$(id -un)" "$d"; done
echo "== a /Applications, b /Applications/Utilities, c /Applications/Suite, d ~/Applications, e /Library/Application Support,"
echo "   f /Users/Shared, g a link in /Applications to an app elsewhere, h /Applications with a newer copy elsewhere, y helper inside an app in /Applications, z /tmp"
mk /Applications/PlaceA.app place.a a; mk /Applications/Utilities/PlaceB.app place.b b; mk /Applications/Suite/PlaceC.app place.c c
mk "$HOME/Applications/PlaceD.app" place.d d; mk "/Library/Application Support/Probe/PlaceE.app" place.e e; mk /Users/Shared/Probe/PlaceF.app place.f f
mk "$W/real/PlaceG.app" place.g g; sudo ln -sfn "$W/real/PlaceG.app" /Applications/PlaceG.app
mk /Applications/PlaceH.app place.h h; mk "$W/copy2/PlaceH.app" place.h h
plutil -replace CFBundleVersion -string 9 "$W/copy2/PlaceH.app/Contents/Info.plist"; plutil -replace CFBundleShortVersionString -string 9 "$W/copy2/PlaceH.app/Contents/Info.plist"; codesign -s - -f "$W/copy2/PlaceH.app" 2> /dev/null
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$W/copy2/PlaceH.app"
mk /Applications/PlaceY.app place.y.main y; mk /Applications/PlaceY.app/Contents/Helpers/Inner.app place.y y; codesign -s - -f /Applications/PlaceY.app 2> /dev/null
mk "$W/loose/PlaceZ.app" place.z z
for b in /Applications/PlaceA.app /Applications/Utilities/PlaceB.app /Applications/Suite/PlaceC.app "$HOME/Applications/PlaceD.app" "/Library/Application Support/Probe/PlaceE.app" \
  /Users/Shared/Probe/PlaceF.app /Applications/PlaceG.app /Applications/PlaceH.app /Applications/PlaceY.app/Contents/Helpers/Inner.app "$W/loose/PlaceZ.app"; do run "$b/Contents/MacOS/probe"; done
sleep 4; look place-start
IDS=place.a,place.b,place.c,place.d,place.e,place.f,place.g,place.h,place.y,place.z
./who ${IDS//,/ }
SYS=0,1,2,3,4,5,6,7,8
T=$(date '+%Y-%m-%d %H:%M:%S')
./assess "on x $SYS $IDS" "wait 2500" "run ./look 301-place-all-allowed" "run ./who" "off x" "wait 1500" "run ./look 302-place-released"
echo "== what macOS logged"
sudo log show --start "$T" --info --debug --style compact --predicate 'process == "MenuBarAgent"' 2> /dev/null | cut -c1-420 | grep -v '^Timestamp' > agent.log; wc -l agent.log
grep -iE 'restrict|allow|assess|place\.|hidden|visib' agent.log | head -120
echo "== the same with the loose app moved into /Applications"
pkill -f PlaceZ.app; pkill -f PlaceD.app; sleep 1; sudo mv "$W/loose/PlaceZ.app" /Applications/PlaceZ.app; run /Applications/PlaceZ.app/Contents/MacOS/probe; sleep 3
./assess "on x $SYS $IDS" "wait 2000" "run ./look 311-z-moved" "off x" "wait 1000"
echo "== other ways to name d (~/Applications) and f (/Users/Shared) on the list"
run "$HOME/Applications/PlaceD.app/Contents/MacOS/probe"; sleep 3
./assess "on x $SYS $IDS,$HOME/Applications/PlaceD.app,file://$HOME/Applications/PlaceD.app/,PlaceD,probe,/Users/Shared/Probe/PlaceF.app,/Users/Shared/Probe/PlaceF.app/Contents/MacOS/probe" "wait 2000" "run ./look 321-paths-too" "off x" "wait 1000"
finish
