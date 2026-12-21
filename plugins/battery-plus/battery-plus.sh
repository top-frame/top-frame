#!/bin/sh
# battery-plus - charge, health, cycles, temperature and charger watts from the IO Registry,
# plus the overnight drain and time-at-95% that Top Frame recorded over time.
#
# Live values come only from `ioreg` (read-only IO Registry, no root, no network). The two history
# rows come from files Top Frame writes in its own data directory, read-only through the manifest's
# `data` permission: `battery_cycles.json` (measured seconds on battery per day) and `dvr-<day>.jsonl`
# (10-second charge samples with the busiest process). Nothing here is ever written.

raw=$(/usr/sbin/ioreg -r -c AppleSmartBattery -l 2>/dev/null || true)

if [ -z "$raw" ]; then
  printf 'Batt n/a\n'
  printf -- '---\n'
  printf 'No battery on this Mac\n'
  exit 0
fi

# First integer for a key; matches both `"K" = 1` and the compact `"K"=1` inside nested dicts.
num() {
  printf '%s\n' "$raw" | sed -n "s/.*\"$1\" *= *\([-0-9][0-9]*\).*/\1/p" | head -1
}
# First Yes/No for a boolean key.
flag() {
  printf '%s\n' "$raw" | sed -n "s/.*\"$1\" *= *\([A-Za-z][A-Za-z]*\).*/\1/p" | head -1
}
# Seconds as `3h 12m`, `47m` or `9s`.
hm() {
  if [ "${1:-0}" -ge 3600 ]; then
    printf '%dh %dm' "$(($1 / 3600))" "$((($1 % 3600) / 60))"
  elif [ "${1:-0}" -ge 60 ]; then
    printf '%dm' "$(($1 / 60))"
  else
    printf '%ds' "${1:-0}"
  fi
}

cur=$(num CurrentCapacity)
max=$(num MaxCapacity)
cycles=$(num CycleCount)
design_cycles=$(num DesignCycleCount9C)
raw_max=$(num AppleRawMaxCapacity)
[ -n "$raw_max" ] || raw_max=$(num FullChargeCapacity)
[ -n "$raw_max" ] || raw_max=$(num NominalChargeCapacity)
design=$(num DesignCapacity)
temp100=$(num Temperature)
# The adapter block is the only place a rated wattage lives; anywhere else would be a guess.
watts=$(printf '%s\n' "$raw" | sed -n 's/.*"AdapterDetails" = {.*"Watts"=\([0-9][0-9]*\).*/\1/p' | head -1)
charging=$(flag IsCharging)
fully=$(flag FullyCharged)
plugged=$(flag ExternalConnected)

pct=''
if [ -n "$cur" ]; then
  if [ -n "$max" ] && [ "$max" -gt 100 ]; then
    pct=$(awk -v c="$cur" -v m="$max" 'BEGIN{printf "%d", 100 * c / m + 0.5}')
  else
    pct=$cur
  fi
fi

# Health is what the app shows: the pack's own maximum over its design capacity (94% on a Mac
# whose top-level MaxCapacity reads 100). Absent capacities mean "not reported", never a guess.
health=''
if [ -n "$raw_max" ] && [ -n "$design" ] && [ "$design" -gt 0 ]; then
  health=$(awk -v r="$raw_max" -v d="$design" 'BEGIN{printf "%d", 100 * r / d + 0.5}')
fi

temp=''
temp_whole=''
if [ -n "$temp100" ]; then
  temp=$(awk -v t="$temp100" 'BEGIN{printf "%.1f", t / 100}')
  temp_whole=$(awk -v t="$temp100" 'BEGIN{printf "%d", t / 100 + 0.5}')
fi

glyph=''
state=''
if [ "$charging" = Yes ]; then
  glyph='↑'
  state='charging'
elif [ "$plugged" = Yes ]; then
  if [ "$fully" = Yes ] || { [ -n "$pct" ] && [ "$pct" -ge 100 ]; }; then
    glyph='full'
    state='plugged in, full'
  else
    glyph='AC'
    state='plugged in, not charging'
  fi
else
  glyph='↓'
  state='on battery'
fi

if [ -n "$pct" ] && [ -n "$temp_whole" ]; then
  printf '%s%% %s %s°\n' "$pct" "$glyph" "$temp_whole"
elif [ -n "$pct" ]; then
  printf '%s%% %s\n' "$pct" "$glyph"
