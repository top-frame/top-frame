#!/bin/sh
# battery-plus - charge, health, cycles, temperature and charger watts from the IO Registry,
# plus the overnight drain and time-at-95% that Top Frame recorded over time.
#
# Live values come only from `ioreg` (read-only IO Registry, no root, no network). The history rows
# come from files Top Frame writes in its own data directory, read-only through the manifest's `data`
# permission: `battery_cycles.json` (seconds on battery per day) and `dvr-<day>.jsonl` (a sample every
# 10 seconds, several MB a day). The few values needed of each sample are kept in this plugin's cache,
# so a run reads only the samples that are new since the last one.
set -u

found='' pct='' health='' cycles='' design_cycles='' temp='' whole='' watts='' charging='' full='' plugged=''
# The first value of each key: `"K" = 1` on a line of its own, `"K"=1` inside a dictionary. Only
# numbers and Yes/No get through, so the assignments printed here are safe to run.
eval "$(/usr/sbin/ioreg -r -c AppleSmartBattery -l -w0 2>/dev/null | awk '
  function take(key, value,   s) {
    if (!(key in own) && match($0, "\"" key "\" = " value)) { s = substr($0, RSTART, RLENGTH); sub(/.* = /, "", s); own[key] = s }
    if (!(key in inner) && match($0, "\"" key "\"=" value)) { s = substr($0, RSTART, RLENGTH); sub(/.*=/, "", s); inner[key] = s }
  }
  function get(key) { return key in own ? own[key] : inner[key] }
  # Newer Macs keep the capacities inside "BatteryData".
  function capacity(key) { return inner[key] + 0 > 0 ? inner[key] + 0 : own[key] + 0 }
  function percent(part, all) { return part + 0 >= all ? 100 : int(100 * part / all + 0.5) }
  /Capacity"/ { take("CurrentCapacity", "[0-9]+"); take("MaxCapacity", "[0-9]+"); take("AppleRawMaxCapacity", "[0-9]+")
    take("FullChargeCapacity", "[0-9]+"); take("NominalChargeCapacity", "[0-9]+"); take("DesignCapacity", "[0-9]+") }
  /CycleCount/ { take("CycleCount", "[0-9]+"); take("DesignCycleCount9C", "[0-9]+") }
  /"Temperature"/ { take("Temperature", "-?[0-9]+") }
  /"IsCharging"|"FullyCharged"|"ExternalConnected"/ { take("IsCharging", "(Yes|No)"); take("FullyCharged", "(Yes|No)"); take("ExternalConnected", "(Yes|No)") }
  # The adapter block is the only place a rated wattage lives; anywhere else would be a guess.
  watts == "" && index($0, "\"AdapterDetails\" = ") { s = substr($0, index($0, "\"AdapterDetails\" = ")); if (match(s, /"Watts"=[0-9]+/)) watts = substr(s, RSTART + 8, RLENGTH - 8) }
  END {
    if (!NR) exit
    cur = get("CurrentCapacity"); max = get("MaxCapacity") + 0; if (max <= 0) max = 100
    # Health is what the app shows: the maximum the pack reports over its design capacity. Without
    # both it is "not reported", never a guess.
    now = capacity("AppleRawMaxCapacity"); if (now <= 0) now = capacity("FullChargeCapacity"); if (now <= 0) now = capacity("NominalChargeCapacity")
    design = capacity("DesignCapacity")
    t = get("Temperature")
    print "found=1"
    if (cur != "") print "pct=" percent(cur, max)
    if (now > 0 && design > 0) print "health=" percent(now, design)
    if (t != "") printf "temp=%.1f whole=%.0f\n", t / 100, t / 100
    print "cycles=" get("CycleCount"), "design_cycles=" get("DesignCycleCount9C"), "watts=" watts
    print "charging=" get("IsCharging"), "full=" get("FullyCharged"), "plugged=" get("ExternalConnected")
  }')"
if [ -z "$found" ]; then
  printf 'No battery\n---\nThis Mac has no battery\n'
  exit 0
fi

if [ "$charging" = Yes ]; then glyph='↑' state='charging'
elif [ "$plugged" != Yes ]; then glyph='↓' state='on battery'
elif [ "$full" = Yes ] || [ "${pct:-0}" -ge 100 ]; then glyph='full' state='plugged in, full'
else glyph='AC' state='plugged in, not charging'
fi

if [ -n "$pct" ]; then printf '%s%% %s%s\n---\n' "$pct" "$glyph" "${whole:+ ${whole}°}"; else printf 'Battery ?\n---\n'; fi
if [ -n "$pct" ]; then printf 'Charge: %s%% (%s)\n' "$pct" "$state"; else printf 'Charge: not reported\n'; fi
if [ -n "$health" ]; then printf 'Health: %s%%\n' "$health"; else printf 'Health: not reported\n'; fi
printf 'Cycles: %s%s\n' "${cycles:-not reported}" "${cycles:+${design_cycles:+ of $design_cycles}}"
if [ -n "$temp" ]; then printf 'Battery temperature: %s °C\n' "$temp"; else printf 'Battery temperature: not reported\n'; fi
if [ "$plugged" = No ]; then printf 'Charger: no adapter\n'
elif [ "$plugged" = Yes ] && [ -n "$watts" ]; then printf 'Charger: %s W\n' "$watts"
else printf 'Charger: not reported\n'; fi

