#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0034: run the Kani harnesses under src/ one at a time, each under its
# own time limit, and record the result in docs/verification/kani-run.txt
# (included in docs/CONFORMANCE.md). Exits non-zero unless every expected
# harness reports VERIFICATION:- SUCCESSFUL within the limit: a failed proof,
# a proof stopped by the limit (no verdict) and a harness missing from the
# list or from src/ all fail the run.
#
# Usage: sh scripts/kani_run.sh [harness ...]
#   With no arguments every expected harness runs. With arguments only those
#   run (each must be in the list); the record and the gate cover just them.
#   KANI_HARNESS_TIMEOUT (seconds, default 900) is the per-harness limit.
set -u
# Fail a pipeline when any stage fails, where the shell has the option
# (bash, zsh, ksh, busybox ash and dash 0.5.11+ do; POSIX added it in 2024).
# shellcheck disable=SC3040
if (set -o pipefail) 2>/dev/null; then set -o pipefail; fi
cd "$(dirname "$0")/.." || exit 1
OUT=docs/verification/kani-run.txt
LIMIT=${KANI_HARNESS_TIMEOUT:-900}
mkdir -p docs/verification

# The harnesses this script expects, in run order (module kernels::proofs).
# ADR-0034 amendment: civil_day_round_trip_and_cycle is split into 13 day
# ranges (kernels::CIVIL_CHUNKS) whose union is the original domain.
# civil_seconds_round_trip (s < 0 half), the product_split assertions of
# arithmetic_set_pos_is_exact, weekly_closed_form_is_exact and
# daily_byday_closed_form_is_exact could not be bounded over their full
# domains and have no full-domain harness: they are NOT in this gate. The
# *_weakened harnesses check their assertions on smaller domains (doc
# comments in src/kernels.rs) and are not proofs of the originals.
EXPECTED="
valid_dates_have_days_in_range
month_index_round_trips
skip_day_lands_in_month_or_neighbour
time_of_day_cycle_is_bounded
empty_limit_spans_whole_cycles
civil_day_round_trip_and_cycle_part01
civil_day_round_trip_and_cycle_part02
civil_day_round_trip_and_cycle_part03
civil_day_round_trip_and_cycle_part04
civil_day_round_trip_and_cycle_part05
civil_day_round_trip_and_cycle_part06
civil_day_round_trip_and_cycle_part07
civil_day_round_trip_and_cycle_part08
civil_day_round_trip_and_cycle_part09
civil_day_round_trip_and_cycle_part10
civil_day_round_trip_and_cycle_part11
civil_day_round_trip_and_cycle_part12
civil_day_round_trip_and_cycle_part13
time_of_day_cycle_is_minimal
arithmetic_set_pos_is_exact_set_pos_index_part
civil_seconds_round_trip_non_negative_weakened
arithmetic_set_pos_product_split_small_radices_weakened
arithmetic_set_pos_product_split_max_radices_weakened
weekly_closed_form_is_exact_small_weakened
weekly_closed_form_is_exact_fixed_rule_weakened
"
# Harnesses that use #[kani::stub] and need cargo kani -Z stubbing.
STUBBED="
civil_seconds_round_trip_non_negative_weakened
"

# Every #[kani::proof] function under src/ must be in the list and every
# listed harness must exist, so a harness added, renamed or removed without
# updating this script fails the run.
EXPECTED="$EXPECTED" python3 - <<'PY' || exit 1
import os, pathlib, re, sys
expected = os.environ["EXPECTED"].split()
found = []
for p in sorted(pathlib.Path("src").rglob("*.rs")):
    lines = p.read_text(encoding="utf-8").splitlines()
    for i, line in enumerate(lines):
        if re.match(r"\s*#\[kani::proof\]", line):
            for nxt in lines[i + 1:]:
                m = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)", nxt)
                if m:
                    found.append(m.group(1))
                    break
bad = False
for name in sorted(set(expected) - set(found)):
    print(f"kani_run.sh: listed but not in src/: {name}", file=sys.stderr)
    bad = True