else
  printf 'Batt n/a\n'
fi

# ---------------------------------------------------------------- the app's own recordings
# The app gives the plugin a fixed PATH and no readable localtime, so `date` here answers in UTC.
# Every day boundary is therefore taken from the recordings themselves, never from a guessed clock.
dir=${TOPFRAME_CONFIG_DIR:-}
nohist='history not available yet - Top Frame needs to have recorded some'
now=$(date +%s 2>/dev/null || true)

# Time on battery today: battery_cycles.json keeps the measured seconds per local day, and the app
# appends one row per day, so the last date in the file is the day it most recently recorded.
batt_txt=$nohist
if [ -n "$dir" ] && [ -f "$dir/battery_cycles.json" ]; then
  body=$(cat "$dir/battery_cycles.json" 2>/dev/null || true)
  key=$(printf '%s' "$body" | sed -n 's/.*"\([0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\)":{.*/\1/p')
  if [ -n "$key" ]; then
    day=$(printf '%s' "$body" | sed -n "s/.*\"$key\":{\([^}]*\)}.*/\1/p")
    secs=$(printf '%s\n' "$day" | sed -n 's/.*"batt_s":\([0-9][0-9]*\).*/\1/p')
    [ -n "$secs" ] && batt_txt=$(hm "$secs")
  fi
fi

# Charge samples, `ts charge` per DVR bucket, plus the busiest process in each bucket. `latest` is
# the newest segment, the app's current day, used for the time-at-95% row.
samples=''
tops=''
latest=''
if [ -n "$dir" ]; then
  for f in "$dir"/dvr-*.jsonl; do
    [ -f "$f" ] || continue
    latest=$f
    # Command substitution strips the trailing newline, so put one back: two daily files must not
    # glue the last record of one onto the first record of the next (Astra F11).
    samples="$samples$(sed -n 's/.*"ts":\([0-9][0-9]*\).*"battery":\([0-9][0-9]*\)\([.][0-9]*\)\{0,1\}.*/\1 \2\3/p' "$f" 2>/dev/null)
"
    tops="$tops$(awk '
      function after(s, k,   i) { i = index(s, k); return i ? substr(s, i + length(k)) : "" }
      function upto(s, ch,   i) { i = index(s, ch); return i ? substr(s, 1, i - 1) : s }
      index($0, "\"top\":{\"cpu\":[{\"pid\":") == 0 { next }
      {
        ts = upto(after($0, "\"ts\":"), ",")
        name = upto(after($0, "\"name\":\""), "\"")
        cpu = upto(after(after($0, "\"start_secs\":"), "\"cpu\":"), ",")
        gsub(/\|/, " ", name)
        if (ts != "" && cpu != "") print ts "|" name "|" cpu
      }
    ' "$f" 2>/dev/null)
"
  done
fi

overnight=$nohist
at95=$nohist
topline='not recorded'

