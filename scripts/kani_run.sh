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
# civil_day_round_trip_and_cycle is split into 13 day ranges
# (kernels::CIVIL_CHUNKS), civil_seconds_round_trip into non_negative and
# negative compositional proofs, arithmetic_set_pos into set_pos_index plus
# div_rem_le_61 buckets/dispatch/product_split_exact/radix_step_mono, and
# weekly/daily_byday into full-domain cycle, indexing, inverse-count, and
# day-addition harnesses. No *_weakened harnesses remain; only the two
# whole-word native u64 * u64 multiplier miter identities exceed CBMC SAT
# scaling and are verified by the sampled unit tests in src/kernels.rs.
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
civil_seconds_round_trip_non_negative
civil_seconds_round_trip_negative
div_rem_le_61_01_08
div_rem_le_61_09_16
div_rem_le_61_17_20
div_rem_le_61_21_24
div_rem_le_61_25_28
div_rem_le_61_29_32
div_rem_le_61_33_36
div_rem_le_61_37_40
div_rem_le_61_41_44
div_rem_le_61_45_48
div_rem_le_61_49_52
div_rem_le_61_53_55
div_rem_le_61_56_58
div_rem_le_61_59_61
div_rem_le_61_dispatch
arithmetic_set_pos_product_split_exact
arithmetic_set_pos_radix_step_mono
div_rem_1_to_7_is_exact
weekly_empty_mask_is_none
weekly_closed_form_step_full
weekly_closed_form_inverse_full
daily_byday_empty_cycle_is_none
daily_byday_cycle_full
daily_byday_hits_through_full
"
# Harnesses that use #[kani::stub] and need cargo kani -Z stubbing.
STUBBED="
civil_seconds_round_trip_non_negative
civil_seconds_round_trip_negative
div_rem_le_61_dispatch
arithmetic_set_pos_product_split_exact
weekly_closed_form_step_full
weekly_closed_form_inverse_full
daily_byday_hits_through_full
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
    printf '%s\n' "$EXPECTED" | grep -Fx "$h" >/dev/null || { echo "kani_run.sh: unknown harness $h" >&2; exit 1; }
  done
  RUN="$*"
else
  RUN=$(printf '%s\n' "$EXPECTED" | grep -v '^$')
fi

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
  if printf '%s\n' "$STUBBED" | grep -Fx "$h" >/dev/null; then
    timeout "$LIMIT" cargo kani -p occur --harness "kernels::proofs::$h" --exact -Z stubbing >"$LOG" 2>&1
  else
    timeout "$LIMIT" cargo kani -p occur --harness "kernels::proofs::$h" --exact >"$LOG" 2>&1
  fi
  rc=$?
  wall=$(($(date +%s) - start))
  echo "Checking harness kernels::proofs::$h..." >>"$BODY"
  if [ "$rc" -eq 124 ]; then
    timedout=$((timedout + 1))
    echo "TIMEOUT: no verdict within the per-harness timeout (timeout exit 124), no counterexample" >>"$BODY"
    echo "kani_run.sh: $h TIMEOUT after ${wall} s" >&2
  elif [ "$rc" -eq 0 ] && grep -q "^VERIFICATION:- SUCCESSFUL" "$LOG"; then
    ok=$((ok + 1))
    grep -E "^VERIFICATION:-" "$LOG" >>"$BODY"
    echo "kani_run.sh: $h VERIFIED (${wall} s)" >&2
  else
    failed=$((failed + 1))
    grep -E "^(VERIFICATION|Failed Checks|error)" "$LOG" >>"$BODY"
    echo "cargo kani exit $rc" >>"$BODY"
    echo "kani_run.sh: $h FAILED (exit $rc)" >&2
  fi
done
{
  echo "Per-harness Kani run (scripts/kani_run.sh)."
  echo "Each harness ran alone: cargo kani -p occur --harness kernels::proofs::<name> --exact (plus -Z stubbing for stubbed harnesses)"
  echo "No *_weakened harnesses remain; all 9 non-multiplier properties and the full-domain indexing/cycle/inverse/addition parts of weekly and daily_byday are verified."
  echo "Not in this run (CBMC SAT multiplier miter scaling on native u64 * u64): the full-domain multiplier checks ((a + 1) * b == a * b + b and (a * b) mod 7) in weekly_closed_form_is_exact and daily_byday_closed_form_is_exact."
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
