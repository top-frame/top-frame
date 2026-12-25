#!/usr/bin/env bash
# Builds Top Frame's actions for the Shortcuts app and puts them into the app bundle, then signs the bundle again.
# They are an extension that macOS starts only while a shortcut runs one of them, so they cost nothing otherwise.
# Needs Xcode. usage: scripts/make-actions.sh <app bundle>
set -euo pipefail
app="${1:?usage: make-actions.sh <app bundle>}"
source="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/actions"
info="$app/Contents/Info.plist"; version="$(plutil -extract CFBundleShortVersionString raw -o - "$info")"
[ -n "$(plutil -extract CFBundleIdentifier raw -o - "$info")" ]
work="$(mktemp -d)"; trap 'rm -rf "${work:?}"' EXIT
sdk="$(xcrun --sdk macosx --show-sdk-path)"; swiftc="$(xcrun -f swiftc)"; oldest=14.0
extension="$app/Contents/Extensions/Actions.appex"; rm -rf "$extension"; mkdir -p "$extension/Contents/MacOS" "$extension/Contents/Resources"

# The compiler writes down what it finds in the types that follow these protocols; the next tool makes the list of
# actions from it, which macOS reads without starting the extension.
echo '["AppIntent","AppEntity","AppEnum","EntityQuery","DynamicOptionsProvider","AppIntentsPackage","AppShortcutsProvider"]' > "$work/protocols.json"
# macOS ends an extension that does not start in _NSExtensionMain ("Unrecognized extension type"). Xcode sets that, too.
for arch in $(lipo -archs "$app/Contents/MacOS/barwatch"); do
  "$swiftc" -O -wmo -parse-as-library -application-extension -module-name Actions -target "$arch-apple-macos$oldest" -sdk "$sdk" \
    -emit-const-values-path "$work/$arch.swiftconstvalues" -Xfrontend -const-gather-protocols-file -Xfrontend "$work/protocols.json" \
    -framework Foundation -Xlinker -e -Xlinker _NSExtensionMain -emit-executable -o "$work/$arch" "$source/Actions.swift"
  last=$arch
done
lipo -create $(lipo -archs "$app/Contents/MacOS/barwatch" | tr ' ' '\n' | sed "s|^|$work/|" | grep -v '/$') -output "$extension/Contents/MacOS/Actions"
strip -x "$extension/Contents/MacOS/Actions"
echo "$source/Actions.swift" > "$work/sources"; echo "$work/$last.swiftconstvalues" > "$work/values"
xcrun appintentsmetadataprocessor --output "$extension/Contents/Resources" --toolchain-dir "$(dirname "$(dirname "$(dirname "$swiftc")")")" \
  --module-name Actions --sdk-root "$sdk" --xcode-version "$(xcodebuild -version | awk '/Build version/{print $3}')" --platform-family macOS \
  --deployment-target "$oldest" --target-triple "$last-apple-macos$oldest" --source-file-list "$work/sources" \
  --swift-const-vals-list "$work/values" --force
test -s "$extension/Contents/Resources/Metadata.appintents/extract.actionsdata"

cp "$source/Info.plist" "$extension/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$extension/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$extension/Contents/Info.plist"
# macOS starts only sandboxed extensions. The one thing this one may do outside is ask the running app over its socket.
# No comments in that file: the kernel refuses to start a program whose entitlements have one.
# macOS ties the folder of a sandboxed program to its signature. Without a certificate that would be another one in every
# version, so it is told to go by the name.
id="$(plutil -extract CFBundleIdentifier raw -o - "$source/Info.plist")"
codesign --force --sign - --entitlements "$source/Actions.entitlements" -r="designated => identifier \"$id\"" "$extension"
codesign --force --sign - --preserve-metadata=entitlements,flags "$app"
codesign --verify --deep --strict "$app"
echo "Shortcuts actions $version: $(du -sh "$extension" | cut -f1)"
