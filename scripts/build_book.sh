#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0044: regenerate the ADRs, docs/DESIGN.md and docs/book/src, then render the
# mdBook into docs/book/book.
set -eu
cd "$(dirname "$0")/.."
python3 tools/build_docs.py
mdbook build docs/book
