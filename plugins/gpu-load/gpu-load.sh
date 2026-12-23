#!/bin/sh
# GPU utilisation and cores from the IO Registry. Read-only, no root, no network.
#
# `ioreg -r -c IOAccelerator` exposes a PerformanceStatistics dictionary with the device, renderer
# and tiler utilisation percentages, plus the GPU model, core count and in-use memory. On a Mac
# that exposes no such node the rows degrade honestly rather than guessing a number.
set -u

raw=$(/usr/sbin/ioreg -r -c IOAccelerator -d 1 -w0 2>/dev/null || true)
[ -n "$raw" ] || raw=$(/usr/sbin/ioreg -r -c AGXAccelerator -d 1 -w0 2>/dev/null || true)

printf '%s\n' "$raw" | awk '
  # The first value of a key: a number, "text", or <"text"> on Intel Macs.
  function take(key,   s) {
    if (key in got || !match($0, "\"" key "\" *= *[<]?\"?[^\",<>}]+")) return
    s = substr($0, RSTART, RLENGTH); sub(/^"[^"]*" *= *[<]?"?/, "", s); got[key] = s
  }
  function row(label, key, unit) { print label ": " (key in got ? got[key] unit : "not reported") }
  { take("model"); take("gpu-core-count"); take("Device Utilization %"); take("Renderer Utilization %"); take("Tiler Utilization %"); take("In use system memory") }
  END {
    use = "Device Utilization %"; mem = "In use system memory"
    print "GPU " (use in got ? got[use] "%" : "n/a")
    print "---"
    row("GPU", "model", "gpu-core-count" in got ? " (" got["gpu-core-count"] " cores)" : "")
    row("Utilisation", use, "%")
    row("Renderer", "Renderer Utilization %", "%")
    row("Tiler", "Tiler Utilization %", "%")
    if (mem in got) { b = got[mem] + 0; got[mem] = b >= 1073741824 ? sprintf("%.1f GB", b / 1073741824) : sprintf("%.0f MB", b / 1048576) }
    row("In use memory", mem, "")
  }'
exit 0
