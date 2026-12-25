#!/bin/bash
# run.sh PROGRAM FOLDER: hides icons with the real app on a real macOS 27 menu bar and checks on screenshots which ones
# macOS draws. PROGRAM is a built `barwatch`, the pictures of the menu bar go to FOLDER.
#
# Small apps with one coloured icon each stand in for other people's. macOS knows an app outside the Applications folder
# by its path and treats it differently, so there are some of both. Top Frame is driven with its command line.
#
# For a CI Mac: it puts apps into /Applications and takes over the menu bar.
set -u
[ -n "${CI:-}" ] || { echo "This writes to /Applications and takes over the menu bar. Set CI=1 to run it anyway."; exit 1; }
here=$(cd "$(dirname "$0")" && pwd); program=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); mkdir -p "$2"; pictures=$(cd "$2" && pwd)
work=$(mktemp -d /tmp/hide.XXXXXX); cd "$work" || exit 1
export ICONS="a=ff0000 b=00c800 c=0050ff d=ff00ff e=ff9600 f=00ffff g=ffff00 h=8c00ff i=8c5a00 j=ff96c8"
export TOPFRAME_CONFIG_DIR=$work/config TOPFRAME_SOCK=$work/socket TOPFRAME_NO_WELCOME=1 TOPFRAME_ISOLATED=1 TOPFRAME_DEBUG=1
sw_vers
swiftc -O -o icon "$here/icon.swift" & swiftc -O -o look "$here/look.swift" & swiftc -O -parse-as-library -o extra "$here/extra.swift" & wait
[ -x icon ] && [ -x look ] && [ -x extra ] || { echo "FAIL the test programs did not build"; exit 1; }

bundle() { # bundle APP ID PROGRAM [COLOUR] [PROGRAM IT STARTS] [SECONDS LATER]
  mkdir -p "$1/Contents/MacOS"; cp "$3" "$1/Contents/MacOS/"
  cat > "$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string><key>CFBundleName</key><string>$(basename "$1" .app)</string>
<key>CFBundleExecutable</key><string>$(basename "$3")</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string><key>LSUIElement</key><true/><key>IconColour</key><string>${4:-}</string>
<key>Starts</key><string>${5:-}</string><key>Later</key><string>${6:-}</string>
</dict></plist>
P
  codesign -s - -f "$1" 2> /dev/null
}
colour() { tr ' ' '\n' <<< "$ICONS" | sed -n "s/^$1=//p"; }
launch() { "$@" > /dev/null 2>&1 & disown; }
bundle /Applications/IconA.app test.icon.a icon "$(colour a)"
bundle /Applications/IconB.app test.icon.b icon "$(colour b)"
bundle "$HOME/Applications/IconC.app" test.icon.c icon "$(colour c)"
bundle "$work/IconD.app" test.icon.d icon "$(colour d)"
bundle "$work/IconF.app" test.icon.f icon "$(colour f)"
app="/Applications/Top Frame.app"; bundle "$app" io.github.ollama123.barwatch "$program"
for a in /Applications/IconA.app /Applications/IconB.app "$HOME/Applications/IconC.app" "$work/IconD.app"; do launch "$a/Contents/MacOS/icon"; done
ICON_COLOUR=$(colour e) launch "$work/icon"

