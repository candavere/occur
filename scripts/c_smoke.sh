#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Build the C ABI static library and run the C smoke test against it.
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo build $OFFLINE --release -p occur-ffi
CC="${CC:-cc}"
"$CC" -std=c99 -Wall -Wextra -Werror -I crates/occur-ffi/include \
  crates/occur-ffi/tests/c/smoke.c "$TARGET_DIR/release/liboccur_ffi.a" \
  -lpthread -ldl -lm -o "$TARGET_DIR/occur_c_smoke"
"$TARGET_DIR/occur_c_smoke"
echo "C smoke test passed"
