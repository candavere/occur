<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Benchmarks

Status: **measured (Mac strict run)** on Apple Silicon (`Darwin 27.0.0 arm64`,
8 CPUs, release profile).

How the numbers were produced:

- On an Apple Silicon Mac, release profile.
- `cargo run --release -p occur-bench --bin compare -- --strict` checks
  that Occur and the [rrule crate](https://crates.io/crates/rrule) give the
  same answers on every benchmarked query before anything is timed (32
  queries, 2 declared differences, 0 undeclared, 0 vanished; `jiff-tzdb
  2026f`, `chrono-tz 2025b`).
- `cargo run --release -p occur-bench --bin ab -- --seed 20261208` times the
  queries for both libraries with interleaved A/B sampling and an A/A control
  arm. A row whose two identical Occur arms differ by 2% or more is marked
  noisy (`list/weekly BYDAY/n1000`, 2.04% A/A) and left out of claims. Times
  are absolute; no ratio is given for `nth` or `between`.
- `scripts/bench_report.sh` runs Occur's own scenarios
  (`cargo bench --bench expand` and `cargo bench -p occur-icu --bench rscale`)
  and writes the [benchmark report](../BENCHMARKS.md) from their unedited
  output, with the host, CPU count, date, and `rustc` version.
- Every row is reported as measured, including rows where Occur is slower. No
  benchmark case, input, or harness is tuned to change a result.

The queries and rules are listed in
[docs/benchmark-rrule.md](https://github.com/candavere/occur/blob/main/docs/benchmark-rrule.md),
with the places where the two libraries' answers differ (those differences
are about results, not speed).
