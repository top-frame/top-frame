#!/bin/sh
# Lint one Top Frame plugin folder before installing it.
#
#   scripts/plugin-lint.sh <plugin-dir>
#
# Checks the manifest the way src-tauri/src/plugins.rs parses it, the entry's syntax, every
# stdout row against parse_output(), secret-shaped output, and a rerun under a profile that
# mirrors the app's sandbox. Shows the rows of that run and the memory it needed. Prints "OK <id>"
# or "FAIL <id>: <reason>" and exits non-zero on failure. Works from any cwd; needs only sh, jq
# (ships with macOS) and mktemp.
set -u

usage() { printf 'usage: %s <plugin-dir>\n' "$0" >&2; exit 2; }
[ $# -eq 1 ] || usage
[ -d "$1" ] || { printf 'FAIL %s: not a directory\n' "$1"; exit 1; }
dir=$(cd "$1" && pwd -P) || { printf 'FAIL %s: cannot resolve path\n' "$1"; exit 1; }
id=$(basename "$dir")

fail() { printf 'FAIL %s: %s\n' "$id" "$1"; exit 1; }
ok() { printf 'ok   %s\n' "$1"; }
note() { printf 'note %s\n' "$1"; }

command -v jq >/dev/null 2>&1 || fail "jq is required (it ships with macOS)"
[ -f "$dir/plugin.json" ] || fail "no plugin.json in $dir"
[ -s "$dir/plugin.json" ] && jq -e . "$dir/plugin.json" >/dev/null 2>&1 || fail "plugin.json is not valid JSON"
[ "$(jq -r 'type' "$dir/plugin.json")" = object ] || fail "plugin.json must be one JSON object"
ok "plugin.json parses"

# --- manifest -------------------------------------------------------------------------------
j() { jq -r "$1" "$dir/plugin.json"; }

for field in id name entry; do
  jq -e --arg f "$field" 'has($f) and (.[$f] | type == "string") and (.[$f] | length > 0)' \
    "$dir/plugin.json" >/dev/null || fail "plugin.json needs a non-empty string \"$field\""
done

mid=$(j '.id')
[ "$mid" = "$id" ] || fail "id \"$mid\" does not match the folder name \"$id\" (install copies into a folder named after id)"
[ "${#mid}" -le 64 ] || fail "id is longer than 64 characters"
case "$mid" in *[!A-Za-z0-9_-]*) fail "id may only use letters, digits, - and _";; esac
ok "id $mid matches the folder name"

name=$(j '.name')
[ "$(jq '.name | length' "$dir/plugin.json")" -le 120 ] || fail "name is longer than 120 characters"
printf '%s' "$name" | grep -q '[^[:space:]]' || fail "name is blank"

desc=$(j '.description // empty')
if [ -n "$desc" ]; then
  [ "$(jq '.description | length' "$dir/plugin.json")" -le 280 ] || fail "description is longer than 280 characters"
  printf '%s' "$desc" | grep -q '[[:cntrl:]]' && fail "description contains a control character (must be one line)"
fi

# Store metadata (the plugin store shows it): checked when present, and noted when missing so a
# third-party folder still passes, while the bundled set in CI is required to carry all of it.
if jq -e 'has("quality")' "$dir/plugin.json" >/dev/null; then
  jq -e '.quality | type == "number" and . == floor and . >= 1 and . <= 5' "$dir/plugin.json" >/dev/null \
    || fail "quality must be a whole number from 1 to 5"
fi
if jq -e 'has("ramMb")' "$dir/plugin.json" >/dev/null; then
  jq -e '.ramMb | type == "number" and . > 0 and . <= 2048' "$dir/plugin.json" >/dev/null \
    || fail "ramMb must be a positive number of megabytes (at most 2048)"
fi
category=$(j '.category // empty')
if [ -n "$category" ]; then
  case "$category" in system|battery|network|developer|security|data|ai) ;; *) fail "category must be system, battery, network, developer, security, data or ai (got \"$category\")";; esac
fi
icon=$(j '.icon // empty')
if [ -n "$icon" ]; then
  [ "$(jq '.icon | length' "$dir/plugin.json")" -le 8 ] || fail "icon must be one short glyph or emoji (at most 8 characters)"
