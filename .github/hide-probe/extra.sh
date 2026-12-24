#!/bin/bash
# After the test: a click on the chevron, the real Settings window, and which folders an allow-list honours.
. .github/hide-probe/setup.sh
cd "$W"; BIN="/Applications/Top Frame.app/Contents/MacOS/barwatch"
swiftc -O -o click "$TOP/click.swift" & clang -framework Cocoa -Wno-deprecated-declarations -o prefs "$TOP/prefs.m" & wait
export TOPFRAME_CONFIG_DIR=$W/config TOPFRAME_SOCK=$W/tf.sock TOPFRAME_NO_WELCOME=1 TOPFRAME_ISOLATED=1 TOPFRAME_DEBUG=1
ask() { python3 - "$TOPFRAME_SOCK" "$1" "${2:-null}" <<'P'
import json, socket, sys
s = socket.socket(socket.AF_UNIX); s.settimeout(20); s.connect(sys.argv[1])
s.sendall((json.dumps({"v": 1, "cmd": sys.argv[2], "args": json.loads(sys.argv[3])}) + "\n").encode())
print(s.makefile().readline().strip())
P
}
run /Applications/ProbeA.app/Contents/MacOS/probe; run /Applications/ProbeB.app/Contents/MacOS/probe; open -n "$W/loose/ProbeD.app"
mkdir -p "$TOPFRAME_CONFIG_DIR"
echo '{"schema":5,"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false,"bar":["cpu"],"hide":{"enabled":true,"hidden":["probe.a"],"always_hidden":["probe.d"],"system_items":[0,1,3,4,5,6,7,8],"auto_rehide_s":0,"click_away":false}}' > "$TOPFRAME_CONFIG_DIR/settings.json"
sed -i '' 's/"system_items":\[[0-9,]*\],//' "$TOPFRAME_CONFIG_DIR/settings.json"
"$BIN" > app.log 2>&1 & TRAY=$!; disown; sleep 6
look click-start a- b+ d-
XY=$("$BIN" bar-rects | python3 -c 'import json,sys; r=[i for i in json.load(sys.stdin) if i["module"]=="chevron"][0]["rect"]; p=next(iter(r["position"].values())); s=next(iter(r["size"].values())); print(p["x"]+s["width"]/2, p["y"]+s["height"]/2)'); echo "     chevron at $XY"
./click $XY; sleep 1.5; look click-reveals a+ b+ d-; ./click $XY; sleep 1.5; look click-hides a- b+ d-
./click $XY; sleep .12; ./click $XY; sleep 1.5; look double-click a+ b+ d+
"$BIN" hide; sleep 1; ask hide_status | cut -c1-600
ask open_settings '{"section":"hide"}' | cut -c1-200; sleep 7; KEEP_FULL=1 look settings a- b+ d-
sips -Z 1024 "shots/full-$N-settings.png" --out settings.png > /dev/null; echo BEGINSCREEN; base64 -b 4000 -i settings.png; echo ENDSCREEN
kill $TRAY; sleep 2; look all-back a+ b+ d+; tail -5 app.log
echo "== which folders an allow-list honours, with room on the bar"
pkill -f Probe; sleep 1
for d in "$HOME/Applications" "/Library/Application Support/Probe" "$HOME/Library/Application Support/Probe" /Users/Shared/Probe "$W/real"; do sudo mkdir -p "$d"; sudo chown "$(id -un)" "$d"; done
mk /Applications/PlaceA.app place.a a; mk "$HOME/Applications/PlaceB.app" place.b b; mk "/Library/Application Support/Probe/PlaceC.app" place.c c; mk "$HOME/Library/Application Support/Probe/PlaceD.app" place.d d
mk /Users/Shared/Probe/PlaceE.app place.e e; mk "$W/real/PlaceF.app" place.f f; sudo ln -sfn "$W/real/PlaceF.app" /Applications/PlaceF.app
for b in /Applications/PlaceA.app "$HOME/Applications/PlaceB.app" "/Library/Application Support/Probe/PlaceC.app" "$HOME/Library/Application Support/Probe/PlaceD.app" /Users/Shared/Probe/PlaceE.app /Applications/PlaceF.app; do run "$b/Contents/MacOS/probe"; done
sleep 5; look folders-start; ./prefs dump | grep -i place | grep isAllowed | cut -c1-420
./assess "on x 0,1,2,3,4,5,6,7,8 place.a,place.b,place.c,place.d,place.e,place.f" "wait 1800" "run ./look 901-folders-all-allowed" "off x" "wait 1000"
finish
# second run: the meeting and folder paths apply the picks again
