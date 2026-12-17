#!/bin/sh
# Latest GitHub Actions run for one repo. Needs "permissions": {"network": true}.
# A missing or bad token is a normal state: it prints a row, and the token itself is never printed.
#
# The API body stays in a shell variable: a plugin may write $TOPFRAME_CACHE but the sandbox does
# not let it read the cache back, and "no runs" must never be shown when the real answer was there.
set -u

repo=${GITHUB_REPO:-top-frame/top-frame}

if [ -z "${GITHUB_TOKEN:-}" ]; then
  printf 'CI ?\n'
  printf -- '---\n'
  printf 'set GITHUB_TOKEN in plugin settings\n'
  exit 0
fi
case "$repo" in
  */*) ;;
  *) printf 'CI ?\n'; printf -- '---\n'; printf 'GITHUB_REPO must look like owner/repo, not "%s"\n' "$repo"; exit 0 ;;
esac

if [ ! -x /usr/bin/jq ]; then
  printf 'CI ?\n'
  printf -- '---\n'
  printf 'jq is missing, so the API response cannot be read\n'
  exit 0
fi

resp=$(/usr/bin/curl -q -sS --max-time 8 -w '\n%{http_code}' \
  -H "Authorization: Bearer $GITHUB_TOKEN" \
  -H 'Accept: application/vnd.github+json' \
  -H 'X-GitHub-Api-Version: 2022-11-28' \
  "https://api.github.com/repos/$repo/actions/runs?per_page=1" 2>/dev/null) || resp=""
code=$(printf '%s' "$resp" | /usr/bin/tail -n 1)
json=$(printf '%s' "$resp" | /usr/bin/sed '$d')
case "$code" in ''|*[!0-9]*) code=000 ;; esac

if [ "$code" != "200" ]; then
  printf 'CI ?\n'
  printf -- '---\n'
  printf 'Repo: %s\n' "$repo"
  if [ "$code" = "000" ]; then
    printf 'GitHub API did not answer (offline, or DNS blocked)\n'
  else
    printf 'GitHub API answered %s (check the token, the repo name, or your rate limit)\n' "$code"
  fi
  exit 0
fi

field() { printf '%s' "$json" | /usr/bin/jq -r "$1" 2>/dev/null; }
name=$(field '.workflow_runs[0].name // ""')
status=$(field '.workflow_runs[0].status // ""')
conclusion=$(field '.workflow_runs[0].conclusion // ""')
branch=$(field '.workflow_runs[0].head_branch // ""')
url=$(field '.workflow_runs[0].html_url // ""')
updated=$(field '.workflow_runs[0].updated_at // ""')

if [ -z "$name" ]; then
  printf 'CI none\n'
  printf -- '---\n'
  printf 'Repo: %s\n' "$repo"
  printf 'No workflow runs found\n'
  exit 0
fi

if [ "$status" = "completed" ]; then
  case "$conclusion" in
    success) printf 'CI ok\n' ;;
    failure|timed_out|startup_failure) printf 'CI failed\n' ;;
    cancelled|skipped) printf 'CI %s\n' "$conclusion" ;;
    *) printf 'CI done\n' ;;
  esac
else
  printf 'CI %s\n' "${status:-unknown}"
fi
printf -- '---\n'
printf 'Repo: %s\n' "$repo"
printf 'Workflow: %s\n' "$name"
printf 'Status: %s%s\n' "$status" "${conclusion:+ ($conclusion)}"
printf 'Branch: %s\n' "$branch"
[ -n "$updated" ] && printf 'Updated: %s\n' "$updated"
case "$conclusion" in
  failure|timed_out|startup_failure) printf 'Latest run %s | color=red\n' "$conclusion" ;;
esac
[ -n "$url" ] && printf 'Open run | href=%s\n' "$url"
exit 0
