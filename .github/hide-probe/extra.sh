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
./click $XY 2; sleep 1.5; look double-click a+ b+ d+
"$BIN" hide; sleep 1; ask hide_status | cut -c1-600
ask open_settings '{"section":"hide"}' | cut -c1-200; sleep 25; KEEP_FULL=1 look settings a- b+ d-
sips -Z 1024 "shots/full-$N-settings.png" --out settings.png > /dev/null; echo BEGINSCREEN; base64 -b 4000 -i settings.png; echo ENDSCREEN
kill $TRAY; sleep 2; look all-back a+ b+ d+; tail -5 app.log
echo "== do icons come back where they were? after 45 s on the bar, each off and on, twice"
pkill -f Probe; sleep 1; for l in A B; do run "/Applications/Probe$l.app/Contents/MacOS/probe"; done; open -n "$HOME/Applications/ProbeC.app"; open -n "$W/loose/ProbeD.app"; run "$W/item"; run /Applications/ProbeG.app/Contents/Library/LoginItems/ProbeGHelper.app/Contents/MacOS/probe
sleep 45; look order-start
for round in 1 2; do for p in "probe.a a" "probe.b b" "probe.c c" "probe.d d" "probe.g.helper g"; do set -- $p
  ./prefs set $1 0 > /dev/null; sleep .8; ./prefs set $1 1 > /dev/null; sleep 1; look "order-$round-$2-was-away"; done; done
echo "== what watching costs: CPU time in 25 s, hiding off and with one pick"
for hide in '{"enabled":false,"hidden":["probe.a"]}' '{"enabled":true,"hidden":["probe.a"],"auto_rehide_s":0}'; do
  echo "{\"schema\":5,\"ping_hosts\":[\"127.0.0.1\"],\"dns_probe\":false,\"captive_check\":false,\"update_check\":false,\"bar\":[\"cpu\"],\"hide\":$hide}" > "$TOPFRAME_CONFIG_DIR/settings.json"
  "$BIN" > app2.log 2>&1 & P=$!; disown; sleep 12; a=$(ps -o cputime= -p $P); sleep 25; b=$(ps -o cputime= -p $P); echo "     $hide: $a -> $b"; kill $P; sleep 2
done
finish
# second run: the meeting and folder paths apply the picks again
