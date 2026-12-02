#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0020: fill vendor/ with every crate in Cargo.lock and fuzz/Cargo.lock
# (dev, binding and fuzzing dependencies included). Needs network once;
# afterwards scripts/*.sh and
#   cargo --config .cargo/config.vendored.toml <cmd> --offline
# work without it. vendor/ is not committed (.gitignore).
set -eu
cd "$(dirname "$0")/.."
# cargo vendor prints a [source] config snippet to stdout and progress to
# stderr. The snippet is not needed (.cargo/config.vendored.toml already
# holds it), so stdout is dropped and stderr is shown only on failure.
err=$(mktemp)
trap 'rm -f "$err"' EXIT
if ! cargo vendor --locked --sync fuzz/Cargo.toml vendor >/dev/null 2>"$err"; then
  cat "$err" >&2
  echo "scripts/vendor.sh: cargo vendor failed" >&2
  exit 1
fi
echo "vendored $(ls vendor | wc -l) crates into vendor/"
