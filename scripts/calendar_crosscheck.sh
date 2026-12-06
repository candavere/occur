#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0058: write docs/verification/calendar-crosscheck.txt from one run of
# tools/calendar_crosscheck.py against the release CLI, labelled with the
# date, host and library versions.
set -u
cd "$(dirname "$0")/.." || exit 1
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
OUT=${1:-docs/verification/calendar-crosscheck.txt}
cargo build $OFFLINE --release -p occur-cli >/dev/null 2>&1 || { echo "build failed"; exit 1; }
LOG=$(mktemp)
python3 tools/calendar_crosscheck.py "$TARGET_DIR/release/occur" >"$LOG" 2>&1
RC=$?
{
  echo "tools/calendar_crosscheck.py, started $(date -u +%Y-%m-%dT%H:%M:%SZ), $(uname -sm), exit $RC"
  python3 - <<'PY'
import importlib.metadata as m
for p in ("sxtwl", "convertdate", "pyluach"):
    try:
        print(f"{p} {m.version(p)}")
    except m.PackageNotFoundError:
        print(f"{p} not installed")
PY
  echo
  cat "$LOG"
} >"$OUT"
rm -f "$LOG"
exit $RC
