#!/bin/sh
# Top Frame Detect (https://github.com/top-frame/topframe-detect): is it installed, and where to get it.
# The plugin sandbox only allows folder metadata outside its own files: no process list (pgrep and
# ps need services it blocks), no clipboard and no reading other apps' files. So this checks the app
# folder and links out; scanning stays inside Detect itself.
# $HOME is the plugin's cache inside the sandbox, so the real home is the part before /Library/.
home="${TOPFRAME_CACHE:-$HOME}"
home="${home%%/Library/*}"
where=''
for d in "/Applications/Top Frame Detect.app" "$home/Applications/Top Frame Detect.app"; do
  [ -d "$d" ] && where="$d" && break
done
if [ -n "$where" ]; then
  printf 'Detect\n---\n'
  printf 'Top Frame Detect is installed\n'
  printf 'Open it from Applications to scan the clipboard and watched folders, offline\n'
else
  printf 'Get Detect\n---\n'
  printf 'Top Frame Detect is not installed\n'
  printf 'A free, offline detector for AI-written text and AI images\n'
fi
printf 'Latest release | href=https://github.com/top-frame/topframe-detect/releases/latest\n'
printf 'How it works | href=https://github.com/top-frame/topframe-detect#readme\n'
exit 0
