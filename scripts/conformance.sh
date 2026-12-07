#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0043: docs/CONFORMANCE.md is generated from a real run of this script.
# Each section is the literal output (or its tail) of a command, with its
# exit code. Steps that need optional tools report "not run" when the tool
# is missing instead of inventing a result. Kani, fuzzing, the MSRV run and
# the libical differential are slow, so they are run separately
# (scripts/kani_run.sh, scripts/fuzz_run.sh, scripts/msrv_run.sh,
# tools/libical-diff/run.sh) and their recorded output in docs/verification/
# is included here as-is. The script exits 1 if any step it ran exited
# non-zero, after writing the report, so a failing step can never be hidden
# by a green run.
#
# ADR-0062: POSIX sh, and only tools and flags that BSD (macOS) and GNU
# agree on; tests/repo_policy.rs checks every script the gate runs. The ADR
# check, the banner check and the toolchain pin are no longer gate steps.
set -u
cd "$(dirname "$0")/.." || exit 1
. scripts/lib.sh
OUT=${1:-docs/CONFORMANCE.md}
# CI points CONFORMANCE_LOG_DIR at a scratch directory so the per-step logs
# survive a red job and can be uploaded as an artifact. A local run still
# uses a temporary directory that is removed on exit.
KEEP_LOG=0
if [ -n "${CONFORMANCE_LOG_DIR:-}" ]; then
  LOG=$CONFORMANCE_LOG_DIR
  mkdir -p "$LOG"
  KEEP_LOG=1
else
  LOG=$(mktemp -d)
fi
trap 'if [ "$KEEP_LOG" = 0 ]; then rm -rf "$LOG"; fi' EXIT
STEPS=""

run() { # name, command...
  name=$1
  shift
  echo ">> $name" >&2
  STEPS="$STEPS $name"
  # ADR-0050: paths in the output are made repo-relative before they are
  # written. The command's own exit code is saved inside the group, since
  # POSIX sh has no PIPESTATUS.
  { "$@" 2>&1; echo $? >"$LOG/$name.rc"; } | python3 scripts/relpaths.py >"$LOG/$name.txt"
}
have() { command -v "$1" >/dev/null 2>&1; }
utc() { python3 -c "import datetime;print(datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'))"; }
ran() { case " $STEPS " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }

START=$(utc)
run fmt          cargo fmt --all --check
run clippy       cargo clippy $OFFLINE --workspace --all-targets --all-features -- -D warnings
run test         cargo test $OFFLINE --workspace --all-features
run no_std_host  cargo build $OFFLINE -p occur --no-default-features --features alloc
run no_std_icu_host cargo build $OFFLINE -p occur-icu --no-default-features
if rustup target list --installed 2>/dev/null | grep -q thumbv7em-none-eabihf; then
  run no_std_thumbv7em cargo build $OFFLINE -p occur --no-default-features --features alloc --target thumbv7em-none-eabihf
  run no_std_icu_thumbv7em cargo build $OFFLINE -p occur-icu --no-default-features --target thumbv7em-none-eabihf
fi
run license      python3 scripts/check_license.py
run spdx         python3 scripts/check_spdx.py
run licenses     python3 scripts/third_party_licenses.py --check THIRD_PARTY_LICENSES.md
run licenses_unit python3 -m unittest scripts/test_third_party_licenses.py
run gen_tests    python3 tools/gen_example_tests.py --check
run rfc7529_fixtures python3 tools/gen_rfc7529_fixtures.py --check
# ADR-0052: every range-end, RSCALE and override reproduction, as a CLI transcript.
run range_repros sh scripts/range_repros.sh
have cc      && run c_smoke    sh scripts/c_smoke.sh
# End state, build step 8: conformance/v1 through the C ABI. c_smoke leaves
# occur_c_cli (the CLI's list mode over the C library) in $CARGO_TARGET_DIR/c;
# the reference adapter drives it as it drives the occur CLI.
c_conformance() {
  python3 conformance/v1/runner.py \
    --impl "python3 conformance/v1/adapters/occur_cli.py --bin ${CARGO_TARGET_DIR:-target}/c/occur_c_cli" \
    --presets strict,libical,dateutil,rust-rrule,rrule-js,shipmonk,rfc8984 \
    --require A:strict,C:strict
}
if ran c_smoke && [ "$(cat "$LOG/c_smoke.rc")" = 0 ]; then run c_conformance c_conformance; fi
have python3 && python3 -c "import pytest" 2>/dev/null && run py_test sh scripts/py_test.sh
# End state, build step 6: when the Python package was built, the readme
# step below also reruns the README's Python quickstart with it.
if ran py_test; then
  OCCUR_PYTHONPATH="${CARGO_TARGET_DIR:-target}/py"
  export OCCUR_PYTHONPATH
