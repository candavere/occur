<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# How this is tested

Occur computes a function of its inputs: f(DTSTART, RRULE, RDATE\*,
EXDATE\*, VTIMEZONE\*, options; tzdb pinned by Cargo.lock) gives a lazy,
strictly increasing, duplicate-free sequence of zoned instants ending no
later than the range end, or a typed error ([design](DESIGN.md)). This page
lists how that is checked, the latest recorded numbers, and how the
documents that report them are produced.

## The checks

- **Two expansion strategies that must agree.** A lazy cursor and a
  brute-force oracle share the parser and the calendar arithmetic and are
  cross-checked on every test rule ([ADR-0011](adr/0011-oracle-and-cursor.md)).
  Because they share code, the independent oracle below, the libical
  differential and the calendar cross-checks cover the shared parts.
- **An independent oracle.** `tests/independent_oracle/` expands recurrence
  sets naively from the iCalendar text, with its own parser, arithmetic
  calendar implementations, `VTIMEZONE` compiler, `Compat` policy model, and
  expand/limit logic, and shares no code with the library (it uses jiff only
  for IANA zone lookups and local-to-instant resolution; a test fails if its
  files name the crate). In `tests/independent_oracle/main.rs` it is compared
  with the cursor and every access call (`iter`, `instances`, `between`,
  `between_keys`, `between_instances`, `contains`, `nth`, `nth_instance`,
  `iter_rev`, `instances_rev`) on the 42 RFC 5545 examples (matching the
  RFC's listed instances), the Gregorian RFC 7529 example without RSCALE,
  3,000 fixed-seed random sets (zoned DTSTARTs around DST transitions in
  twelve zones including 30- and 45-minute offsets, negative DST and
  Pacific/Apia's skipped day, plus UTC, floating and DATE values, every FREQ,
  BYxxx parts, BYSETPOS, COUNT or UNTIL, RDATE, EXDATE and RECURRENCE-ID
  overrides), `VTIMEZONE` zones, `GapPolicy::Skip` (targeted and randomized),
  multiple `RRULE`s with `EXRULE` / `RDATE` / `EXDATE` interplay, and all 7
  `Compat` presets. Set `OCCUR_ORACLE_CASES` for a longer run,
  `OCCUR_ORACLE_SEED` for another sequence and `OCCUR_ORACLE_ONLY` to rerun
  given case numbers. In `crates/occur-icu/tests/oracle_differential.rs` the
  same independent oracle covers `RSCALE` + `SKIP` across all 9 arithmetic
  calendars (`GREGORIAN`, `BUDDHIST`, `ROC`, `ETHIOPIC`, `ETHIOAA`, `COPTIC`,
  `ISLAMIC-CIVIL`, `ISLAMIC-TBLA`, `HEBREW`, cross-checked against ICU4X
  across 1900..=2100) and the `conformance/v1` corpus across all 7 `Compat`
  presets. The astronomical `CHINESE` calendar is non-arithmetic and is
  covered instead by `crates/occur-icu/tests/rfc7529.rs` and
  `tools/calendar_crosscheck.py` (`sxtwl`). A call that answers
  `StepBudgetExceeded` is not compared; the test fails if more than 1% do.
  A fixed list of periods with thousands of candidates
  (`large_candidate_products_oracle_cursor_access`) covers the cursors' lazy
  visit of large periods across DST gaps and folds.
- **Closed forms against brute force.** `tests/closed_forms_corpus.rs`
  takes every set of the vendored shipmonk corpus (single RRULE rows), the
  RFC 5545 and RFC 7529 examples and seeded sets for the shapes the corpus
  lacks, and asks the hidden `RecurrenceSet::access_form` which form or
  tier answers `nth` (U1 to U4, the `T1-...` period forms, `RANK`, `CYCLE`,
  or the walk). For each set a form answers, brute force is the
  independent oracle's first 300 members (forward iteration alone where
  the oracle does not model the set, BYSECOND=60), which must equal
  iteration; then `nth(k)` for a spread of `k` (with the end reason past
  the end), `between_keys` on a spread of windows, `nth` of the last
  member under a 32-step budget for Tier 1 sets without a zone (a form
  that fell back to walking fails there), and for Tier 2 `nth` around the
  first two 400-year boundaries within 4,000 members. For a finished set
  the oracle's horizon is one 400-year cycle past the last member and at
  most 9999-12-29 (members Occur yields on the last two days of the range
  are checked by iteration alone); a `between` window that the default
  step budget stops (the typed error, not a wrong answer) is checked again
  under 100,000,000 steps and counted. Separate tests cover
  the rank adjustment with moved and cancelled overrides and the
  THISANDFUTURE `between` seek against the oracle. The default run is
  bounded by those counts; `closed_forms_corpus_long` (ignored) repeats it
  with ten times the members and a hundred times the cycle bound. Run with
  `--nocapture` to print the coverage per form.
