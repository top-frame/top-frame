#!/bin/bash
# How does Xcode build such an extension, and does macOS recognise that one?
here=$PWD/.github/shortcuts-probe; work=$(mktemp -d); sw_vers; xcodebuild -version; dev=$(xcode-select -p)
echo "== what Xcode knows about this kind of product"
grep -rl "extensionkit-extension" "$dev/.." --include='*.xcspec' 2>/dev/null | while read -r f; do echo "$f"; grep -n -B3 -A45 'Identifier = "\?com.apple.product-type.extensionkit-extension' "$f"; done | cut -c1-200 | head -150
echo "== names in the framework"; for f in ExtensionFoundation ExtensionKit; do find "$(xcrun --show-sdk-path)/System/Library/Frameworks/$f.framework" -name '*.tbd' | head -1 | xargs grep -o "_[A-Za-z]*Main[A-Za-z]*\|_EXRunning[A-Za-z]*" | sort -u | head -40; done
echo "== Xcode's build"; (cd "$here" && xcodebuild -project Ref.xcodeproj -target Actions -configuration Release SYMROOT="$work/out" OBJROOT="$work/obj" build > "$work/build.txt" 2>&1; echo "ended with $?")
grep -A3 "^Ld " "$work/build.txt" | cut -c1-2500; grep "error:" "$work/build.txt" | head
ref=$(find "$work/out" -name 'Actions.appex' | head -1); echo "$ref"; find "$ref" -type f; plutil -p "$ref/Contents/Info.plist"; codesign -d --entitlements - "$ref" 2>&1 | head -30
otool -l "$ref/Contents/MacOS/Actions" | grep -A3 "LC_MAIN\|LC_LOAD_DYLIB" | grep "name\|entryoff"; nm "$ref/Contents/MacOS/Actions" 2>/dev/null | grep -i "main" | head
go() { echo "== $1"; from=$(date +%s); "$2" & p=$!; ( sleep 6; kill $p 2>/dev/null ) 2>/dev/null & wait $p; echo "  ended with $?"; sleep 5; python3 "$here/crash.py" "$from"; }
go "Xcode's, started directly" "$ref/Contents/MacOS/Actions"
sdk=$(xcrun --sdk macosx --show-sdk-path)
for entry in _NSExtensionMain _EXExtensionMain; do
  cp -R "$ref" "$work/$entry.appex"
  swiftc -O -wmo -parse-as-library -application-extension -module-name Actions -target "$(uname -m)-apple-macos14.0" -sdk "$sdk" -Xlinker -e -Xlinker "$entry" -framework Foundation -framework ExtensionFoundation \
    -o "$work/$entry.appex/Contents/MacOS/Actions" src-tauri/actions/Actions.swift 2>&1 | grep "error\|ndefined" | head -5
  codesign -f -s - --entitlements src-tauri/actions/Actions.entitlements "$work/$entry.appex"; go "mine with $entry" "$work/$entry.appex/Contents/MacOS/Actions"
done
