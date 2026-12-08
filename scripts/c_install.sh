#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Install the Occur C ABI into PREFIX: the header, static and shared
# libraries (plus import library and bin/ DLL on Windows), pkg-config file
# (lib/pkgconfig/occur.pc), and CMake package (lib/cmake/Occur/OccurConfig.cmake
# and OccurConfigVersion.cmake). Experimental and unpublished.
# Usage: sh scripts/c_install.sh PREFIX
# OCCUR_NATIVE_LIBS overrides the system libraries a static link needs.
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
if [ $# -ne 1 ]; then
  echo "usage: sh scripts/c_install.sh PREFIX" >&2
  exit 2
fi
mkdir -p "$1"
PREFIX=$(cd "$1" && pwd)
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    if command -v cygpath >/dev/null 2>&1; then
      PREFIX_CMAKE=$(cygpath -m "$PREFIX")
    else
      PREFIX_CMAKE=$PREFIX
    fi
    IS_WIN=1
    ;;
  *)
    PREFIX_CMAKE=$PREFIX
    IS_WIN=0
    ;;
esac
T="${CARGO_TARGET_DIR:-target}"
# shellcheck disable=SC2086 # $OFFLINE is a list of arguments
cargo build $OFFLINE --release -p occur-ffi
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/occur-ffi/Cargo.toml | head -n 1)
if [ -n "${OCCUR_NATIVE_LIBS:-}" ]; then
  NATIVE="$OCCUR_NATIVE_LIBS"
elif [ "$IS_WIN" -eq 1 ]; then
  NATIVE="-lkernel32 -ladvapi32 -lntdll -luserenv -lws2_32 -lbcrypt -ldbghelp"
else
  NATIVE="-lpthread -ldl -lm"
fi
if [ "$IS_WIN" -eq 1 ] && [ -z "${OCCUR_NATIVE_LIBS:-}" ]; then
  NATIVE_CMAKE="kernel32.lib;advapi32.lib;ntdll.lib;userenv.lib;ws2_32.lib;bcrypt.lib;dbghelp.lib"
else
  NATIVE_CMAKE=$(echo "$NATIVE" | tr ' ' ';')
fi
mkdir -p "$PREFIX/include" "$PREFIX/lib/pkgconfig" "$PREFIX/lib/cmake/Occur"
cp crates/occur-ffi/include/occur.h "$PREFIX/include/occur.h"
if [ "$IS_WIN" -eq 1 ]; then
  mkdir -p "$PREFIX/bin"
  [ -f "$T/release/occur_ffi.dll" ] && cp "$T/release/occur_ffi.dll" "$PREFIX/bin/occur_ffi.dll"
  [ -f "$T/release/occur_ffi.dll.lib" ] && cp "$T/release/occur_ffi.dll.lib" "$PREFIX/lib/occur_ffi.dll.lib"
  [ -f "$T/release/occur_ffi.lib" ] && cp "$T/release/occur_ffi.lib" "$PREFIX/lib/occur_ffi.lib"
fi
for f in liboccur_ffi.a liboccur_ffi.so liboccur_ffi.dylib liboccur_ffi.dll.a; do
  if [ -f "$T/release/$f" ]; then
    cp "$T/release/$f" "$PREFIX/lib/$f"
  fi
done
fill() {
  sed -e "s|@PREFIX@|$PREFIX_CMAKE|g" -e "s|@VERSION@|$VERSION|g" \
    -e "s|@NATIVE_LIBS@|$NATIVE|g" -e "s|@NATIVE_LIBS_CMAKE@|$NATIVE_CMAKE|g" "$1"
}
fill crates/occur-ffi/occur.pc.in >"$PREFIX/lib/pkgconfig/occur.pc"
fill crates/occur-ffi/cmake/OccurConfig.cmake.in >"$PREFIX/lib/cmake/Occur/OccurConfig.cmake"
fill crates/occur-ffi/cmake/OccurConfigVersion.cmake.in >"$PREFIX/lib/cmake/Occur/OccurConfigVersion.cmake"
echo "c_install: installed occur $VERSION into $PREFIX"
