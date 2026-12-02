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
<!-- enable after cargo publish -->
<!-- <a href="https://crates.io/crates/occur"><img src="https://img.shields.io/crates/v/occur.svg" alt="crates.io"></a> -->
<!-- <a href="https://docs.rs/occur"><img src="https://docs.rs/occur/badge.svg" alt="docs.rs"></a> -->
</p>

Occur is a Rust library and command-line tool for expanding iCalendar
recurrence sets (`DTSTART`, `RRULE`, `RDATE` and `EXDATE` from RFC 5545),
including RFC 7529 `RSCALE` for non-Gregorian calendars. It is built on
[jiff](https://github.com/BurntSushi/jiff), says exactly what happens at a DST
gap or overlap, and is deterministic for a given version and pinned time-zone
database. The Rust crates are the supported surface; the C, Python and
WebAssembly bindings live in this repository but are not published yet.

## Quick start

### Install

The command-line tool is the `occur-cli` crate, which installs a binary called
`occur`. The MSRV is Rust 1.88.

```sh
cargo install --git https://github.com/candavere/occur occur-cli
```

To use the library, add it as a Git dependency:

```toml
[dependencies]
occur = { git = "https://github.com/candavere/occur" }
```

### Command line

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

### Rust

```rust
use occur::RecurrenceSet;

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

## Performance vs rust-rrule

One run of the same rules and queries on Occur and the
[rrule crate](https://crates.io/crates/rrule) 0.14.0, timed with criterion
0.8.2 (30 samples) on Linux aarch64, ARM Neoverse-V2, 2 CPUs, rustc 1.100.1,
release profile. Every rule is in America/New_York. Times are criterion's
estimates; the full intervals, the machine and the raw output are in
[docs/benchmark-rrule.md](https://github.com/candavere/occur/blob/main/docs/benchmark-rrule.md).

| Query | Occur | rrule | Faster |
|---|---|---|---|
| list 1000, `FREQ=DAILY` | 499.44 µs | 242.51 µs | rrule, 2.06x |
| list 1000, `FREQ=WEEKLY;BYDAY=MO,WE,FR` | 368.74 µs | 221.83 µs | rrule, 1.66x |
| list 500, `FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1` | 917.73 µs | 290.21 µs | rrule, 3.16x |
| list 200, `FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO` | 159.73 µs | 245.70 µs | Occur, 1.54x |
| list 1000, `FREQ=HOURLY` across the March DST gap | 538.30 µs | 296.87 µs | rrule, 1.81x |
| `nth` 10000, daily | 885.65 ns | 2.5386 ms | Occur, 2866x |
| `nth` 5000, weekly BYDAY | 1.1450 µs | 1.1488 ms | Occur, 1003x |
| `between`, one month of a daily rule in 2030 | 18.640 µs | 375.50 µs | Occur, 20.1x |
| `between`, one day of an hourly rule in 2027 | 19.492 µs | 4.3213 ms | Occur, 222x |

rrule is 1.7 to 3.2 times faster at listing instances one by one in 4 of 5
cases. Occur wins BYWEEKNO, and wins `nth` and `between` because it does not
walk from DTSTART (a closed form for `nth`, a seek to the window for
`between`); rrule's iterator walks from DTSTART. The answers differ in two
places: after 2099 chrono-tz's New York table runs out and rrule stays on
EST (126 of the 200 BYWEEKNO instances are an hour later), and rrule returns
the 07:00 UTC instant twice in the hourly spring-forward gap, where Occur
returns it once. Reproduce with
`cargo bench -p occur-bench --bench vs_rrule` (answers:
`cargo run --release -p occur-bench --bin compare`).

## Features

- **RFC 5545 recurrence sets:** `DTSTART`, `RRULE`, `RDATE` and `EXDATE`,
  with strict parsing and verified errata applied.
- **RFC 7529:** `RSCALE` and `SKIP` for Chinese, Hebrew, Ethiopic and other
  calendars through ICU4X, with cross-checks against independent calendars.
- **A defined DST policy:** shift by default, opt-in Skip, and the first
  occurrence in a fall-back overlap.
- **Two expansion strategies that must agree:** a lazy cursor and a brute-force oracle share the parser and calendar arithmetic and are cross-checked; the libical differential and calendar cross-checks cover the shared parts.
- **Bounded access API:** `iter`, `iter_rev`, `nth`, `between`, `contains` and
  `end_reason`, with `Options::step_budget` (default 2,000,000 periods) and
  `Error::StepBudgetExceeded` when it is spent.
- **Termination:** rules that can never match end, and unsupported calendar
  ranges are reported as a distinct end reason.
- **Deterministic:** IANA zones from jiff, `VTIMEZONE` support, a bundled tzdb,
  and a `no_std` + `alloc` core.
- **Bindings in the repo:** C ABI version 3, Python (PyO3) and WebAssembly are
  frozen and not published.

Decision records: [architecture decision records](https://github.com/candavere/occur/blob/main/docs/adr/README.md).

## Correctness and verification

Occur computes a function of its inputs: f(DTSTART, RRULE, RDATE\*,
EXDATE\*, VTIMEZONE\*, options; tzdb pinned by Cargo.lock) gives a lazy,
strictly increasing, duplicate-free sequence of zoned instants ending no
later than the range end, or a typed error
([design](https://github.com/candavere/occur/blob/main/docs/DESIGN.md)). Its
verification combines Rust tests, pytest, Node tests, Kani proofs, cargo-fuzz,
a differential run against libical 3.0.20 and calendar cross-checks against
libraries that do not use ICU4X. Fuzzing is robustness evidence (no panic,
bounded time), not correctness evidence. The numbers below are copied by the
README generator from the generated reports, not typed by hand.

<!-- BEGIN GENERATED: verification -->
From the last recorded runs (conformance run 2026-12-02T07:26:43Z to 2026-12-02T07:32:00Z):

- `scripts/conformance.sh`: 21 of 21 steps exited 0 ([CONFORMANCE.md](https://github.com/candavere/occur/blob/main/docs/CONFORMANCE.md)).
- Rust: 287 tests passed, 0 failed, 3 ignored (opt-in: the full cross-check in `tests/access.rs` and the failure count in `crates/occur-icu/tests/limits_differential.rs`) across 38 test binaries and doc-test runs, including 42 RFC 5545 §3.8.5.3 example tests and 5 RFC 7529 §4.3 example tests.
- Python bindings: 23 pytest tests passed; WebAssembly bindings: 15 `node:test` tests passed, 0 failed.
- Kani: 5 of 5 harnesses verified, 0 failures, recorded on the maintainer's machine ([docs/verification/kani-run.txt](https://github.com/candavere/occur/blob/main/docs/verification/kani-run.txt)).
- cargo-fuzz (robustness evidence, not correctness evidence): 6 targets, `parse` 1,800,524 runs (exit 0), `expand` 1,740,585 runs (exit 0), `codec` 4,547,690 runs (exit 0), `slow` 7,551,246 runs (exit 0), `range_end` 1,757 runs (exit 0), `limits` 780 runs (exit 0), recorded on the maintainer's machine ([docs/verification/fuzz-run.txt](https://github.com/candavere/occur/blob/main/docs/verification/fuzz-run.txt)).
- libical differential (600 random rules): agrees with libical except for known libical behaviour (libical drops a DTSTART that doesn't match the rule; 347 cases): 493 of 521 rules where both produced output. 79 excluded as errors (60 libical, 19 Occur). 28 real differences, 28 traced to an ADR (22 checked on the outputs, 6 by rule shape) ([docs/verification/libical-diff.txt](https://github.com/candavere/occur/blob/main/docs/verification/libical-diff.txt)).
- Calendars, against libraries that do not use ICU4X: Chinese New Year (sxtwl) 200 of 200 years agree in 1901..2100; Chinese leap months 1900..2100 (sxtwl) 74 identical, Occur 74, reference 74; 1 Tishrei (pyluach) 4300 of 4300 years agree in 1900..6199; 1 Adar or Adar I (pyluach) 4300 of 4300 years agree in 1900..6199 ([docs/verification/calendar-crosscheck.txt](https://github.com/candavere/occur/blob/main/docs/verification/calendar-crosscheck.txt)).
- Decisions: 63 ADRs in [docs/adr/](https://github.com/candavere/occur/blob/main/docs/adr/README.md).
<!-- END GENERATED: verification -->

How each check runs: [docs/CONFORMANCE.md](https://github.com/candavere/occur/blob/main/docs/CONFORMANCE.md)
(`scripts/conformance.sh`), the decision records in
[docs/adr/](https://github.com/candavere/occur/blob/main/docs/adr/README.md), the libical
differential in [tools/libical-diff/](https://github.com/candavere/occur/blob/main/tools/libical-diff/run.sh), Kani in
the [verification log](https://github.com/candavere/occur/blob/main/docs/verification/kani-run.txt)
(`scripts/kani_run.sh`) and fuzzing in
the [fuzz log](https://github.com/candavere/occur/blob/main/docs/verification/fuzz-run.txt)
(`scripts/fuzz_run.sh`). [docs/BENCHMARKS.md](https://github.com/candavere/occur/blob/main/docs/BENCHMARKS.md)
is a single-machine run of Occur alone;
[docs/benchmark-rrule.md](https://github.com/candavere/occur/blob/main/docs/benchmark-rrule.md)
is a head-to-head run against the rrule crate on one machine, with correctness
disagreements listed separately from the timings.

### DST and calendars, shown with real output

Every block in this section is generated by `scripts/gen_readme_examples.py`,
which runs the `occur` binary built from this repository and pastes its real
output; CI fails when the README is stale.

On 8 March 2026 New York clocks jump from 02:00 to 03:00, so 02:30 does not
exist that day. With the default shift the instance moves to 03:30 EDT and
still counts toward `COUNT`; with `--gap skip` it is dropped and `COUNT`
reaches one day further.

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

RFC 7529 `RSCALE=CHINESE` with the first day of the first month gives the
Chinese New Year; the output is in Gregorian dates.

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

## Security

Untrusted recurrence input can cost CPU and memory; see
[SECURITY.md](https://github.com/candavere/occur/blob/main/SECURITY.md) for the threat model,
the bounds and how to report a problem privately.

## Comparison and FAQ

See the [FAQ, comparison table and footnotes](https://github.com/candavere/occur/blob/main/docs/incompatibilities.md)
for common questions, where Occur's answers differ from other libraries, and
the source-linked feature comparison.

## AI-assisted development

This repository was written with the help of an AI system. RFC text is
vendored and quoted mechanically, and expected test outputs were derived by
hand from the RFCs and verified errata rather than copied from other
libraries or issue reports. Review it as you would any third-party code.

## License

Copyright (C) 2026 Deep Mehta. Licensed under the
[Apache License, Version 2.0](https://github.com/candavere/occur/blob/main/LICENSE).
