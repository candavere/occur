<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Guide

## What Occur is

Occur is a Rust library and command-line tool for expanding iCalendar
recurrence sets (`DTSTART`, `RRULE`, `RDATE` and `EXDATE` from RFC 5545),
including RFC 7529 `RSCALE` for non-Gregorian calendars. It is built on
[jiff](https://github.com/BurntSushi/jiff), says exactly what happens at a DST
gap or overlap, and is deterministic for a given version and pinned time-zone
database. The Rust crates are the supported surface. The C, Python and
WebAssembly bindings in this repository are experimental, unpublished, and
not supported yet.

## Three layers

Occur's Rust API comes in three layers. Most programs need
only the first.

1. **Layer 1, the crate root.** `occur::parse(rule, dtstart)` returns the
   instances as an iterator and `occur::next(rule, dtstart, n)` returns the
   first `n`. The root also has `Error`, `ErrorKind`, `Occurrence` and the
   `IntoDtstart` trait.
2. **Layer 2, named modules.** `occur::sets` (whole recurrence sets with
   `RDATE`, `EXDATE` and `RECURRENCE-ID` overrides), `occur::query` (`nth`,
   `between`, reverse iteration, end reasons), `occur::builder` (rules built
   in code), `occur::tz` (time zones, the DST-gap policy, the tzdb version),
   `occur::civil` (dates and times without a zone), `occur::options`
   (parsing and compatibility options, the step budget) and
   `occur::diagnostics` (the parts of an error).
3. **Layer 3, `occur::spec`.** Raw property types and RFC 7529 details:
   calendars for `RSCALE`, `SKIP`, `VTIMEZONE`, the jCal and xCal codecs,
   raw value parsers and the supported-range constants.

Every public item is in exactly one layer; the full list is
[API layers](API_LAYERS.md).

## The start is required

`DTSTART` is the first instance and the source of every part the rule
leaves out (the time of day, the weekday, the day of the month). Occur never
assumes one. The `dtstart` argument of `occur::parse` and `occur::next`
takes:

| Form | Meaning |
|---|---|
| `"20260105T090000"` | a floating local time (no zone) |
| `"20260105T090000Z"` | UTC |
| `"TZID=Europe/Berlin:20260105T090000"` | a local time in an IANA zone |
| `"VALUE=DATE:20260105"` | an all-day start |
| `"DTSTART;TZID=Europe/Berlin:20260105T090000"` | the whole content line |
| `occur::sets::Stamp`, `occur::civil::Date`, `occur::civil::DateTime` | typed values |

A date-only start in iCalendar text must include `VALUE=DATE`. Without it,
`DTSTART` defaults to `DATE-TIME`, so `DTSTART:20261207` is rejected (RFC
5545 §3.2.20 and §3.8.2.4). For an all-day recurrence every Monday, use:

```text
DTSTART;VALUE=DATE:20261207
RRULE:FREQ=WEEKLY;BYDAY=MO
```

The first three occurrences are `2026-12-07`, `2026-12-14` and `2026-12-21`,
as dates without a time or time zone. With `occur::parse` or `occur::next`,
pass `"VALUE=DATE:20261207"` as the start argument.

## Errors

An `occur::Error` prints one plain line. `Error::details()` returns the
property, the position of the rule part and the RFC section, for tools and
for readers who want them.

```rust
let e = occur::next("FREQ=DAILY;;COUNT=3", "20260105T090000", 3).unwrap_err();
assert_eq!(e.to_string(), "invalid RRULE: empty part (two semicolons in a row?)");
let d = e.details();
assert_eq!((d.property, d.position), (Some("RRULE"), Some(2)));
assert_eq!(d.rfc.as_deref(), Some("RFC 5545 §3.3.10"));
```

## DST and calendars


On 8 March 2026 New York clocks jump from 02:00 to 03:00, so 02:30 does not
exist that day. With the default shift the instance moves to 03:30 EDT and
still counts toward `COUNT`; with `--gap skip` (`GapPolicy::Skip`) it is
dropped and `COUNT` reaches one day further.

<!-- BEGIN GENERATED: dst-gap -->
```console
$ occur --dtstart TZID=America/New_York:20260307T023000 --rrule 'FREQ=DAILY;COUNT=4'
2026-03-07T02:30:00-05:00[America/New_York]
2026-03-08T03:30:00-04:00[America/New_York]
2026-03-09T02:30:00-04:00[America/New_York]
2026-03-10T02:30:00-04:00[America/New_York]
$ occur --dtstart TZID=America/New_York:20260307T023000 --rrule 'FREQ=DAILY;COUNT=4' --gap skip
2026-03-07T02:30:00-05:00[America/New_York]
2026-03-09T02:30:00-04:00[America/New_York]
2026-03-10T02:30:00-04:00[America/New_York]
2026-03-11T02:30:00-04:00[America/New_York]
```

| # | Default (`--gap shift`) | Opt-in `--gap skip` |
|---|---|---|
| 1 | `2026-03-07T02:30:00-05:00[America/New_York]` | `2026-03-07T02:30:00-05:00[America/New_York]` |
| 2 | `2026-03-08T03:30:00-04:00[America/New_York]` | `2026-03-09T02:30:00-04:00[America/New_York]` |
| 3 | `2026-03-09T02:30:00-04:00[America/New_York]` | `2026-03-10T02:30:00-04:00[America/New_York]` |
| 4 | `2026-03-10T02:30:00-04:00[America/New_York]` | `2026-03-11T02:30:00-04:00[America/New_York]` |
<!-- END GENERATED: dst-gap -->

On 1 November 2026 New York clocks go back from 02:00 to 01:00, so 01:30
happens twice. Occur uses the first occurrence, the earlier offset.

<!-- BEGIN GENERATED: fold -->
```console
$ occur --dtstart TZID=America/New_York:20261031T013000 --rrule 'FREQ=DAILY;COUNT=3'
2026-10-31T01:30:00-04:00[America/New_York]
2026-11-01T01:30:00-04:00[America/New_York]
2026-11-02T01:30:00-05:00[America/New_York]
```
<!-- END GENERATED: fold -->

RFC 7529 `RSCALE` expands rules in other calendars through ICU4X (the
`occur-icu` crate). `RSCALE=CHINESE` with the first day of the first month
gives the Chinese New Year; the output is in Gregorian dates.

<!-- BEGIN GENERATED: rscale -->
```console
$ occur --dtstart VALUE=DATE:20260217 --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=5'
2026-02-17
2027-02-06
2028-01-26
2029-02-13
2030-02-03
```
<!-- END GENERATED: rscale -->

## What it doesn't do


- **No `.ics` parsing.** Occur expands recurrence sets only. It does not
  parse `VCALENDAR` or `VEVENT`; pass it the content lines, as shown in [Common tasks](common-tasks.md).
- **Strict input.** Rules that RFC 5545 forbids are rejected, not guessed:
  for example `BYWEEKNO` outside `FREQ=YEARLY`, a UTC `UNTIL` with a floating
  `DTSTART`, `EXRULE` (removed in RFC 5545) and several `RRULE`s (opt in
  with `MultipleRrules::Union`). `BYEASTER` is not supported.
- **`DTSTART` is always the first instance**, even when it does not match the
  rule. Some libraries drop it; RFC 5545 leaves such sets undefined.
- **Chinese and Dangi dates after 2100** are ICU4X's approximation: up to
  2100 they agree with sxtwl, after it they can differ (the first New Year
  difference is 2104).
- **Observational Islamic calendars** (`islamic`, `islamic-rgsa`) are
  rejected with an error; the deterministic Hijri calendars are supported.
- **Bindings.** The C, Python and WebAssembly bindings are experimental,
  unpublished, and not supported yet.

Where Occur's answers differ from libical, python-dateutil and other
libraries, and why:
[incompatibilities and FAQ](https://github.com/candavere/occur/blob/main/docs/incompatibilities.md).
