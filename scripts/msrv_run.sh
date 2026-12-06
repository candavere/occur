#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# One MSRV, Rust 1.88, for every crate. Builds the core
# (default features and no_std + alloc) and runs the whole workspace's
# tests on 1.88, and records the result in docs/verification/msrv-run.txt
# (included in docs/CONFORMANCE.md). The toolchain builds into its own target
# directory, removed afterwards, without debug info to keep it small.
set -u
cd "$(dirname "$0")/.." || exit 1
. scripts/lib.sh
OUT=docs/verification/msrv-run.txt
BASE=${OCCUR_MSRV_TARGET_DIR:-${TMPDIR:-/tmp}/occur-msrv}
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
mkdir -p docs/verification
UTC=$(python3 -c "import datetime;print(datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))")
STATUS=0
step() { # label, cargo args...
  label=$1
  shift
  echo "== $label: cargo +1.88 $*"
  echo "   $(rustc +1.88 --version)"
  CARGO_TARGET_DIR="$BASE" cargo +1.88 "$@" $OFFLINE >"$BASE.log" 2>&1
  step_rc=$?
  grep -E "^(     Running|   Doc-tests|test result:|error)" "$BASE.log" | sed 's| (/.*||'
  [ $step_rc -ne 0 ] && tail -n 5 "$BASE.log"
  echo "   exit code $step_rc"
  [ $step_rc -ne 0 ] && STATUS=1
  return 0
}
{
  echo "MSRV checks (Rust 1.88), started $UTC, $(uname -srm)"
  step "core, default features" build -p occur
  step "core, no_std + alloc" build -p occur --no-default-features --features alloc
  step "occur-icu, no_std + alloc" build -p occur-icu --no-default-features
  step "workspace tests" test --workspace --all-features
} >"$OUT"
rm -rf "$BASE" "$BASE.log"
# ADR-0050: no machine-specific paths in the recorded output.
python3 scripts/relpaths.py <"$OUT" >"$OUT.tmp" && mv "$OUT.tmp" "$OUT"
cat "$OUT"
exit $STATUS
