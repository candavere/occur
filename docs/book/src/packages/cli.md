<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# occur-cli

The `occur` command: expand iCalendar recurrence rules (RFC 5545 RRULE,
RDATE, EXDATE, and RFC 7529 RSCALE) from the command line, with
[Occur](https://github.com/candavere/occur).

The common case is `occur next "<RRULE>" --start <DTSTART>`, which prints
the first 10 instances (`--count N` for another number). The start is
required; there is no default.

```console
$ occur next 'FREQ=WEEKLY;BYDAY=MO' --start 20260105T090000 --count 2
2026-01-05T09:00:00
2026-01-12T09:00:00
```

The general form takes content lines:

```console
$ occur 'DTSTART;TZID=Europe/Berlin:20260105T090000' 'RRULE:FREQ=MONTHLY;BYDAY=1MO,-1FR;COUNT=4'
2026-01-05T09:00:00+01:00[Europe/Berlin]
2026-01-30T09:00:00+01:00[Europe/Berlin]
2026-02-02T09:00:00+01:00[Europe/Berlin]
2026-02-27T09:00:00+01:00[Europe/Berlin]
```

Content lines come from positional arguments, `--file`, standard input or
`--dtstart` / `--rrule` / `--rdate` / `--exdate`. Modes: list (default),
`--between`, `--contains`, `--nth`, `--rev`, and the jCal / xCal codecs.
`occur --help` lists the common options and `occur --help-all` lists every
option.

Exit status: 0 success (a set that ends at the supported range is noted on
standard error); 1 `--nth` found no such instance; 2 an input or option
error; 3 the step budget ran out before the answer (raise it with
`--step-budget N`); 4 an internal error.

Rust 1.88 or newer. Licensed under the Apache License, Version 2.0.