- **Allocations.** `tests/alloc_free.rs` installs a counting global
  allocator (per-thread counts) and asserts that steady-state iteration
  allocates nothing after a warm-up on 11 rule shapes, that closed-form
  `nth` allocates nothing, and that walking `nth` and `between` allocate
  only their result and the BYSETPOS buffer. Parsing is not counted. Not
  covered: a zoned SECONDLY or dense MINUTELY rule within an hour of a DST
  transition, where the cursor's buffer moves to a map.
- **Step budget and collection limits.** `tests/candidate_budget.rs`,
  `tests/analysis_budget.rs` (the sub-daily emptiness analysis and the
  VTIMEZONE onset walk are charged to the step budget) and
  `tests/collection_limit.rs` (`between_limited` and its variants return a
  prefix of the full window and stop the walk at the limit).
- **RFC examples.** Every RFC 5545 section 3.8.5.3 example and every RFC 7529
  section 4.3 example is a test, generated from the vendored RFC text.
- **Kani proofs** on the isolated period kernels
  ([ADR-0034](adr/0034-kani-kernels.md)), run by `scripts/kani_run.sh`, which
  runs each listed harness alone (`KANI_HARNESS_TIMEOUT`, default 900 s) and
  fails unless every `#[kani::proof]` harness under `src/` is listed and
  verifies. All 11 original kernel properties and all 46 gate harnesses
  verify over their full domains with zero `*_weakened` harnesses: civil
  day and seconds round trips (over `DAY_LO..=DAY_HI` and both `s >= 0` and
  `s < 0` using `>> 7 / 675`), the 400-year cycle (`part01`..`part13`
  tiling `DAY_LO..=DAY_HI`), time-of-day cycle bounds and minimality,
  WEEKLY closed-form arithmetic (`weekly_closed_form_step_full`,
  `weekly_closed_form_inverse_full`), division-free mod-7 DAILY BYDAY
  closed-form arithmetic (`daily_byday_cycle_full`,
  `daily_byday_hits_through_full`), and full-domain BYSETPOS rank and
  mixed-radix `product_split` decomposition (using 8-entry constant-divisor
  buckets `div_rem_le_61_*`). Seven harnesses compose with the civil-day
  parts via `-Z stubbing` (`DAY_LO..=DAY_HI` identity stubs). CI runs all 46
  harnesses across 4 shards. Each property's body is also run by unit tests
  over sampled or exhaustive inputs.
- **cargo-fuzz**, robustness evidence (no panic, bounded time), not
  correctness evidence ([ADR-0042](adr/0042-fuzz-and-differential.md)), run
  by `scripts/fuzz_run.sh`, which fails on any crash, timeout or
  out-of-memory. `expand`, `cursor_parity`, `compat` (covering every
  `Compat` preset and single-policy option against iteration, access paths,
  and the independent oracle) and `cartesian_dos` share their checks with
  `tests/fuzz_regressions.rs`, which replays their seeds on stable.
