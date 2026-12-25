#!/bin/bash
work=$(mktemp -d); app="$work/Test.app"; mkdir -p "$app/Contents/MacOS"; plutil -create xml1 "$app/Contents/Info.plist"
for pair in CFBundleIdentifier=test.topframe.actions CFBundleExecutable=Test CFBundlePackageType=APPL; do plutil -insert "${pair%%=*}" -string "${pair#*=}" "$app/Contents/Info.plist"; done
swiftc -o "$app/Contents/MacOS/Test" .github/conn-probe/main.swift
t=$(getconf DARWIN_USER_TEMP_DIR); echo "outside: $t"
python3 -c '
import socket,sys,os
s=socket.socket(socket.AF_UNIX); s.bind(sys.argv[1]); s.listen(50)
while True: s.accept()' "${t}topframe.sock" & sleep 1
try() {
  printf '<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/>%s</dict></plist>' "$2" > "$work/e.plist"
  echo "== $1"; codesign -f -s - --entitlements "$work/e.plist" "$app" 2>/dev/null; "$app/Contents/MacOS/Test" "${t}topframe.sock" "/private${t}topframe.sock"
}
sb='<key>com.apple.security.temporary-exception.sbpl</key><array><string>'
cp src-tauri/actions/Actions.entitlements "$work/real.plist"; echo "== the real one"; codesign -f -s - --entitlements "$work/real.plist" "$app"; "$app/Contents/MacOS/Test" "${t}topframe.sock" "/private${t}topframe.sock"
try "sandbox alone" ""
try "regex, no hash" "$sb(allow network-outbound (regex \"/topframe[.]sock\$\"))</string></array>"
try "remote unix-socket path-regex" "$sb(allow network-outbound (remote unix-socket (path-regex #\"/topframe[.]sock\$\")))</string></array>"
try "everything over the network" "$sb(allow network*)</string></array>"
try "network and files" "$sb(allow network*)</string><string>(allow file* (regex #\"/topframe[.]sock\$\"))</string></array>"
try "network client" "<key>com.apple.security.network.client</key><true/>"
try "network client and the rule for files" "<key>com.apple.security.network.client</key><true/>$sb(allow file* (regex #\"/topframe[.]sock\$\"))</string></array>"
try "files by path" "<key>com.apple.security.temporary-exception.files.absolute-path.read-write</key><array><string>/private/var/folders/</string></array>"
try "files by path, network client" "<key>com.apple.security.network.client</key><true/><key>com.apple.security.temporary-exception.files.absolute-path.read-write</key><array><string>/private/var/folders/</string></array>"
sleep 2; log show --last 2m --style compact --predicate 'process == "kernel" AND eventMessage CONTAINS "Sandbox: Test"' | grep "^2026" | cut -c1-260 | sort -u -k6 | tail -20
kill %1
