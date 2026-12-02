#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0034: run the Kani harnesses in src/kernels.rs and record the result in
# docs/verification/kani-run.txt (included in docs/CONFORMANCE.md).
set -u
cd "$(dirname "$0")/.."
OUT=docs/verification/kani-run.txt
mkdir -p docs/verification
UTC=$(python3 -c "import datetime;print(datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))")
{
  echo "cargo kani -p occur, started $UTC, $(uname -srm), $(cargo kani --version 2>/dev/null | head -1)"
  # cargo-kani does not accept --config, so it fetches crates from the
  # registry (ADR-0020: "offline" covers cargo builds, not CI tools).
  cargo kani -p occur 2>&1 | grep -E "^(Checking harness|VERIFICATION|Verification Time|Complete|Failed Checks|error)"
} >"$OUT"
# ADR-0050: no machine-specific paths in the recorded output.
python3 scripts/relpaths.py <"$OUT" >"$OUT.tmp" && mv "$OUT.tmp" "$OUT"
cat "$OUT"