fails=0 shots=0
result() { echo "$1"; [[ $1 == PASS* ]] || fails=$((fails + 1)); }
soon() { # soon NAME WANTED…: right within a few seconds, in two looks in a row: icons that slide cover each other for a moment
  shots=$((shots + 1))
  for _ in $(seq "${TRIES:-8}"); do
    out=$(./look "$pictures" "$(printf %02d $shots)-$1" "${@:2}") && sleep .2 && out=$(./look "$pictures" "$(printf %02d $shots)-$1" "${@:2}") && break; sleep .5
  done
  result "$out"
}
still() { # still NAME WANTED…: right now, and in every look of the next few seconds
  shots=$((shots + 1))
  for _ in 1 2 3 4 5 6; do out=$(./look "$pictures" "$(printf %02d $shots)-$1" "${@:2}") || break; sleep .3; done
  result "$out"
}
topframe() { "$app/Contents/MacOS/barwatch" "$@" > cli.txt 2>&1 || result "FAIL topframe $*: $(head -c 300 cli.txt)"; }
ask() { # ask COMMAND [JSON]: what the dashboard would get
  python3 - "$TOPFRAME_SOCK" "$1" "${2:-null}" <<'P'
import json, socket, sys
s = socket.socket(socket.AF_UNIX); s.settimeout(20); s.connect(sys.argv[1])
s.sendall((json.dumps({"v": 1, "cmd": sys.argv[2], "args": json.loads(sys.argv[3])}) + "\n").encode())
print(s.makefile().readline().strip())
P
}
change() { # change PYTHON: edits the settings `s` of the running app, as the Settings window does
  python3 - "$TOPFRAME_SOCK" "$1" > change.txt 2>&1 <<'P' || result "FAIL change $1: $(tail -c 300 change.txt)"
import json, socket, sys
def ask(cmd, args=None):
    c = socket.socket(socket.AF_UNIX); c.settimeout(20); c.connect(sys.argv[1])
    c.sendall((json.dumps({"v": 1, "cmd": cmd, "args": args}) + "\n").encode())
    return json.loads(c.makefile().readline())["ok"]
s = ask("settings_get"); exec(sys.argv[2]); ask("settings_set", {"settings": s})
P
}
settings() { # settings SCHEMA HIDE: a fresh settings file
  rm -rf "$TOPFRAME_CONFIG_DIR/settings.json"; mkdir -p "$TOPFRAME_CONFIG_DIR"
  printf '{"schema":%s,"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false,"bar":[%s],"hide":%s}' "$1" "${BAR:-\"cpu\"}" "$2" \
    > "$TOPFRAME_CONFIG_DIR/settings.json"
}
start() {
  "$app/Contents/MacOS/barwatch" >> app.txt 2>&1 & pid=$!; disown
  for _ in $(seq 75); do "$app/Contents/MacOS/barwatch" bar-rects > /dev/null 2>&1 && return; sleep .2; done
  result "FAIL Top Frame did not start"
}
stop() { kill "$pid"; for _ in $(seq 40); do kill -0 "$pid" 2> /dev/null || return; sleep .2; done; result "FAIL Top Frame did not quit"; }
own() { # own NAME: Top Frame's own icons are on the bar. macOS gives one it never placed no height, and one that an
  # allow-list took away keeps its place, so the picture has to show them too.
  "$app/Contents/MacOS/barwatch" bar-rects | python3 -c '
import json, sys
bad = [i["module"] for i in json.load(sys.stdin) if i["parts"] and not (i["rect"] and next(iter(i["rect"]["size"].values()))["height"])]
print("FAIL not on the bar: " + ", ".join(bad) if bad else "PASS own icons")' > own.txt; result "$(cat own.txt)"
  own_places=$("$app/Contents/MacOS/barwatch" bar-rects | python3 -c '
import json, sys
def one(i):
    (unit, at), size = next(iter(i["rect"]["position"].items())), next(iter(i["rect"]["size"].values()))
    return ":".join([i["module"].replace(":", "-"), str(at["x"]), str(size["width"])] + (["px"] if unit == "Physical" else []))
print(" ".join(one(i) for i in json.load(sys.stdin) if i["parts"] and i["rect"]))')
  OWN=$own_places soon "own-$1" own+
}

# macOS notes where a new icon sits after some 20 seconds. Before that, one that comes back lands at the left end.
# It decides about the place, so the order is only shown below, not tested.
sleep 30
soon start a+ b+ c+ d+ e+ time+; order=$(sed -n 's/.*from left: \([a-j]*\).*/\1/p' <<< "$out")
echo "== one icon is picked: it goes, and no other one"
settings 5 '{"enabled":true,"hidden":["test.icon.a"],"auto_rehide_s":3,"click_away":false}'; start
soon one-pick a- b+ c+ d+ e+
still one-pick-stays a- b+ c+ d+ e+
own one-pick
topframe reveal; soon reveal a+ b+ c+ d+ e+
echo "     order before: $order, now:$(sed 's/.*from left://' <<< "$out")"
soon hidden-again a- b+ c+ d+ e+
pkill -f IconA.app; sleep 1; launch /Applications/IconA.app/Contents/MacOS/icon; sleep 1; still starts-hidden a- b+
echo "== a pick after Reveal all, from outside the Applications folder"
topframe reveal-all; soon reveal-all a+ b+ c+ d+ e+
topframe move test.icon.d hidden; soon second-pick a- b+ c+ d- e+
topframe move test.icon.a visible; soon first-visible-again a+ b+ c+ d- e+
echo "== several changes at once"
topframe move test.icon.b hidden; topframe move test.icon.b visible; topframe move test.icon.c hidden; topframe move test.icon.a hidden
soon several a- b+ c- d- e+
still several-stay a- b+ c- d- e+
echo "== Always hidden: only Reveal all brings it back"
topframe move test.icon.d always-hidden; topframe reveal; soon reveal-keeps-always a+ b+ c+ d- e+
topframe reveal-all; soon reveal-all-always a+ b+ c+ d+ e+
topframe hide; soon hide-all-picks a- b+ c- d- e+
echo "== an app that is picked before macOS has ever seen it"
# macOS lists an app once its icon is there, so the icon shows for a moment. (That it exists shows when Top Frame stops.)
topframe move test.icon.f hidden; launch "$work/IconF.app/Contents/MacOS/icon"; sleep 2
TRIES=12 soon picked-before a- b+ c- d- e+ f-; still picked-before-stays a- b+ c- d- e+ f-
echo "== it starts again at once, as after an update of its own: macOS has forgotten its switch by then"
pkill -f IconF.app; launch "$work/IconF.app/Contents/MacOS/icon"; sleep 2
TRIES=12 soon starts-again a- b+ c- d- e+ f-; still starts-again-stays a- b+ c- d- e+ f-
echo "== a folder of apps counts as Always hidden"
change 's["layouts"]["folders"] = [{"name": "Work", "apps": ["test.icon.b"]}]'; soon folder a- b- c- d- e+ f-
change 's["layouts"]["folders"] = []'; soon no-folder a- b+ c- d- e+ f-
echo "== a meeting hides the rest, and gives it back"
topframe mode meeting; soon meeting a- b- c- d- e- f- time+; topframe mode off; soon after-meeting a- b+ c- d- e+ f-; own after-meeting
echo "== Top Frame is stopped: every icon is back, also when nothing can be written any more"
chmod a-w "$TOPFRAME_CONFIG_DIR"; stop; chmod u+w "$TOPFRAME_CONFIG_DIR"; soon stopped a+ b+ c+ d+ e+ f+
echo "== it is killed while icons are hidden: the next start knows about them"
pkill -f IconF.app
settings 5 '{"enabled":true,"hidden":["test.icon.a"],"always_hidden":["test.icon.d"]}'; start; soon before-crash a- b+ c+ d- e+
kill -9 "$pid"; sleep 1; settings 5 '{"enabled":false,"hidden":["test.icon.a"],"always_hidden":["test.icon.d"]}'; start
soon back-after-crash a+ b+ c+ d+ e+; stop
echo "== settings from before 2.1: a Visible list, then one pick"
settings 4 '{"enabled":true,"visible":["test.icon.b"],"hidden":["test.icon.a"],"show_new":false}'; start; soon old-settings a- b+ c+ d+ e+; stop
echo "== every app that is not in Visible"
settings 5 '{"enabled":true,"visible":["test.icon.b"],"show_new":false,"auto_rehide_s":0,"click_away":false}'; start; soon only-visible a- b+ c- d- e-; own only-visible
# The list changes, and what it hides must not show for a moment meanwhile.
for i in 1 2 3; do change 's["hide"]["visible"] = ["test.icon.b", "test.icon.x'$i'"]' & still "no-flash-$i" a- b+ d-; wait $!; done
topframe reveal; soon only-visible-reveal a+ b+ c+ d+ e+; topframe hide; soon only-visible-again a- b+ c- d- e-
stop; soon only-visible-stopped a+ b+ c+ d+ e+
echo "== the clock is hidden: only an allow-list can do that, and Top Frame names what goes with it"
settings 5 '{"enabled":true,"hidden":["test.icon.a"],"system_items":[0,1,3,4,5,6,7,8],"auto_rehide_s":0,"click_away":false}'; start; soon clock a- b+ c- d- e- time-; own clock
gone=$(ask hide_status); case $gone in *'"gone_too":['*IconC*IconD*) echo "PASS names them";; *) result "FAIL gone_too: $gone";; esac
topframe reveal; soon clock-reveal a+ b+ c+ d+ e+ time+
gone=$(ask hide_status); case $gone in *'"gone_too":[]'*) echo "PASS names nothing while all show";; *) result "FAIL gone_too: $gone";; esac
topframe hide; soon clock-again a- b+ c- time-
change 's["hide"]["system_always_hidden"] = [2]'; topframe reveal; soon always-hidden-clock a+ b+ time-; topframe reveal-all; soon clock-reveal-all a+ b+ c+ d+ e+ time+
topframe hide; soon clock-third a- b+ c- time-
change 's["hide"]["system_items"] = list(range(9))'; soon clock-visible-again a- b+ c+ d+ e+ time+; still clock-visible-stays a- b+ c+ d+ e+
change 's["hide"]["enabled"] = False'; soon hiding-off a+ b+ c+ d+ e+; stop
echo "== switches and the allow-list at the same time: a stays hidden or comes back, whatever the list does"
settings 5 '{"enabled":true,"hidden":["test.icon.a"],"always_hidden":["test.icon.c"],"system_items":[0,1,3,4,5,6,7,8],"auto_rehide_s":0,"click_away":false}'; start; soon mixed a- b+ c- time-
topframe reveal; soon mixed-reveal a+ b+ c- d+ e+ time+; still mixed-reveal-stays a+ b+ c- d+ e+ time+; topframe hide; soon mixed-hide a- b+ c- time-
topframe move test.icon.b hidden; soon mixed-pick a- b- c- time-
change 's["hide"]["system_items"] = list(range(9))'; soon mixed-clock-back a- b- c- d+ e+ time+; still mixed-clock-back-stays a- b- c- d+ e+ time+
for i in 1 2 3; do # an icon comes back in the very moment the list goes up
  change 's["hide"]["system_items"] = [0,1,3,4,5,6,7,8]; s["hide"]["hidden"] = []'; soon "swap-$i" a+ b+ c- time-
  change 's["hide"]["system_items"] = list(range(9))'; soon "swap-back-$i" a+ b+ c- d+ e+ time+
  change 's["hide"]["hidden"] = ["test.icon.a", "test.icon.b"]'; soon "swap-again-$i" a- b- c- d+ e+ time+
