#!/bin/sh
# Memory free percentage, with wired, compressed and app memory. Read-only, no root, no network.
#
# The free figure comes from `memory_pressure -Q`, which reports the system-wide free percentage
# that already accounts for purgeable and compressed memory - the honest pressure number, not just
# free pages over total. vm_stat supplies the breakdown, hw.memsize the total.
set -u

{ /usr/bin/memory_pressure -Q; /usr/bin/vm_stat; /usr/sbin/sysctl hw.memsize; } 2>/dev/null | awk '
  # Binary units, the way macOS reports memory.
  function size(b) { return b >= 1073741824 ? sprintf("%.1f GB", b / 1073741824) : sprintf("%.0f MB", b / 1048576) }
  function row(label, pages) { print label ": " (page && pages != "" ? size(pages * page) : "not reported") }
  /memory free percentage:/ { free = $NF + 0 }                       # "54%"
  match($0, /page size of [0-9]+ bytes/) { page = substr($0, RSTART + 13) + 0 }
  /^Pages free:/ { unused = $NF + 0 }                                # "12345."
  /^Pages wired down:/ { wired = $NF + 0 }
  /^Pages occupied by compressor:/ { packed = $NF + 0 }
  /^Anonymous pages:/ { apps = $NF + 0 }
  /^hw.memsize:/ { total = $2 + 0 }
  END {
    # Without memory_pressure: the free pages over the total.
    if (free == "" && page && unused != "" && total) free = int(100 * unused * page / total)
    print (free == "" ? "Mem n/a" : "Mem " free "% free")
    print "---"
    print "Free: " (free == "" ? "not reported - memory_pressure and vm_stat both failed" : free "%")
    print "Total: " (total ? size(total) : "not reported")
    row("Wired", wired); row("Compressed", packed); row("App memory", apps)
  }'
exit 0
