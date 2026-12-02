<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Changelog

Occur is pre-1.0: a 0.x minor version may break the API, and every break is
listed here. Decisions are recorded here instead of in new ADRs.

## 0.1.1 (unreleased)

A documentation and checks release. `occur` and `occur-cli` are 0.1.1;
`occur-icu` is unchanged (no file in its package changed) and stays 0.1.0.
Expansion results are unchanged.

### `occur`

- New `Override::new(recurrence_id, start, range)`. Build an `Override`
  with it; marking the five public structs `#[non_exhaustive]` is held for
  0.2.0 because `cargo semver-checks` reports it as a breaking change.
- README reordered for users of the crate: install, parse, `iter`, `nth`
  and `between` with an example each, the command line, using Occur with an
  existing `.ics` parser, DST and calendars, what it doesn't do, then
  benchmarks. Verification details moved to `docs/testing.md` (How this is
  tested), linked once.
- README benchmark section: losses first, no ratio for `nth` or `between`
  (rrule walks from DTSTART, so the chosen distance sets the ratio), "one
  run, one machine", the rows whose outputs differ marked, each library's
  tzdb named, and a "where rrule is ahead" table. Same wording in
  `docs/benchmark-rrule.md`.
- The bindings are described as experimental, unpublished and not supported
  yet, everywhere.

### `occur-cli`

- Built against `occur` 0.1.1. The `--help` text no longer mentions an
  internal project round.

### Decisions

- ADR-0009: the 221 shipmonk/rrule corpus cases that drop a non-matching
  DTSTART are documented; the decision stands.
- ADR-0024: amended with the RFC 8984 section 4.3.3.1 conflict (YEARLY with
  BYMONTHDAY but no BYMONTH, or BYWEEKNO but no BYDAY; 58 corpus cases).
  No behaviour change in 0.1.x; an opt-in RFC 8984 mode is planned for
  0.2.0. `BYWEEKNO=-53` without `BYDAY` is one of these cases and is
  documented, with tests.
- ADR-0029: amended. Empty rule parts (`FREQ=DAILY;;COUNT=2`, a leading or
  trailing `;`) are skipped in 0.1.x, pinned by a test, and rejected from
  0.2.0.
- ADR-0021 and ADR-0048: corrected; there is no `rust-toolchain.toml`.
- ADR-0034 and ADR-0042: the `kani` and `fuzz-smoke` CI jobs fail on a
  failed proof or a crash.
- ADR-0050: the leak scan's AI tool list is plain text (it was ROT13 and
  that was not disclosed), the allowlist entries are listed, the banner
  check is a manual step, and the README's AI disclosure names the tools
  used, from one constant.
- ADR-0060: the README has no Known issues section.

### Checks

- `scripts/kani_run.sh` exits 1 when `cargo kani` fails or fewer harnesses
  verify than `src/kernels.rs` defines (it lost cargo's exit code in a
  pipe), and is POSIX sh. `scripts/fuzz_run.sh` exits 1 when any target
  crashes, times out or runs out of memory (it always exited 0). The `kani`
  and `fuzz-smoke` CI jobs no longer have `continue-on-error`.
- New frozen-outcome test on the shipmonk/rrule corpus
  (`crates/occur-icu/tests/corpus_shipmonk.rs`, 1,647 cases): its MIT,
  BSD-3-Clause and Apache-2.0 case sets are vendored with their NOTICE and
  licence files in `crates/occur-icu/tests/corpus/shipmonk/`; the MPL-2.0
  sets are not. Results per source and per reason are in
  `docs/incompatibilities.md`. The tools are in `tools/shipmonk-corpus/`.
- New tests: `empty_rule_parts_are_skipped`,
  `byweekno_minus_53_is_week_one_of_53_week_years` and
  `byweekno_minus_53_with_byday` (`tests/edge_cases.rs`).
- Removed the ignored `count_failures` test.
- Comments that named internal project rounds now cite ADRs.

## 0.1.0 (2026-12-02)

The first version published on crates.io: `occur`, `occur-icu` and
`occur-cli`. This release adds bounded queries,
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
