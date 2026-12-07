#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0042: run every cargo-fuzz target for a fixed time and record the real
# libFuzzer summary in docs/verification/fuzz-run.txt (included in
# docs/CONFORMANCE.md). Needs nightly + cargo-fuzz. A crash lands in
# fuzz/artifacts/<target>/; once fixed, copy the reproducer into
# fuzz/seeds/<target>/, where it is replayed on stable by
# tests/fuzz_regressions.rs (crates/occur-icu/tests/fuzz_range_end.rs for
# the range_end target, ADR-0052). Usage: scripts/fuzz_run.sh [SECS]
# [RANGE_END_SECS] [LIMITS_SECS]; range_end and limits default to at least
# 600 s: range_end targets the end of the supported range where a panic once
# hid, and limits is the uncapped differential (ADR-0061, ADR-0063). Exits
# non-zero when any target crashes, times out or runs out of memory (any
# non-zero libFuzzer exit), after writing the report.
set -u
# Fail a pipeline when any stage fails, where the shell has the option
# (bash, zsh, ksh, busybox ash and dash 0.5.11+ do; POSIX added it in 2024).
# shellcheck disable=SC3040
if (set -o pipefail) 2>/dev/null; then set -o pipefail; fi
cd "$(dirname "$0")/.." || exit 1
SECS=${1:-60}
RANGE_SECS=${2:-$(( SECS > 600 ? SECS : 600 ))}
LIMITS_SECS=${3:-$(( SECS > 600 ? SECS : 600 ))}
OUT=docs/verification/fuzz-run.txt
mkdir -p docs/verification
# Keep the full log of every target: CI uploads this directory on failure.
LOGDIR=${FUZZ_LOG_DIR:-fuzz/smoke-logs}
mkdir -p "$LOGDIR"
UTC=$(python3 -c "import datetime;print(datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))")
{
  echo "cargo-fuzz, ${SECS}s per target (range_end ${RANGE_SECS}s, limits ${LIMITS_SECS}s), started $UTC, $(uname -srm)"
  cargo +nightly --version
} >"$OUT"
# ADR-0061: limits is the uncapped cursor/oracle/nth differential.
# End state: cursor_parity (access calls against the cursor), compat (the
# parse options; a placeholder until Compat exists) and cartesian_dos (huge
# BYxxx products within the step budget).
FAILED=""
for t in parse expand codec slow range_end limits cursor_parity compat cartesian_dos; do
  mkdir -p "fuzz/corpus/$t"
  # Committed seeds (every range-end reproduction) start the corpus.
  if [ -d "fuzz/seeds/$t" ]; then cp -n fuzz/seeds/"$t"/* "fuzz/corpus/$t/" 2>/dev/null || true; fi
  t_secs=$SECS
  [ "$t" = range_end ] && t_secs=$RANGE_SECS
  [ "$t" = limits ] && t_secs=$LIMITS_SECS
  log="$LOGDIR/$t.log"
  # The time-budget targets run uninstrumented by a sanitizer (ADR-0010):
  # slow and cartesian_dos assert wall-clock bounds.
  san=address
  [ "$t" = slow ] && san=none
  [ "$t" = cartesian_dos ] && san=none
  # limits makes up to 16 calls per input, each allowed the library's
  # default step budget (2,000,000 periods, ADR-0063). Before 0.1.0 a
  # never-matching MINUTELY input took 0.8 s in release and over 10 s under
  # the address sanitizer, so this target gets 120 s per input instead of
  # lowering the budget the differential runs with.
  per_input=10
  [ "$t" = limits ] && per_input=120
  (cd fuzz && cargo +nightly fuzz run --sanitizer "$san" "$t" "corpus/$t" -- \
      -max_total_time="$t_secs" -max_len=512 -timeout="$per_input" -rss_limit_mb=2048) >"$log" 2>&1
  rc=$?
  if [ "$rc" -ne 0 ]; then
    FAILED="$FAILED $t"
    # Evidence first: the log was kept, and a crash is copied out of the
    # gitignored artifact directory so CI can upload it.
    echo "fuzz_run.sh: $t exited $rc; last 80 lines of $log:" >&2
    tail -n 80 "$log" >&2 || true
    if [ -d "fuzz/artifacts/$t" ]; then
      mkdir -p "fuzz/failures/$t"
      cp -R "fuzz/artifacts/$t/." "fuzz/failures/$t/" || true
    fi
  fi
  {
    echo
    echo "== $t (exit $rc)"
    grep -E "^(Done [0-9]+ runs|==[0-9]+== ERROR|SUMMARY|Test unit written|error)" "$log" || true
  } >>"$OUT"
done
# ADR-0050: no machine-specific paths in the recorded output.
python3 scripts/relpaths.py <"$OUT" >"$OUT.tmp" && mv "$OUT.tmp" "$OUT"
cat "$OUT"
if [ -n "$FAILED" ]; then
  echo "fuzz_run.sh: FAILED:$FAILED" >&2
  exit 1
fi
