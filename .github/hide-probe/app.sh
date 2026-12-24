#!/bin/bash
# app.sh LABEL BUNDLE…: Top Frame itself, driven by its command line, next to the coloured icons.
. .github/hide-probe/setup.sh
cd "$W"
export TOPFRAME_CONFIG_DIR=$W/config TOPFRAME_SOCK=$W/tf.sock TOPFRAME_NO_WELCOME=1 TOPFRAME_ISOLATED=1 TOPFRAME_DEBUG=1
RUN=0
tf() { "$BIN" "$@" > "$W/cli.out" 2>&1 || { echo "     topframe $*: $(head -c 300 "$W/cli.out")"; }; }
begin() { # begin JSON-of-hide
  rm -rf "$TOPFRAME_CONFIG_DIR"; mkdir -p "$TOPFRAME_CONFIG_DIR"; RUN=$((RUN + 1)); LOG=$W/$LABEL-$RUN.log
  printf '{"schema":4,"ping_hosts":["127.0.0.1"],"dns_probe":false,"captive_check":false,"update_check":false,"public_ip":false,"ui_keep_s":0,"bar":["cpu"],"hide":%s}' "$1" > "$TOPFRAME_CONFIG_DIR/settings.json"
  "$BIN" > "$LOG" 2>&1 & TRAY=$!; disown
  for _ in $(seq 60); do "$BIN" bar-rects > /dev/null 2>&1 && break; sleep .2; done
  sleep "${2:-5}"
}
end() { kill "$TRAY" 2> /dev/null; for _ in $(seq 20); do kill -0 "$TRAY" 2> /dev/null || break; sleep .2; done; sleep 1.5; }
start_items
while [ $# -gt 1 ]; do
  LABEL=$1; BIN=$2/Contents/MacOS/barwatch; shift 2
  echo; echo "=================== $LABEL: $("$BIN" --version) in ${BIN%/Contents*}"
  echo "== only a is picked, other apps stay"
  begin '{"enabled":true,"hidden":["probe.a"],"show_new":true,"auto_rehide_s":3,"click_away":false}'
  look "$LABEL-pick-a" a- b+ c+ d+ e+ f+ g+ h+
  grep -E 'menu bar|hide' "$LOG" | head -5; "$BIN" bar-rects | head -c 300; echo
  tf reveal; sleep 1.5; look "$LABEL-reveal" a+ b+ c+ d+ e+ f+ g+ h+
  sleep 4; look "$LABEL-hidden-again" a- b+ c+ d+ e+ f+ g+ h+
  echo "== an app that was in the app folder starts (y), and one from elsewhere (z)"
  run /Applications/ProbeY.app/Contents/MacOS/probe; run "$W/loose/ProbeZ.app/Contents/MacOS/probe"
  sleep 9; look "$LABEL-new-apps" a- b+ y+ z+
  pkill -f ProbeY.app; pkill -f ProbeZ.app; sleep 5
  echo "== reveal everything, then pick b"
  tf reveal-all; sleep 1.5; look "$LABEL-reveal-all" a+ b+ g+
  tf move probe.b hidden; sleep 3; look "$LABEL-pick-b" a- b- g+
  echo "== b visible again"
  tf move probe.b visible; sleep .3; look "$LABEL-b-back-0.3s"; sleep 3; look "$LABEL-b-back" a- b+ g+
  echo "== two changes at once: g out and back, b picked right after"
  tf move probe.g.helper hidden; sleep 2; look "$LABEL-g-out" a- b+ g-
  tf move probe.g.helper visible; tf move probe.b hidden; sleep 4; look "$LABEL-g-back-b-out" a- b- g+
  end; look "$LABEL-quit" a+ b+ g+
  echo "== settings from before 2.1: a Visible list, then one pick"
  begin '{"enabled":true,"visible":["probe.b"],"hidden":["probe.a"],"show_new":false,"click_away":false}'
  look "$LABEL-old-settings" a- b+ g+; cat "$TOPFRAME_CONFIG_DIR/settings.json" | head -c 200; echo
  end
  echo "== hiding on, nothing picked, then one pick"
  begin '{"enabled":true,"show_new":true,"click_away":false}'
  look "$LABEL-nothing-picked" a+ b+ g+
  tf move probe.a hidden; sleep 3; look "$LABEL-first-pick" a- b+ g+
  end
done
finish
