#!/bin/sh
# Thermal pressure and CPU temperature from what macOS exposes without root.
# A sensor that is not exposed prints "not reported" - never a guessed number.

pressure=''
temp=''
temp_note=''

# Thermal pressure: a sysctl when the kernel offers one, else `pmset -g therm`.
tp=$(/usr/sbin/sysctl -n kern.thermal_pressure 2>/dev/null || true)
if [ -n "$tp" ]; then
  pressure="$tp"
fi

if [ -z "$pressure" ]; then
  pmset_out=$(/usr/bin/pmset -g therm 2>/dev/null || true)
  if [ -n "$pmset_out" ]; then
    # Intel Macs print CPU_Speed_Limit when the CPU is being throttled for heat.
    limit=$(printf '%s\n' "$pmset_out" | sed -n 's/.*CPU_Speed_Limit *= *\([0-9][0-9]*\).*/\1/p' | head -1)
    if [ -n "$limit" ]; then
      pressure="$limit% CPU speed limit"
    elif printf '%s\n' "$pmset_out" | grep -q 'No thermal warning level has been recorded'; then
      pressure='nominal (no warning level recorded)'
    fi
  fi
fi

# CPU temperature: the only non-root sources are Intel xcpm levels, which are levels and not
# degrees, so they are labelled as such. On Apple silicon there is no non-root source at all.
for oid in machdep.xcpm.cpu_thermal_level machdep.xcpm.gpu_thermal_level; do
  v=$(/usr/sbin/sysctl -n "$oid" 2>/dev/null || true)
  if [ -n "$v" ]; then
    temp="$v"
    temp_note='macOS level, not degrees Celsius'
    break
  fi
done

if [ -n "$pressure" ]; then
  printf 'Thermal: %s\n' "$pressure"
else
  printf 'Thermal: not reported\n'
fi

printf -- '---\n'
if [ -n "$pressure" ]; then
  printf 'Thermal pressure: %s\n' "$pressure"
else
  printf 'Thermal pressure: not reported - pmset cannot read it inside the plugin sandbox\n'
fi
if [ -n "$temp" ]; then
  printf 'CPU temperature: %s (%s)\n' "$temp" "$temp_note"
else
  printf 'CPU temperature: not reported - macOS exposes no CPU temperature without root\n'
fi