done
stop; soon mixed-stopped a+ b+ c+ d+ e+ time+
echo "== the first use, from the menu or the shortcut: it switches hiding on"
settings 5 '{"enabled":false,"hidden":["test.icon.a"]}'; start; soon not-yet a+ b+ c+ d+ e+
topframe toggle; soon first-use a- b+ c+ d+ e+; own first-use; topframe toggle; soon toggled a+ b+ c+ d+ e+; topframe quit; soon quit a+ b+ c+ d+ e+
# From here on without d and e: with more icons the menu bar of a small screen is full, and macOS leaves some out.
pkill -f IconD.app; pkill -f "$work/icon"
echo "== an app that ran from another folder before it was moved to Applications: macOS keeps the old path, and its switch does nothing"
only() { settings 5 '{"enabled":true,"hidden":["'"$1"'"],"auto_rehide_s":0,"click_away":false}'; start; }
again() { pkill -f "$(basename "$1")"; sleep 1; [ -z "${2:-}" ] || { mkdir -p "$2"; mv "$1" "$2/"; }; open -n -g "${2:-$(dirname "$1")}/$(basename "$1")"; }
bundle "$work/IconG.app" test.icon.g icon "$(colour g)"; open -n -g "$work/IconG.app"; TRIES=24 soon outside g+; sleep 2
only test.icon.g; soon outside-pick a+ b+ c+ g-
again "$work/IconG.app" "$work/other"; sleep 4; TRIES=12 soon other-folder a+ b+ c+ g-; topframe reveal; soon other-folder-reveal g+; topframe hide; soon other-folder-hide g-
stop; soon outside-stopped g+
again "$work/other/IconG.app" /Applications; TRIES=24 soon moved g+; sleep 2
only test.icon.g; soon moved-pick a+ b+ c+ g-; still moved-pick-stays a+ b+ c+ g-
topframe reveal; soon moved-reveal a+ b+ c+ g+; topframe hide; soon moved-hide a+ b+ c+ g-
again /Applications/IconG.app; sleep 3; still moved-starts-hidden a+ b+ c+ g-
stop; soon moved-stopped a+ b+ c+ g+; pkill -f IconG.app
echo "== one app starts another: macOS files the icon of the second under the switch of the first"
bundle /Applications/IconJ.app test.icon.j icon "$(colour j)"; bundle /Applications/IconH.app test.icon.h icon "$(colour h)" /Applications/IconJ.app/Contents/MacOS/icon
open -n -g /Applications/IconH.app; TRIES=24 soon both h+ j+; sleep 2
only test.icon.j; soon second-only a+ b+ c+ h+ j-; still second-only-stays a+ b+ c+ h+ j-
# Only an allow-list can hide the first alone, and that would take c along. So h stays, and Settings says why.
topframe move test.icon.j visible; topframe move test.icon.h hidden; soon first-stays a+ b+ c+ h+ j+; still first-stays-on a+ b+ c+ h+ j+
state=$(ask hide_status); case $state in *'"problem":"macOS cannot hide IconH'*) echo "PASS says why";; *) result "FAIL status: $state";; esac
pkill -f IconC.app; TRIES=16 soon first-only a+ b+ h- j+; still first-only-stays a+ b+ h- j+
topframe move test.icon.h visible; soon neither a+ b+ h+ j+; stop; pkill -f 'Icon[HJ].app'
echo "== a hidden app starts another one: macOS puts the new icon behind its switch, and the hidden one must still come back"
bundle /Applications/IconJ2.app test.icon.j2 icon "$(colour j)"; bundle /Applications/IconH2.app test.icon.h2 icon "$(colour h)" /Applications/IconJ2.app/Contents/MacOS/icon 30
open -n -g /Applications/IconH2.app; TRIES=16 soon starter h+ j-; sleep 2
only test.icon.h2; soon starter-hidden a+ b+ h- j-
# Top Frame notices the second app within some seconds, and the first icon must not show for a moment while it reacts.
TRIES=50 soon started a+ b+ h- j+; for i in 1 2 3 4 5; do still "started-stays-$i" a+ b+ h- j+; done
topframe reveal; soon started-reveal a+ b+ h+ j+; still started-reveal-stays a+ b+ h+ j+; topframe hide; soon started-hide a+ b+ h- j+
stop; soon started-stopped a+ b+ h+ j+; pkill -f 'Icon[HJ]2.app'
launch "$HOME/Applications/IconC.app/Contents/MacOS/icon"; TRIES=24 soon c-again c+
echo "== an app that is nothing but its icon lives on"
bundle /Applications/IconI.app test.icon.i extra "$(colour i)"; open -n -g /Applications/IconI.app; TRIES=24 soon swiftui i+; before=$(pgrep -f IconI.app)
only test.icon.i; soon swiftui-pick a+ b+ c+ i-; sleep 3; topframe reveal; soon swiftui-reveal i+; topframe hide; soon swiftui-hide i-; stop; soon swiftui-stopped i+
[ -n "$before" ] && [ "$(pgrep -f IconI.app)" = "$before" ] && echo "PASS it still runs" || result "FAIL it ran as '$before' and runs as '$(pgrep -f IconI.app)' now"
echo "== a Mac that keeps its list of switches to itself, as each one does at first: a pick waits instead of taking c, d and e along"
pkill -f IconI.app; launch "$work/IconD.app/Contents/MacOS/icon"; ICON_COLOUR=$(colour e) launch "$work/icon"; TRIES=24 soon all-again a+ b+ c+ d+ e+
export TOPFRAME_NO_DISK_ACCESS=1
settings 5 '{"enabled":true,"hidden":["test.icon.a"],"auto_rehide_s":3,"click_away":false}'; start
soon asks a+ b+ c+ d+ e+ time+; sleep 2; still asks-stays a+ b+ c+ d+ e+ time+; own asks
state=$(ask hide_status); for want in '"switch_access":false' '"asks":true' IconC IconD '"problem":null'; do
  case $state in *"$want"*) ;; *) result "FAIL no $want in the status: $state";; esac