# Time at 95%+ "today": the newest DVR segment is the app's current day, so count only its samples.
if [ -n "$latest" ]; then
  s95=$(sed -n 's/.*"ts":\([0-9][0-9]*\).*"battery":\([0-9][0-9]*\)\([.][0-9]*\)\{0,1\}.*/\1 \2\3/p' "$latest" 2>/dev/null | awk '
    NF >= 2 { n++; T[n] = $1 + 0; C[n] = $2 + 0 }
    END { if (n < 2) exit; s = 0; for (i = 1; i < n; i++) if (C[i] >= 95) { g = T[i+1] - T[i]; if (g > 10) g = 10; s += g } print s }')
  [ -n "$s95" ] && at95=$(hm "$s95")
fi

if [ -n "$samples" ]; then
  # Prefer the last night, 23:00 -> 07:00 local, but only when the sandbox actually exposes local
  # time (`date` answers in UTC otherwise). Fall back to the longest gap-free stretch that really
  # lost charge. Either way the number comes from recorded samples.
  today=$(date +%Y-%m-%d 2>/dev/null || true)
  localmid=$(date -j -f "%Y-%m-%d %H:%M:%S" "$today 00:00:00" "+%s" 2>/dev/null || true)
  utcmid=$(date -u -j -f "%Y-%m-%d %H:%M:%S" "$today 00:00:00" "+%s" 2>/dev/null || true)
  if [ -n "$localmid" ] && [ "$localmid" != "$utcmid" ]; then
    wstart=$((localmid - 3600)); wend=$((localmid + 25200)); win=night
    [ -n "$now" ] && [ "$now" -lt "$wend" ] && wend=$now
  else
    wstart=0; wend=0; win=run
  fi
  picked=$(printf '%s\n' "$samples" | awk -v start="$wstart" -v end="$wend" -v win="$win" '
    NF >= 2 { n++; T[n] = $1 + 0; C[n] = $2 + 0 }
    END {
      if (win == "night") {
        f = 0
        for (i = 1; i <= n; i++) if (T[i] >= start && T[i] <= end) {
          if (!f) { f = 1; a = T[i]; ca = C[i] }
          b = T[i]; cb = C[i]
        }
        if (f && b - a >= 3600 && ca - cb >= 1) { printf "night %d %d %.4f %.4f\n", a, b, ca, cb; exit }
      }
      best = 0
      i = 1
      while (i <= n) {
        j = i
        while (j + 1 <= n && T[j+1] - T[j] <= 1200) j++
        if (T[j] - T[i] >= 3600 && C[i] - C[j] >= 1 && T[j] - T[i] > best) { best = T[j] - T[i]; a = T[i]; b = T[j]; ca = C[i]; cb = C[j] }
        i = j + 1
      }
      if (best > 0) printf "run %d %d %.4f %.4f\n", a, b, ca, cb
      else printf "none 0 0 0 0\n"
    }')
  kind=$(printf '%s\n' "$picked" | awk 'NR==1{print $1}')
  if [ "$kind" = night ] || [ "$kind" = run ]; then
    wa=$(printf '%s\n' "$picked" | awk 'NR==1{print $2}')
    wb=$(printf '%s\n' "$picked" | awk 'NR==1{print $3}')
    ca=$(printf '%s\n' "$picked" | awk 'NR==1{print $4}')
    cb=$(printf '%s\n' "$picked" | awk 'NR==1{print $5}')
    rate=$(awk -v a="$wa" -v b="$wb" -v x="$ca" -v y="$cb" 'BEGIN{printf "%.1f", (x - y) / ((b - a) / 3600)}')
    if [ "$kind" = night ]; then
      span=$(printf '%s-%s' "$(date -r "$wa" +%H:%M 2>/dev/null)" "$(date -r "$wb" +%H:%M 2>/dev/null)")
      overnight="$rate %/h (overnight, $span)"
    else
      overnight="$rate %/h over $(hm "$((wb - wa))")"
    fi
    if [ -n "$tops" ]; then
      top=$(printf '%s\n' "$tops" | awk -F'|' -v a="$wa" -v b="$wb" '
        { if ($1 + 0 >= a && $1 + 0 <= b) { c = $3 + 0; if (c > best) { best = c; nm = $2 } } }
        END { if (best > 0) printf "%s (%d%% CPU)", nm, best }')
      [ -n "$top" ] && topline=$top
    fi
  fi
fi

# ---------------------------------------------------------------- the dropdown
printf -- '---\n'
if [ -n "$pct" ]; then
  printf 'Charge: %s%% (%s)\n' "$pct" "$state"
else
  printf 'Charge: not reported\n'
fi
if [ -n "$health" ]; then
  printf 'Health: %s%%\n' "$health"
else
  printf 'Health: not reported\n'
fi
if [ -n "$cycles" ] && [ -n "$design_cycles" ]; then
  printf 'Cycles: %s of %s\n' "$cycles" "$design_cycles"
elif [ -n "$cycles" ]; then
  printf 'Cycles: %s\n' "$cycles"
else
  printf 'Cycles: not reported\n'
fi
if [ -n "$temp" ]; then
  printf 'Battery temperature: %s °C\n' "$temp"
else
  printf 'Battery temperature: not reported - this Mac exposes no pack sensor to a plugin\n'
fi
if [ "$plugged" = Yes ]; then
  if [ -n "$watts" ]; then
    printf 'Charger: %s W\n' "$watts"
  else
    printf 'Charger: not reported\n'
  fi
elif [ -n "$plugged" ]; then
  printf 'Charger: no adapter\n'
else
  printf 'Charger: not reported - no adapter state from the IO Registry\n'
fi
printf 'On battery today: %s\n' "$batt_txt"
printf 'At 95%%+ today: %s\n' "$at95"
printf 'Overnight drain: %s\n' "$overnight"
printf 'Top drainer: %s\n' "$topline"
