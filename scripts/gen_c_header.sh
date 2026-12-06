#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Regenerate the C header crates/occur-ffi/include/occur.h from
# crates/occur-ffi/src/lib.rs with cbindgen (end state, build step 8).
# With --check, compare instead of writing and exit 1 when the checked-in
# header is out of date (CI runs this). Pinned: cbindgen 0.29.2
# (cargo install --locked cbindgen --version 0.29.2).
set -eu
cd "$(dirname "$0")/.."
HEADER=crates/occur-ffi/include/occur.h
WANT=0.29.2
if ! command -v cbindgen >/dev/null 2>&1; then
  echo "gen_c_header: cbindgen is not installed (cargo install --locked cbindgen --version $WANT)" >&2
  exit 2
fi
HAVE=$(cbindgen --version | sed 's/^cbindgen //')
if [ "$HAVE" != "$WANT" ]; then
  echo "gen_c_header: cbindgen $HAVE, the header is generated with $WANT; output may differ" >&2
fi
TMP=$(mktemp)
trap 'rm -f "$TMP" "$TMP.raw"' EXIT
(cd crates/occur-ffi && cbindgen --quiet --config cbindgen.toml --output "$TMP.raw" .)
# Negative constants in parentheses, so an expression like
# `x-OCCUR_ERR_NULL` stays valid C (cbindgen writes them bare).
sed 's/^#define \(OCCUR_[A-Z0-9_]*\) \(-[0-9][0-9]*\)$/#define \1 (\2)/' "$TMP.raw" >"$TMP"
if [ "${1:-}" = "--check" ]; then
  if cmp -s "$TMP" "$HEADER"; then
    echo "gen_c_header: $HEADER is up to date"
  else
    echo "gen_c_header: $HEADER is out of date; run sh scripts/gen_c_header.sh" >&2
    diff -u "$HEADER" "$TMP" >&2 || true
    exit 1
  fi
else
  cp "$TMP" "$HEADER"
  echo "gen_c_header: wrote $HEADER"
fi