- **libical differential**: random rules expanded by Occur and libical
  3.0.20, every difference traced to a decision record
  ([tools/libical-diff/](https://github.com/candavere/occur/blob/main/tools/libical-diff/run.sh)).
- **Calendar cross-checks** against libraries that do not use ICU4X (sxtwl,
  pyluach, convertdate).
- **Third-party corpus.** The shipmonk/rrule test corpus, with results per
  source and per reason in
  [incompatibilities.md](incompatibilities.md#the-shipmonkrrule-corpus); its
  MIT, BSD and Apache-licensed case sets are vendored as a frozen-outcome test
  (`crates/occur-icu/tests/corpus_shipmonk.rs`).

## Disagreements the independent oracle found

Every disagreement between the independent oracle and the library, and how
it was resolved. None was resolved by loosening a comparison.

1. Library bug, fixed. A zone that skips a whole calendar day (Pacific/Apia,
   2011-12-30) maps two days of a DAILY or WEEKLY rule onto one instant;
   iteration keeps it once, but the closed-form `nth` and the COUNT-aware
   start of `between` / `contains` counted both days
   ([ADR-0036](adr/0036-access-api.md)). Pinned by
   `whole_day_gap_closed_forms_match_iteration` in `tests/dst.rs`.
2. Library reading kept, oracle changed. BYWEEKNO across year ends: the
   oracle first took the whole week-numbering year as the YEARLY period;
   the library takes the calendar year and each day's own week number,
   as python-dateutil does ([ADR-0023](adr/0023-byweekno-week-years.md)).
3. Library reading kept, oracle changed. A time in a DST gap before
   DTSTART's civil time but after its instant is an instance; the library
   compares with DTSTART and counts COUNT by instant
   ([ADR-0009](adr/0009-dtstart-first-instance.md)).
4. Oracle bug, fixed: a UTC EXDATE of a zoned set was read in DTSTART's
   zone.
5. Oracle bug, fixed: an expansion cut by the comparison horizon was
   reported as complete.
6. Test bug, fixed: `between` windows were cut by index rather than by
   start, which is wrong when two overrides start at the same time.

## Latest recorded numbers

The block below is generated by `scripts/gen_readme_examples.py` from the
generated reports; nothing in it is typed by hand.

<!-- BEGIN GENERATED: verification -->
From the last recorded runs (see docs/CONFORMANCE.md and docs/verification/):

- `scripts/conformance.sh`: 26 of 26 steps run exited 0 ([CONFORMANCE.md](CONFORMANCE.md)).
- Rust: 488 tests passed, 0 failed, 3 ignored (opt-in, run with `--ignored`) across 56 test binaries and doc-test runs, including 42 RFC 5545 §3.8.5.3 example tests and 5 RFC 7529 §4.3 example tests.
- Python bindings: 35 pytest tests passed; WebAssembly bindings: 42 `node:test` tests passed, 0 failed. C ABI: the C suite's 187 checks, 0 failed, in each run (header static shared libical_example c_cli asan_ubsan pkg_config cmake; skipped: valgrind).
- Kani: 7 of 11 properties proven over their full domains; 4 not bounded over their full domains and not proven: civil_seconds_round_trip for s < 0, the product_split assertions of arithmetic_set_pos_is_exact, weekly_closed_form_is_exact, daily_byday_closed_form_is_exact; 25 of 25 gate harnesses verified (0 failures, 0 with no verdict within the 900 s limit per harness), 5 of them weakened (5 verified; smaller domains, not proofs of the original properties) ([docs/verification/kani-run.txt](https://github.com/candavere/occur/blob/main/docs/verification/kani-run.txt)).
- cargo-fuzz (robustness evidence, not correctness evidence): 9 targets, `parse` 1,000,000 runs (exit 0), `expand` 800,002 runs (exit 0), `codec` 1,000,000 runs (exit 0), `slow` 1,000,000 runs (exit 0), `range_end` 3,027 runs (exit 0), `limits` 63 runs (exit 0), `cursor_parity` 100,005 runs (exit 0), `compat` 50,007 runs (exit 0), `cartesian_dos` 100,007 runs (exit 0), recorded on the maintainer's machine ([docs/verification/fuzz-run.txt](https://github.com/candavere/occur/blob/main/docs/verification/fuzz-run.txt)).
- libical differential (600 random rules): agrees with libical except for known libical behaviour (libical drops a DTSTART that doesn't match the rule; 347 cases): 493 of 521 rules where both produced output. 79 excluded as errors (60 libical, 19 Occur). 28 real differences, 28 traced to an ADR (22 checked on the outputs, 6 by rule shape) ([docs/verification/libical-diff.txt](https://github.com/candavere/occur/blob/main/docs/verification/libical-diff.txt)).
- Calendars, against libraries that do not use ICU4X: Chinese New Year (sxtwl) 200 of 200 years agree in 1901..2100; Chinese New Year (sxtwl, 2101..2200) 100 of 100 years agree in 2101..2200; Chinese leap months 1900..2100 (sxtwl) 74 identical, Occur 74, reference 74; 1 Tishrei (pyluach) 4300 of 4300 years agree in 1900..6199; 1 Adar or Adar I (pyluach) 4300 of 4300 years agree in 1900..6199 ([docs/verification/calendar-crosscheck.txt](https://github.com/candavere/occur/blob/main/docs/verification/calendar-crosscheck.txt)).
- Decisions: 63 ADRs in [docs/adr/](adr/index.md).
<!-- END GENERATED: verification -->

## Where the numbers come from

- [CONFORMANCE.md](CONFORMANCE.md) is the literal output of one run of
  `scripts/conformance.sh`, the gate CI runs on Linux and stock macOS
  ([ADR-0043](adr/0043-reports-from-real-runs.md)).
- The public conformance suite, [conformance/v1](https://github.com/candavere/occur/blob/main/conformance/v1/README.md):
  JSON Lines cases in three tiers (A: RFC 5545 with errata and RFC 7529;
  B: other libraries' conventions; C: bounds and rejects), a
  language-agnostic `runner.py` and the occur CLI as the reference adapter.
  `scripts/conformance.sh` runs it under every preset and requires every
  Tier A and Tier C case to pass under `strict`; the per-tier, per-source
  and per-preset counts are in its README.
- Kani and fuzzing are slow, so they run separately and their recorded output
  is in [verification/kani-run.txt](https://github.com/candavere/occur/blob/main/docs/verification/kani-run.txt) and
  [verification/fuzz-run.txt](https://github.com/candavere/occur/blob/main/docs/verification/fuzz-run.txt).
- Benchmarks: the measured comparison with `rrule` and Occur's own scenarios
  are in [benchmark-rrule.md](reference/benchmark-rrule.md) and
  [BENCHMARKS.md](BENCHMARKS.md).
- README output blocks and the numbers above are generated by
  `scripts/gen_readme_examples.py`, which runs the `occur` binary; CI fails
  when they are stale ([ADR-0050](adr/0050-readme-generation-and-repo-checks.md)).
- Decision records are generated by `tools/build_docs.py` from
  `tools/adr_data.py`, with the RFC text they quote copied mechanically from
  `spec/` ([ADR-0045](adr/0045-adr-process.md)). The index is
  [adr/README.md](adr/index.md). Decisions after ADR-0063 are recorded in
  the [CHANGELOG](reference/changelog.md).
- `scripts/leak_scan.py` and the link checks run in CI
  ([ADR-0050](adr/0050-readme-generation-and-repo-checks.md)).
