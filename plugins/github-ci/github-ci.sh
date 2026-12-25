#!/bin/sh
# The latest GitHub Actions run of one repository. Needs "permissions": {"network": true}.
#   GITHUB_REPO   owner/name
#   GITHUB_TOKEN  optional for public repositories, needed for private ones. It is only sent to
#                 api.github.com, on standard input so it never shows up in the process list.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'CI ?' 'jq is missing. On macOS 14 and older run: brew install jq'

repo=${GITHUB_REPO:-top-frame/top-frame}
case "$repo" in */*/* | *[!A-Za-z0-9._/-]* | /* | */) say 'CI ?' 'GITHUB_REPO must look like owner/name' ;; */*) ;; *) say 'CI ?' 'GITHUB_REPO must look like owner/name' ;; esac

auth=""
if [ -n "${GITHUB_TOKEN:-}" ]; then
  # @json quotes the value for curl's config parser; newlines cannot become new options.
  auth=$(jq -r -n --arg t "$GITHUB_TOKEN" '$t | gsub("[\\r\\n]"; " ") | "Authorization: Bearer " + . | @json | "header = " + .' 2>/dev/null) ||
    say 'CI ?' 'GITHUB_TOKEN could not be encoded safely'
fi
resp=$({
  [ -n "$auth" ] && printf '%s\n' "$auth"
  printf 'url = "https://api.github.com/repos/%s/actions/runs?per_page=1"\n' "$repo"
} | /usr/bin/curl -q -sS --connect-timeout 3 --max-time 8 -w '\n%{http_code}' -A top-frame-plugin \
  -H 'Accept: application/vnd.github+json' -H 'X-GitHub-Api-Version: 2022-11-28' -K - 2>/dev/null)
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
case "$code" in
  200) ;;
  401) say 'CI ?' 'GitHub refused GITHUB_TOKEN' ;;
  403 | 429) say 'CI ?' 'Too many requests, or the token may not read Actions' ;;
  404) say 'CI ?' "$repo was not found" 'A private repository needs GITHUB_TOKEN in Settings › Plugins' ;;
  '' | 000) say 'CI offline' 'GitHub did not answer' ;;
  *) say 'CI ?' "GitHub answered with error $code" ;;
esac
body=$(printf '%s' "$resp" | sed '$d')
case "$body" in
  *[![:space:]]*) ;;
  *) say 'CI offline' 'GitHub did not answer' ;;
esac
printf '%s' "$body" | jq -r --arg repo "$repo" '
  def flat: tostring | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " · ");
  .workflow_runs[0] as $r
  | if $r == null then "CI none", "---", "\($repo) has no workflow runs" else
      (if $r.status != "completed" then ["running", "Running", ""]
       elif $r.conclusion == "success" then ["ok", "Passed", ""]
       elif ($r.conclusion | IN("failure", "timed_out", "startup_failure")) then ["failed", "Failed", " | color=red"]
       else [$r.conclusion // "done", ($r.conclusion // "Done" | gsub("_"; " ")), ""] end) as $s
      | "CI \($s[0] | .[:20])", "---", "\($s[1]): \($r.name | flat) on \($r.head_branch // "?" | flat)\($s[2])",
        ($r.display_title // "" | flat | select(. != "" and . != $r.name)), "\($repo) · \($r.updated_at | fromdate | strflocaltime("%d %b, %H:%M"))",
        "Open this run | href=\($r.html_url)"
    end' 2>/dev/null || say 'CI ?' 'GitHub sent an answer this plugin does not understand'
exit 0
