<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Occur against the rrule crate

A head-to-head comparison of Occur and [rrule](https://crates.io/crates/rrule)
(rust-rrule) on the same rules and queries.

Timings: **measured (Mac strict run)** on Apple Silicon (`macos`, `aarch64`,
8 CPUs, `--seed 20261208`, 30 rounds, 3 warmup rounds, 20 ms target per
sample). Both timing harnesses check `compare --strict` first (`tzdb`: Occur
`jiff-tzdb 2026f`, `rrule` `chrono-tz 2025b`; 32 queries, 2 declared
differences, 0 undeclared, 0 vanished).

## Measured results (ab harness, Apple Silicon)

Absolute medians from `cargo run --release -p occur-bench --bin ab -- --seed 20261208`
(30 samples per arm, reported in microseconds, `1 us = 1,000 ns`). The `nth`
and `between` rows are reported as absolute times only, with no ratios. Rows
whose identical `occur` and `occur-aa` arms differ by 2% or more are marked
`noisy` and excluded from comparisons.

### List queries

| Row | occur (us) | occur-aa (us) | rrule (us) | A/A noise |
|---|---|---|---|---|
| list/daily/n1000 | 187.44 | 188.16 | 134.12 | 0.38% (ok) |
| list/weekly BYDAY/n1000 | 146.74 | 143.78 | 135.66 | 2.04% (noisy) |
| list/monthly BYSETPOS/n500 | 350.87 | 349.53 | 244.13 | 0.38% (ok) |
| list/yearly BYWEEKNO/n200 | 154.72 | 153.26 | 248.45 | 0.95% (ok) |
| list/zoned DST-crossing hourly/n1000 | 246.76 | 247.36 | 186.79 | 0.24% (ok) |
| list/daily floating/n1000 | 136.97 | 138.94 | 157.67 | 1.43% (ok) |
| list/daily UTC/n1000 | 136.74 | 136.72 | 129.86 | 0.01% (ok) |
| list/hourly UTC/n1000 | 178.83 | 178.62 | 183.61 | 0.12% (ok) |

### Random access (`nth`) queries (absolute times)

| Row | occur (us) | occur-aa (us) | rrule (us) | A/A noise |
|---|---|---|---|---|
| nth/daily/10000 | 6.78 | 6.80 | 1321.69 | 0.36% (ok) |
| nth/weekly BYDAY/5000 | 7.92 | 7.91 | 660.23 | 0.10% (ok) |
| nth/monthly BYSETPOS/200 | 19.72 | 19.67 | 97.09 | 0.24% (ok) |
| nth/yearly BYWEEKNO/50 | 22.18 | 22.21 | 62.47 | 0.13% (ok) |

### Window (`between`) queries (absolute times)

| Row | occur (us) | occur-aa (us) | rrule (us) | rrule-range (us) | A/A noise |
|---|---|---|---|---|---|
| between/daily/1898571600-1901246400 | 9.05 | 9.07 | 204.12 | 203.65 | 0.15% (ok) |
| between/zoned DST-crossing hourly/1825545600-1825632000 | 16.86 | 16.88 | 2670.62 | 2657.94 | 0.13% (ok) |
| between/monthly BYSETPOS/2208988800-2240611200 | 11.69 | 11.69 | 87.72 | 87.73 | 0.01% (ok) |
| between/yearly BYWEEKNO/2524608000-2840140800 | 10.81 | 10.83 | 43.17 | 43.41 | 0.17% (ok) |
| between/daily UTC/1898571600-1901246400 | 5.16 | 5.16 | 196.60 | 196.53 | 0.05% (ok) |
| between/hourly UTC/1825545600-1825632000 | 5.34 | 5.34 | 2628.95 | 2612.19 | 0.07% (ok) |

### Cold start (parse + first 10 instances)

| Row | occur (us) | occur-aa (us) | rrule (us) | A/A noise |
|---|---|---|---|---|
| cold/daily/take10 | 4.08 | 4.08 | 3.08 | 0.10% (ok) |
| cold/weekly BYDAY/take10 | 4.00 | 3.99 | 3.48 | 0.13% (ok) |
| cold/monthly BYSETPOS/take10 | 9.60 | 9.59 | 6.65 | 0.03% (ok) |
| cold/yearly BYWEEKNO/take10 | 9.77 | 9.81 | 14.18 | 0.36% (ok) |
| cold/zoned DST-crossing hourly/take10 | 8.06 | 8.06 | 3.64 | 0.04% (ok) |
| cold/daily floating/take10 | 2.98 | 2.98 | 3.17 | 0.11% (ok) |
| cold/daily UTC/take10 | 2.97 | 2.97 | 2.85 | 0.17% (ok) |
| cold/hourly UTC/take10 | 3.41 | 3.41 | 3.44 | 0.02% (ok) |

## Setup

- rrule 0.14.0 (chrono-tz 0.10.4); release profile. Each library runs on
  its own time-zone data: rrule on chrono-tz (IANA 2025b), Occur on jiff's
  bundled tzdb (IANA 2026f); `compare --strict` checks both versions.
- Code: [`crates/occur-bench`](https://github.com/candavere/occur/tree/main/crates/occur-bench) (not published).
  `cargo run --release -p occur-bench --bin compare -- --strict` checks the
  answers and exits non-zero on any difference that is not one of the two
  declared below. `cargo run --release -p occur-bench --bin ab` is the
  timing harness of record: interleaved A/B sampling (each round runs every
  arm once, in a seeded random order) with an A/A control arm and the
  noise gate (a row whose two identical Occur arms differ by 2% or more is
  marked noisy and left out of any claim). `cargo bench -p occur-bench
  --bench vs_rrule` times the same queries with criterion (30 samples,
  1 s warm-up, 3 s measurement). Both timing harnesses run the correctness
  check first and stop if it fails. Parsing is outside the timed part for
  both libraries, except on the cold-start rows.
- rrule arms: its iterator (`take`, `Iterator::nth`, and `skip_while` plus
  `take_while` for a window) and, on the window rows, its range API
  (`after(lo)`, `before(hi - 1 s)`, `all_unchecked()`; both bounds are
  inclusive, so this is the window [lo, hi) on whole seconds).
- Answers are compared as Unix seconds, or on the wall clock for the
  floating row (rrule reads a floating DTSTART in the machine's own zone).

| Case | Rule |
|---|---|
| daily | `FREQ=DAILY` from 2026-01-01 09:00 New York |
| weekly BYDAY | `FREQ=WEEKLY;BYDAY=MO,WE,FR` from 2026-01-05 09:00 New York |
| monthly BYSETPOS | `FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1` from 2026-01-30 17:00 New York |
| yearly BYWEEKNO | `FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO` from 2026-05-11 09:00 New York |
| zoned DST-crossing hourly | `FREQ=HOURLY` from 2026-03-07 00:00 New York (crosses the 8 March gap) |
| daily floating | `FREQ=DAILY` from 2026-01-01 09:00, floating |
| daily UTC | `FREQ=DAILY` from 2026-01-01 14:00 UTC |
| hourly UTC | `FREQ=HOURLY` from 2026-03-07 05:00 UTC |

Queries: a list of each case's first instances (1000, 500 for monthly,
200 for yearly); `nth` daily [10000], weekly BYDAY [5000], monthly
BYSETPOS [200] and yearly BYWEEKNO [50]; `between` daily (March 2030),
hourly (one UTC day in November 2027), monthly BYSETPOS (the UTC year
2040), yearly BYWEEKNO (2050 to 2059), daily UTC (March 2030) and hourly
UTC (the same day in 2027); and a cold start (parse, then the first 10
instances) for every case. The monthly and yearly `nth` indexes ask for
instances before 2100 (see "BYWEEKNO from 2100" below). The `nth` and
`between` rows will be reported as absolute times only, with no ratio.

## Correctness, reported separately

The answers do not depend on the machine; `compare` prints them.

| Query | Result |
|---|---|
| list daily (1000), weekly BYDAY (1000), monthly BYSETPOS (500) | agree |
| list yearly BYWEEKNO (200) | differ (declared): 126 of 200, every instance from 2100-05-17 on |
| list zoned DST-crossing hourly (1000) | differ (declared): from index 27 on (one instance apart) |
| list daily floating, daily UTC, hourly UTC (1000 each) | agree |
| every `nth` row | agree |
| every `between` row, both rrule arms | agree |
| every cold-start row | agree |

Why they differ:

- **BYWEEKNO from 2100.** rrule reads time zones from chrono-tz, whose
  prebuilt table for America/New_York ends with the transition at Unix
  4097214000 (2099-11-01); after it the offset stays at EST, so rrule puts
  2100-05-17 09:00 at 14:00 UTC. Occur uses jiff, which applies the tz
  database's rule for future years and gives EDT, 13:00 UTC. Before 2100
  the two agree.
- **The spring-forward hour.** 2026-03-08 02:00 does not exist in New York.
  Both libraries put it at 03:00 EDT (07:00 UTC), the same instant as the
  next hourly instance. rrule returns that instant twice (indexes 26 and 27);
  Occur returns it once, because a recurrence set holds each instant once
  (RFC 5545 §3.8.5.1: "Duplicate instances are ignored."). From index 27 on
  Occur is one instance ahead. `GapPolicy::Skip` does not give rrule's
  sequence either: it drops 02:00 instead of merging it into 03:00, so the
  members are the same as with Occur's default (checked with the CLI on
  `FREQ=HOURLY;COUNT=30` from 2026-03-07 00:00 New York: identical output
  under `--gap shift` and `--gap skip`). These are the two RFC readings, the
  pre-erratum text of RFC 5545 §3.3.10 (Skip) and erratum 4271 (Shift);
  rrule's extra instance comes from returning the shifted instant a second
  time.

## Where rrule is ahead (features)

| | rrule 0.14.0 | Occur 0.2 |
|---|---|---|
| `EXRULE` | yes (`exrule` feature) | rejected (removed in RFC 5545) |
| `BYEASTER` | yes (`by-easter` feature) | no |
| serde | yes (`serde` feature) | no |
| Value types | chrono and chrono-tz | jiff |
| Track record | on crates.io since October 2020, about 2.0 million downloads (crates.io, 3 December 2026) | first release 2 December 2026 |
| MSRV | 1.74.0 (`rust-version` of 0.14.0) | 1.88 |
