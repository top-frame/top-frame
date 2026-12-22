#!/bin/sh
# Top Frame plugin entry point. Replace the body of this file with the real work; keep the exit
# code at 0 and keep the output to the row grammar below.
#
# Output grammar (src-tauri/src/plugins.rs::parse_output, docs/PLUGINS.md):
#   - the FIRST line is the menu-bar title, drawn as-is and clipped at 24 characters
#   - a line that is exactly "---" starts the dropdown
#   - every other line is a row:  Title | key=value | key=value
#     known keys: color font size href bash refresh terminal alternate dropdown trim sfimage
#                 image length ansi, and paramN
#     href must be https:// (or http://), or the one scheme declared in urlScheme
#   - a title containing " | " is split, so never put a bare " | " inside text; use " · "
#   - at most 500 lines are read, at most 250 rows are drawn
#
# Constraints the app enforces (docs/PLUGIN-AUTHORING.md): deny-by-default sandbox, fixed PATH,
# HOME and the only writable directory are $TOPFRAME_CACHE, no network unless the manifest asked,
# no readings unless it asked, whole run killed at timeoutSeconds.
set -u

# Declared in plugin.json's "environment"; unset until the user fills it in Settings › Plugins.
TARGET="${MY_PLUGIN_TARGET:-}"

# Never invent a value. If you cannot read the real one, say so.
value=""
if [ -n "$TARGET" ]; then
  value="not reported"
fi

# Line 1: the menu-bar text.
printf '%s\n' "My Plugin"
printf -- '---\n'

if [ -z "$TARGET" ]; then
  printf '%s\n' "Set MY_PLUGIN_TARGET in Settings › Plugins"
else
  printf '%s\n' "Target: ${value}"
fi
printf 'My Plugin guide | href=https://example.com/my-plugin\n'

exit 0
