#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0042: run every cargo-fuzz target and record the result in
# docs/verification/fuzz-run.txt (included in docs/CONFORMANCE.md).
# Needs nightly + cargo-fuzz. A crash lands in fuzz/artifacts/<target>/;
# once fixed, copy the reproducer into fuzz/seeds/<target>/, where it is
# replayed on stable by tests/fuzz_regressions.rs (crates/occur-icu/tests/
# fuzz_range_end.rs for the range_end target, ADR-0052).
#
# The default mode is a deterministic smoke: each target first replays its
# committed seeds (fuzz/seeds/<target>/) with a fixed seed, then runs a
# fixed number of fresh cases from those seeds. Run counts are capped so
# the whole smoke finishes in about the time the previous time-boxed run
# took, using the throughput recorded in docs/verification/fuzz-run.txt
# (limits ~0.5 exec/s, range_end ~43 exec/s, the rest thousands per second).
# FUZZ_MODE=time switches to a seeded time-boxed run (used by
# .github/workflows/fuzz-nightly.yml); FUZZ_SEED and FUZZ_TIME_SECS override
# the seed and the per-target budget; FUZZ_TOOLCHAIN pins the toolchain (the CI
# gate sets nightly-2026-12-07). The gate mode never reads the wall
# clock, so regenerating the report gives the same bytes.
# Exits non-zero when any target crashes, times out or runs out of memory
# (any non-zero libFuzzer exit), after writing the report.
set -u
# Fail a pipeline when any stage fails, where the shell has the option
# (bash, zsh, ksh, busybox ash and dash 0.5.11+ do; POSIX added it in 2024).
# shellcheck disable=SC3040
if (set -o pipefail) 2>/dev/null; then set -o pipefail; fi
cd "$(dirname "$0")/.." || exit 1
OUT=docs/verification/fuzz-run.txt
mkdir -p docs/verification
# Keep the full log of every target: CI uploads this directory on failure.
LOGDIR=${FUZZ_LOG_DIR:-fuzz/smoke-logs}
# Scratch corpus; removed first so leftovers cannot perturb a run.
WORK=${FUZZ_WORK_DIR:-fuzz/smoke-corpus}
rm -rf "$WORK"
mkdir -p "$LOGDIR" "$WORK"
WORK_ABS=$(CDPATH='' cd "$WORK" && pwd)
trap 'rm -rf "$WORK"' EXIT
MODE=${FUZZ_MODE:-runs}
TIME_SECS=${FUZZ_TIME_SECS:-600}
SEED=${FUZZ_SEED:-20240317}
TC=${FUZZ_TOOLCHAIN:-nightly}

fails=""

fresh_runs() {
  case "$1" in
    parse)         echo 1000000 ;;
    expand)        echo 800000 ;;
    codec)         echo 1000000 ;;
    slow)          echo 1000000 ;;
    range_end)     echo 3000 ;;
    limits)        echo 60 ;;
    cursor_parity) echo 100000 ;;
    compat)        echo 50000 ;;
    cartesian_dos) echo 100000 ;;
    *)             echo 10000 ;;
  esac
}

# run_phase <target> <phase> <corpus> <fresh-runs> <sanitizer> <per-input>
run_phase() {
  t=$1; phase=$2; corpus=$3; n=$4; san=$5; per_input=$6
  log="$LOGDIR/$t-$phase.log"
  if [ "$MODE" = time ]; then
    set -- -timeout="$per_input" -rss_limit_mb=2048 -max_len=512 -max_total_time="$TIME_SECS"
    if [ -n "${FUZZ_SEED:-}" ]; then set -- "$@" -seed="$FUZZ_SEED"; fi
  else
    set -- -timeout="$per_input" -rss_limit_mb=2048 -max_len=512 -seed="$SEED" -runs="$n"
  fi
  (cd fuzz && cargo +"$TC" fuzz run --sanitizer "$san" "$t" "$corpus" -- "$@") >"$log" 2>&1
  rc=$?
  if [ "$rc" -ne 0 ]; then
    fails="$fails $t:$phase"
    # Evidence first: the log was kept, and a crash is copied out of the
    # gitignored artifact directory so CI can upload it.
    echo "fuzz_run.sh: $t ($phase) exited $rc; last 80 lines of $log:" >&2
    tail -n 80 "$log" >&2 || true
    if [ -d "fuzz/artifacts/$t" ]; then
      mkdir -p "fuzz/failures/$t"
      cp -R "fuzz/artifacts/$t/." "fuzz/failures/$t/" || true
    fi
  fi
  echo "$rc"
}

summary=""
for t in parse expand codec slow range_end limits cursor_parity compat cartesian_dos; do
  san=address
  case "$t" in
    slow|cartesian_dos) san=none ;;
  esac
  per_input=10
  [ "$t" = limits ] && per_input=120
  mkdir -p "$WORK_ABS/$t-seeds" "$WORK_ABS/$t-fresh"
  nseeds=0
  if [ -d "fuzz/seeds/$t" ]; then
    for f in fuzz/seeds/"$t"/*; do
      [ -f "$f" ] || continue
      cp "$f" "$WORK_ABS/$t-seeds/"
      cp "$f" "$WORK_ABS/$t-fresh/"
      nseeds=$((nseeds + 1))
    done
  fi
  n=$(fresh_runs "$t")
  if [ "$MODE" = runs ] && [ "$nseeds" -gt 0 ]; then
    seed_state="exit $(run_phase "$t" seeds "$WORK_ABS/$t-seeds" "$nseeds" "$san" "$per_input")"
  else
    seed_state="skipped (no committed seeds)"
  fi
  fresh_rc=$(run_phase "$t" fresh "$WORK_ABS/$t-fresh" "$n" "$san" "$per_input")
  total=0
  for log in "$LOGDIR/$t-seeds.log" "$LOGDIR/$t-fresh.log"; do
    [ -f "$log" ] || continue
    s=$(sed -n -E 's/^Done ([0-9]+) runs.*/\1/p' "$log" | tail -1)
    [ -n "$s" ] && total=$((total + s))
  done
  err=$(grep -h -E '^==[0-9]+== ERROR|^SUMMARY|^Test unit written|^error' "$LOGDIR/$t-seeds.log" "$LOGDIR/$t-fresh.log" 2>/dev/null || true)
  summary="$summary
== $t (seeds $seed_state, fresh exit $fresh_rc)
${err:+$err
}Done $total runs in <time>"
done
if [ "$MODE" = time ]; then
  seed_note=${FUZZ_SEED:-random}
else
  seed_note=${FUZZ_SEED:-$SEED}
fi
{
  echo "cargo-fuzz smoke (mode $MODE, seed $seed_note); fresh runs per target are fixed in scripts/fuzz_run.sh (FUZZ_MODE=time gives the time-boxed nightly run)."
  printf '%s\n' "$summary"
} >"$OUT"
# ADR-0050: no machine-specific paths or volatile values in the recorded output.
python3 scripts/relpaths.py <"$OUT" >"$OUT.tmp" && mv "$OUT.tmp" "$OUT"
cat "$OUT"
if [ -n "$fails" ]; then
  echo "fuzz_run.sh: FAILED:$fails" >&2
  exit 1
fi
