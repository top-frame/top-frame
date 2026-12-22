#!/bin/sh
# Top Frame Detect (https://github.com/top-frame/topframe-detect): is it installed, and where to get it.
# The sandbox cannot run or read other apps, so this only looks whether the app folder exists;
# scanning stays inside Detect itself.
home=${TOPFRAME_CACHE:-$HOME}
home=${home%%/Library/*}   # $HOME is the plugin's cache; the real home is the part before /Library/
if [ -d '/Applications/Top Frame Detect.app' ] || [ -d "$home/Applications/Top Frame Detect.app" ]; then
  printf 'Detect\n---\n'
  printf 'Installed. Open it from Applications to check text and images, offline\n'
else
  printf 'Get Detect\n---\n'
  printf 'Not installed. A free, offline detector for AI-written text and AI images\n'
fi
printf 'Latest release | href=https://github.com/top-frame/topframe-detect/releases/latest\n'
printf 'How it works | href=https://github.com/top-frame/topframe-detect#readme\n'
exit 0
