#!/usr/bin/env bash
# Whether the actions for the Shortcuts app reach Top Frame: the same code and the same sandbox in a small program, because
# macOS starts the real one only from a shortcut. Needs Xcode, and no Top Frame running.
set -euo pipefail
source="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/actions"; work="$(mktemp -d)"; server=
trap 'kill $server 2>/dev/null || true; rm -rf "${work:?}"' EXIT
app="$work/Test.app"; mkdir -p "$app/Contents/MacOS"; plutil -create xml1 "$app/Contents/Info.plist"
for pair in CFBundleIdentifier=test.topframe.actions CFBundleExecutable=Test CFBundlePackageType=APPL; do
  plutil -insert "${pair%%=*}" -string "${pair#*=}" "$app/Contents/Info.plist"
done
echo 'do { print(try topframe("status", "x")) } catch { print("\(error)") }' > "$work/main.swift"
swiftc -o "$app/Contents/MacOS/Test" "$source/Connection.swift" "$work/main.swift"
codesign --force --sign - --entitlements "$source/Actions.entitlements" "$app"
ask() { "$app/Contents/MacOS/Test" > "$work/said" 2>&1 || true; cat "$work/said"; }
ask; grep -q "Open Top Frame first" "$work/said"
python3 - "$(getconf DARWIN_USER_TEMP_DIR)topframe.sock" <<'P' &
import json, os, socket, sys
s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1]); s.listen()
try:
    c, _ = s.accept(); r = json.loads(c.makefile().readline()); c.sendall((json.dumps({"ok": f"got {r['cmd']} {r['args']['action']} {r['args']['arg']}"}) + "\n").encode())
finally:
    os.remove(sys.argv[1])
P
server=$!; for _ in $(seq 50); do [ -S "$(getconf DARWIN_USER_TEMP_DIR)topframe.sock" ] && break; sleep .1; done
ask; grep -qx "got cli status x" "$work/said"
