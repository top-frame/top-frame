#!/bin/sh
# Power bank test in one command.
#
# Snapshots the Mac, then logs the power bank session while it runs, then snapshots again and
# prints the summary and a before/after comparison. Leave it running and use power bank mode as you
# normally would; it exits by itself when the mode turns off (or after the hour limit).
#
#   scripts/pb-test.sh            # wait up to 12 hours for a session
#   scripts/pb-test.sh 4          # wait up to 4 hours
#
# Results go to $PB_DOCTOR_DIR (default: the temp dir). Need a working Python 3.
set -e
here=$(cd "$(dirname "$0")" && pwd)
hours="${1:-12}"
tmp=${TMPDIR:-/tmp}
DIR="${PB_DOCTOR_DIR:-${tmp%/}/topframe-doctor}"
mkdir -p "$DIR"

echo "Power bank test — this window logs the session and prints how it did."
python3 "$here/pb-doctor.py" --label before --out "$DIR/test-before.json"
python3 "$here/pb-watch.py" --interval 30 --hours "$hours"
python3 "$here/pb-doctor.py" --label after --out "$DIR/test-after.json"
echo
python3 "$here/pb-doctor.py" --compare "$DIR/test-before.json" "$DIR/test-after.json"
