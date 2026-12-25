#!/bin/sh
# Whether the services you depend on report a problem, from their public status pages (Atlassian Statuspage).
# Needs "permissions": {"network": true}. STATUS_SERVICES lists up to eight: a name from the table below,
# or the host name of any status page of that kind. The open incidents are asked for only while there are some.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }
command -v jq >/dev/null 2>&1 || say 'Status ?' 'jq is missing. On macOS 14 and older run: brew install jq'

hosts=$(printf '%s' "${STATUS_SERVICES:-github}" | tr '[:upper:]' '[:lower:]' | tr ', \t\r' '\n\n\n\n' | sed 's#^[a-z]*://##; s#/.*##' | awk '
  BEGIN {
    split("github=www.githubstatus.com claude=status.claude.com openai=status.openai.com cloudflare=www.cloudflarestatus.com " \
      "discord=discordstatus.com npm=status.npmjs.org vercel=www.vercel-status.com netlify=www.netlifystatus.com " \
      "atlassian=status.atlassian.com bitbucket=bitbucket.status.atlassian.com zoom=www.zoomstatus.com dropbox=status.dropbox.com " \
      "reddit=www.redditstatus.com figma=status.figma.com notion=www.notion-status.com linear=linearstatus.com sentry=status.sentry.io " \
      "digitalocean=status.digitalocean.com python=status.python.org docker=www.dockerstatus.com twilio=status.twilio.com " \
      "supabase=status.supabase.com 1password=status.1password.com rubygems=status.rubygems.org", pairs, " ")
    for (i in pairs) { eq = index(pairs[i], "="); known[substr(pairs[i], 1, eq - 1)] = substr(pairs[i], eq + 1) }
  }
  NF { h = $0 in known ? known[$0] : $0; if (!seen[h]++ && n++ < 8) print h }')
[ -n "$hosts" ] || say 'Status ?' 'Enter services, for example github,claude,cloudflare'
for host in $hosts; do
  case "$host" in
    *[!a-z0-9.-]* | .* | -* | *..*) say 'Status ?' 'Services are names such as github, or the host names of status pages' ;;
    *.*) ;;
    *) say 'Status ?' "\"$host\" is not on the list. Use the host name of its status page" ;;
  esac
done

cd "${TOPFRAME_CACHE:-$HOME}" || exit 1
rm -f status-*.json open-*.json
ask() { # prefix path hosts...
  prefix=$1 path=$2; shift 2
  for host in "$@"; do printf 'url = "https://%s/api/v2/%s.json"\noutput = "%s-%s.json"\n' "$host" "$path" "$prefix" "$host"; done |
    /usr/bin/curl -q -sS -f -L --proto-redir =https -Z --connect-timeout 3 --max-time 5 --max-filesize 1000000 -K - >/dev/null 2>&1
}
# shellcheck disable=SC2086 # host names hold no spaces
ask status status $hosts
troubled=$(for host in $hosts; do
  jq -e '.status.indicator | IN("none", null) | not' "status-$host.json" >/dev/null 2>&1 && printf '%s\n' "$host"
done)
# shellcheck disable=SC2086
[ -n "$troubled" ] && ask open incidents/unresolved $troubled

rows=$(for host in $hosts; do
  # An answer that is not a status page counts as none.
  jq -e '.status.indicator | type == "string"' "status-$host.json" >/dev/null 2>&1 || { jq -cn --arg host "$host" '{$host, rank: 4}'; continue; }
  if ! jq -e '.incidents | type == "array"' "open-$host.json" >/dev/null 2>&1; then printf '{"incidents":[]}' > "open-$host.json"; fi
  jq -c --arg host "$host" --slurpfile open "open-$host.json" '{$host, name: (.page.name // $host), says: (.status.description // ""),
    rank: ({critical: 0, major: 1, minor: 2, maintenance: 3, none: 5}[.status.indicator] // 2),
    open: [$open[0].incidents[]? | .name // empty][:3]}' "status-$host.json" 2>/dev/null
done)
printf '%s\n' "$rows" | jq -rs '
  def flat: tostring | gsub("[[:cntrl:]]"; " ") | gsub(" [|] "; " · ") | if length > 90 then .[:89] + "…" else . end;
  def short: flat | sub(" [Ss]tatus$"; "") | if length > 13 then .[:12] + "…" else . end;
  def word: ["down", "outage", "degraded", "maintained", "?", "ok"][.];
  sort_by(.rank) as $all | ($all | map(select(.rank < 3))) as $bad | ($all | map(select(.rank != 4))) as $known
  | (if ($known | length) == 0 then "Status offline"
     elif ($bad | length) > 1 then "Problems at \($bad | length) services"
     elif ($bad | length) == 1 then "\($bad[0].name | short) \($bad[0].rank | word)"
     elif ($known | length) == 1 then "\($known[0].name | short) \($known[0].rank | word)"
     else "Services ok" end), "---",
    ($all[] | if .rank == 4 then "\(.host): no answer from its status page | href=https://\(.host)/"
      else "\(.name | flat): \(.says | flat)\(if .rank < 3 then " | color=red" else "" end) | href=https://\(.host)/", (.open[] | "Incident: \(flat)") end)' 2>/dev/null ||
  say 'Status ?' 'A status page sent an answer this plugin does not understand'
exit 0