# ---------------------------------------------------------------- the app's own recordings
none='nothing recorded yet (Settings › System history)'
dir=${TOPFRAME_CONFIG_DIR:-}
now=$(/bin/date +%s)
today=$(/bin/date +%Y-%m-%d)
midnight=$(/bin/date -j -f '%Y-%m-%d %H:%M:%S' "$today 00:00:00" +%s 2>/dev/null) || midnight=''

secs=''
[ -n "$dir" ] && secs=$(sed -n "s/.*\"$today\":{[^}]*\"batt_s\":\([0-9][0-9]*\).*/\1/p" "$dir/battery_cycles.json" 2>/dev/null)

files=''
if [ -n "$dir" ] && [ -n "$midnight" ] && cd "${TOPFRAME_CACHE:-$HOME}" 2>/dev/null; then
  # A recording is named after its day in UTC. Last night and today are in two of them, or three.
  day=$(((midnight - 3600) / 86400))
  for old in samples-*; do
    [ "${old#samples-}" -ge "$day" ] 2>/dev/null || rm -f "$old"
  done
  while [ "$day" -le "$((now / 86400))" ]; do
    from="$dir/dvr-$day.jsonl" kept="samples-$day"
    day=$((day + 1))
    size=$(/usr/bin/stat -f %z "$from" 2>/dev/null) || continue
    # "@ N" closes every addition: the first N bytes of the recording are done. Without it the last
    # addition was cut short; past the end, the recording was deleted. Both start again.
    at=$(tail -n 1 "$kept" 2>/dev/null)
    case "$at" in '@ '[0-9]*) at=${at#@ } ;; *) at=0 ;; esac
    [ "$at" -le "$size" ] || at=0
    [ "$at" -gt 0 ] || : > "$kept"
    if [ "$at" -lt "$size" ]; then
      tail -c "+$((at + 1))" "$from" | awk '
        function after(s, key,   i) { i = index(s, key); return i ? substr(s, i + length(key)) : "" }
        function upto(s, end,   i) { i = index(s, end); return i ? substr(s, 1, i - 1) : s }
        {
          ts = upto(after(substr($0, 1, 60), "\"ts\":"), ",")
          rest = after(substr($0, 1, 900), "\"battery\":")
          charge = upto(rest, ",")
          if (ts !~ /^[0-9]+$/ || charge !~ /^[0-9]+[.]?[0-9]*$/) next
          busiest = after(rest, "\"top\":{\"cpu\":[{")
          name = upto(after(busiest, "\"name\":\""), "\"")
          gsub(/[|]/, " ", name)
          print ts, charge, upto(after(after(busiest, "\"start_secs\":"), "\"cpu\":"), ",") + 0, name
        }' >> "$kept" && printf '@ %s\n' "$size" >> "$kept"
    fi
    files="$files $kept"
  done
fi

# shellcheck disable=SC2086 # the names hold no spaces
awk -v midnight="${midnight:-0}" -v secs="$secs" -v none="$none" '
  function span(s) { return s >= 3600 ? int(s / 3600) "h " int(s % 3600 / 60) "m" : s >= 60 ? int(s / 60) "m" : int(s) "s" }
  function clock(t) { t = (t - midnight + 86400) % 86400; return sprintf("%02d:%02d", int(t / 3600), int(t % 3600 / 60)) }
  function rate(lost, s) { return sprintf("%.1f%% per hour", lost * 3600 / s) }
  function named(   s) { s = $0; sub(/^[^ ]* [^ ]* [^ ]* /, "", s); return s }
  # A stretch without a gap of 20 minutes is over: the longest one that lost charge is kept.
  function over() { if (last - run >= 3600 && run_c - last_c >= 1 && last - run > best) { best = last - run; best_c = run_c - last_c; best_u = run_u; best_n = run_n } }
  $1 == "@" || $1 <= last { next }   # a mark, or a sample read twice
  {
    if (last >= midnight && last) { seen = 1; if (last_c >= 95) high += $1 - last > 10 ? 10 : $1 - last }
    if ($1 >= midnight - 3600 && $1 <= midnight + 25200) {
      if (!from) { from = $1; from_c = $2 }
      to = $1; to_c = $2
      if ($3 > night_u) { night_u = $3; night_n = named() }
    }
    if ($1 - last > 1200) { over(); run = $1; run_c = $2; run_u = 0; run_n = "" }
    if ($3 > run_u) { run_u = $3; run_n = named() }
    last = $1; last_c = $2
  }
  END {
    over()
    drain = none; busiest = "not recorded"
    if (to - from >= 3600) {
      drain = (from_c - to_c >= 1 ? rate(from_c - to_c, to - from) : "none") " (" clock(from) "-" clock(to) ")"
      if (night_n != "") busiest = sprintf("%s (%d%% CPU)", night_n, night_u)
    } else if (best) {
      drain = rate(best_c, best) " over " span(best)
      if (best_n != "") busiest = sprintf("%s (%d%% CPU)", best_n, best_u)
    }
    print "On battery today: " (secs == "" ? none : span(secs))
    print "At 95% or more today: " (seen ? span(high) : none)
    print "Overnight drain: " drain
    print "Busiest app then: " busiest
  }' ${files:-/dev/null}
exit 0
