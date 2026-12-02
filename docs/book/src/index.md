<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
<p align="center">
  <img src="https://raw.githubusercontent.com/candavere/occur/main/docs/assets/occur-banner.svg" width="880" alt="Radial clock of daily recurrence instances in America/New_York: the 02:30 mark in the March DST gap shifts to 03:30 EDT, two overlapping dots mark the November fall-back fold, and faint Chinese and Hebrew calendar rings hint at RSCALE.">
</p>

<h1 align="center">Occur</h1>

<p align="center">iCalendar recurrence rules for Rust, with a defined answer for every DST gap and overlap.</p>

<p align="center">
<a href="https://github.com/candavere/occur/actions/workflows/ci.yml"><img src="https://github.com/candavere/occur/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache-2.0"></a>
<a href="https://github.com/candavere/occur/blob/main/Cargo.toml"><img src="https://img.shields.io/badge/MSRV-1.88-orange" alt="MSRV: Rust 1.88"></a>
<a href="https://candavere.github.io/occur/"><img src="https://img.shields.io/badge/docs-mdBook-informational" alt="Documentation (mdBook)"></a>
<a href="https://crates.io/crates/occur"><img src="https://img.shields.io/crates/v/occur.svg" alt="crates.io"></a>
<a href="https://docs.rs/occur"><img src="https://docs.rs/occur/badge.svg" alt="docs.rs"></a>
</p>