fi
[ -f "$dir/README.md" ] || note "no README.md (the store detail page would be empty)"
for f in quality ramMb category icon; do
  jq -e "has(\"$f\")" "$dir/plugin.json" >/dev/null || note "no \"$f\" in plugin.json (the store cards need it)"
done

render=$(j '.render // "both"')
case "$render" in menu-bar|dashboard|both) ;; *) fail "render must be menu-bar, dashboard or both (got \"$render\")";; esac

jq -e '(.refreshSeconds // 60) | type == "number"' "$dir/plugin.json" >/dev/null || fail "refreshSeconds must be a number"
jq -e '(.timeoutSeconds // 10) | type == "number"' "$dir/plugin.json" >/dev/null || fail "timeoutSeconds must be a number"
refresh=$(j '.refreshSeconds // 60')
timeout=$(j '.timeoutSeconds // 10')
case "$refresh" in ''|*[!0-9]*) fail "refreshSeconds must be a whole number of seconds";; esac
case "$timeout" in ''|*[!0-9]*) fail "timeoutSeconds must be a whole number of seconds";; esac
[ "$refresh" -ge 15 ] && [ "$refresh" -le 86400 ] || fail "refreshSeconds must be 15-86400 (got $refresh)"
[ "$timeout" -ge 1 ] && [ "$timeout" -le 30 ] || fail "timeoutSeconds must be 1-30 (got $timeout)"
ok "timeout ${timeout}s, refresh ${refresh}s"

jq -e '(.permissions // {}) | type == "object" and ((.network // false) | type == "boolean") and ((.data // false) | type == "boolean")' \
  "$dir/plugin.json" >/dev/null || fail "permissions must be an object with boolean network/data"
network=$(j '.permissions.network // false')
data=$(j '.permissions.data // false')

jq -e '(.environment // []) | type == "array" and length <= 32 and all(.[]; type == "string" and test("^[A-Z0-9_]{1,64}$"))' \
  "$dir/plugin.json" >/dev/null || fail "environment must list at most 32 names of A-Z, 0-9 and _ (no PATH, HOME or TOPFRAME_*)"
for key in $(j '.environment[]?'); do
  case "$key" in
    PATH|HOME|SHELL|IFS|ENV|BASH_ENV|ZDOTDIR|CDPATH|GIT_CONFIG|PYTHONPATH|PYTHONHOME|NODE_OPTIONS|PERL5OPT|RUBYOPT|TMPDIR|TMP|TEMP|TOPFRAME_CACHE|TOPFRAME_CONFIG_DIR|TOPFRAME_STATUS|XDG_CACHE_HOME|DYLD_*|LD_*|GIT_CONFIG_*)
      fail "environment must not declare $key (the app sets or blocks it)";;
  esac
done

jq -e '(.environment // []) as $env | (.plainSettings // []) | type == "array" and all(.[]; type == "string" and (. as $k | $env | index($k) != null))' \
  "$dir/plugin.json" >/dev/null || fail "plainSettings must list names that are also in environment"
jq -e '(.environment // []) as $env | (.settingInfo // {}) | type == "object" and all(to_entries[];
    (.key as $k | $env | index($k) != null) and (.value | type == "object"
      and (.label | type == "string" and test("[^\\s]") and length <= 40 and (test("[[:cntrl:]]") | not))
      and (.hint // "" | type == "string" and length <= 160 and (test("[[:cntrl:]]") | not))))' \
  "$dir/plugin.json" >/dev/null || fail "settingInfo must give names from environment a label (at most 40 characters) and a hint (at most 160)"
jq -e '(.environment // []) - ((.settingInfo // {}) | keys) == []' "$dir/plugin.json" >/dev/null ||
  note "a setting has no label in settingInfo (Settings shows its bare name)"

guide=$(j '.guide // empty')
if [ -n "$guide" ]; then
  case "$guide" in http://*|https://*) ;; *) fail "guide must be an http(s) link";; esac
fi

url_scheme=$(j '.urlScheme // empty')
if [ -n "$url_scheme" ]; then
  [ "${#url_scheme}" -ge 2 ] && [ "${#url_scheme}" -le 32 ] || fail "urlScheme must be 2-32 characters"
  case "$url_scheme" in [a-z]*) ;; *) fail "urlScheme must start with a lowercase letter";; esac
  case "$url_scheme" in *[!a-z0-9+.-]*) fail "urlScheme may only use a-z, 0-9, +, - and .";; esac
  case "$url_scheme" in http|https|file|data|javascript|blob|topframe|topframe-lid) fail "urlScheme must not be a reserved scheme";; esac
