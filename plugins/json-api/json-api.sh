#!/bin/sh
# Fetch a JSON URL and print the value at a dot-path. Needs "permissions": {"network": true}.
#
# JSON_API_URL   required, http(s)
# JSON_API_PATH  required, dot-path such as data.metrics.temperature. A segment of digits is an
#                array index, so items.0.name works too, as does jq's .items[0].name. Keys containing
#                a dot are not addressable.
# JSON_API_UNIT  optional, appended to the menu-bar title and the Value row
# JSON_API_TOKEN optional, sent as "Authorization: Bearer <token>", or a whole header: "X-API-Key: abc"
#
# Parsing uses jq. python3 is not usable in a plugin: /usr/bin/python3 is a shim the sandbox blocks.
set -u

url=${JSON_API_URL:-}
path=${JSON_API_PATH:-}
unit=${JSON_API_UNIT:-}
token=${JSON_API_TOKEN:-}

degraded() { # title  hint
  printf '%s\n---\n' "$1"
  printf '%s\n' "$2"
  exit 0
}

[ -n "$url" ] || degraded 'Set up JSON value' 'Enter a web address, and where the value is, in Settings › Plugins'
case "$url" in
  http://*|https://*) ;;
  *) degraded 'JSON ?' 'The web address must start with http:// or https://' ;;
esac
[ -n "$path" ] || degraded 'Set up JSON value' 'Enter where the value is in Settings › Plugins, for example data.temperature'
command -v jq >/dev/null 2>&1 || degraded 'JSON ?' 'jq is missing. On macOS 14 and older run: brew install jq'

# Keep user-controlled metadata from becoming plugin options or extra rows.
flat() { VALUE="$1" jq -r -n 'env.VALUE | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " / ")' 2>/dev/null || printf '(unprintable value)'; }

# The address and the token go to curl on standard input, quoted for its config parser, and to jq in the
# environment: arguments show up in the process list. A redirect is not followed, so neither goes elsewhere.
resp=$(URL="$url" TOKEN="$token" jq -r -n '
  def quoted: gsub("[\\r\\n]+"; " ") | @json;
  "url = " + (env.URL | quoted),
  (env.TOKEN | gsub("^\\s+|\\s+$"; "") | if . == "" then empty else "header = " + (if test("^[A-Za-z0-9-]+: ") then . else "Authorization: Bearer " + . end | quoted) end)' 2>/dev/null |
  /usr/bin/curl -q -g -sS --connect-timeout 3 --max-time 8 -w '\n%{http_code}' -H 'Accept: application/json' -K - 2>/dev/null) || resp=""
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
body=$(printf '%s' "$resp" | /usr/bin/sed '$d')
case "$code" in ''|*[!0-9]*) code=000 ;; esac

# Never show a query string, or the "name:password@" before the host: a URL can carry a key in both.
# The request uses the full URL.
disp=$(printf '%s' "${url%%[?#]*}" | /usr/bin/sed 's#^\([a-z]*://\)[^/]*@#\1#')
disp=$(flat "$disp")
path_out=$(flat "$path")

if [ "$code" != "200" ]; then
  if [ "$code" = "000" ]; then
    degraded 'JSON ?' "$disp did not answer"
  else
    degraded 'JSON ?' "$disp answered with error $code"
  fi
fi

# Render the value: scalars as-is, arrays/objects as a short summary, a missing path as a marker.
# Anything that lands in a row is flattened first, so a " | " or a newline inside a string cannot
# break the row grammar. JSON null is a value; only an absent path gets the marker.
rendered=$(printf '%s' "$body" | jq -r --arg p "$path" '
  def path_exists($p):
    if ($p | length) == 0 then true
    elif type == "object" then
      if ($p[0] | type) == "string" and has($p[0]) then .[$p[0]] | path_exists($p[1:])
      else false end
    elif type == "array" then
      if ($p[0] | type) == "number" and $p[0] >= 0 and $p[0] < length then .[$p[0]] | path_exists($p[1:])
      else false end
    else false end;
  . as $root
  | ($p | gsub("\\[(?<n>[0-9]+)\\]"; ".\(.n)") | ltrimstr("$") | ltrimstr(".") | split(".") | map(if test("^[0-9]+$") then tonumber else . end)) as $path
  | (try ($root | getpath($path)) catch null) as $v
  | (if $v == null then (if ($root | path_exists($path)) then "null" else "(no value at this path)" end)
    elif ($v | type) == "boolean" or ($v | type) == "number" then ($v | tostring)
    elif $v == "" then "(empty)"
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

# The unit is appended after the jq rendering too, so flatten it with the same row rules.
if [ -n "$unit" ]; then
  unit=$(flat "$unit")
fi

if [ -z "$rendered" ]; then
  degraded 'JSON ?' "$disp did not send JSON"
fi

if [ "$rendered" = "(no value at this path)" ]; then
  printf 'JSON ?\n'
  printf -- '---\n'
  printf 'Path: %s\n' "$path_out"
  printf 'No value at that path in %s\n' "$disp"
  exit 0
fi

printf '%s%s\n' "$rendered" "$unit"
printf -- '---\n'
printf 'Value: %s%s\n' "$rendered" "$unit"
printf 'Path: %s\n' "$path_out"
printf 'URL: %s\n' "$disp"
exit 0
