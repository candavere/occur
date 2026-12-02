#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Build the PyO3 extension module and run its pytest suite (ADR-0041).
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
PYTHON="${PYTHON:-python3}"
# The cdylib is named differently on each OS, and Python loads occur.so on
# Unix but occur.pyd on Windows (ADR-0051). A macOS framework Python needs
# dynamic_lookup for the PyO3 symbols.
case "$(uname -s)" in
  Darwin)
    LIB=liboccur.dylib
    MOD=occur.so
    export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-undefined -C link-arg=dynamic_lookup"
    ;;
  MINGW*|MSYS*|CYGWIN*)
    LIB=occur.dll
    MOD=occur.pyd
    ;;
  *)
    LIB=liboccur.so
    MOD=occur.so
    ;;
esac
PYO3_PYTHON="$PYTHON" cargo build $OFFLINE --release -p occur-py
OUT="$TARGET_DIR/py"
mkdir -p "$OUT"
cp "$TARGET_DIR/release/$LIB" "$OUT/$MOD"
PYTHONPATH="$OUT" "$PYTHON" -m pytest -q -p no:cacheprovider crates/occur-py/tests