Occur is a Rust library and command-line tool for expanding iCalendar
recurrence sets (`DTSTART`, `RRULE`, `RDATE` and `EXDATE` from RFC 5545),
including RFC 7529 `RSCALE` for non-Gregorian calendars. It is built on
[jiff](https://github.com/BurntSushi/jiff), says exactly what happens at a DST
gap or overlap, and is deterministic for a given version and pinned time-zone
database. The Rust crates are the supported surface. The C, Python and
WebAssembly bindings in this repository are experimental, unpublished, and
not supported yet.

## Install

The library:

```toml
[dependencies]
occur = "0.1"
```

The command-line tool is the `occur-cli` crate, which installs a binary called
`occur`:

```sh
cargo install occur-cli
```

The MSRV is Rust 1.88.

## Parse a recurrence set

A recurrence set is the `DTSTART`, `RRULE`, `RDATE` and `EXDATE` content
lines of one event, one per line. `RecurrenceSet::parse` reads them and
returns a typed error for anything RFC 5545 does not allow.

```rust
use occur::RecurrenceSet;

let set = RecurrenceSet::parse(
    "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=5",
)?;
# let _ = set;
# Ok::<(), occur::Error>(())
```

## Iterate, jump, or ask for a window

`iter` lists instances in order, lazily:

```rust
# use occur::RecurrenceSet;
let set = RecurrenceSet::parse(
    "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=5",
)?;
for occ in set.iter()? {
    println!("{occ}");
}
# Ok::<(), occur::Error>(())
```

```text
2026-03-07T02:30:00-05:00[America/New_York]
2026-03-08T03:30:00-04:00[America/New_York]
2026-03-09T02:30:00-04:00[America/New_York]
2026-03-10T02:30:00-04:00[America/New_York]
2026-03-11T02:30:00-04:00[America/New_York]
```

`nth` returns one instance by its 0-based index, without listing the ones
before it when the rule allows that:

```rust
# use occur::RecurrenceSet;
let set = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR")?;
let tenth = set.nth(9)?.expect("the rule has no end");
assert_eq!(tenth.to_string(), "2026-01-21T09:00:00");
# Ok::<(), occur::Error>(())
```

`between` returns the instances in a half-open window `[start, end)`:

```rust
use occur::{RecurrenceSet, value::parse_dtstart};

let set = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY")?;
let march = set.between(
    &parse_dtstart("20260301T000000")?,
    &parse_dtstart("20260401T000000")?,
)?;
assert_eq!(march.len(), 31);
# Ok::<(), occur::Error>(())
```

`contains`, `iter_rev` and `end_reason` complete the access API. Every call
is bounded by a step budget (`Options::with_step_budget`, default 2,000,000
periods) and returns `Error::StepBudgetExceeded` when it is spent.

### From the command line

Expand the first Monday and the last Friday of each month in Berlin:

<!-- BEGIN GENERATED: quick-cli -->
```console
$ occur --dtstart TZID=Europe/Berlin:20260105T090000 --rrule 'FREQ=MONTHLY;BYDAY=1MO,-1FR;COUNT=4'
2026-01-05T09:00:00+01:00[Europe/Berlin]
2026-01-30T09:00:00+01:00[Europe/Berlin]
2026-02-02T09:00:00+01:00[Europe/Berlin]
2026-02-27T09:00:00+01:00[Europe/Berlin]
```
<!-- END GENERATED: quick-cli -->

`occur --help` lists `--between`, `--nth`, `--contains`, `--rev` and the
other options.

### From an existing calendar parser

Occur does not read `.ics` files. Take the `DTSTART`, `RRULE`, `RDATE` and
`EXDATE` properties from the parser you already use, write each one back as a
content line (name, parameters, value), and pass the lines to
`RecurrenceSet::parse`. With the [`ical`](https://crates.io/crates/ical)
crate:

```rust
let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:standup\r\n\
DTSTART;TZID=Europe/Paris:20260105T093000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=3\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
for cal in ical::IcalParser::new(ics.as_bytes()) {
    for event in cal?.events {
        let mut lines = Vec::new();
        for p in &event.properties {
            if !["DTSTART", "RRULE", "EXDATE", "RDATE"].contains(&p.name.as_str()) {
                continue;
            }
            let params: String = (p.params.iter().flatten())
                .map(|(k, v)| format!(";{k}={}", v.join(",")))
                .collect();
            lines.push(format!("{}{params}:{}", p.name, p.value.as_deref().unwrap_or("")));
        }
        let set = occur::RecurrenceSet::parse(&lines.join("\n"))?;
        assert_eq!(set.iter()?.count(), 3);
    }
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

`ical` is not an Occur dependency; any parser that gives you property names,
parameters and values works the same way. The full recipe is
[examples/ics_expand.rs](https://github.com/candavere/occur/blob/main/examples/ics_expand.rs)
([walkthrough](https://github.com/candavere/occur/blob/main/docs/ics-recipe.md)).

## DST and calendars

Every block in this section is generated by `scripts/gen_readme_examples.py`,
which runs the `occur` binary built from this repository and pastes its real
output; CI fails when the README is stale.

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
  parse `VCALENDAR` or `VEVENT`; pass it the content lines, as shown above.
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

## Performance vs rust-rrule

One run, one machine (Linux aarch64 VM, ARM Neoverse-V2, 2 CPUs), with the
[rrule crate](https://crates.io/crates/rrule) 0.14.0, criterion 0.8.2 (30
samples), rustc 1.100.1 and the release profile. Intervals are within this
run only, and the comparison is being redone on two machines for 0.1.2. Each
library runs on its own time-zone data (rrule: chrono-tz 0.10.4, IANA 2025b;
Occur: jiff's bundled IANA 2026f). Every rule is in America/New_York. The
full intervals and raw output are in
[docs/benchmark-rrule.md](https://github.com/candavere/occur/blob/main/docs/benchmark-rrule.md).

Listing instances one by one, rrule was faster in 4 of 5 cases, by 1.7 to
3.2 times:

| Query | Occur | rrule | Faster | Outputs |
|---|---|---|---|---|
| list 1000, `FREQ=DAILY` | 499.44 µs | 242.51 µs | rrule, 2.06x | agree |
| list 1000, `FREQ=WEEKLY;BYDAY=MO,WE,FR` | 368.74 µs | 221.83 µs | rrule, 1.66x | agree |
| list 500, `FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1` | 917.73 µs | 290.21 µs | rrule, 3.16x | agree |
| list 1000, `FREQ=HOURLY` across the March DST gap | 538.30 µs | 296.87 µs | rrule, 1.81x | **differ** (see below) |
| list 200, `FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO` | 159.73 µs | 245.70 µs | Occur, 1.54x | **differ** (see below) |

`nth` and `between` are shown without a ratio. rrule answers them by walking
from `DTSTART`, so its time grows with the distance from `DTSTART`, and the
distance chosen for this run sets the ratio. Occur uses a closed form for
`nth` and a seek to the window for `between`.

| Query | Occur | rrule | Outputs |
|---|---|---|---|
| `nth` 10000, daily | 885.65 ns | 2.5386 ms | agree |
| `nth` 5000, weekly BYDAY | 1.1450 µs | 1.1488 ms | agree |
| `between`, one month of a daily rule in 2030 | 18.640 µs | 375.50 µs | agree |
| `between`, one day of an hourly rule in 2027 | 19.492 µs | 4.3213 ms | agree |

The outputs differ in two places. After 2099 chrono-tz's New York table runs
out and rrule stays on EST (126 of the 200 BYWEEKNO instances are an hour
later), and rrule returns the 07:00 UTC instant twice in the hourly
spring-forward gap, where Occur returns it once. Reproduce with
`cargo bench -p occur-bench --bench vs_rrule` (answers:
`cargo run --release -p occur-bench --bin compare`).

Where rrule is ahead:

| | rrule 0.14.0 | Occur 0.1 |
|---|---|---|
| `EXRULE` | yes (`exrule` feature) | rejected (removed in RFC 5545) |
| `BYEASTER` | yes (`by-easter` feature) | no |
| serde | yes (`serde` feature) | no |
| Value types | chrono and chrono-tz | jiff |
| Track record | on crates.io since October 2020, about 2.0 million downloads (crates.io, 3 December 2026) | first release 2 December 2026 |
| MSRV | 1.74.0 (`rust-version` of 0.14.0) | 1.88 |

## How this is tested

Two expansion strategies that must agree, RFC example tests, Kani proofs,
fuzzing, a libical differential and calendar cross-checks. The checks, the
latest recorded numbers and the decision records are on one page:
[How this is tested](https://github.com/candavere/occur/blob/main/docs/testing.md).

## Security

Untrusted recurrence input can cost CPU and memory; see
[SECURITY.md](https://github.com/candavere/occur/blob/main/SECURITY.md) for the threat model,
the bounds and how to report a problem privately.

## AI-assisted development

<!-- BEGIN GENERATED: ai-tools -->
AI assistance was used in building this project.
<!-- END GENERATED: ai-tools -->

## License

Copyright (C) 2026 Deep Mehta. Licensed under the
[Apache License, Version 2.0](https://github.com/candavere/occur/blob/main/LICENSE).
