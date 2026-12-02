#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# ADR-0020: build dist/occur-<version>-vendored-src.tar.gz, the source tree
# (tracked files only) plus vendor/, attached to each release by CI so the
# release builds offline with .cargo/config.vendored.toml.
set -eu
cd "$(dirname "$0")/.."
VERSION=${1:?usage: release_tarball.sh VERSION}
bash scripts/vendor.sh
NAME="occur-$VERSION"
mkdir -p dist
{ git ls-files; find vendor -type f; } | sort -u \
  | tar --transform "s,^,$NAME/," -czf "dist/$NAME-vendored-src.tar.gz" -T -
sha256sum "dist/$NAME-vendored-src.tar.gz" > "dist/$NAME-vendored-src.tar.gz.sha256"
cat "dist/$NAME-vendored-src.tar.gz.sha256"
