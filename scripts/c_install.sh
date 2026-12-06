#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Install the Occur C ABI into PREFIX (end state, build step 8): the header,
# the static and shared libraries, a pkg-config file (lib/pkgconfig/occur.pc)
# and a CMake package (lib/cmake/Occur/OccurConfig.cmake). Unix layout;
# experimental and unpublished. Usage: sh scripts/c_install.sh PREFIX
# OCCUR_NATIVE_LIBS overrides the system libraries a static link needs
# (default: -lpthread -ldl -lm).
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
if [ $# -ne 1 ]; then
  echo "usage: sh scripts/c_install.sh PREFIX" >&2
  exit 2
fi
mkdir -p "$1"
PREFIX=$(cd "$1" && pwd)
T="${CARGO_TARGET_DIR:-target}"
# shellcheck disable=SC2086 # $OFFLINE is a list of arguments
cargo build $OFFLINE --release -p occur-ffi
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/occur-ffi/Cargo.toml | head -n 1)
NATIVE="${OCCUR_NATIVE_LIBS:--lpthread -ldl -lm}"
NATIVE_CMAKE=$(echo "$NATIVE" | tr ' ' ';')
mkdir -p "$PREFIX/include" "$PREFIX/lib/pkgconfig" "$PREFIX/lib/cmake/Occur"
cp crates/occur-ffi/include/occur.h "$PREFIX/include/occur.h"
for f in liboccur_ffi.a liboccur_ffi.so liboccur_ffi.dylib; do
  if [ -f "$T/release/$f" ]; then
    cp "$T/release/$f" "$PREFIX/lib/$f"
  fi
done
fill() {
  sed -e "s|@PREFIX@|$PREFIX|g" -e "s|@VERSION@|$VERSION|g" \
    -e "s|@NATIVE_LIBS@|$NATIVE|g" -e "s|@NATIVE_LIBS_CMAKE@|$NATIVE_CMAKE|g" "$1"
}
fill crates/occur-ffi/occur.pc.in >"$PREFIX/lib/pkgconfig/occur.pc"
fill crates/occur-ffi/cmake/OccurConfig.cmake.in >"$PREFIX/lib/cmake/Occur/OccurConfig.cmake"
echo "c_install: installed occur $VERSION into $PREFIX"