fi

open=$(j '.open // empty')
if [ -n "$open" ]; then
  case "$open" in
    http://*|https://*) ;;
    *) [ -n "$url_scheme" ] && case "$open" in "$url_scheme":*) ;; *) fail "open must be http(s) or the scheme declared in urlScheme";; esac ;;
  esac
fi

# --- entry ----------------------------------------------------------------------------------
entry=$(j '.entry')
case "$entry" in /*) fail "entry must be a relative path";; esac
oldifs=$IFS; IFS=/; set -- $entry; IFS=$oldifs
for part in "$@"; do
  [ -n "$part" ] && [ "$part" != . ] && [ "$part" != .. ] || fail "entry must not contain empty, . or .. segments"
done
entry_path="$dir/$entry"
[ -e "$entry_path" ] || fail "entry $entry does not exist"
[ -L "$entry_path" ] && fail "entry $entry must not be a symlink"
[ -f "$entry_path" ] || fail "entry $entry must be a regular file"
[ -x "$entry_path" ] || fail "entry $entry is not executable (chmod +x $entry)"
ok "entry $entry is executable"

head -n 1 "$entry_path" | grep -q '^#!' || fail "entry needs a #! line (the app execs the file directly)"
shebang=$(head -n 1 "$entry_path")
case "$shebang" in
  *node*) command -v node >/dev/null 2>&1 && { node --check "$entry_path" || fail "entry fails node --check"; ok "entry passes node --check"; } || note "node not on PATH; skipped node --check";;
  *python*) command -v python3 >/dev/null 2>&1 && { python3 -c 'import sys; compile(open(sys.argv[1]).read(), sys.argv[1], "exec")' "$entry_path" || fail "entry fails python compile"; ok "entry passes python compile"; } || note "python3 not on PATH; skipped the syntax check";;
  *sh*)
    case "$shebang" in *zsh*) shell=zsh;; *bash*) shell=bash;; *) shell="sh";; esac
    command -v "$shell" >/dev/null 2>&1 && { "$shell" -n "$entry_path" || fail "entry fails $shell -n"; ok "entry passes $shell -n"; } || note "$shell not on PATH; skipped $shell -n";;
  *) note "no syntax check for this entry type";;
esac

# --- run like the app does ------------------------------------------------------------------
command -v mktemp >/dev/null 2>&1 || fail "mktemp is required"
work=$(mktemp -d "${TMPDIR:-/tmp}/topframe-plugin-lint.XXXXXX") || fail "cannot create a temp dir"
# The sandbox goes by real paths, and a Mac's temporary folder is behind a link (/var is /private/var).
work=$(cd "$work" && pwd -P) || fail "cannot resolve the temp dir"
trap 'rm -rf "$work"' EXIT HUP INT TERM
cache="$work/cache"
mkdir "$cache" || fail "cannot create a cache dir"
cd "$cache" || fail "cannot enter the cache dir"
out="$work/stdout"
err="$work/stderr"
limit=$((timeout + 2))

# With the data permission the app also hands over its last readings (`plugin_status` in app.rs).
status='{"version":"0","snapshot":{"uptime":93784,"cpu":12.5,"load":[2.1,1.9,1.7],"mem_used":9000000000,"mem_total":17179869184,"disk_used":300000000000,"disk_total":494384795648,"thermal":0,"low_power":false,"battery":{"percent":81,"charging":false,"plugged":true,"full":false,"minutes":null,"health":93,"cycles":120},"wifi":null,"vpn":null,"cpu_temp":48.2},"ping":null,"fans":[1200,1310],"cpu_temp":48.2}'

# Fixed PATH and cache-shaped HOME, exactly what plugins.rs gives a plugin. Takes the place of the
# subshell it runs in, so the time limit below stops the plugin itself.
plugin_env() {
  [ "$data" = true ] && set -- TOPFRAME_STATUS="$status" "$@"
  exec env -i \
    PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin \
    HOME="$cache" TOPFRAME_CACHE="$cache" \
    TMPDIR="$cache" TMP="$cache" TEMP="$cache" XDG_CACHE_HOME="$cache" \
    "$@"
}

run_limited() { # seconds stdout stderr command...
  lim=$1; o=$2; e=$3; shift 3
  # The caps of `cap_resources` in plugins.rs: 32 open files, files of 2 MB, a second of CPU time
  # more than the time limit.
  # shellcheck disable=SC3045 # both shells macOS uses for sh have these
  ( ulimit -n 32; ulimit -f 4096; ulimit -t "$((timeout + 1))"; "$@" ) >"$o" 2>"$e" &
  pid=$!
  ( sleep "$lim"; kill -9 "$pid" 2>/dev/null ) >/dev/null 2>&1 &
  watcher=$!
  wait "$pid"; rc=$?
  kill "$watcher" 2>/dev/null
  wait "$watcher" 2>/dev/null
  return "$rc"
}

# The row grammar of parse_output(): "---" or "Title | key=value | ...".
validate_rows() { # file label
  awk -v scheme="$url_scheme" -v label="$2" '
    BEGIN {
      split("color font size href bash refresh terminal alternate dropdown trim sfimage image length ansi", a, " ")
      for (i in a) known[a[i]] = 1
      bad = 0; rows = 0; seps = 0; first = 1
    }
    {
      line = $0
      gsub("\r", "", line)
      if (NR > 500) { printf "%s: more than 500 lines; the app parses only the first 500\n", label; bad = 1; exit 1 }
      if (line ~ /^[[:space:]]*---[[:space:]]*$/) {
        if (first) { printf "%s: line 1 is a separator; the menu-bar title must come first\n", label; bad = 1 }
        first = 0; seps++; next
      }
      first = 0
      n = split(line, p, / \| /)
      title = p[1]
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", title)
      if (title == "") { printf "%s: line %d has an empty title\n", label, NR; bad = 1; next }
      rows++
      if (rows == 1 && length(title) > 24)
        { printf "%s: the menu-bar title is %d characters; the app cuts it at 24, so shorten it\n", label, length(title); bad = 1 }
      for (i = 2; i <= n; i++) {
        opt = p[i]
        eq = index(opt, "=")
        if (eq == 0) { printf "%s: line %d option \"%s\" is not key=value; the app ignores it\n", label, NR, opt; bad = 1; continue }
        key = substr(opt, 1, eq - 1); val = substr(opt, eq + 1)
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", key)
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", val)
        gsub(/^["\047]|["\047]$/, "", val)
        if (!(key in known) && key !~ /^param/)
          { printf "%s: line %d option \"%s\" is unknown; the app drops it\n", label, NR, key; bad = 1 }
        if (key == "href" && val !~ /^https?:\/\// && !(scheme != "" && index(val, scheme ":") == 1))
          { printf "%s: line %d href \"%s\" is neither http(s) nor the declared urlScheme; the row is dead\n", label, NR, val; bad = 1 }
      }
    }
    END {
      if (NR == 0) { printf "%s: printed nothing\n", label; bad = 1 }
      if (rows == 0 && NR > 0) { printf "%s: no title row; the menu bar would stay empty\n", label; bad = 1 }
      if (rows > 250) printf "note %s: %d rows; the app draws at most 250\n", label, rows
      if (bad) exit 1
      printf "%s: %d lines, %d rows, %d separators\n", label, NR, rows, seps
    }
  ' "$1"
}

# Tokens and keys a plugin must never print. Long base64url runs are caught by shape; paths
# contain "/" and are excluded, so a real base64 blob with "/" can slip through.
check_secrets() { # files...
  for f in "$@"; do
    [ -s "$f" ] || continue
    grep -Eq '(sk-[A-Za-z0-9_-]{16,}|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[baprs]-[A-Za-z0-9-]{10,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)' "$f" && return 1
    awk 'match($0, /[A-Za-z0-9+_-]{40,}/) { s = substr($0, RSTART, RLENGTH); if (s ~ /[a-z]/ && s ~ /[A-Z]/ && s ~ /[0-9]/) { print; exit 1 } }' "$f" | grep -q . && return 1
  done
  return 0
}

run_limited "$limit" "$out" "$err" plugin_env "$entry_path"
rc=$?
[ "$rc" -eq 0 ] || fail "entry exited $rc (timeout ${timeout}s, or a crash); stderr: $(head -c 300 "$err" | tr '\n' ' ')"
[ -s "$out" ] || fail "entry printed nothing on stdout"
LC_ALL=C tr -d '\r' < "$out" | LC_ALL=C grep -q '[[:cntrl:]]' && fail "stdout contains control characters (they break the row parser)"
validate_rows "$out" "stdout" || fail "stdout rows do not match the documented grammar"
ok "stdout rows parse"
check_secrets "$out" "$err" || fail "output looks like it contains a secret/token (stdout or stderr)"
ok "no secret-looking output"

# --- the app always sandboxes; a plugin that only works without one is broken ------------------
if [ -x /usr/bin/sandbox-exec ]; then
  quote() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }
  plugin_q=$(quote "$dir")
  cache_q=$(quote "$cache")
  profile="$work/profile.sb"
  {
    printf '(version 1)(deny default)'
    printf '(allow file-read* (literal "/") (subpath "/System") (subpath "/usr") (subpath "/bin") (subpath "/sbin") (subpath "/dev") (subpath "/private/var/db/dyld") (subpath "/private/var/db/timezone") (subpath "/opt/homebrew/bin") (subpath "/opt/homebrew/lib") (subpath "/opt/homebrew/opt") (subpath "/opt/homebrew/Cellar") (subpath "%s") (subpath "/private/etc/ssl") (literal "/private/etc/hosts") (literal "/private/etc/resolv.conf") (literal "/private/etc/paths") (literal "/private/etc/localtime"))' "$plugin_q"
    printf '(allow file-read-metadata)'
    # In the app the cache is a folder of the plugin's own, so it can be read back.
    printf '(allow file-read* (subpath "%s"))' "$cache_q"
    printf '(allow file-write* (literal "/dev/null") (subpath "%s"))' "$cache_q"
    printf '(allow sysctl-read)(allow process-fork)(allow process-exec)'
    [ "$network" = true ] && printf '(allow network*)'
    printf '\n'
  } > "$profile" || fail "cannot write the sandbox profile"
  [ "$data" = true ] && note "the data permission needs the app's own data dir; this lint cannot grant it, so a data-only failure here is expected"
  # The run below has the plugin's own declared env keys UNSET, so only the unconfigured path is
  # exercised. Test the configured paths by hand; a plugin must still exit 0 with no env.
  [ "$(j '.environment | length')" -gt 0 ] && note "the sandboxed run has this plugin's env keys unset - test the configured paths by hand"
  sout="$work/sandbox-stdout"
  serr="$work/sandbox-stderr"
  run_limited "$limit" "$sout" "$serr" plugin_env /usr/bin/time -l /usr/bin/sandbox-exec -f "$profile" "$entry_path"
  src=$?
  [ "$src" -eq 0 ] || fail "works unsandboxed but not under the app's sandbox (exit $src); stderr: $(head -c 300 "$serr" | tr '\n' ' ')"
  validate_rows "$sout" "sandbox" || fail "the sandboxed run printed rows the app cannot parse"
  check_secrets "$sout" "$serr" || fail "sandboxed output looks like it contains a secret/token"
  ok "runs under the app's sandbox"
  # What `time -l` adds to the error output: the peak of the largest process.
  peak=$(sed -n 's/^ *\([0-9][0-9]*\)  *maximum resident set size.*/\1/p' "$serr" | tail -n 1)
  [ -n "$peak" ] && note "one run needs $(((peak + 1048575) / 1048576)) MB of memory (ramMb: $(j '.ramMb // "not set"'))"
  out=$sout
else
  note "sandbox-exec not found; skipped the sandbox check (the app refuses to run plugins without it)"
fi

printf 'what it shows:\n'
sed 's/^/  | /' "$out"
printf 'OK %s\n' "$id"
