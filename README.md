<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Occur

Occur turns an iCalendar recurrence rule (RFC 5545 `RRULE`) and its start into the dates and times it describes, with a defined answer for every DST gap and overlap.

Install: `cargo add occur` (the command line: `cargo install occur-cli`).

```rust
for t in occur::parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000")? {
    println!("{t}"); // first 2026-01-05T09:00:00+01:00[Europe/Berlin], the start
}
# Ok::<(), occur::Error>(())
```

- [Common tasks](https://github.com/candavere/occur/blob/main/docs/common-tasks.md): recurrence sets, `nth`, `between`, the command line, `.ics` input
- [Guide](https://github.com/candavere/occur/blob/main/docs/guide.md): the three API layers, DTSTART forms, errors, DST and calendars, what Occur doesn't do
- [Cookbook](https://github.com/candavere/occur/blob/main/docs/cookbook.md) and [ecosystem recipes](https://github.com/candavere/occur/blob/main/docs/recipes/README.md): overrides, compatibility modes, `ical`, Python `icalendar`, JavaScript Temporal, libical
- [Migration guides](https://github.com/candavere/occur/blob/main/docs/migration/rust-rrule.md): from the rrule crate, [python-dateutil](https://github.com/candavere/occur/blob/main/docs/migration/python-dateutil.md), [rrule.js](https://github.com/candavere/occur/blob/main/docs/migration/rrule-js.md), [libical](https://github.com/candavere/occur/blob/main/docs/migration/libical.md), [RFC 8984](https://github.com/candavere/occur/blob/main/docs/migration/rfc8984.md)
- [Reference](https://github.com/candavere/occur/blob/main/docs/reference/README.md): conformance, RFC notes, compatibility modes, benchmarks, security
- [API layers](https://github.com/candavere/occur/blob/main/docs/API_LAYERS.md), [API docs](https://docs.rs/occur), [the book](https://candavere.github.io/occur/)

<p align="center">
<a href="https://github.com/candavere/occur/actions/workflows/ci.yml"><img src="https://github.com/candavere/occur/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache-2.0"></a>
<a href="https://github.com/candavere/occur/blob/main/Cargo.toml"><img src="https://img.shields.io/badge/MSRV-1.88-orange" alt="MSRV: Rust 1.88"></a>
<a href="https://candavere.github.io/occur/"><img src="https://img.shields.io/badge/docs-mdBook-informational" alt="Documentation (mdBook)"></a>
<a href="https://crates.io/crates/occur"><img src="https://img.shields.io/crates/v/occur.svg" alt="crates.io"></a>
<a href="https://docs.rs/occur"><img src="https://docs.rs/occur/badge.svg" alt="docs.rs"></a>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/candavere/occur/main/docs/assets/occur-banner.svg" width="880" alt="Radial clock of daily recurrence instances in America/New_York: the 02:30 mark in the March DST gap shifts to 03:30 EDT, two overlapping dots mark the November fall-back fold, and faint Chinese and Hebrew calendar rings hint at RSCALE.">
</p>

## From the command line

<!-- BEGIN GENERATED: next-cli -->
```console
$ occur next 'FREQ=WEEKLY;BYDAY=MO,WE' --start TZID=Europe/Berlin:20260105T090000 --count 4
2026-01-05T09:00:00+01:00[Europe/Berlin]
2026-01-07T09:00:00+01:00[Europe/Berlin]
2026-01-12T09:00:00+01:00[Europe/Berlin]
2026-01-14T09:00:00+01:00[Europe/Berlin]
```
<!-- END GENERATED: next-cli -->

`occur --help` lists the common options; `occur --help-all` lists every
option.

## From Python

<!-- BEGIN GENERATED: python-quickstart -->
```python
import occur

for t in occur.parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000"):
    print(t)
```

Output:

```text
2026-01-05 09:00:00+01:00
2026-01-07 09:00:00+01:00
2026-01-12 09:00:00+01:00
2026-01-14 09:00:00+01:00
```
<!-- END GENERATED: python-quickstart -->

The start is required here too. Options are keyword arguments, and
`occur.dateutil` stands in for `dateutil.rrule`; see the
[Python package's README](https://github.com/candavere/occur/blob/main/crates/occur-py/README.md).

## From JavaScript

<!-- BEGIN GENERATED: js-quickstart -->
```js
import { parse } from "@occur/rrule";

for (const t of parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000")) {
  console.log(String(t));
}
```

Output:

```text
2026-01-05T09:00:00+01:00[Europe/Berlin]
2026-01-07T09:00:00+01:00[Europe/Berlin]
2026-01-12T09:00:00+01:00[Europe/Berlin]
2026-01-14T09:00:00+01:00[Europe/Berlin]
```
<!-- END GENERATED: js-quickstart -->

The start is required here too. Options are one object, `RRule`,
`RRuleSet` and `rrulestr` stand in for rrule.js, and instances convert to
`Date` or Temporal values; see the
[JavaScript package's README](https://github.com/candavere/occur/blob/main/crates/occur-wasm/README.md).
The npm package name is not decided yet.

## From C

<!-- BEGIN GENERATED: c-quickstart -->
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

Output:

```text
2026-01-05T09:00:00+01:00[Europe/Berlin]
2026-01-07T09:00:00+01:00[Europe/Berlin]
2026-01-12T09:00:00+01:00[Europe/Berlin]
2026-01-14T09:00:00+01:00[Europe/Berlin]
```
<!-- END GENERATED: c-quickstart -->

The start is required here too. Options are an `OccurOptions` handle,
every handle and returned string has a free function, and errors are
status codes with `occur_last_error_message()`; `scripts/c_install.sh`
installs pkg-config and CMake files. See the
[C ABI's README](https://github.com/candavere/occur/blob/main/crates/occur-ffi/README.md).

The Rust crates are the supported surface. The C, Python and WebAssembly
bindings in this repository are experimental, unpublished, and not
supported yet.

## AI-assisted development

<!-- BEGIN GENERATED: ai-disclosure -->
AI assistance was used in building this project.
<!-- END GENERATED: ai-disclosure -->

## License

Copyright (C) 2026 Deep Mehta. Licensed under the
[Apache License, Version 2.0](https://github.com/candavere/occur/blob/main/LICENSE).
