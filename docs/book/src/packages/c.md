<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# occur-ffi: the C ABI

The C, Python and WebAssembly bindings in this repository are experimental,
unpublished, and not supported yet. Nothing is published (`publish = false`,
no packages, no tags). The Rust crates are the supported surface. ABI version
4 (`OCCUR_ABI_VERSION`); the ABI may still change before a release.

```c
#include <stdio.h>
#include "occur.h"

int main(void) {
    OccurSet *set = NULL;
    if (occur_parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000",
                    NULL, &set) != OCCUR_OK) {
        fprintf(stderr, "%s\n", occur_last_error_message());
        return 1;
    }
    OccurIter *it = NULL;
    occur_iter_new(set, &it);
    char buf[64];
    size_t n;
    while ((n = occur_iter_next_string(it, buf, sizeof buf)) > 0 && !OCCUR_STRING_ERR(n))
        printf("%s\n", buf);
    occur_iter_free(it);
    occur_set_free(set);
    return 0;
}
```

The first call mirrors the Rust Layer 1 call `occur::parse(rule, dtstart)`:
one RRULE value and its DTSTART, which is required (NULL is an error, never
a default). `occur_set_parse` reads content lines (DTSTART, RRULE, RDATE,
EXDATE, VTIMEZONE).

## The API

The header is [`include/occur.h`](https://github.com/candavere/occur/blob/main/crates/occur-ffi/include/occur.h), generated from
`src/lib.rs` by cbindgen 0.29.2 (`sh scripts/gen_c_header.sh`; CI runs it
with `--check`). Every call goes through `occur-bindings-core`, the layer
the Python and JavaScript packages use, so options, errors and limits mean
the same in each language. [docs/API_LAYERS.md](../reference/api-layers.md)
lists every function with its layer.

| Area | Functions |
|---|---|
| Layer 1 | `occur_parse`, `occur_iter_new`, `occur_iter_next`, `occur_iter_next_string`, `occur_iter_free`, `occur_set_free`, `occur_last_error_message` |
| Options | `occur_options_new`, `occur_options_set_compat`, `_set_gap`, `_set_step_budget`, `_set_limit`, `_set_ignore_unknown`, `occur_options_free` |
| Sets | `occur_set_parse`, `occur_set_add_override`, `occur_set_dtstart`, `occur_set_to_ics` |
| Queries | `occur_set_iter_rev`, `occur_iter_end_reason`, `occur_set_between`, `occur_set_between_instances`, `occur_set_after`, `occur_set_before`, `occur_set_nth`, `occur_set_nth_or_end`, `occur_set_contains`, `occur_parse_key` |
| Text | `occur_rule_to_text` (English only), `occur_string_free` |
| Errors | `occur_last_error_code`, `_kind`, `_message`, `_detail`, `_property`, `_position`, `_rfc`, `occur_last_error_clear` |
| Library | `occur_abi_version`, `occur_tzdb_version`, `occur_default_collection_limit`, `occur_default_step_budget` |

**Ownership.** `OccurOptions`, `OccurSet` and `OccurIter` are opaque
handles the library allocates and the caller frees with
`occur_options_free`, `occur_set_free` and `occur_iter_free`; strings from
`occur_rule_to_text` and `occur_set_to_ics` are freed with
`occur_string_free`. Every free function accepts NULL. The library never
keeps a pointer it was given: options are copied into a set, and an
iterator holds what it needs, so either may be freed first.

**Results.** Instances come back in caller-provided `OccurInstance`
structs (key, kind, offset, wall-clock fields) or arrays
(`occur_set_between`: pass NULL and 0 to count first), as text in a
caller buffer (`occur_iter_next_string`: pass NULL and 0 to size it), or
through iterator handles. A key orders instances: Unix seconds for UTC and
zoned values, civil seconds since 1970 for dates and floating times;
`occur_parse_key` turns a DTSTART-style string into one.

**Errors.** Calls return `OCCUR_SOME` (1) / `OCCUR_NONE` (0), or
`OCCUR_OK` (0), on success and a negative code on failure:
`OCCUR_ERR_NULL`, `OCCUR_ERR_LIBRARY` (bad input or query),
`OCCUR_ERR_PANIC` (a bug), `OCCUR_ERR_BUDGET` (step budget),
`OCCUR_ERR_LIMIT` (more instances than the collection limit, default
`occur_default_collection_limit()`), `OCCUR_ERR_USAGE` (unknown preset or
gap name, text that is not UTF-8). After a failure,
`occur_last_error_message()` is one plain line and `_kind`, `_detail`,
`_property`, `_position` and `_rfc` give the rest. A caught panic never
unwinds into C. An iterator that returned an error keeps returning it.

**Threads.** A set may be read from several threads at once;
`occur_set_add_override` and `occur_set_free` need exclusive access, as do
the option setters. An iterator may move between threads but not be used
from two at once. The last error is kept per thread.

## Building and linking

`cargo build --release -p occur-ffi` builds `liboccur_ffi.a` and
`liboccur_ffi.so` (`.dylib` on macOS). A static link also needs the
system libraries Rust uses (`-lpthread -ldl -lm` on Linux).
`sh scripts/c_install.sh PREFIX` (Unix) and `./scripts/c_install.ps1 PREFIX`
(Windows MSVC) install the header, libraries (`bin/occur_ffi.dll`,
`lib/occur_ffi.dll.lib`, and `lib/occur_ffi.lib` on Windows),
`lib/pkgconfig/occur.pc`, `lib/cmake/Occur/OccurConfig.cmake`, and
`lib/cmake/Occur/OccurConfigVersion.cmake`:

```sh
cc app.c $(pkg-config --cflags --libs occur)            # shared
```

```cmake
find_package(Occur 0.2 CONFIG REQUIRED)
target_link_libraries(app PRIVATE Occur::occur)          # or Occur::occur_static
```

Windows is tested with MSVC through `scripts/c_smoke_msvc.ps1` and
`scripts/c_install.ps1` (including the CMake consumer check).

## Migrating from libical

[examples/c/libical_migration.c](https://github.com/candavere/occur/blob/main/examples/c/libical_migration.c)
shows a libical `icalrecur_iterator` loop and the same loop over this ABI.

## Status

Nothing is published: no packages and no registry entries. The CMake
package provides both `OccurConfig.cmake` and `OccurConfigVersion.cmake`,
and the CI `c-package` job builds, installs, and consumes it from a tiny
C program on Linux, macOS, and Windows.

## Testing

`sh scripts/c_smoke.sh` checks the header against cbindgen, builds
`tests/c/smoke.c`, `quickstart.c` and `abi_test.c` (the C suite) with
`-std=c99 -Wall -Wextra -Werror -pedantic` against the static and the
shared library, runs the suite again under AddressSanitizer and
UndefinedBehaviorSanitizer and under Valgrind when available, and builds
the quickstart through pkg-config and CMake from a staged install.
`scripts/conformance.sh` then runs conformance/v1 through the library
(`tests/c/occur_c_cli.c`). The Rust side is tested in `tests/abi.rs` and
`src/tests.rs`.
