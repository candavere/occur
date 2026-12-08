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
  sets naively from the RFC 5545 text, with its own parser, calendar
  arithmetic and expand/limit logic, and shares no code with the library
  (it uses jiff only for zone lookups and the local-to-instant step; a test
  fails if its files name the crate). It is compared with the cursor and
  every access call (`iter`, `instances`, `between`, `between_keys`,
  `between_instances`, `contains`, `nth`, `nth_instance`, `iter_rev`,
  `instances_rev`) on the 42 RFC 5545 examples (where it also matches the
  RFC's listed instances), the Gregorian RFC 7529 example without RSCALE,
  and 3,000 fixed-seed random sets: zoned DTSTARTs placed around real DST
  transitions in twelve zones (including 30- and 45-minute offsets,
  negative DST and Pacific/Apia's skipped day), UTC, floating and DATE
  values, every FREQ, BYxxx parts, BYSETPOS, COUNT or UNTIL, RDATE, EXDATE
  (also as UTC instants) and RECURRENCE-ID overrides (THISINSTANCE,
  THISANDFUTURE, cancelled). Set `OCCUR_ORACLE_CASES` for a longer run,
  `OCCUR_ORACLE_SEED` for another sequence and `OCCUR_ORACLE_ONLY` to rerun
  given case numbers. Not covered, with the
  reason: RSCALE and SKIP (the oracle would have to re-implement the
  non-Gregorian calendars; the RFC 7529 examples and the calendar
  cross-checks cover them), VTIMEZONE, `GapPolicy::Skip`, more than one
  RRULE (outside RFC 5545, ADR-0038) and the `Compat` presets (not built
  yet). A call that answers `StepBudgetExceeded` is not compared; the test
  fails if more than 1% do. A fixed list of periods with thousands of
  candidates (`large_candidate_products_oracle_cursor_access`) covers the
  cursors' lazy visit of large periods across DST gaps and folds.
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
  runs each harness it lists alone under a 900 s limit and fails unless every
  listed harness verifies. The end-state properties assert exact equalities
  (civil day and seconds round trips, the 400-year cycle, the time-of-day
  cycle's minimality, the WEEKLY and DAILY BYDAY closed-form index
  arithmetic, the rank decomposition and BYSETPOS index of arithmetic
  BYSETPOS). 7 of the 11 properties are proven over their full domains.
  4 are not: `civil_seconds_round_trip` (proven for s >= 0 only), the
  `product_split` assertions of `arithmetic_set_pos_is_exact` (its
  `set_pos_index` assertions are proven), `weekly_closed_form_is_exact` and
  `daily_byday_closed_form_is_exact`; no domain that keeps their original
  ranges reached a verdict. The gate lists 25 harnesses, 5 of them weakened
  (`*_weakened`, smaller domains stated in their doc comments, not proofs of
  the original properties); no weakened DAILY BYDAY harness verified. Each
  property's body is also run by a unit test over sampled or exhaustive
  inputs.
- **cargo-fuzz**, robustness evidence (no panic, bounded time), not
  correctness evidence ([ADR-0042](adr/0042-fuzz-and-differential.md)), run
  by `scripts/fuzz_run.sh`, which fails on any crash, timeout or
  out-of-memory. The end-state targets `cursor_parity`, `compat` (a
  placeholder until the `Compat` policy exists) and `cartesian_dos` share
  their checks with `tests/fuzz_regressions.rs`, which replays their seeds
  on stable.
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
   ([ADR-0036](adr/0036-access-api.md), amended). Pinned by
   `whole_day_gap_closed_forms_match_iteration` in `tests/dst.rs`.
2. Library reading kept, oracle changed. BYWEEKNO across year ends: the
   oracle first took the whole week-numbering year as the YEARLY period;
   the library takes the calendar year and each day's own week number,
   as python-dateutil does ([ADR-0023](adr/0023-byweekno-week-years.md),
   amended with this reading for the maintainer's review).
3. Library reading kept, oracle changed. A time in a DST gap before
   DTSTART's civil time but after its instant is an instance; the library
   compares with DTSTART and counts COUNT by instant
   ([ADR-0009](adr/0009-dtstart-first-instance.md), amended).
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
- Benchmarks: pending the maintainer's Mac strict run; no timings are
  published until then. [BENCHMARKS.md](BENCHMARKS.md) will hold Occur's own
  scenarios and [benchmark-rrule.md](reference/benchmark-rrule.md) the comparison with
  the rrule crate, whose correctness disagreements are listed there already.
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
