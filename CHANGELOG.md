<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Changelog

Occur is pre-1.0: a 0.x minor version may break the API, and every break is
listed here. Decisions are recorded here instead of in new ADRs.

## 0.1.0 (unreleased)

The first version prepared for crates.io: `occur`, `occur-icu` and
`occur-cli` (nothing has been published). This release adds bounded queries,
fixes for rule-limit and override handling, and a larger public API.

Licensed under Apache-2.0.

### Every query is bounded (ADR-0063)

- New `Options::step_budget` (default `DEFAULT_STEP_BUDGET` = 2,000,000
  periods). `nth`, `nth_or_end`, `end_reason`, `between`, `between_keys`,
  `contains`, `expand` and the collecting forms of `iter_rev` /
  `iter_rev_from` stop when it is spent and return the new
  `Error::StepBudgetExceeded { steps }`. One budget covers a whole call,
  unions, RDATE, EXDATE and overrides included. Lazy iterators are not
  budgeted.
- When every RRULE has COUNT, `nth_or_end` at or past the COUNT bound returns
  the new `Nth::Beyond { bound }` without visiting a period; `nth` returns
  `None`. Before, such a call walked up to COUNT members (over 30 s for
  `COUNT=4294967295`).
- `between` starts at the window for COUNT rules with a closed form and for
  sets whose overrides are all RANGE=THISINSTANCE; before, both walked from
  DTSTART.
- An RSCALE sub-daily rule whose reachable times never fall on a BYDAY
  weekday ends at once instead of walking to its calendar's range end.

### Fixes

- A `Rule` with INTERVAL=0 (or any value the parser rejects) can no longer be
  built; `Plan` construction always runs the rule check. Earlier versions
  accepted `rule.interval = 0` through the public field and hung.
- A VTIMEZONE observance RRULE finer than DAILY is `Error::Unsupported`;
  onsets are capped at `vtimezone::MAX_ONSETS` (100,000); the TZif writer
  checks every count and index into its field width. Earlier versions ran
  out of memory on a SECONDLY observance.
- Two overrides that move instances to the same start are both kept, in
  RECURRENCE-ID order. Earlier versions kept one.
- Indexes are `u64` end to end (`nth`, `nth_or_end`, the CLI, the C ABI),
  so no index is narrowed to `usize` on a 32-bit target.
- The step meter counts in a pointer-sized atomic on targets without 64-bit
  atomics, so the `no_std` + `alloc` build compiles for thumbv7em again (the
  first step-budget meter used `AtomicU64`, which that target lacks).
- The error for an RSCALE calendar the provider lacks now names the
  observational `islamic` and `islamic-rgsa` calendars that occur-icu does
  not implement.

### Public API changes (`occur`)

`cargo semver-checks check-release -p occur --baseline-root <previous tree>
--release-type minor` (cargo-semver-checks 0.51.0) ran 202 checks: 196
pass, 6 fail, 58 skipped. The six failures are the breaking changes below:
enums and `Options` marked `#[non_exhaustive]`, `kernels` items now
`#[doc(hidden)]`, and `Rule`'s public fields removed. It does not compare
parameter types, so the `nth` / `nth_or_end` change from `usize` to `u64` is
listed here by hand. The same command for `occur-icu` reports no change
that needs a semver update.

Breaking:

- `RecurrenceSet::nth(n: usize)` is now `nth(n: u64)`, and
  `nth_or_end(n: usize)` is now `nth_or_end(n: u64)`.
- `Rule`'s fields are private. Read them with the new getters `rscale()`,
  `skip()`, `freq()`, `interval()`, `count()`, `until()`, `wkst()`,
  `by_second()`, `by_minute()`, `by_hour()`, `by_day()`, `by_month_day()`,
  `by_year_day()`, `by_week_no()`, `by_month()`, `by_set_pos()`; build one
  with `Rule::parse` or the new `Rule::builder(freq)` / `RuleBuilder`.
- `Options` is `#[non_exhaustive]` and has two new fields, `step_budget` and
  `tzdb`; build it with `Options::default()` and the new `with_calendars`,
  `with_gap`, `with_multiple_rrules`, `with_step_budget` and `with_tzdb`.
