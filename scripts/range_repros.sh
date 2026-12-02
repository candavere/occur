#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0052, ADR-0054, ADR-0055, ADR-0056: run every range-end, RSCALE and
# override reproduction through the release CLI and print a transcript:
# the command, its exit status, the instance count, the first and last
# instance, the elapsed time and standard error. Each case must end in
# values, a typed error or a reported range end, never a panic (exit 101)
# or an internal error (exit 4; exit 3 is the step budget, ADR-0063).
# Usage: scripts/range_repros.sh [OCCUR]
# (default: build and use the release binary). Exits 1 if any case
# panicked or timed out.
set -u
cd "$(dirname "$0")/.." || exit 1
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
BIN=${1:-}
if [ -z "$BIN" ]; then
  cargo build $OFFLINE --release -p occur-cli >/dev/null 2>&1 || { echo "build failed"; exit 1; }
  BIN="$TARGET_DIR/release/occur"
fi
FAIL=0
OUT=$(mktemp)
ERR=$(mktemp)
run() {
  # ADR-0062: portable time limit and timing (no GNU timeout or date +%N).
  # POSIX sh: no `local`, so the names are unique to this function.
  run_res=$(python3 scripts/timed.py 120 "$OUT" "$ERR" "$BIN" "$@")
  rc=${run_res%% *}
  ms=${run_res##* }
  printf '$ occur'
  printf " '%s'" "$@"
  printf '\n  exit %s, %s instances, %s ms\n' "$rc" "$(wc -l <"$OUT" | tr -d ' ')" "$ms"
  [ -s "$OUT" ] && printf '  first %s\n  last  %s\n' "$(head -n 1 "$OUT")" "$(tail -n 1 "$OUT")"
  [ -s "$ERR" ] && sed 's/^/  stderr: /' "$ERR" | head -n 3
  case $rc in 0|1|2|3) ;; *) FAIL=1 ;; esac
}
D=VALUE=DATE:20260217
echo "# A1: ICU4X year range"
for c in HEBREW ETHIOAA BUDDHIST CHINESE DANGI JAPANESE ETHIOPIC COPTIC PERSIAN INDIAN ROC ISLAMIC-CIVIL GREGORIAN; do
  run --dtstart $D --rrule "RSCALE=$c;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1" --limit 0
done
run --dtstart $D --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=8000' --limit 0
run --dtstart $D --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;UNTIL=99991231' --limit 0
for r in 'RSCALE=HEBREW;FREQ=YEARLY;INTERVAL=5000;COUNT=1' 'RSCALE=CHINESE;FREQ=YEARLY;INTERVAL=8000;COUNT=1' \
         'RSCALE=ETHIOAA;FREQ=YEARLY;INTERVAL=2500;COUNT=1' 'RSCALE=CHINESE;FREQ=MONTHLY;INTERVAL=96000;COUNT=1'; do
  run --dtstart $D --rrule "$r" --limit 0
done
run --dtstart VALUE=DATE:62300101 --rrule 'RSCALE=HEBREW;FREQ=DAILY;BYMONTHDAY=1' --limit 0
echo
echo "# A2: THISANDFUTURE override past jiff's largest instant"
run --dtstart TZID=Pacific/Honolulu:20260102T100000 --rrule 'FREQ=DAILY;COUNT=3' --rdate 99991231T230000Z \
    --override '20260102T200000Z=20260102T210000Z;THISANDFUTURE' --limit 0
echo
echo "# A3: the end of the supported range"
run --dtstart 20260101T090000 --rrule FREQ=YEARLY --limit 0
run --dtstart 20260101T090000 --rrule 'FREQ=YEARLY;COUNT=10000' --limit 0
run --dtstart 20260101T090000 --rrule FREQ=YEARLY --nth 7973
run --dtstart 20260101T090000 --rrule FREQ=YEARLY --nth 7974
run --dtstart 99991230T000000 --rrule FREQ=HOURLY --limit 0
run --dtstart TZID=Pacific/Honolulu:99991230T000000 --rrule FREQ=HOURLY --limit 0
run --dtstart TZID=Pacific/Kiritimati:99991230T000000 --rrule FREQ=HOURLY --limit 0
run --dtstart TZID=Pacific/Honolulu:99991230T120000 --rrule FREQ=HOURLY --limit 0
run --dtstart TZID=Pacific/Honolulu:99991230T130000 --rrule FREQ=HOURLY --limit 0
run --dtstart 99991231T235959Z --rrule FREQ=SECONDLY --limit 0
echo
echo "# A5: cursor and oracle on RSCALE leap-month rules"
run --dtstart $D --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;BYDAY=WE;COUNT=4' --limit 0
run --dtstart $D --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;BYDAY=WE;COUNT=4' \
    --strategy oracle --horizon 30000101T000000 --limit 0
run --dtstart VALUE=DATE:92780524 --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=4L;BYDAY=TU' --limit 0
run --dtstart VALUE=DATE:92780524 --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=4L;BYDAY=TU' \
    --strategy oracle --horizon 99991231T235959 --limit 0
echo
echo "# A6: MONTHLY RSCALE"
run --dtstart $D --rrule 'RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L' --limit 0
run --dtstart $D --rrule 'RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L' --limit 40
run --dtstart VALUE=DATE:90000101 --rrule 'RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L' --limit 0
echo
echo "# Round 7 (B1, B6): step budget and never-matching RSCALE rules"
run --nth 18446744073709551615 'DTSTART;TZID=America/New_York:20260101T090000' 'RRULE:RSCALE=GREGORIAN;FREQ=SECONDLY;COUNT=4294967295'
run --nth 9223372036854775808 'DTSTART;TZID=America/New_York:20260101T090000' 'RRULE:RSCALE=GREGORIAN;FREQ=SECONDLY;COUNT=4294967295'
run --nth 1000000 'DTSTART;TZID=America/New_York:20260101T090000' 'RRULE:FREQ=SECONDLY'
run --nth 100000000 'DTSTART;TZID=America/New_York:20260101T090000' 'RRULE:FREQ=SECONDLY'
run --limit 0 'DTSTART:20260101T090000' 'RRULE:RSCALE=HEBREW;FREQ=MINUTELY;INTERVAL=7;BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR'
rm -f "$OUT" "$ERR"
exit $FAIL