fi
have node && have wasm-bindgen && run wasm_test sh scripts/wasm_test.sh
# ADR-0050: repository checks. The report this script writes (and its book
# copy) is excluded here because it is rewritten below; the new report is
# leak-scanned at the end, and the script fails if it has a finding.
run leak_scan    python3 scripts/leak_scan.py --exclude "$OUT" --exclude docs/book/src/CONFORMANCE.md
run leak_unit    python3 -m unittest scripts/test_leak_scan.py
run readme       python3 scripts/gen_readme_examples.py --check
# Build step 5: the public conformance suite. Its sources' SHA-256 values,
# then every case against the occur CLI under every preset; Tier A and
# Tier C must pass under strict (conformance/v1/README.md).
conformance_v1() {
  cargo build $OFFLINE -q -p occur-cli || return 1
  python3 conformance/v1/runner.py \
    --impl "python3 conformance/v1/adapters/occur_cli.py --bin ${CARGO_TARGET_DIR:-target}/debug/occur" \
    --presets strict,libical,dateutil,rust-rrule,rrule-js,shipmonk,rfc8984 \
    --require A:strict,C:strict
}
run conformance_v1_sources python3 conformance/v1/build.py --check
run conformance_v1 conformance_v1
# ADR-0062: the scripts the gate runs are POSIX sh (also checked by
# tests/repo_policy.rs); shellcheck in sh mode, when installed, checks it.
have shellcheck && run shellcheck shellcheck -s sh -S warning scripts/conformance.sh \
  scripts/range_repros.sh scripts/check_links.sh scripts/build_book.sh scripts/c_smoke.sh \
  scripts/gen_c_header.sh scripts/c_install.sh scripts/py_test.sh scripts/wasm_test.sh scripts/msrv_run.sh scripts/fuzz_run.sh scripts/vendor.sh
have mdbook && run book sh scripts/build_book.sh
have mdbook && have lychee && run links sh scripts/check_links.sh
END=$(utc)

{
  echo "<!-- SPDX-License-Identifier: Apache-2.0 -->"
  echo "<!-- Copyright (C) 2026 Deep Mehta -->"
  echo "# Conformance report"
  echo
  echo "Generated by \`scripts/conformance.sh\` (ADR-0043). Every block is real command"
  echo "output from one run on the machine below; nothing is edited by hand."
  echo
  echo "- Run (UTC): $START to $END"
  echo "- Host: $(uname -srm), $(python3 -c 'import os;print(os.cpu_count() or 1)') CPUs"
  echo "- rustc: $(rustc --version)"
  echo "- cargo: $(cargo --version)"
  echo
  echo "## Summary"
  echo
  echo "| Step | Exit code |"
  echo "|---|---|"
  for n in $STEPS; do echo "| $n | $(cat "$LOG/$n.rc") |"; done
  for n in no_std_thumbv7em no_std_icu_thumbv7em c_smoke c_conformance py_test wasm_test shellcheck book links; do
    ran "$n" || echo "| $n | not run (tool not installed) |"
  done
  echo
  echo "## Test suites (\`cargo test --workspace --all-features\`)"
  echo
  echo '```text'
  grep -E "^(     Running|   Doc-tests|test result:)" "$LOG/test.txt"
  echo '```'
  for n in $STEPS; do
    [ "$n" = test ] && continue
    echo
    echo "## $n"
    echo
    echo '```text'
    if [ "$n" = conformance_v1 ]; then cat "$LOG/$n.txt"; else tail -n 12 "$LOG/$n.txt"; fi
    echo '```'
  done
  for f in msrv-run kani-run fuzz-run libical-diff calendar-crosscheck; do
    echo
    echo "## $f"
    echo
    if [ -f "docs/verification/$f.txt" ]; then
      echo "Recorded in \`docs/verification/$f.txt\`:"
      echo
      echo '```text'
      cat "docs/verification/$f.txt"
      echo '```'
    else
      echo "Not run."
    fi
  done
} >"$OUT"
echo "wrote $OUT" >&2
STATUS=0
# Owner decision of 2026-12-03 (the README loop): the `readme` step above
# checked the generated blocks against the previous report. When this run
# wrote the repository's report, regenerate the blocks that read it
# (docs/testing.md) and check them, so README.md, docs/testing.md and the
# report agree after one run.
if [ "$OUT" = docs/CONFORMANCE.md ]; then
  if ! python3 scripts/gen_readme_examples.py >/dev/null ||
    ! python3 scripts/gen_readme_examples.py --check >/dev/null; then
    echo "conformance: generated blocks do not match the new report" >&2
    STATUS=1
  fi
fi
# Refresh the book copies (the report and docs/testing.md), then leak-scan
# the report and its copy (ADR-0050).
python3 tools/build_docs.py >/dev/null
if ! python3 scripts/leak_scan.py "$OUT" docs/book/src/CONFORMANCE.md; then
  echo "conformance: $OUT has leak-scan findings" >&2
  STATUS=1
fi
for n in $STEPS; do
  if [ "$(cat "$LOG/$n.rc")" != 0 ]; then
    echo "conformance: step $n exited $(cat "$LOG/$n.rc")" >&2
    echo "conformance: last 60 lines of $n:" >&2
    tail -n 60 "$LOG/$n.txt" >&2
    STATUS=1
  fi
done
exit $STATUS
