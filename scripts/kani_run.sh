#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0034: run the Kani harnesses in src/kernels.rs and record the result in
# docs/verification/kani-run.txt (included in docs/CONFORMANCE.md). Exits
# non-zero when cargo kani exits non-zero or when the number of
# "VERIFICATION:- SUCCESSFUL" lines differs from the number of harnesses, so
# a failed or missing proof can never pass.
set -u
cd "$(dirname "$0")/.." || exit 1
OUT=docs/verification/kani-run.txt
mkdir -p docs/verification
UTC=$(python3 -c "import datetime;print(datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))")
LOG=$(mktemp)
trap 'rm -f "$LOG"' EXIT
EXPECTED=$(grep -c "kani::proof" src/kernels.rs)
# cargo-kani does not accept --config, so it fetches crates from the
# registry (ADR-0020: "offline" covers cargo builds, not CI tools). Its exit
# code is saved before the output is filtered.
cargo kani -p occur >"$LOG" 2>&1
rc=$?
OK=$(grep -c "^VERIFICATION:- SUCCESSFUL" "$LOG")
{
  echo "cargo kani -p occur, started $UTC, $(uname -srm), $(cargo kani --version 2>/dev/null | head -1)"
  grep -E "^(Checking harness|VERIFICATION|Verification Time|Complete|Failed Checks|error)" "$LOG"
  echo "cargo kani exit $rc; $OK of $EXPECTED harnesses verified"
} >"$OUT"
# ADR-0050: no machine-specific paths in the recorded output.
python3 scripts/relpaths.py <"$OUT" >"$OUT.tmp" && mv "$OUT.tmp" "$OUT"
cat "$OUT"
if [ "$rc" -ne 0 ] || [ "$OK" -ne "$EXPECTED" ]; then
  echo "kani_run.sh: FAILED (exit $rc, $OK of $EXPECTED verified)" >&2
  exit 1
fi
