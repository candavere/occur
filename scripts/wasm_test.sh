#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# The JavaScript package (ADR-0041; end state, build step 7). Builds the
# WASM module, generates both wasm-bindgen glues into crates/occur-wasm/pkg
# (--target nodejs for the Node entry, --target web for the browser entry;
# wasm-bindgen-cli's version must equal the wasm-bindgen crate in
# Cargo.lock), then runs:
# - the node:test suites in crates/occur-wasm/tests (TAP output), including
#   docs.test.mjs, which runs every JavaScript block of the docs pages,
# - tsc --strict on the type sample, when tsc is installed (OCCUR_TSC
#   names it; else `tsc` on PATH),
# - conformance/v1 through the WASM build (Tier A and Tier C must pass under
#   strict, as for the CLI),
# - the seeded rrule.js comparison (tools/diff/run.py --occur-wasm), when
#   NODE_PATH (one directory) holds rrule.js; it also checks every WASM
#   answer against the CLI's.
# Optional packages (rrule, temporal-polyfill, typescript) are found
# through NODE_PATH; a missing one is reported as not run.
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo build $OFFLINE --release -p occur-wasm --target wasm32-unknown-unknown
WASM="$TARGET_DIR/wasm32-unknown-unknown/release/occur_wasm.wasm"
PKG=crates/occur-wasm/pkg
wasm-bindgen --target nodejs --out-dir "$PKG/node" "$WASM"
wasm-bindgen --target web --out-dir "$PKG/web" "$WASM"
# The TAP reporter prints "# pass N" / "# fail N" on every platform; the
# default reporter differs between terminals and operating systems.
# The TAP output is kept, and its pass and fail counts are repeated as the
# last lines, which scripts/conformance.sh keeps in docs/CONFORMANCE.md.
TAP="$TARGET_DIR/wasm-node-tests.tap"
status=0
node --test --test-reporter=tap crates/occur-wasm/tests/bindings.test.mjs crates/occur-wasm/tests/rrule.test.mjs \
  crates/occur-wasm/tests/web.test.mjs crates/occur-wasm/tests/readme.test.mjs \
  crates/occur-wasm/tests/docs.test.mjs > "$TAP" 2>&1 || status=$?
cat "$TAP"
[ "$status" = 0 ] || exit "$status"
TSC="${OCCUR_TSC:-tsc}"
if command -v "$TSC" >/dev/null 2>&1; then
  echo "wasm_test: $("$TSC" --version)"
  "$TSC" --strict --noEmit --target es2022 --module es2022 --moduleResolution bundler --lib es2022,dom \
    crates/occur-wasm/tests/typecheck_sample.ts
  echo "wasm_test: index.d.ts type-checked (tsc --strict)"
else
  echo "wasm_test: tsc not installed; index.d.ts not type-checked"
fi
cargo build $OFFLINE -q -p occur-cli
OCCUR_BIN="$TARGET_DIR/debug/occur"
python3 conformance/v1/runner.py --impl "node tools/diff/adapters/occur_wasm_adapter.mjs" \
  --presets strict,libical,dateutil,rust-rrule,rrule-js,shipmonk,rfc8984 --require A:strict,C:strict
if [ -n "${NODE_PATH:-}" ] && node -e 'require("rrule")' >/dev/null 2>&1; then
  python3 tools/diff/run.py --occur "$OCCUR_BIN" --occur-wasm --only rrule.js --seed 20261203 --cases 200 \
    --node-modules "$NODE_PATH"
else
  echo "wasm_test: rrule (rrule.js) not on NODE_PATH; seeded rrule.js comparison not run"
fi
echo "wasm_test: node:test totals (repeated from above):"
grep -E '^# (pass|fail) ' "$TAP"
