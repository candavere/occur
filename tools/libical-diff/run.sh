#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0042: build the libical helper and the Occur CLI, run the differential
# and record the summary in docs/verification/libical-diff.txt.
set -eu
cd "$(dirname "$0")/../.."
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
CASES=${1:-600}
SEED=${2:-7}
if ! pkg-config --exists icu-i18n 2>/dev/null && command -v brew >/dev/null 2>&1; then
  ICU_PREFIX=$(brew --prefix icu4c 2>/dev/null || true)
  if [ -n "$ICU_PREFIX" ] && [ -d "$ICU_PREFIX/lib/pkgconfig" ]; then
    PKG_CONFIG_PATH="$ICU_PREFIX/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
    export PKG_CONFIG_PATH
  fi
fi
# Embed the library directory so the helper loads a locally installed libical
# (for example under $HOME/.local) even when a parent process strips DYLD_*.
LIBICAL_LIBDIR=$(pkg-config --variable=libdir libical)
# shellcheck disable=SC2046 # pkg-config prints several flags that must split into separate words
gcc -O2 -o "$TARGET_DIR/libical_expand" tools/libical-diff/libical_expand.c $(pkg-config --cflags --libs libical) -Wl,-rpath,"$LIBICAL_LIBDIR"
cargo build $OFFLINE --release -p occur-cli
mkdir -p tools/libical-diff
RES=$(python3 tools/libical-diff/compare.py "$TARGET_DIR/release/occur" "$TARGET_DIR/libical_expand" "$CASES" "$SEED" tools/libical-diff/last-run.json)
mkdir -p docs/verification
{
  echo "libical differential (libical $(pkg-config --modversion libical)), seed $SEED, $CASES random floating rules, first 12 instances each"
  echo "Every non-agreeing case is classified by ADR in docs/verification/libical-diff.txt."
  echo "$RES"
} > docs/verification/libical-diff.txt
python3 scripts/relpaths.py <docs/verification/libical-diff.txt >docs/verification/libical-diff.txt.tmp && mv docs/verification/libical-diff.txt.tmp docs/verification/libical-diff.txt
cat docs/verification/libical-diff.txt
