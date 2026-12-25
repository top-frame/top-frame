#!/bin/sh
# The latest GitHub Actions runs of one repository. Needs "permissions": {"network": true}.
#   GITHUB_REPO   owner/name
#   GITHUB_BRANCH optional, looks at this branch only
#   GITHUB_TOKEN  optional for public repositories, needed for private ones. It is only sent to
#                 api.github.com, on standard input so it never shows up in the process list.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'CI ?' 'jq is missing. On macOS 14 and older run: brew install jq'

repo=${GITHUB_REPO:-top-frame/top-frame}
case "$repo" in */*/* | *[!A-Za-z0-9._/-]* | /* | */) say 'CI ?' 'The repository must look like owner/name' ;; */*) ;; *) say 'CI ?' 'The repository must look like owner/name' ;; esac

branch=$(printf '%s' "${GITHUB_BRANCH:-}" | tr -d ' \t\r\n')
set --
[ -n "$branch" ] && set -- -G --data-urlencode "branch=$branch"

auth=""
if [ -n "${GITHUB_TOKEN:-}" ]; then
  # @json quotes the value for curl's config parser; newlines cannot become new options.
  # jq reads it from the environment: an argument would show up in the process list.
  auth=$(jq -r -n 'env.GITHUB_TOKEN | gsub("[\\r\\n]"; " ") | "Authorization: Bearer " + . | @json | "header = " + .' 2>/dev/null) ||
    say 'CI ?' 'The access token could not be encoded safely'
fi
resp=$({
  [ -n "$auth" ] && printf '%s\n' "$auth"
  printf 'url = "https://api.github.com/repos/%s/actions/runs?per_page=15"\n' "$repo"
} | /usr/bin/curl -q -sS --compressed "$@" --connect-timeout 3 --max-time 8 -w '\n%{http_code}' -A top-frame-plugin \
  -H 'Accept: application/vnd.github+json' -H 'X-GitHub-Api-Version: 2022-11-28' -K - 2>/dev/null)
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
case "$code" in
  200) ;;
  401) say 'CI ?' 'GitHub refused the access token' ;;
  403 | 429) say 'CI ?' 'Too many requests, or the token may not read Actions' ;;
  404) say 'CI ?' "$repo was not found" 'A private repository needs an access token in Settings › Plugins' ;;
  '' | 000) say 'CI offline' 'GitHub did not answer' ;;
  *) say 'CI ?' "GitHub answered with error $code" ;;
esac
body=$(printf '%s' "$resp" | sed '$d')
case "$body" in
  *[![:space:]]*) ;;
  *) say 'CI offline' 'GitHub did not answer' ;;
esac
# One push starts a run of every workflow, so the newest run alone can be green next to a red one. All the
# runs of the newest commit count, each workflow by its latest run.
printf '%s' "$body" | jq -r --arg repo "$repo" --arg on "${branch:+ on this branch}" '
  def flat: tostring | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " · ");
  def at: fromdate | strflocaltime("%d %b, %H:%M");
  # 0 failed, 1 running, 2 passed, 3 anything else (cancelled, skipped, waiting for approval)
  def rank: if .status != "completed" then 1
    elif .conclusion | IN("failure", "timed_out", "startup_failure") then 0
    elif .conclusion == "success" then 2 else 3 end;
  .workflow_runs as $runs | $runs[0] as $new
  | if $new == null then "CI none", "---", "\($repo) has no workflow runs" + $on else
      (reduce ($runs[] | select(.head_sha == $new.head_sha and .head_branch == $new.head_branch)) as $r ([];
         if any(.[]; .workflow_id == $r.workflow_id) then . else . + [$r] end)
       | map(. + {rank: rank}) | sort_by(.rank)) as $all
      | ($all | map(select(.rank == 0)) | length) as $failed | ($all | map(select(.rank == 1)) | length) as $running
      | ($all | map(select(.rank == 2)) | length) as $passed
      | "CI \(if $failed > 0 then "failed" elif $running > 0 then "running" elif $passed > 0 then "ok" else ($all[0].conclusion // "done" | gsub("_"; " ") | .[:20]) end)", "---",
        ($all[:8][] | "\(if .rank == 0 then "Failed" elif .rank == 1 then "Running" elif .rank == 2 then "Passed" else (.conclusion // "done" | gsub("_"; " ") | (.[:1] | ascii_upcase) + .[1:]) end): \(.name | flat) on \(.head_branch // "?" | flat)\(if .rank == 0 then " | color=red" else "" end) | href=\(.html_url)"),
        (if ($all | length) > 8 then "and \(($all | length) - 8) more" else empty end),
        ($new.display_title // "" | flat | select(. != "" and . != $new.name)), "\($repo) · \($new.updated_at | at)",
        "All runs | href=https://github.com/\($repo)/actions"
    end' 2>/dev/null || say 'CI ?' 'GitHub sent an answer this plugin does not understand'
exit 0
