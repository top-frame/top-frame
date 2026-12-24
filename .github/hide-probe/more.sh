#!/bin/bash
# The questions the per-app switch leaves open.
. .github/hide-probe/setup.sh
cd "$W"
clang -framework Cocoa -Wno-deprecated-declarations -o prefs "$TOP/prefs.m" & swiftc -O -parse-as-library -o extra "$TOP/extra.swift" & wait
SYS=0,1,2,3,4,5,6,7,8
echo "== 1. what the app is told: a is AppKit, z is SwiftUI with a setting of its own"
mk /Applications/ProbeX.app probe.x z; cp extra /Applications/ProbeX.app/Contents/MacOS/probe; codesign -s - -f /Applications/ProbeX.app 2> /dev/null
PROBE_LOG=$W/a.log run /Applications/ProbeA.app/Contents/MacOS/probe; run /Applications/ProbeB.app/Contents/MacOS/probe; run /Applications/ProbeX.app/Contents/MacOS/probe
for i in $(seq 40); do sleep .25; ./prefs dump | grep -q probe.x && break; done; echo "     listed after about $((i * 250)) ms"
sleep 2; look told-start a+ b+ z+
state() { echo "     $1: a.log=$(tr '\n' ';' < a.log) | a defaults: $(defaults read probe.a 2> /dev/null | tr -d '\n ') | x defaults: $(defaults read probe.x 2> /dev/null | tr -d '\n ')"; }
state start
./prefs set probe.a 0 probe.x 0 > /dev/null; sleep 2; look told-switched-off a- b+ z-; state "switched off"
./prefs set probe.a 1 probe.x 1 > /dev/null; sleep 2; look told-switched-on a+ b+ z+; state "switched on"
./assess "on x $SYS probe.b" "wait 2000" "run ./look 151-told-assertion a- b+ z-" "off x" "wait 2000" "run ./look 152-told-assertion-gone a+ b+ z+"; state "after the assertion"
echo "== off while x starts again, then on"
./prefs set probe.x 0 > /dev/null; sleep 1; pkill -f ProbeX.app; sleep 1; run /Applications/ProbeX.app/Contents/MacOS/probe; sleep 3; look told-x-restarted z-; ./prefs set probe.x 1 > /dev/null; sleep 2; look told-x-on z+; state "x restarted while off"
echo "== 2. an assertion that allows a, while a is switched off and on"
./assess "on x $SYS probe.a,probe.b,probe.x" "wait 1200" "run ./prefs set probe.a 0" "wait 1500" "run ./look 161-off-under-assertion a- b+" "run ./prefs set probe.a 1" "wait 1500" "run ./look 162-on-under-assertion a+ b+" "off x" "wait 1200"
echo "== 3. which number is which system item"
for k in Sound Bluetooth WiFi Battery Display KeyboardBrightness ScreenMirroring FocusModes NowPlaying; do defaults -currentHost write com.apple.controlcenter $k -int 18; done
defaults -currentHost read com.apple.controlcenter 2> /dev/null | head -40; killall ControlCenter 2> /dev/null; sleep 5; look sys-everything
for i in 0 1 2 3 4 5 6 7 8 9 10 11 12; do ./assess "on x $i probe.b" "wait 900" "run ./look 17$(printf %02d $i)-only-system-$i" "off x" "wait 500"; done
echo "== 4. where an app must run from"
pkill -f Probe; sleep 1
for d in "$HOME/Applications" "/Library/Application Support/Probe" /Users/Shared/Probe /Applications/Suite/Deep "$W/real"; do sudo mkdir -p "$d"; sudo chown "$(id -un)" "$d"; done
mk /Applications/PlaceA.app place.a a; mk /Applications/Utilities/PlaceB.app place.b b; mk /Applications/Suite/PlaceC.app place.c c; mk "$HOME/Applications/PlaceD.app" place.d d
mk "/Library/Application Support/Probe/PlaceE.app" place.e e; mk /Users/Shared/Probe/PlaceF.app place.f f; mk "$W/real/PlaceG.app" place.g g; sudo ln -sfn "$W/real/PlaceG.app" /Applications/PlaceG.app
mk /Applications/Suite/Deep/PlaceH.app place.h h; mk /Applications/PlaceY.app place.y.main y; mk "/Applications/PlaceY.app/Contents/Resources/Inner Helper.app" place.y y; codesign -s - -f /Applications/PlaceY.app 2> /dev/null
for b in /Applications/PlaceA.app /Applications/Utilities/PlaceB.app /Applications/Suite/PlaceC.app "$HOME/Applications/PlaceD.app" "/Library/Application Support/Probe/PlaceE.app" \
  /Users/Shared/Probe/PlaceF.app /Applications/PlaceG.app /Applications/Suite/Deep/PlaceH.app "/Applications/PlaceY.app/Contents/Resources/Inner Helper.app"; do run "$b/Contents/MacOS/probe"; done
sleep 5; look place-start; ./prefs dump | grep 'place' | grep isAllowed | cut -c1-420
./assess "on x $SYS place.a,place.b,place.c,place.d,place.e,place.f,place.g,place.h,place.y" "wait 1800" "run ./look 181-place-all-allowed" "off x" "wait 1000"
finish
