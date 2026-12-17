#!/bin/sh
# Fetch a JSON URL and print the value at a dot-path. Needs "permissions": {"network": true}.
#
# JSON_API_URL   required, http(s)
# JSON_API_PATH  required, dot-path such as data.metrics.temperature. A segment of digits is an
#                array index, so items.0.name works too. Keys containing a dot are not addressable.
# JSON_API_UNIT  optional, appended to the menu-bar title and the Value row
#
# Parsing uses /usr/bin/jq, which is on the plugin PATH and readable inside the sandbox. python3 is
# NOT usable here: /usr/bin/python3 is an xcrun shim that the sandbox blocks, and node is not on the
# plugin PATH. When jq is missing the script says so instead of guessing.
set -u

url=${JSON_API_URL:-}
path=${JSON_API_PATH:-}
unit=${JSON_API_UNIT:-}

degraded() { # title  hint
  printf '%s\n---\n' "$1"
  printf '%s\n' "$2"
  exit 0
}

[ -n "$url" ] || degraded 'json-api ?' 'set JSON_API_URL (an http or https JSON endpoint) in plugin settings'
case "$url" in
  http://*|https://*) ;;
  *) degraded 'json-api ?' 'JSON_API_URL must start with http:// or https://' ;;
esac
[ -n "$path" ] || degraded 'json-api ?' 'set JSON_API_PATH (for example data.metrics.temperature) in plugin settings'
[ -x /usr/bin/jq ] || degraded 'json-api ?' 'jq is missing, so the JSON reply cannot be read'

resp=$(/usr/bin/curl -q -sS --connect-timeout 3 --max-time 8 -w '\n%{http_code}' "$url" 2>/dev/null) || resp=""
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
body=$(printf '%s' "$resp" | /usr/bin/sed '$d')
case "$code" in ''|*[!0-9]*) code=000 ;; esac

# Never show a query string: it is the one place a URL can carry a key. The request uses the full URL.
disp=${url%%\?*}

if [ "$code" != "200" ]; then
  if [ "$code" = "000" ]; then
    degraded 'json-api ?' "$disp did not answer (offline, DNS blocked, or not reachable)"
  else
    degraded 'json-api ?' "$disp answered HTTP $code (not a JSON 200)"
  fi
fi

# Render the value: scalars as-is, arrays/objects as a short summary, a missing path as a marker.
# Anything that lands in a row is flattened first, so a " | " or a newline inside a string cannot
# break the row grammar.
rendered=$(printf '%s' "$body" | /usr/bin/jq -r --arg p "$path" '
  ($p | split(".") | map(if test("^[0-9]+$") then tonumber else . end)) as $path
  | (try getpath($path) catch null) as $v
  | (if $v == null then "(no value at this path)"
    elif ($v | type) == "boolean" or ($v | type) == "number" then ($v | tostring)
    elif ($v | type) == "string" then $v
    elif ($v | type) == "array" then
      ($v | if length == 0 then "(empty array)"
        elif (length <= 4) and all(.[]; (type == "string" or type == "number" or type == "boolean"))
          then "[" + (map(tostring) | join(", ")) + "]"
        else "[" + (length | tostring) + " items] " + (.[0:3] | map(tostring) | join(", ")) + ", ..." end)
    elif ($v | type) == "object" then
      ($v | "{" + (length | tostring) + " keys} " + (keys_unsorted[0:4] | join(", ")))
    else "(" + ($v | type) + ")" end)
  | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " / ")
' 2>/dev/null) || rendered=""

if [ -z "$rendered" ]; then
  degraded 'json-api ?' "$disp answered, but its body is not JSON this jq can read"
fi

if [ "$rendered" = "(no value at this path)" ]; then
  printf 'json-api ?\n'
  printf -- '---\n'
  printf 'Path: %s\n' "$path"
  printf 'No value at that path in %s\n' "$disp"
  exit 0
fi

printf '%s%s\n' "$rendered" "$unit"
printf -- '---\n'
printf 'Value: %s%s\n' "$rendered" "$unit"
printf 'Path: %s\n' "$path"
printf 'URL: %s\n' "$disp"
exit 0
