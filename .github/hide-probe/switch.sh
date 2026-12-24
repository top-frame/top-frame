#!/bin/bash
# macOS's own switch for one app (System Settings > Menu Bar): does it hide exactly that app, at once, and bring it back?
. .github/hide-probe/setup.sh
cd "$W"
clang -framework Cocoa -Wno-deprecated-declarations -o prefs "$TOP/prefs.m" & swiftc -O -o who "$TOP/who.swift" & wait
start_items; look start
echo "== what macOS keeps about menu bar apps"
P="$HOME/Library/Group Containers/group.com.apple.controlcenter/Library/Preferences/group.com.apple.controlcenter.plist"; ls -la "$P"
plutil -p "$P" 2>&1 | cut -c1-300 | head -20
./prefs dump | cut -c1-600; ./prefs raw | head -60
one() { # one ID LETTER : off, and on again
  T0=$(python3 -c 'import time;print(time.time())')
  ./prefs set "$1" 0; look "$2-off-at-once"; sleep 1.2; look "$2-off" "$2-"; ./prefs set "$1" 1; sleep 1.5; look "$2-on-again" "$2+"
}
echo "== a (/Applications)"; one probe.a a
echo "== d (/tmp)"; one probe.d d
echo "== c (~/Applications)"; one probe.c c
echo "== e (a copy of an app that is also in /Applications)"; one probe.e e
echo "== f (no bundle)"; one item f
echo "== g (helper inside an app)"; one probe.g.helper g
echo "== a and d together, then five quick flips"
./prefs set probe.a 0 probe.d 0; sleep 1.5; look a-d-off a- b+ c+ d- e+ f+ g+ h+; ./who | head -20
./prefs set probe.a 1 probe.d 1; sleep 1.5; look a-d-on a+ b+ c+ d+ e+ f+ g+ h+
for i in 1 2 3 4 5; do ./prefs set probe.a 0 > /dev/null; sleep .15; ./prefs set probe.a 1 > /dev/null; sleep .15; done; sleep 1; look quick-flips a+ b+ c+ d+ e+ f+ g+ h+
echo "== a is off and its app starts again; then a new app starts"
./prefs set probe.a 0; sleep 1; pkill -f ProbeA.app; sleep 1; run /Applications/ProbeA.app/Contents/MacOS/probe; sleep 3; look a-relaunched a- b+ c+ d+ e+ f+ g+ h+
run "$W/loose/ProbeZ.app/Contents/MacOS/probe"; sleep 4; look z-started a- b+ c+ d+ e+ f+ g+ h+ z+; ./prefs dump | grep -c isAllowed
echo "== the menu bar process starts again while a is off"
sudo killall MenuBarAgent; sleep 5; look agent-restarted a- b+ c+ d+ e+ f+ g+ h+
./prefs set probe.a 1; sleep 1.5; look all-on a+ b+ c+ d+ e+ f+ g+ h+
echo "== from an app of its own: does macOS ask for permission?"
sudo mkdir -p /Applications/PrefsTool.app/Contents/MacOS; sudo cp prefs /Applications/PrefsTool.app/Contents/MacOS/prefs
sudo tee /Applications/PrefsTool.app/Contents/Info.plist > /dev/null <<'P'
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>probe.prefstool</string><key>CFBundleName</key><string>PrefsTool</string><key>CFBundleExecutable</key><string>prefs</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>
P
sudo chown -R "$(id -un)" /Applications/PrefsTool.app; codesign -s - -f /Applications/PrefsTool.app 2> /dev/null
T=$(date '+%Y-%m-%d %H:%M:%S'); : > own.txt
open -n --env PREFS_OUT="$W/own.txt" /Applications/PrefsTool.app --args set probe.a 0; sleep 4; cat own.txt; look own-app-a-off a-
KEEP_FULL=1 look own-app-screen > /dev/null
open -n --env PREFS_OUT="$W/own.txt" /Applications/PrefsTool.app --args set probe.a 1; sleep 3; look own-app-a-on a+
sudo log show --start "$T" --info --debug --style compact --predicate 'subsystem == "com.apple.TCC" OR process == "cfprefsd"' 2> /dev/null | grep -iE 'prefstool|AppData|controlcenter' | cut -c1-360 | head -30
echo "== the assertion and the switch at the same time: everything allowed by the assertion, a off by its switch"
./prefs set probe.a 0; ./assess "on x 0,1,2,3,4,5,6,7,8 probe.a,probe.b,probe.c,probe.d,probe.e,probe.g.helper,probe.h" "wait 1500" "run ./look 901-both" "off x" "wait 1500" "run ./look 902-assertion-gone"
./prefs set probe.a 1; sleep 1; look end a+ b+ c+ d+ e+ f+ g+ h+
(cd shots && f=$(ls full-*own-app-screen.png 2> /dev/null | head -1) && [ -n "$f" ] && sips -Z 1000 "$f" --out "$W/screen.png" > /dev/null && cd .. && echo BEGINSCREEN && base64 -b 4000 -i "$W/screen.png" && echo ENDSCREEN)
finish
