#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Build the Python package (PyO3 extension module occur._occur plus the
# Python half in crates/occur-py/python/occur), run its pytest suite, and
# type-check the stubs with mypy and pyright when they are installed
# (ADR-0041). maturin is not needed: cargo builds
# the module and this script lays the package out as a wheel would.
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
PYTHON="${PYTHON:-python3}"
# The cdylib is named differently on each OS, and Python loads _occur.so on
# Unix but _occur.pyd on Windows (ADR-0051). A macOS framework Python needs
# dynamic_lookup for the PyO3 symbols.
case "$(uname -s)" in
  Darwin)
    LIB=lib_occur.dylib
    MOD=_occur.so
    export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-undefined -C link-arg=dynamic_lookup"
    ;;
  MINGW*|MSYS*|CYGWIN*)
    LIB=_occur.dll
    MOD=_occur.pyd
    ;;
  *)
    LIB=lib_occur.so
    MOD=_occur.so
    ;;
esac
# Built as an extension module (no libpython link), as maturin builds it.
# Use the interpreter's absolute path so PyO3 invalidates cached linker
# settings when setup-python selects a different patch release on CI.
PYO3_PYTHON=$("$PYTHON" -c 'import sys; print(sys.executable)')
export PYO3_PYTHON
PYO3_BUILD_EXTENSION_MODULE=1 cargo build $OFFLINE --release -p occur-py
OUT="$TARGET_DIR/py"
rm -rf "$OUT/occur"
mkdir -p "$OUT"
cp -R crates/occur-py/python/occur "$OUT/occur"
cp "$TARGET_DIR/release/$LIB" "$OUT/occur/$MOD"
PYTHONPATH="$OUT" PYTHONUNBUFFERED=1 "$PYTHON" -m pytest -v -p no:cacheprovider crates/occur-py/tests
# The stubs: the package itself and a sample program, under mypy --strict.
if "$PYTHON" -m mypy --version >/dev/null 2>&1; then
  MYPYPATH=crates/occur-py/python "$PYTHON" -m mypy --strict --no-incremental \
    --cache-dir "$OUT/.mypy_cache" -p occur
  MYPYPATH=crates/occur-py/python "$PYTHON" -m mypy --strict --no-incremental \
    --cache-dir "$OUT/.mypy_cache" crates/occur-py/tests/typecheck_sample.py
else
  echo "py_test: mypy not installed; stubs not type-checked"
fi
if command -v pyright >/dev/null 2>&1; then
  pyright --pythonpath "$(command -v "$PYTHON")" -p crates/occur-py/pyrightconfig.json
else
  echo "py_test: pyright not installed; stubs not checked with it"
fi
