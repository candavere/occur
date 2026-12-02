#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Build the WASM bindings, generate Node.js glue with wasm-bindgen-cli (its
# version must equal the wasm-bindgen crate in Cargo.lock) and run the
# node:test suite (ADR-0041).
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo build $OFFLINE --release -p occur-wasm --target wasm32-unknown-unknown
OUT="$TARGET_DIR/wasm-node"
wasm-bindgen --target nodejs --out-dir "$OUT" "$TARGET_DIR/wasm32-unknown-unknown/release/occur_wasm.wasm"
# Node opens the glue by a native path: on Windows (Git Bash) `pwd -W`
# gives C:/... instead of the /c/... form Node may not open.
OUT_ABS="$(cd "$OUT" && { pwd -W 2>/dev/null || pwd; })"
# The TAP reporter prints "# pass N" / "# fail N" on every platform; the
# default reporter differs between terminals and operating systems.
OCCUR_WASM="$OUT_ABS/occur_wasm.js" node --test --test-reporter=tap crates/occur-wasm/tests/bindings.test.mjs