done
# macOS's own panel for it, open at the right folder. Nobody can click Allow here, so there is only a picture.
ask hide_access > /dev/null; sleep 3; screencapture -x "$pictures/panel.png"; stop; soon asks-stopped a+ b+ c+ d+ e+
echo "== and when no other icon would go: the allow-list hides the pick until macOS allows the switches"
pkill -f IconC.app; pkill -f IconD.app; pkill -f "$work/icon"; sleep 1; start
soon list-pick a- b+ time+; still list-pick-stays a- b+ time+; own list-pick
topframe reveal; soon list-reveal a+ b+; soon list-again a- b+
topframe reveal-all; soon list-reveal-all a+ b+; topframe move test.icon.b hidden; soon list-second-pick a- b- time+
topframe move test.icon.a visible; soon list-first-visible a+ b-; topframe move test.icon.b always-hidden; topframe reveal; soon list-reveal-keeps-always a+ b-
topframe reveal-all; soon list-reveal-all-always a+ b+; topframe hide; soon list-hide a+ b-
topframe mode meeting; soon list-meeting a- b- time+; topframe mode off; soon list-after-meeting a+ b-; own list-after-meeting
pkill -f IconA.app; sleep 1; launch /Applications/IconA.app/Contents/MacOS/icon; soon list-app-starts a+ b-
stop; soon list-stopped a+ b+
settings 5 '{"enabled":false,"hidden":["test.icon.a"]}'; start; soon list-not-yet a+ b+
topframe toggle; soon list-first-use a- b+; own list-first-use; topframe toggle; soon list-toggled a+ b+
topframe hide; soon list-before-crash a- b+; kill -9 "$pid"; soon list-crashed a+ b+
unset TOPFRAME_NO_DISK_ACCESS
echo "== the clock goes, and Top Frame's own icons stay: at the start, while it runs, and the ones that come later"
export BAR='"cpu","mem"'; noclock='"system_items":[0,1,3,4,5,6,7,8]'
for i in 1 2 3; do settings 5 '{"enabled":true,'"$noclock"',"click_away":false}'; start; soon "own-start-$i" a+ b+ time-; own "start-$i"; stop; done
settings 5 '{"enabled":true,"click_away":false}'; start; soon own-shown a+ b+ time+; own shown
change 's["hide"]["system_items"].remove(2)'; soon own-clock-goes a+ b+ time-; own clock-goes; sleep 3; own clock-goes-later
change 's["bar"] = ["cpu", "mem", "timer"]' & still own-new-no-flash a+ b+ time-; wait $!; own new-item
change 's["bar"] = ["mem"]'; soon own-fewer a+ b+ time-; own fewer; stop
echo "== the same with a copy that runs from outside the Applications folder: an allow-list would take its icons, so the clock stays until it is moved"
home="$HOME/Applications/Top Frame.app"; mv "$app" "$home"; app=$home
settings 5 '{"enabled":true,"hidden":["test.icon.a"],'"$noclock"',"auto_rehide_s":0,"click_away":false}'; start
soon away a- b+ time+; own away; sleep 4; still away-stays a- b+ time+; own away-later
state=$(ask hide_status); case $state in *'"misplaced":true'*) echo "PASS says why";; *) result "FAIL status: $state";; esac
for name in TOPFRAME_CONFIG_DIR TOPFRAME_SOCK TOPFRAME_NO_WELCOME TOPFRAME_ISOLATED TOPFRAME_DEBUG; do launchctl setenv "$name" "${!name}"; done
ask move_to_applications > move.txt 2>&1; for _ in $(seq 40); do kill -0 "$pid" 2> /dev/null || break; sleep .2; done
app="/Applications/Top Frame.app"; for _ in $(seq 75); do pid=$(pgrep -f "^$app/Contents/MacOS/barwatch" | head -1); [ -n "$pid" ] && "$app/Contents/MacOS/barwatch" bar-rects > /dev/null 2>&1 && break; sleep .2; done
if [ -n "$pid" ] && [ ! -e "$home" ]; then
  echo "PASS it moved itself"; TRIES=16 soon moved-home a- b+ time-; own moved-home; stop; soon moved-home-stopped a+ b+ time+
else result "FAIL it did not move: $(head -c 300 move.txt)"; fi
for name in TOPFRAME_CONFIG_DIR TOPFRAME_SOCK TOPFRAME_NO_WELCOME TOPFRAME_ISOLATED TOPFRAME_DEBUG; do launchctl unsetenv "$name"; done
[ "$fails" = 0 ] && echo "All right." || { echo "$fails wrong. What Top Frame said:"; grep -v '^chevron\|^cpu\|status items' app.txt | tail -60; }
pkill -f 'Icon[A-J]2*.app'; pkill -f "$work/icon"
exit $((fails > 0))
