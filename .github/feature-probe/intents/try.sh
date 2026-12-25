#!/bin/bash
# Builds the extension, puts it into the published app, and looks whether macOS and Shortcuts take it.
set -x
here=$(cd "$(dirname "$0")" && pwd); work=$(mktemp -d); cd "$work" || exit 1
curl -sSfL --retry 3 -o app.zip "https://github.com/$GITHUB_REPOSITORY/releases/download/v5.0.5/Top-Frame-5.0.5-macOS.zip"
ditto -x -k app.zip published; app="/Applications/Top Frame.app"; ditto published/Barwatch.app "$app"
ext="$app/Contents/Extensions/Actions.appex"; mkdir -p "$ext/Contents/MacOS" "$ext/Contents/Resources"; cp "$here/Info.plist" "$ext/Contents/"
sdk=$(xcrun --show-sdk-path); chain=$(dirname "$(dirname "$(dirname "$(xcrun -f swiftc)")")"); xcodebuild -version
echo '["AppIntent","EntityQuery","AppEntity","TransientEntity","AppEnum","AppShortcutProviding","AppShortcutsProvider","AnyResolverProviding","AppIntentsPackage","DynamicOptionsProvider"]' > protocols.json
swiftc -O -parse-as-library -application-extension -module-name Actions -target arm64-apple-macos14.0 -sdk "$sdk" -emit-module -emit-module-path Actions.swiftmodule \
  -emit-const-values-path Actions.swiftconstvalues -Xfrontend -const-gather-protocols-file -Xfrontend protocols.json -wmo \
  -Xlinker -e -Xlinker _NSExtensionMain -emit-executable -o "$ext/Contents/MacOS/Actions" "$here/Intents.swift"
ls -la; echo "$here/Intents.swift" > sources.txt; echo "$work/Actions.swiftconstvalues" > values.txt
xcrun appintentsmetadataprocessor --help 2>&1 | head -60
xcrun appintentsmetadataprocessor --output "$ext/Contents/Resources" --toolchain-dir "$chain" --module-name Actions --sdk-root "$sdk" \
  --xcode-version "$(xcodebuild -version | awk '/Build version/{print $3}')" --platform-family macOS --deployment-target 14.0 \
  --target-triple arm64-apple-macos14.0 --source-file-list sources.txt --swift-const-vals-list values.txt --binary-file "$ext/Contents/MacOS/Actions" \
  --bundle-identifier io.github.ollama123.barwatch.actions --compile-time-extraction --force
find "$ext"; head -c 1500 "$ext"/Contents/Resources/Metadata.appintents/extract.actionsdata; echo
codesign -f -s - --entitlements "$here/entitlements.plist" "$ext"; codesign -f -s - "$app"; codesign --verify --deep --strict --verbose=2 "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
open "$app"; sleep 12
pluginkit -m -v -i io.github.ollama123.barwatch.actions; pluginkit -m -v -p com.apple.appintents-extension | head
sqlite3 ~/Library/Shortcuts/ToolKit/Tools-active "select id from Tools where id like '%barwatch%' or id like '%Actions%';" 2>&1 | head; ls ~/Library/Shortcuts ~/Library/Shortcuts/ToolKit
log show --last 1m --style compact --predicate 'eventMessage CONTAINS "barwatch.actions"' | tail -25
