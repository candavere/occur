#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0050: link check with lychee.
#   sh scripts/check_links.sh             relative links, images and #anchors
#                                         in every tracked Markdown file and
#                                         in the built mdBook (offline; CI on
#                                         every push and pull request)
#   sh scripts/check_links.sh --external  every external URL as well (CI on a
#                                         schedule, so a flaky site cannot
#                                         block a pull request)
# spec/ holds byte-identical RFC copies and is not checked. The placeholder
# repository and Pages URLs (github.com/candavere/occur,
# candavere.github.io/occur, docs.rs/occur*) are excluded from the external
# check until they exist.
# Round 7 (S5): POSIX sh; the file list is built in the positional
# parameters instead of a Bash array.
set -eu
cd "$(dirname "$0")/.."
LIST=$(mktemp)
trap 'rm -f "$LIST"' EXIT
if ! git ls-files --cached --others --exclude-standard '*.md' 2>/dev/null | grep -v '^spec/' >"$LIST"; then
  find . -name '*.md' -not -path './vendor/*' -not -path './target/*' -not -path './spec/*' \
    -not -path './docs/book/book/*' -not -path './fuzz/corpus/*' | sed 's|^\./||' >"$LIST"
fi
if [ -d docs/book/book ]; then
  find docs/book/book -name '*.html' -not -name 'print.html' -not -name '404.html' -not -name 'toc.html' >>"$LIST"
fi
MODE=${1:-}
set --
while IFS= read -r f; do set -- "$@" "$f"; done <"$LIST"
if [ "$MODE" = "--external" ]; then
  exec lychee --no-progress --include-fragments --max-retries 3 \
    --exclude '^https://github\.com/candavere/occur' \
    --exclude '^https://candavere\.github\.io/occur' \
    --exclude '^https://docs\.rs/occur' \
    --exclude '^https://crates\.io/crates/occur' \
    "$@"
fi
exec lychee --no-progress --offline --include-fragments "$@"
