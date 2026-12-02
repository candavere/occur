<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Occur against the rrule crate

A head-to-head run of Occur and [rrule](https://crates.io/crates/rrule)
(rust-rrule) on the same rules and queries. The raw output, unedited, is in
[verification/bench-rrule.txt](verification/bench-rrule.txt). One machine,
one run, and intervals are within this run only; your numbers will differ.
The comparison is being redone on two machines for 0.1.2. Each library runs
on its own time-zone data: rrule on chrono-tz 0.10.4 (IANA 2025b), Occur on
jiff's bundled IANA 2026f.

## Setup

- Machine: Linux 6.12.110+ aarch64, ARM Neoverse-V2, 2 CPUs.
- Rust 1.100.1, release profile.
- Occur 0.1.0 (this tree, jiff 1.0.3, bundled tzdb); rrule 0.14.0 (chrono-tz
  0.10.4); criterion 0.8.2 with 30 samples, 1 s warm-up, 3 s measurement.
- Code: [`crates/occur-bench`](../crates/occur-bench) (not published).
  `cargo run --release -p occur-bench --bin compare` checks the answers;
  `cargo bench -p occur-bench --bench vs_rrule` times them. Parsing is
  outside the timed loop for both libraries.
- Every rule starts in America/New_York. Answers are compared as Unix
  seconds.

| Case | Rule |
|---|---|
| daily | `FREQ=DAILY` from 2026-01-01 09:00 |
| weekly BYDAY | `FREQ=WEEKLY;BYDAY=MO,WE,FR` from 2026-01-05 09:00 |
| monthly BYSETPOS | `FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1` from 2026-01-30 17:00 |
| yearly BYWEEKNO | `FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO` from 2026-05-11 09:00 |
| zoned DST-crossing hourly | `FREQ=HOURLY` from 2026-03-07 00:00 (crosses the 8 March gap) |

## Correctness, reported separately

| Query | Result |
|---|---|
| list daily (1000) | agree |
| list weekly BYDAY (1000) | agree |
| list monthly BYSETPOS (500) | agree |
| list yearly BYWEEKNO (200) | differ: 126 of 200, every instance from 2100-05-17 on |
| list zoned DST-crossing hourly (1000) | differ: from index 27 on (one instance apart) |
| nth daily [10000], nth weekly BYDAY [5000] | agree |
| between daily (March 2030), between hourly (one UTC day in Nov 2027) | agree |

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
  Occur is one instance ahead. With `GapPolicy::Skip` Occur gives the same
  sequence (02:00 is dropped instead of merged).

## Timings

Criterion's estimate (lower and upper bound in brackets), lower is faster.

| Query | Occur | rrule |
|---|---|---|
| list daily (1000) | 499.44 µs [498.90, 500.11] | 242.51 µs [241.16, 244.50] |
| list weekly BYDAY (1000) | 368.74 µs [367.91, 369.85] | 221.83 µs [221.50, 222.24] |
| list monthly BYSETPOS (500) | 917.73 µs [916.04, 919.90] | 290.21 µs [289.71, 290.93] |
| list yearly BYWEEKNO (200) | 159.73 µs [159.59, 159.90] | 245.70 µs [245.27, 246.18] |
| list zoned DST-crossing hourly (1000) | 538.30 µs [537.60, 539.22] | 296.87 µs [296.19, 297.77] |
| nth daily [10000] | 885.65 ns [883.07, 888.14] | 2.5386 ms [2.5150, 2.5607] |
| nth weekly BYDAY [5000] | 1.1450 µs [1.1411, 1.1494] | 1.1488 ms [1.1335, 1.1591] |
| between daily (31 instances) | 18.640 µs [18.528, 18.808] | 375.50 µs [375.13, 375.76] |
| between hourly (23 instances) | 19.492 µs [19.427, 19.583] | 4.3213 ms [4.3150, 4.3270] |

What the numbers say, and only that:

- Listing instances one by one, rrule was faster in four of five cases
  (1.7 to 3.2 times), and Occur in the BYWEEKNO case.
- `nth` and `between` on these rules were faster in Occur because it answers
  them without walking from DTSTART (a closed form for `nth`, a seek to the
  window for `between`). rrule's iterator walks from DTSTART; that is how
  its documentation queries an unbounded rule.
  No ratio is given for these rows: rrule's time grows with the distance
  from DTSTART, so the distance chosen for this run sets the ratio.
