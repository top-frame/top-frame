#!/bin/bash
# What the private assertion really does, without Top Frame in between.
. .github/hide-probe/setup.sh
cd "$W"
echo "== who is on the bar before anything is hidden"
look empty
start_items; look items-started
SYS=0,1,2,3,4,5,6,7,8
ALL=probe.a,probe.b,probe.c,probe.d,probe.e,probe.g.helper,probe.g.main,probe.h,probe.y,probe.z
NOA=${ALL#probe.a,}
L="run $W/look"
echo "== 1. everything allowed: whatever is missing cannot be kept by the allow-list"
./assess "on x $SYS $ALL" "wait 1500" "$L 201-all-allowed" "off x" "wait 1500" "$L 202-released"
echo "== 2. allow all but a, then allow a again without releasing"
./assess "on x $SYS $NOA" "wait 1500" "$L 211-without-a" "on y $SYS $ALL" "off x" "wait 1500" "$L 212-a-allowed-again" "wait 3000" "$L 213-a-later" "off y" "wait 1500" "$L 214-released"
echo "== 3. release and hide again after 0, 100, 300, 700 ms"
for ms in 0 100 300 700; do
  ./assess "on x $SYS $NOA" "wait 1500" "off x" "wait $ms" "on y $SYS $ALL" "wait 1800" "$L 22$ms-back-after-$ms" "off y" "wait 1200"
done
echo "== 4. a second assertion while the first is live: a hidden by one, b by the other"
NOB=${ALL/probe.b,/}
./assess "on x $SYS $NOA" "wait 1200" "on y $SYS $NOB" "wait 1500" "$L 231-both-live" "off x" "wait 1500" "$L 232-first-gone" "off y" "wait 1200"
./assess "on x $SYS $NOA" "wait 1200" "on y $SYS $NOB" "off x" "wait 1500" "$L 233-swapped-at-once" "off y" "wait 1200"
echo "== 5. ids in another case, unknown ids, a long list"
UP=$(tr a-z A-Z <<<"$ALL"); MANY=$ALL$(printf ',com.example.app%d' $(seq 600))
./assess "on x $SYS $UP" "wait 1500" "$L 241-upper-case" "off x" "wait 1200"
./assess "on x $SYS $MANY" "wait 1500" "$L 242-600-more-ids" "off x" "wait 1200"
echo "== 6. an app that starts while hiding is on: y was allowed, z was not"
NOZ=${ALL%,probe.z}
./assess "on x $SYS $NOZ" "wait 1200" "run (/Applications/ProbeY.app/Contents/MacOS/probe & $W/loose/ProbeZ.app/Contents/MacOS/probe &) >/dev/null 2>&1" "wait 3000" "$L 251-y-and-z-started" "on y $SYS $ALL" "off x" "wait 1500" "$L 252-z-allowed-now" "off y" "wait 1500" "$L 253-released"
echo "== 7. system items only, nothing else"
./assess "on x $SYS" "wait 1500" "$L 261-no-apps" "off x" "wait 1200"
finish
