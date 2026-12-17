#!/bin/sh
# Uptime, load average and the busiest process by CPU. Read-only, no root, no network.
#
# Load average and boot time come from `sysctl`, which the plugin sandbox allows. The busiest
# process comes from `ps`, which the sandbox blocks, so it degrades to an honest row.

load=$(/usr/sbin/sysctl -n vm.loadavg 2>/dev/null || true)          # { 2.27 4.42 6.07 }
boot=$(/usr/sbin/sysctl -n kern.boottime 2>/dev/null || true)        # { sec = ..., usec = ... }
now=$(/bin/date +%s 2>/dev/null || true)

load1=$(printf '%s\n' "$load" | tr -d '{}' | awk '{print $1}')
load5=$(printf '%s\n' "$load" | tr -d '{}' | awk '{print $2}')
load15=$(printf '%s\n' "$load" | tr -d '{}' | awk '{print $3}')

# The trailing comma after the seconds is what keeps this off the `usec` field.
boot_sec=$(printf '%s\n' "$boot" | sed -n 's/.*sec *= *\([0-9][0-9]*\),.*/\1/p' | head -1)

if [ -n "$boot_sec" ] && [ -n "$now" ] && [ "$now" -gt "$boot_sec" ]; then
  up=$(( now - boot_sec ))
  days=$(( up / 86400 ))
  hours=$(( (up % 86400) / 3600 ))
  mins=$(( (up % 3600) / 60 ))
  if [ "$days" -gt 0 ]; then
    up_text="${days}d ${hours}h"
  elif [ "$hours" -gt 0 ]; then
    up_text="${hours}h ${mins}m"
  else
    up_text="${mins}m"
  fi
else
  up_text='not reported'
fi

busy=$(/bin/ps -Ao pcpu,comm -r 2>/dev/null | sed -n '2p')
busy_pcpu=$(printf '%s\n' "$busy" | awk '{print $1}')
busy_name=$(printf '%s\n' "$busy" | awk '{ $1 = ""; sub(/^ +/, ""); print }')
if [ -n "$busy_name" ]; then busy_name=$(basename "$busy_name"); fi

if [ -n "$load1" ]; then
  if [ "$up_text" = 'not reported' ]; then
    printf 'Load %s\n' "$load1"
  else
    printf 'Load %s - up %s\n' "$load1" "$up_text"
  fi
else
  printf 'Load n/a\n'
fi

printf -- '---\n'
if [ "$up_text" = 'not reported' ]; then
  printf 'Uptime: not reported\n'
else
  printf 'Uptime: up %s\n' "$up_text"
fi
if [ -n "$load1" ]; then
  printf 'Load average: %s %s %s (1 / 5 / 15 min)\n' "$load1" "$load5" "$load15"
else
  printf 'Load average: not reported\n'
fi
if [ -n "$busy" ] && [ -n "$busy_name" ]; then
  printf 'Busiest process: %s (%s%% CPU)\n' "$busy_name" "$busy_pcpu"
else
  printf 'Busiest process: not reported - the plugin sandbox blocks ps and top\n'
fi
