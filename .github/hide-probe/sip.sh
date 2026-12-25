#!/bin/bash
# Is this Mac protected like a normal one, and what may an app without any right do with macOS's list of menu bar apps?
sw_vers; csrutil status; uname -m
TOP=$PWD/.github/hide-probe; W=$(mktemp -d /private/tmp/sip.XXXXXX); cd "$W" || exit 1
clang -framework Cocoa -Wno-deprecated-declarations -o rights "$TOP/rights.m" || exit 1
A=/Applications/Rights.app; mkdir -p $A/Contents/MacOS; cp rights $A/Contents/MacOS/
cat > $A/Contents/Info.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>r.rights</string><key>CFBundleName</key><string>Rights</string><key>CFBundleExecutable</key><string>rights</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleVersion</key><string>1</string><key>LSUIElement</key><true/></dict></plist>
P
codesign -s - -f $A 2> /dev/null; ls -la ~/Library/Group\ Containers/group.com.apple.controlcenter/Library/Preferences/ 2>&1 | tail -2
T=$(date '+%Y-%m-%d %H:%M:%S')
for what in messages safari file folder prefs; do : > "$what.txt"; open -n --stdout "$PWD/$what.txt" --stderr "$PWD/$what.txt" $A --args $what; sleep 5; echo "  $what -> $(tr '\n' ' ' < "$what.txt")$(pgrep -f $A/Contents > /dev/null && echo ' STILL WAITING')"; pkill -9 -f $A/Contents; done
sudo log show --start "$T" --info --debug --style compact --predicate 'process == "cfprefsd" OR process == "tccd" OR process == "sandboxd"' 2> /dev/null | grep -iE 'rights|controlcenter|AppData' | cut -c1-420 | head -24
exit 0
