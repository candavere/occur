#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# The C tests of the C ABI (end state, build step 8). Builds the static and
# the shared library, then:
#   - checks include/occur.h against cbindgen (scripts/gen_c_header.sh
#     --check), when cbindgen is installed;
#   - compiles smoke.c, quickstart.c (the README C quickstart), abi_test.c
#     (the suite),
#     the libical migration example and occur_c_cli.c with -std=c99
#     -Wall -Wextra -Werror -pedantic, and runs the first three linked
#     against the static library and against the shared one;
#   - runs abi_test.c again with AddressSanitizer + UndefinedBehavior-
#     Sanitizer, when the compiler supports them, and under Valgrind, when
#     installed;
#   - installs into a temporary prefix (scripts/c_install.sh) and builds the
#     quickstart through pkg-config and through CMake, when installed.
# occur_c_cli (the occur CLI's list mode over the C ABI) is left in
# $CARGO_TARGET_DIR/c for scripts/conformance.sh, which runs conformance/v1
# through it. The last line repeats what ran and what was skipped.
set -eu
cd "$(dirname "$0")/.."
. scripts/lib.sh
T="${CARGO_TARGET_DIR:-target}"
OUT="$T/c"
rm -rf "$OUT"
mkdir -p "$OUT"
# Absolute paths from here on: CMake does not resolve a relative
# CMAKE_PREFIX_PATH from the repo root, and the rpath must not depend on
# the working directory (CARGO_TARGET_DIR defaults to the relative "target").
T=$(cd "$T" && pwd)
OUT="$T/c"
CC="${CC:-cc}"
CFLAGS="-std=c99 -Wall -Wextra -Werror -pedantic"
SYSLIBS="-lpthread -ldl -lm"
INC="crates/occur-ffi/include"
SRC="crates/occur-ffi/tests/c"
RAN=""
SKIPPED=""
ran() { RAN="$RAN $1"; }
skipped() { SKIPPED="$SKIPPED $1"; echo "c_smoke: $1 skipped ($2)"; }
have() { command -v "$1" >/dev/null 2>&1; }

if have cbindgen; then
  sh scripts/gen_c_header.sh --check
  ran header
else
  skipped header "cbindgen not installed"
fi

cargo build $OFFLINE --release -p occur-ffi
LIB=$(cd "$T/release" && pwd)
STATIC="$LIB/liboccur_ffi.a"

static_build() { # name file [extra flags]
  name=$1
  src=$2
  shift 2
  $CC $CFLAGS "$@" -I "$INC" "$src" "$STATIC" $SYSLIBS -o "$OUT/$name"
}
shared_build() { # name file
  $CC $CFLAGS -I "$INC" "$2" -L"$LIB" -loccur_ffi -Wl,-rpath,"$LIB" -lpthread -o "$OUT/$1"
}

for t in smoke quickstart abi_test; do
  static_build "${t}_static" "$SRC/$t.c"
  "$OUT/${t}_static"
  shared_build "${t}_shared" "$SRC/$t.c"
  "$OUT/${t}_shared"
done
ran static
ran shared
if [ "$(uname -s)" = Linux ]; then
  # The shared build must load liboccur_ffi.so, not a static copy.
  ldd "$OUT/abi_test_shared" | grep -q 'liboccur_ffi\.so'
fi
static_build libical_migration examples/c/libical_migration.c
"$OUT/libical_migration"
ran libical_example
static_build occur_c_cli "$SRC/occur_c_cli.c"
printf 'DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=2\n' | "$OUT/occur_c_cli" --limit 5 --compat strict >"$OUT/cli.txt"
[ "$(wc -l <"$OUT/cli.txt" | tr -d ' ')" = 2 ]
ran c_cli

# Sanitizers: only when a trivial program builds and runs with them.
printf 'int main(void) { return 0; }\n' >"$OUT/probe.c"
if $CC -fsanitize=address,undefined "$OUT/probe.c" -o "$OUT/probe" >/dev/null 2>&1 && "$OUT/probe"; then
  static_build abi_test_asan "$SRC/abi_test.c" -g -fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=undefined
  # LeakSanitizer is not supported on macOS: asking for it makes the
  # sanitizer runtime warn and exit 1 after the tests pass, so only
  # request leak detection where the platform provides it.
  case "$(uname -s)" in
    Darwin) LEAKS=0 ;;
    *) LEAKS=1 ;;
  esac
  ASAN_OPTIONS=detect_leaks=$LEAKS:abort_on_error=0 UBSAN_OPTIONS=print_stacktrace=1:halt_on_error=1 "$OUT/abi_test_asan"
  ran asan_ubsan
else
  skipped asan_ubsan "$CC does not build with -fsanitize=address,undefined"
fi

if have valgrind; then
  valgrind -q --error-exitcode=99 --leak-check=full --show-possibly-lost=no \
    --errors-for-leak-kinds=definite,indirect \
    "$OUT/abi_test_static"
  ran valgrind
else
  skipped valgrind "not installed"
fi

PREFIX="$OUT/prefix"
if have pkg-config; then
  sh scripts/c_install.sh "$PREFIX" >/dev/null
  PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig"
  export PKG_CONFIG_PATH
  # shellcheck disable=SC2046 # pkg-config prints separate flags
  $CC $CFLAGS $(pkg-config --cflags occur) "$SRC/smoke.c" -Wl,-rpath,"$PREFIX/lib" \
    $(pkg-config --libs occur) -o "$OUT/pc_shared"
  "$OUT/pc_shared" >/dev/null
  # The static archive by path, then the system libraries Libs.private names.
  PRIV=$(pkg-config --static --libs-only-l occur | sed 's/-loccur_ffi//')
  # shellcheck disable=SC2046
  $CC $CFLAGS $(pkg-config --cflags occur) "$SRC/smoke.c" "$PREFIX/lib/liboccur_ffi.a" $PRIV \
    -o "$OUT/pc_static"
  "$OUT/pc_static" >/dev/null
  ran pkg_config
else
  skipped pkg_config "not installed"
fi
if have cmake; then
  [ -d "$PREFIX" ] || sh scripts/c_install.sh "$PREFIX" >/dev/null
  cmake -S crates/occur-ffi/tests/cmake -B "$OUT/cmake" -DCMAKE_PREFIX_PATH="$PREFIX" \
    -DCMAKE_C_COMPILER="$CC" >"$OUT/cmake.log" 2>&1 || { cat "$OUT/cmake.log"; exit 1; }
  cmake --build "$OUT/cmake" >>"$OUT/cmake.log" 2>&1 || { cat "$OUT/cmake.log"; exit 1; }
  "$OUT/cmake/consumer_shared" >/dev/null
  "$OUT/cmake/consumer_static" >/dev/null
  ran cmake
else
  skipped cmake "not installed"
fi
rm -rf "$PREFIX" "$OUT/cmake" "$OUT/probe" "$OUT/probe.c"
echo "C tests passed; ran:$RAN; skipped:${SKIPPED:- none}"
