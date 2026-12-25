set -u
swiftc -o dark .github/ink-probe/dark.swift || exit 1
curl -sSfL --retry 3 -o app.zip https://github.com/top-frame/top-frame/releases/download/v5.0.4/Top-Frame-5.0.4-macOS.zip
ditto -x -k app.zip old
sw_vers
swiftc -o look scripts/hide-test/look.swift || exit 1; mkdir -p pics
shoot() { ICONS="a=ff0000" ./look pics "$1"; echo "PICTURE $1"; base64 -b 3000 -i "pics/$1.png"; echo "END"; }
for v in old new; do
  bin=old/Barwatch.app/Contents/MacOS/barwatch; [ $v = new ] && bin=src-tauri/target/release/barwatch
  a="$PWD/run-$v/Top Frame.app"; mkdir -p "$PWD/run-$v"; cp -R old/Barwatch.app "$a"; cp "$bin" "$a/Contents/MacOS/barwatch"; codesign -s - -f --deep "$a" 2> /dev/null
  export TOPFRAME_CONFIG_DIR=$PWD/run-$v/config TOPFRAME_SOCK=/tmp/ink-$v TOPFRAME_NO_WELCOME=1 TOPFRAME_ISOLATED=1; mkdir -p "$TOPFRAME_CONFIG_DIR"
  printf '{"schema":5,"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false,"bar_mode":"single","bar":["cpu","mem","ping"],"widgets":{"ping":"status"},"bar_icons":{"mem":"🔥"}}' > "$TOPFRAME_CONFIG_DIR/settings.json"
  ./dark 0; "$a/Contents/MacOS/barwatch" > "$v.log" 2>&1 & pid=$!
  sleep 14; "$a/Contents/MacOS/barwatch" --version; shoot "$v-light"; ./dark 1; sleep 6; defaults read -g AppleInterfaceStyle; shoot "$v-dark"; ./dark 0; sleep 6; shoot "$v-light-again"
  "$a/Contents/MacOS/barwatch" bar-rects; tail -5 "$v.log"; kill $pid; sleep 2
done
