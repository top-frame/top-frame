#!/bin/sh
# Running Docker containers: count plus up to three names.
# A missing CLI or a stopped daemon is a normal state, so every failure path prints a row.
set -u

docker=$(command -v docker 2>/dev/null) || docker=""
if [ -z "$docker" ]; then
  printf 'Docker ?\n'
  printf -- '---\n'
  printf 'Docker CLI is not installed\n'
  exit 0
fi

names=$("$docker" ps --format '{{.Names}}' 2>/dev/null)
if [ $? -ne 0 ]; then
  printf 'Docker ?\n'
  printf -- '---\n'
  printf 'Docker is not reachable: daemon down, or the plugin sandbox blocks its socket\n'
  exit 0
fi

count=$(printf '%s\n' "$names" | grep -c .)
printf 'Docker %s\n' "$count"
printf -- '---\n'
printf 'Running containers: %s\n' "$count"
printf '%s\n' "$names" | grep . | /usr/bin/head -n 3
exit 0
