# Sourced: builds the tools and the coloured menu bar apps in $W.
# a /Applications, opened          b /Applications, started directly   c ~/Applications, opened
# d /tmp, opened                   e the /tmp copy of an app that is also in /Applications
# f a program without a bundle     g a login-item helper inside an app  h /tmp, started directly
set -u
TOP=$PWD/.github/hide-probe
W=$(mktemp -d /tmp/probe.XXXXXX); export SHOTS=$W/shots; mkdir -p "$SHOTS"
export PROBES="a=ff0000 b=00c800 c=0050ff d=ff00ff e=ff9600 f=00ffff g=ffff00 h=8c00ff y=8c5a00 z=ff96c8"
colour() { tr ' ' '\n' <<<"$PROBES" | sed -n "s/^$1=//p"; }
echo "== machine"; sw_vers; uname -m
pgrep -lf 'MenuBarAgent|ControlCenter|SystemUIServer' | head -5
system_profiler SPDisplaysDataType 2>/dev/null | grep -E 'Resolution|Main Display' | head -4
swiftc -O -o "$W/item" "$TOP/item.swift" & swiftc -O -o "$W/look" "$TOP/look.swift" & swiftc -O -o "$W/sheet" "$TOP/sheet.swift" &
clang -O1 -framework Cocoa -o "$W/assess" "$TOP/assess.m" & wait
ls "$W"

mk() { # mk BUNDLE ID LETTER
  sudo mkdir -p "$1/Contents/MacOS"; sudo cp "$W/item" "$1/Contents/MacOS/probe"
  sudo tee "$1/Contents/Info.plist" > /dev/null <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleName</key><string>$(basename "$1" .app)</string>
<key>CFBundleExecutable</key><string>probe</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>1</string>
<key>LSUIElement</key><true/>
<key>ProbeColour</key><string>$(colour "$3")</string>
</dict></plist>
P
  sudo chown -R "$(id -un)" "$1"; codesign -s - -f "$1" 2>/dev/null
}
run() { "$@" > /dev/null 2>&1 & }
mk /Applications/ProbeA.app probe.a a
mk /Applications/ProbeB.app probe.b b
mkdir -p "$HOME/Applications"; mk "$HOME/Applications/ProbeC.app" probe.c c
mk "$W/loose/ProbeD.app" probe.d d
mk /Applications/ProbeE.app probe.e e; mk "$W/copy/ProbeE.app" probe.e e
mk /Applications/ProbeG.app probe.g.main g; mk /Applications/ProbeG.app/Contents/Library/LoginItems/ProbeGHelper.app probe.g.helper g
codesign -s - -f /Applications/ProbeG.app 2>/dev/null
mk "$W/loose/ProbeH.app" probe.h h
mk /Applications/ProbeY.app probe.y y; mk "$W/loose/ProbeZ.app" probe.z z
start_items() {
  open -n /Applications/ProbeA.app; run /Applications/ProbeB.app/Contents/MacOS/probe
  open -n "$HOME/Applications/ProbeC.app"; open -n "$W/loose/ProbeD.app"
  run "$W/copy/ProbeE.app/Contents/MacOS/probe"
  PROBE_COLOUR=$(colour f) run "$W/item"
  run /Applications/ProbeG.app/Contents/Library/LoginItems/ProbeGHelper.app/Contents/MacOS/probe
  run "$W/loose/ProbeH.app/Contents/MacOS/probe"
  sleep 4
}
N=100
look() { N=$((N + 1)); "$W/look" "$N-$1" "${@:2}"; }
finish() {
  "$W/sheet" "$W/sheet.png"; ls -la "$W/sheet.png"
  echo BEGIN64; base64 -b 4000 -i "$W/sheet.png"; echo END64
}
