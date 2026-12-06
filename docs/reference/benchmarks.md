<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Benchmarks

Status: **pending: Mac strict run.** No timings are published until then.

How the numbers will be produced:

- On the maintainer's Mac (Apple Silicon), idle, release profile.
- `cargo run --release -p occur-bench --bin compare -- --strict` checks
  that Occur and the [rrule crate](https://crates.io/crates/rrule) give the
  same answers on every benchmarked query before anything is timed. It
  exits non-zero on any difference other than the two declared ones, and
  under `--strict` also when a declared difference no longer reproduces or
  a tz database version is not the pinned one.
- `cargo run --release -p occur-bench --bin ab` times the queries for both
  libraries with interleaved A/B sampling and an A/A control arm. A row
  whose two identical Occur arms differ by 2% or more is marked noisy and
  is left out of any claim. Times are absolute; no ratio is given for an
  `nth` or `between` row. The criterion bench
  (`cargo bench -p occur-bench --bench vs_rrule`) times the same rows.
- `scripts/bench_report.sh` runs Occur's own scenarios
  (`cargo bench --bench expand` and `cargo bench -p occur-icu --bench rscale`)
  and writes the [benchmark report](../BENCHMARKS.md) from their unedited
  output, with the host and date.
- Every row is reported as measured, including rows where Occur loses. No
  benchmark case, input or harness is tuned to change a result.

The queries and rules are listed in
[docs/benchmark-rrule.md](https://github.com/candavere/occur/blob/main/docs/benchmark-rrule.md),
with the places where the two libraries' answers differ (those differences
are about results, not speed).