- Every public enum is `#[non_exhaustive]`: `Error`, `EndReason`, `Nth`,
  `Strategy`, `MultipleRrules`, `Range`, `GapPolicy`, `Freq`, `Until`,
  `Skip`, `Weekday`, `Stamp`, `Kind`, `Occurrence`, `Transition`,
  `kernels::DayTarget` and `codec::jcal::Json`. A `match` on them from
  another crate needs a wildcard arm.
- New enum variants: `Error::StepBudgetExceeded { steps: u64 }` and
  `Nth::Beyond { bound: u64 }`.
- `kernels` is `#[doc(hidden)]`: still reachable for the Kani harnesses and
  fuzz targets, no longer documented or part of the supported API.
- MSRV is Rust 1.88 for every crate, forced by
  proptest 1.12 and icu_calendar 2.4; there is no pinned toolchain file.
- `jiff-tzdb` is required as `1.0` (it was `=1.0.0`), so a downstream lock
  file can take a newer 1.x tzdb.

Added:

- `pub use jiff;`, so callers use the same jiff as Occur.
- `DEFAULT_STEP_BUDGET`, `RuleBuilder`, `RecurrenceSet::end_reason()`,
  `RecurrenceSet::options()`, `Options::step_budget`, `Options::tzdb` (an
  injectable `jiff::tz::TimeZoneDatabase`; `None` is the bundled one) and the
  `Options::with_*` builders.
- On `Occurrence`: `year()`, `month()`, `day()`, `hour()`, `minute()`,
  `second()`, `time_zone()`, `zone_name()`, `timestamp()`.
- Conversions: `TryFrom<Date> for jiff::civil::Date`,
  `From<jiff::civil::Date> for Date`,
  `TryFrom<DateTime> for jiff::civil::DateTime`,
  `From<jiff::civil::DateTime> for DateTime`,
  `From<jiff::ZonedDateTime> for Stamp`, `From<jiff::Timestamp> for Stamp`,
  `From<jiff::civil::DateTime> for Stamp`, `From<jiff::civil::Date> for Stamp`,
  `TryFrom<&Occurrence> for jiff::ZonedDateTime`,
  `TryFrom<&Occurrence> for jiff::civil::DateTime`.
- `tz::Zones::with_db`, `tz::Zones::lookup_iana`, `vtimezone::MAX_ONSETS`.

### `occur-cli`

- Exit statuses are renumbered: 0 success, 1 `--nth` found no such
  instance, 2 a usage or parse error, **3 the step budget was spent (new)**,
  **4 an internal error (was 3)**. `--help` lists them.
- New `--step-budget N`; content lines can be given as positional arguments
  (`occur --nth 5 'DTSTART:...' 'RRULE:...'`).
- `--nth` past the COUNT bound says "its COUNT allows at most N" and exits 1.

### Frozen bindings (`occur-ffi`, `occur-py`, `occur-wasm`)

No API work; `publish = false`. They follow the core's changes only to keep
compiling and passing their tests: the C ABI adds `OCCUR_END_BEYOND_COUNT`
(6) for `Nth::Beyond` and no longer narrows the index; Python's `nth` takes a
`u64` and reports `"beyond-count"`; WASM's `nthEndReason` reports
`"beyond-count"`.

### Project

- ADRs are frozen at ADR-0063; the ADR
  check, the banner check and the toolchain pin are no longer in CI or the
  gate.
- The gate scripts are POSIX sh and use only tools and flags BSD (macOS) and
  GNU agree on; CI's `gate-macos` job runs the gate with macOS's `/bin/sh`.
- `THIRD_PARTY_LICENSES.md` is split into runtime dependencies of the
  published crates, runtime dependencies only the bindings add, and
  dev/test/benchmark/fuzz-only dependencies.
- New: `crates/occur-bench` (Occur against the rrule crate, not published),
  `examples/ics_expand.rs` (`.ics` recipe, `ical` as a dev-dependency),
  `docs/benchmark-rrule.md`, `docs/ics-recipe.md`,
  `docs/incompatibilities.md`,
  `.github/workflows/release.yml` (gate and `cargo publish --dry-run` on a
  tag; the real publish only by hand, with a token the owner adds).
