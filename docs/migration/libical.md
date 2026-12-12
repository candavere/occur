<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# From libical

For C code that expands recurrences with libical's `icalrecur_*` API
(libical 3.x or 4.x; libical 4 replaced the by-value rule parser with a
refcounted pointer). Occur's C ABI (`crates/occur-ffi`, ABI version 4) is **experimental and
unpublished**; the header is `crates/occur-ffi/include/occur.h` and
[crates/occur-ffi/README.md](../../crates/occur-ffi/README.md) has
building and linking (`scripts/c_install.sh`, pkg-config, CMake). Occur
does not parse `VCALENDAR` or `VEVENT`: keep libical (or another parser)
for that and pass each event's properties to Occur as strings.

A complete, compiled example of the loop below is the
[C libical recipe](../recipes/c-libical.md).

## The calls side by side

| libical 4.0.9 | Occur C ABI |
|---|---|
| `icalrecurrencetype_new_from_string(rule)` (unref when done; `icalrecurrencetype_from_string` in 3.x) + `icaltime_from_string(start)` + `icaltime_set_timezone(&start, icaltimezone_get_builtin_timezone(tzid))` | `occur_parse(rule, "TZID=Zone:YYYYMMDDTHHMMSS", opts, &set)`: one call, DTSTART required |
| `icalrecur_iterator_new(recur, start)` | `occur_iter_new(set, &it)` (forward) or `occur_set_iter_rev(set, &it)` (needs COUNT or UNTIL) |
| `icalrecur_iterator_next(it)` until `icaltime_is_null_time` | `occur_iter_next(it, &inst) == OCCUR_SOME`, or `occur_iter_next_string` for RFC 3339 text; `occur_iter_end_reason` says why it ended |
| `icalrecur_iterator_free(it)` | `occur_iter_free(it)`; `occur_set_free(set)` |
| `icalrecur_iterator_set_start(it, t)` | `occur_set_after(set, key, inclusive, &inst)`, or `occur_set_between` for a window |
| `icalrecur_expand_recurrence(rule, start, count, array)` | `occur_set_between` into a caller array, up to the collection limit |
| RDATE, EXDATE and RECURRENCE-ID handled by the caller around `icalcomponent_foreach_recurrence` | `occur_set_parse` reads DTSTART, RRULE, RDATE, EXDATE and VTIMEZONE lines; `occur_set_add_override` moves or cancels one instance |
| `icalerrno` | a status code from every call; `occur_last_error_message()` (one line) and `occur_last_error_property`, `_position`, `_rfc` |
| `struct icaltimetype` | `OccurInstance`: wall-clock fields, UTC offset, kind and a sortable `key` |

The full list of C functions and their layers is in
[API layers](../API_LAYERS.md#c-cratesoccur-ffi).

## Where the answers differ

From the libical differential (`tools/libical-diff`, 600 random floating
rules with libical 4.0.9) and the seeded zoned comparison in
[tools/diff](https://github.com/candavere/occur/blob/main/tools/diff/README.md);
both are described in
[Incompatibilities](../incompatibilities.md#libical-409):

- libical drops a DTSTART the rule does not produce; Occur always returns
  it first ([ADR-0009](../adr/0009-dtstart-first-instance.md)). The
  `libical` preset (`occur_options_set_compat(opts, "libical")`) reads it
  libical's way, and also counts BYWEEKNO intervals in week-numbering
  years and accepts empty rule parts, as libical does.
- BYSETPOS: libical has applied it differently (not at all with FREQ=WEEKLY
  in 3.x, beyond a DAILY or HOURLY period in some rules); neither class
  occurred in the libical 4.0.9 runs. Occur applies it per period
  ([ADR-0027](../adr/0027-bysetpos-ordering.md)).
- A time in a DST gap: libical moves some later instances forward by the
  gap too; Occur moves only the instance in the gap
  ([ADR-0005](../adr/0005-gap-policy-shift-default.md)). A repeated time:
  libical takes the second pass in some cases, Occur the first
  ([ADR-0006](../adr/0006-fold-first-occurrence.md)).
- An RDATE equal to an RRULE instance is returned twice by libical, once
  by Occur.
- Rules RFC 5545 forbids are an error in Occur, a status code with a
  one-line message ([ADR-0029](../adr/0029-strict-parsing.md)).

The Occur answers are checked against the RFC examples, an independent
oracle and the conformance/v1 corpus; see
[How this is tested](../testing.md).