for name in sorted(set(found) - set(expected)):
    print(f"kani_run.sh: in src/ but not listed: {name}", file=sys.stderr)
    bad = True
if len(expected) != len(set(expected)) or len(found) != len(set(found)):
    print("kani_run.sh: duplicate harness name", file=sys.stderr)
    bad = True
sys.exit(1 if bad else 0)
PY

if [ "$#" -gt 0 ]; then
  for h in "$@"; do
    printf '%s\n' "$EXPECTED" | grep -qx "$h" || { echo "kani_run.sh: unknown harness $h" >&2; exit 1; }
  done
  RUN="$*"
else
  RUN=$(printf '%s\n' "$EXPECTED" | grep -v '^$')
fi

UTC=$(python3 -c "import datetime;print(datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))")
LOG=$(mktemp)
BODY=$(mktemp)
trap 'rm -f "$LOG" "$BODY"' EXIT
total=0
ok=0
failed=0
timedout=0
# cargo-kani does not accept --config, so it fetches crates from the
# registry (ADR-0020: "offline" covers cargo builds, not CI tools). Each
# harness runs alone; its exit code is saved before the output is filtered.
for h in $RUN; do
  total=$((total + 1))
  start=$(date +%s)
  if printf '%s\n' "$STUBBED" | grep -qx "$h"; then
    timeout "$LIMIT" cargo kani -p occur --harness "kernels::proofs::$h" --exact -Z stubbing >"$LOG" 2>&1
  else
    timeout "$LIMIT" cargo kani -p occur --harness "kernels::proofs::$h" --exact >"$LOG" 2>&1
  fi
  rc=$?
  wall=$(($(date +%s) - start))
  echo "Checking harness kernels::proofs::$h..." >>"$BODY"
  if [ "$rc" -eq 124 ]; then
    timedout=$((timedout + 1))
    echo "TIMEOUT: no verdict within $LIMIT s (timeout exit 124), no counterexample" >>"$BODY"
    echo "kani_run.sh: $h TIMEOUT after $LIMIT s" >&2
  elif [ "$rc" -eq 0 ] && grep -q "^VERIFICATION:- SUCCESSFUL" "$LOG"; then
    ok=$((ok + 1))
    grep -E "^(VERIFICATION|Verification Time)" "$LOG" >>"$BODY"
    echo "Wall time: ${wall}s" >>"$BODY"
    echo "kani_run.sh: $h VERIFIED (${wall} s)" >&2
  else
    failed=$((failed + 1))
    grep -E "^(VERIFICATION|Verification Time|Failed Checks|error)" "$LOG" >>"$BODY"
    echo "cargo kani exit $rc" >>"$BODY"
    echo "kani_run.sh: $h FAILED (exit $rc)" >&2
  fi
done
{
  echo "Per-harness Kani run (scripts/kani_run.sh), started $UTC, $(uname -srm), $(cargo kani --version 2>/dev/null | head -1)."
  echo "Each harness ran alone: timeout $LIMIT cargo kani -p occur --harness kernels::proofs::<name> --exact (plus -Z stubbing for the stubbed civil_seconds_round_trip_non_negative_weakened)"
  echo "Harnesses named *_weakened check the original assertions on a smaller domain (doc comment in src/kernels.rs); they are not full-domain proofs."
  echo "Not in this run (no full-domain harness, could not be bounded): civil_seconds_round_trip for s < 0, the product_split assertions of arithmetic_set_pos_is_exact, weekly_closed_form_is_exact, daily_byday_closed_form_is_exact."
  echo "A harness stopped by the $LIMIT s limit has no verdict and counts as not verified."
  cat "$BODY"
  echo "Summary: $ok of $total harnesses verified, $failed failures, $timedout not finished within $LIMIT s"
} >"$OUT"
# ADR-0050: no machine-specific paths in the recorded output.
python3 scripts/relpaths.py <"$OUT" >"$OUT.tmp" && mv "$OUT.tmp" "$OUT"
cat "$OUT"
if [ "$ok" -ne "$total" ]; then
  echo "kani_run.sh: FAILED ($ok of $total verified, $failed failed, $timedout timed out)" >&2
  exit 1
fi
