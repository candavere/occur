<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Changelog

Occur is pre-1.0: a 0.x minor version may break the API, and every break is
listed here. Decisions are recorded here instead of in new ADRs, and existing
ADRs are kept accurate in place.

## Unreleased

- Engine & metering: removed `Meter::unlimited` so all oracle expansions run
  lazily through `oracle::OracleStream` under the caller's step budget.
- Formal verification (`kani`): eliminated all 5 `*_weakened` harnesses; all 46
  harnesses in `scripts/kani_run.sh` (split across 6 CI shards) verify their
  full domains, using `>> 7 / 675` civil-seconds split (`src/civil.rs`),
  division-free mod-7 `daily_byday_cycle`, and 8-entry constant-divisor
  buckets for `div_rem_le_61` (`src/kernels.rs`).
- Calendars (`occur-icu`): added a `sxtwl`-derived Chinese transition table
  (`crates/occur-icu/src/chinese_sxtwl.rs`) covering extended years
  `2100..=9999` (7,900/7,900 New Years and 37/37 leap months in `2101..=2200`
  cross-checked exact against `sxtwl`).
- Independent oracle: extended `tests/independent_oracle/` and added
  `crates/occur-icu/tests/oracle_differential.rs`, covering all 9 arithmetic
  `RSCALE` calendars + `SKIP`, `VTIMEZONE`, `GapPolicy::Skip`, multiple
  `RRULE`s with `EXRULE` / `RDATE` / `EXDATE` interplay, all 7 `Compat`
  presets, `conformance/v1` (4,870 preset-case comparisons), and the `expand`
  and `compat` fuzz targets.
- C ABI packaging: added `crates/occur-ffi/cmake/OccurConfigVersion.cmake.in`,
  Windows MSVC install layout (`scripts/c_install.ps1` and Windows support in
  `scripts/c_install.sh`), CMake consumer testing on Windows
  (`scripts/c_smoke_msvc.ps1`), and the `c-package` CI matrix job on Linux,
  macOS, and Windows.
- Bindings & release workflow: set `occur-rrule` as the npm package name in
  `crates/occur-wasm/package.json` (`"private": true`), standardized the
  experimental bindings notice across READMEs and docs, and added
  `python-dateutil` to `.github/workflows/release.yml`.
- Benchmarks: ran the strict Apple Silicon (`arm64`) benchmark suite
  (`compare --strict`, `ab`, and `scripts/bench_report.sh`) and recorded the
  measured results in `docs/BENCHMARKS.md`, `docs/benchmark-rrule.md`, and
  `docs/reference/benchmarks.md`.
- Fuzzing (`limits`): the `ERROR: libFuzzer: deadly signal` crash on Linux
  x86_64 in ci #18 (run 47813227179) could not be reproduced locally on macOS
  arm64 because no Docker/Colima linux/amd64 container runtime could be
  installed; it stays open pending PR/nightly CI reproduction or artifact
  evidence.

## 0.2.0 (2026-12-06)

Build step 1 of the end state: parser strictness and the API cleanup. This
is a breaking release for `occur` and `occur-icu`. `occur`, `occur-icu`
and `occur-cli` go to 0.2.0. Expansion results are unchanged for every input
that still parses, except the closed-form fix below (build step 2), which
makes `nth`, `contains` and `between` agree with iteration where they did
not.

Build step 2: an independent test oracle and hard verification gates.

Amendment A-PD (progressive disclosure): the API, the CLI, errors and the
docs are presented in three layers. Presentation only; expansion results
are unchanged.

Build step 3: engine work on the cursor and the access tiers. Expansion
results are unchanged (the independent oracle and the cursor parity checks
compare them); the step budget now also counts candidates inside a period.

Build step 3b: the two analyses that ran outside the step budget are
metered, and collecting calls can stop at a limit. Expansion results are
unchanged.

Build step 3c: steady-state iteration allocates nothing, raw instances for
bindings, more closed forms and the 400-year jump for `nth`, and a
THISANDFUTURE `between` that starts near its window. Expansion results are
unchanged (the independent oracle, the cursor parity checks and the new
corpus brute-force test compare them), apart from the fixes listed
below.

Build step 4: compatibility policies, presets and the RFC 8984
RecurrenceRule codec. Additive; the default is unchanged.

Owner decisions of 2026-12-03 19:49 IST (build step 5a): ADR-0023 is
decided, an opt-in `WeekPolicy`, and documentation fixes. The default is
unchanged.

Build step 5: the conformance suite `conformance/v1/`, benchmark harness
mechanics (no timings), differential harnesses in `tools/diff/`, and the
fixes from the tool runs. Expansion results are unchanged.

Build step 6: the shared binding layer and the Python package. The
Python package is experimental and unpublished; nothing is on PyPI. The
Rust crates are unchanged.

Kani rework (ADR-0034, amended): the kernel proofs are reworked and three
overflow defects that Kani found are fixed. Expansion results inside the
supported civil range are unchanged.

Build step 7: the JavaScript package on the shared binding layer. It is
experimental and unpublished; nothing is on npm. The Rust crates are
unchanged.

Build step 8: the C ABI (version 4) on the shared binding layer. It is
experimental and unpublished. The Rust crates are unchanged;
`occur-bindings-core` (internal) gains two calls.

Build step 9: documentation. No library code changes; expansion results
are unchanged.

### Upgrading from 0.1.x

Expansion results are unchanged for every input that still parses. The
breaking changes, each listed in full below:

- Paths (A-PD): the root keeps only `parse`, `next`, `IntoDtstart`,
  `Error`, `ErrorKind`, `Occurrence` and `jiff`; everything else moved
  to a Layer 2 module (`sets`, `query`, `builder`, `options`,
  `diagnostics`, `tz`, `civil`) or to `occur::spec`. docs/API_LAYERS.md
  gives each item's 0.1 path and its new path, for example
  `occur::RecurrenceSet` is now `occur::sets::RecurrenceSet`.
- Parsing is stricter: empty rule parts, empty RDATE or EXDATE values, an
  empty or repeated VTIMEZONE `TZID`, and observance RDATE or EXDATE
  parameters other than `VALUE=DATE-TIME` and `X-` are rejected.
- Errors: `Display` is one plain line; use `Error::details()` for the full
  text. `Error::Rule`, `Value`, `Unsupported` and `OutOfRange` hold a
  `diagnostics::Message` instead of a `String`.
- Structs: `Options`, `Override`, `Instance`, `civil::Date`,
  `civil::DateTime`, `MonthId`, `ByDay`, `Observance` and `VTimeZone` have
  private fields with getters; `Override`, `Instance`, `Observance`,
  `VTimeZone` and `tz::Resolved` are `#[non_exhaustive]`, and `Weekday` no
  longer is. `BuiltinCalendars` and `occur_icu::IcuCalendars` are built
  with `::new()` or `Default`.
- `Override::start()` returns `Option<&Stamp>`; `iter_rev` and
  `iter_rev_from` return `RevIter`.
- BYDAY is kept in canonical order, so `Display` may print it in another
  order than written, and `Rule` equality compares RSCALE
  case-insensitively.
- Verification items (`Strategy`, `expand`, `kernels`, `steps` and others)
  moved under the hidden `occur::__internal` and are not covered by semver.
- The unpublished bindings (C ABI version 4, the Python and WebAssembly
  modules) changed too; see their sections.

### Documentation (build step 9)

- New pages: `docs/cookbook.md` (reverse iteration, end reasons,
  RECURRENCE-ID overrides, compatibility modes, DST-gap skipping, step
  budgets, building and printing rules, errors); ecosystem recipes in
  `docs/recipes/` (Rust with `ical` including moved instances, Python
  `icalendar`, JavaScript Temporal, C next to libical, and an index);
  migration guides in `docs/migration/` (the rrule crate, python-dateutil,
  rrule.js and rrule-temporal, libical, JSCalendar / RFC 8984);
  `docs/packages.md`.
- The book has three parts (user guide, migration guides, reference) and
  now includes every Markdown page under `docs/`, the crate READMEs,
  `docs/benchmark-rrule.md`, CONTRIBUTING and this changelog;
  `tools/build_docs.py` fails when a page is missing from it and keeps
  absolute links to this repository's pages inside the book.
  `docs/incompatibilities.md` moved from the Reference section to the user
  guide (book path `incompatibilities.md`).
- Every code example in the docs is compiled or run by a test
  (`tests/repo_policy.rs` `every_doc_example_is_tested`): `docs/compat.md`,
  the cookbook, the Rust migration guides and recipe are doc-tests of
  `occur`; the occur-icu README is a doc-test of `occur-icu`; new
  `crates/occur-py/tests/test_docs.py` and
  `crates/occur-wasm/tests/docs.test.mjs` run the Python and JavaScript
  blocks; the `.ics` recipe and the libical recipe show generated copies of
  `examples/ics_expand.rs` and `examples/c/libical_migration.c`.
- `docs/API_LAYERS.md`: the Python, JavaScript and C tables are checked
  against `occur.__all__`, the Node entry's exports and `occur.h`.
- Kani mentions now all say: 7 of 11 properties proven over their full
  domains; 4 not bounded; 25 of 25 gate harnesses verified, 5 weakened.
- CI pins mdBook 0.5.4 and installs icalendar 7.3.2 for the docs tests.
- Benchmarks are unchanged: pending: Mac strict run; no timings.

### C ABI (build step 8)

- Changed (breaking for the unpublished C ABI): `OCCUR_ABI_VERSION` and
  `occur_abi_version()` are 4. `crates/occur-ffi` calls
  `occur-bindings-core`, the layer the Python and JavaScript packages
  use, and no longer `occur` or `occur-icu` directly, so options, errors
  and the collection limit mean the same in C.
- Changed: `occur_set_parse(text, opts, &set)` takes an options handle
  (NULL for the defaults) and returns a status code; the `gap_skip` flag
  and the error buffer are gone (`occur_options_set_gap`, the
  `occur_last_error_*` getters).
- Added: Layer 1 `occur_parse(rule, dtstart, opts, &set)`, DTSTART
  required (Amendment A-PD 1 and 4).
- Added: the opaque `OccurOptions` builder (`occur_options_new`,
  `_set_compat`, `_set_gap`, `_set_step_budget`, `_set_limit`,
  `_set_ignore_unknown`, `occur_options_free`).
- Added: `occur_set_add_override`, `occur_set_iter_rev`,
  `occur_set_between_instances` (`OccurInstancePair`: start and
  RECURRENCE-ID), `occur_set_after`, `occur_set_before`,
  `occur_set_dtstart`, `occur_parse_key`, `occur_rule_to_text` (English
  only), `occur_set_to_ics`, `occur_string_free`,
  `occur_default_collection_limit`, `occur_default_step_budget`.
- Added: errors as codes plus a per-thread last error. New codes
  `OCCUR_ERR_BUDGET` (step budget), `OCCUR_ERR_LIMIT` (collection limit),
  `OCCUR_ERR_USAGE` (unknown preset or gap name, text that is not UTF-8)
  and `OCCUR_OK`; `occur_last_error_code`, `_kind`, `_message` (one line,
  A-PD 5), `_detail`, `_property`, `_position`, `_rfc`, `_clear`.
- Changed: `occur_set_between` stops at the collection limit (default
  `DEFAULT_COLLECTION_LIMIT`) and returns `OCCUR_ERR_LIMIT` instead of
  collecting the whole window.
- Fixed: `OCCUR_END_BEYOND_COUNT` (6) was returned by
  `occur_set_nth_or_end` but missing from the hand-written header. The
  header is now generated by cbindgen 0.29.2 from `src/lib.rs`
  (`crates/occur-ffi/cbindgen.toml`, `scripts/gen_c_header.sh`; CI runs
  `--check`), and negative constants are parenthesised.
- Added: `scripts/c_install.sh PREFIX` installs the header, the static and
  shared libraries, `occur.pc` and `OccurConfig.cmake`
  (`Occur::occur`, `Occur::occur_static`); Unix layout only.
- Added: thread-safety rules in the header and the crate README, and a
  libical migration example (`examples/c/libical_migration.c`).
- Tests: `crates/occur-ffi/tests/abi.rs` (21) and `src/tests.rs` (10)
  replace the ABI 3 tests; `occur-bindings-core` gains 2. The C suite
  `crates/occur-ffi/tests/c/abi_test.c` runs from `scripts/c_smoke.sh`
  against the static and the shared library, under AddressSanitizer +
  UndefinedBehaviorSanitizer and Valgrind when available, and through
  pkg-config and CMake from a staged install. conformance/v1 runs through
  the C library (`tests/c/occur_c_cli.c`, a step of
  `scripts/conformance.sh` and of the CI bindings job). The README has a
  generated C quickstart.
- Not built: no package of any kind is published, the CMake package has
  no version file, and no Windows install layout exists. CI was not run.
- Fixed: `scripts/c_smoke.sh` made its output paths absolute, so the
  CMake step finds the staged package when `CARGO_TARGET_DIR` is unset
  (CMake does not resolve a relative `CMAKE_PREFIX_PATH` from the repo
  root). Found by an independent run on 2026-12-04 with cmake installed.

### JavaScript package (build step 7)

- Changed (breaking for the unpublished WebAssembly module):
  `crates/occur-wasm` is rebuilt on `occur-bindings-core`, the layer the
  Python package uses, and no longer depends on `occur` or `occur-icu`
  directly. Its Rust half is a raw wasm-bindgen layer (`RawSet`,
  `RawError`, batch iterators); the API is a hand-written ESM facade,
  `js/occur.mjs` and `js/rrule.mjs`, typed by `js/index.d.ts`. The old
  `RecurrenceSet(text, gap)` constructor and its `list`, `keys`,
  `between(lo, hi)` and `nthEndReason` methods are gone.
- New: the first documented call is Layer 1, `parse(rule, dtstart)`, with
  DTSTART required and advanced options as one object (`compat`, `gap`,
  `stepBudget`, `limit`, `ignoreUnknown`) (A-PD 4). `dtstart` is a DTSTART
  string, an RFC 9557 string, a `Date` or a Temporal value; an offset that
  is not the zone's at that time is refused.
- New: `RecurrenceSet` iterates (`[Symbol.iterator]`, lazily, in batches),
  reverses (`iterRev`), and answers `after`, `before` and `between` with
  `inc`, `contains`, `nth` and `nthOrEnd` (a number or a bigint up to
  2^53 - 1), `endReason`, `instances` with RECURRENCE-IDs,
  `withOverride`, `overrides`, `toArray`, `toText` (English only) and
  `toICS`. Instances are `Occurrence` objects: RFC 3339 / RFC 9557 text,
  the key, epoch milliseconds for UTC and zoned values, offset and zone,
  `toDate()` and `toTemporal()` (Temporal `PlainDate`, `PlainDateTime` or
  `ZonedDateTime`, from `globalThis.Temporal` or a namespace passed in).
- New: query numbers are keys checked in Rust: `NaN`, the infinities,
  fractions and integers past 2^53 - 1 throw on `between`, `contains`,
  `after`, `before` and `nth` instead of being rounded or wrapped.
- New: `between` and `toArray` stop at the collection limit (default
  `DEFAULT_COLLECTION_LIMIT`, 100,000) and throw an `OccurError` of kind
  `limit-exceeded` instead of returning a cut-off list.
- New: errors are `OccurError` with `kind`, a one-line `message` and
  `details` (`message`, `property`, `position`, `rfc`) (A-PD 5).
- New: an rrule.js-style drop-in, `RRule`, `RRuleSet`, `rrulestr`,
  `Frequency`, `Weekday` and `datetime`, read with the `rrule-js` preset
  and returning `Date` values as rrule.js does. `dtstart` is required, and
  `all()` without an iterator throws `limit-exceeded` on an unbounded rule;
  the differences are in docs/incompatibilities.md, "rrule.js drop-in".
- Packaging: one `package.json` with `"exports"`: `node` loads the
  wasm-bindgen `--target nodejs` module synchronously; `browser`,
  `worker` and `default` load the `--target web` module after
  `await init()` (or `initSync`); `./sync` and `./wasm` name the two.
  The package name is the single `"name"` setting (`@occur/rrule` for now,
  undecided; the fallback is `occur-rrule`); the package stays
  `"private": true` and nothing is on npm. Not built: the napi-rs native
  Node binaries, the slim `./gregorian` entry and `wasm-opt -Oz`.
- Tests and scripts: `scripts/wasm_test.sh` builds both glues into
  `crates/occur-wasm/pkg/`, runs the `node:test` suites
  (`crates/occur-wasm/tests/`: the API, the drop-in, the web entry and the
  README quickstart), `tsc --strict` on `tests/typecheck_sample.ts` when
  TypeScript is installed, conformance/v1 through the WebAssembly build
  (`tools/diff/adapters/occur_wasm_adapter.mjs`; Tier A and Tier C must
  pass under strict), and, when rrule.js is on `NODE_PATH`, the seeded
  rrule.js comparison `tools/diff/run.py --occur-wasm`, which also checks
  every WebAssembly answer against the command-line tool's. The README has
  a JavaScript quickstart (`js-quickstart`, generated and checked by
  `scripts/gen_readme_examples.py`, with the package name read from
  `package.json`). CI's bindings job installs rrule.js 2.8.1, TypeScript
  5.9.3 and temporal-polyfill 1.0.9 for these checks.
- Fixed: `scripts/gen_readme_examples.py` missed pytest's
  "31 passed, 4 warnings in" summary, so docs/testing.md said the Python
  bindings were not run when they were.

### Kani kernel proofs (ADR-0034, amended)

- Fixed: `weekday_index_of_day` overflowed on `z + 3` for a day number
  within 3 of `i64::MAX` (Kani counterexample: `daily_byday_day(1,
  4294967294, 127, 2^31)` returns day `i64::MAX`, and its weekday was then
  computed as `(z + 3).rem_euclid(7)`). It now takes the residue first,
  `(z.rem_euclid(7) + 3) % 7`, the same value wherever the old form did not
  overflow, and is total on `i64`. Regression test
  `kernels::tests::closed_form_checks_near_i64_max`.
- Fixed: `daily_byday_day` returned `None` (reported as overflow) for a day
  that fits in `i64` when the first day `d0` is negative, because the step
  `k x interval` was multiplied with `checked_mul` in `i64` before adding
  `d0` (Kani counterexample: `d0 = -4371586, interval = 1935682948, mask =
  3, j = 1361405366` is day `9223372036853640698`). The step is now a `u64`
  product added with `checked_add_unsigned`; `None` still means the day
  does not fit in `i64`. Regression test
  `kernels::tests::closed_form_checks_near_i64_max`.
- Fixed (test and proof code only, `#[cfg(any(kani, test))]`):
  `check_weekly_closed_form` overflowed on `rel = d - ws0` when `ws0 < 0`
  and `d` is near `i64::MAX` (Kani counterexample: `ws0 = -2, interval =
  31252369, mask = 0b110, m = 84321580656` gives `d = i64::MAX - 1`). The
  distances are now `u64` (`abs_diff`). Regression test
  `kernels::tests::closed_form_checks_near_i64_max`.
- None of the three changes any expansion result inside the supported
  civil range (years -9999..=9999, ADR-0052): the affected day numbers lie
  near `i64::MAX`, far outside it.
- Known, not changed: `weekly_day_after_first_week` has the same pattern as
  the old `daily_byday_day` (the product `week x 7 x interval` is checked in
  `i64` before `ws0` is added), so with `ws0 < 0` it can return `None` for a
  day that would fit in `i64`. No assertion covers it, and such days lie far
  outside the supported civil range.
- Kani (ADR-0034 amendment): 7 of the 11 original properties are proven
  over their full domains: the 6 unchanged harnesses and
  `civil_day_round_trip_and_cycle`, now split into 13 harnesses over day
  ranges that tile its original domain. Four could not be bounded over
  their full domains and have no full-domain harness:
  `civil_seconds_round_trip` (proven only for s >= 0, compositionally, with
  stubs for `civil_from_days` and `days_from_civil` that assert the day is
  inside the domain the civil day harnesses prove), the `product_split`
  assertions of `arithmetic_set_pos_is_exact` (its `set_pos_index`
  assertions are proven), `weekly_closed_form_is_exact` and
  `daily_byday_closed_form_is_exact`. Weakened harnesses (`*_weakened`,
  smaller domains stated in their doc comments) run in their place; none
  verified for the daily closed form. `scripts/kani_run.sh` now lists every
  harness, runs each alone under a 900 s limit and fails unless all listed
  harnesses verify; the recorded run verified 25 of 25 listed gate
  harnesses, 5 of them weakened (so 7 of the 11 properties are proven over
  their full domains, not 11).

### Python bindings (build step 6)

- New: the internal crate `crates/occur-bindings-core` (`publish = false`,
  `#![forbid(unsafe_code)]`), the one Rust layer the language bindings
  call instead of `occur` (section 4 of the end state). It owns
  `BindingOptions` (compat preset and gap policy by name, step budget,
  unknown properties, collection limit defaulting to
  `DEFAULT_COLLECTION_LIMIT`), `BindingError` and `ErrorKind` (one plain
  line first, the details apart, A-PD 5), and `Set` with `iter`,
  `iter_rev`, `instances`, `after` / `before` / `between` with an
  inclusive flag, `nth_or_end`, `contains`, overrides, `to_text` and the
  jCal and xCal codecs. Every collecting call stops at the set's limit and
  reports it. Python does not go through `occur-ffi`.
- Changed (breaking for the unpublished Python module): `crates/occur-py`
  is rebuilt on that layer as a mixed package: the compiled half is
  `occur._occur`, the Python half `python/occur/` (`__init__.py`, the stubs
  `__init__.pyi` and `_occur.pyi`, `py.typed`, `_errors.py`,
  `dateutil.py`). The first documented call is Layer 1,
  `occur.parse(rule, dtstart)`, with DTSTART required and options as
  keyword arguments (A-PD 4). `occur.RecurrenceSet` iterates, reverses
  (`iter_rev`), answers `between`, `after` and `before` with `inc`,
  `nth`, `nth_or_end`, `in`, `instances` with RECURRENCE-IDs,
  `with_override`, `overrides`, `compat`, `step_budget` and `limit`.
  Instances are `datetime.datetime` with `zoneinfo.ZoneInfo` (UTC:
  `datetime.timezone.utc`; floating: naive) or `datetime.date`. Errors are
  `occur.OccurError` (a `ValueError`) and one subclass per kind, with
  `details()`. `between` raises `LimitExceeded` past the limit (default
  `DEFAULT_COLLECTION_LIMIT`, 100,000) instead of returning a cut-off
  list. The old `list`, `expand` and positional `gap` methods are gone.
- New: `occur.dateutil` with drop-in `rrule`, `rruleset` and `rrulestr`
  (also importable from `occur`), read with the `dateutil` preset. The
  differences from python-dateutil are in docs/incompatibilities.md,
  "python-dateutil drop-in (occur.dateutil)";
  `crates/occur-py/tests/test_dateutil_compat.py` compares the two on
  the conformance/v1 cases and freezes the 147 that differ in
  `dateutil_differences.json`.
- Packaging: `requires-python = ">=3.9"` and pyo3 `abi3-py39` (were 3.8
  and `abi3-py38`); `"extension-module"` is only in pyproject.toml
  (`[tool.maturin] features`), no longer a Cargo feature, so
  `cargo test --workspace` links. The version is dynamic (taken from
  `crates/occur-py/Cargo.toml`), the path dependency carries a version for
  the sdist, Windows depends on `tzdata`, and the module declares
  `gil_used = false`. Expansion runs with the GIL released (`py.detach`).
  The package name is the single `name` setting in pyproject.toml.
- Tests and scripts: `scripts/py_test.sh` lays the package out as a wheel
  would, runs pytest, and type-checks the stubs with mypy `--strict` and
  pyright when installed. `scripts/conformance.sh` reruns the README's
  Python quickstart with the built package after its `py_test` step. The
  README has a Python quickstart (`python-quickstart`, generated and
  checked by `scripts/gen_readme_examples.py`). CI installs
  python-dateutil and mypy, runs the bindings job on Python 3.9, builds
  the abi3 wheel and the sdist without uploading them, and adds a
  free-threaded CPython 3.13t job. `scripts/third_party_licenses.py`
  lists `occur-bindings-core` as first-party.

### Conformance, benchmarks and differentials (build step 5)

- Tool-run fixes: the `occur-ffi`, `occur-py` and `occur-wasm` READMEs
  linked to a README anchor that does not exist; they now link to
  `docs/guide.md#what-it-doesnt-do`. The Kani-only match arms in
  `src/kernels.rs` that used `assert!` in expression position are blocks
  (no behaviour change; Kani's future-incompatibility warning is gone).
- New: the public conformance suite `conformance/v1/`: a neutral JSON Lines
  case schema (`schema.json`), a language-agnostic `runner.py` that drives
  any implementation through a line-based adapter protocol (the occur CLI
  is the reference adapter), and a tiered rubric (Tier A: RFC 5545 with
  errata and RFC 7529; Tier B: convention probes; Tier C: bounds and
  rejects). 1,677 cases: 1,647 from the vendored MIT, BSD-3-Clause and
  Apache-2.0 sets and 30 of Occur's own, each input pinned by SHA-256 in
  `sources.toml`; the MPL-2.0 sets are only fetched by the optional
  `fetch_mpl.py` into a gitignored cache, checked against pinned hashes.
  Under `strict` the CLI passes all 62 Tier A and all 123 Tier C cases.
  `crates/occur-icu/tests/conformance_v1.rs` runs the same cases through
  the library and freezes the counts; `scripts/conformance.sh` runs the
  runner. `THIRD_PARTY_LICENSES.md` gains a "Vendored data files" section
  (the Unicode attribution of `spec/cldr-calendar.xml`, the corpus and the
  suite's cases), and `tests/repo_policy.rs` checks the suite's hashes,
  licences and headers.
- Benchmark harness (`crates/occur-bench`), code only; nothing was timed
  and no benchmark page has numbers. `compare` now exits 1 on any
  difference other than the two declared ones (it used to exit 0 always),
  prints both tz database versions, and `--strict` also fails when a
  declared difference no longer reproduces or a tz database is not the
  pinned version. New `ab` binary: interleaved A/B sampling with a seeded
  run order, an A/A control arm on every row and the A/A noise gate
  (< 2%; a row at or over it is marked noisy and left out of claims),
  writing raw samples, medians and machine metadata. New rows: floating
  and UTC cases, cold start (parse + 10 instances) for every case,
  MONTHLY BYSETPOS=-1 and YEARLY BYWEEKNO `nth` and `between`, and rrule's
  range API arm (`after`, `before(hi - 1 s)`, `all_unchecked`) on every
  window. The criterion bench has the same rows and panics before timing
  when the correctness check fails. `OPENCODE_BENCH_MAC.md` and the
  benchmark pages describe the new commands; the pages stay "pending: Mac
  strict run".
- New: differential harnesses in `tools/diff/` (development tools, not
  part of any crate). `gen.py` draws seeded random sets (zoned DTSTARTs
  near DST changes, RDATE, EXDATE, UNTIL, BYSETPOS); `run.py` runs them
  through Occur and, through small adapters, python-dateutil, rrule.js,
  rrule-temporal, the rrule crate (a standalone wrapper crate outside the
  workspace), libical (a C program) and Occur's own RFC 8984 round trip,
  each under the preset that emulates it, and counts every disagreement by
  class with its case ids (one class is a heuristic and says so). The
  adapters call the external libraries; none is vendored. Results of one
  200-case batch (seed 20261203) are in `tools/diff/README.md`, and the
  behaviours it found are in `docs/incompatibilities.md` (python-dateutil
  rejects TZID on RDATE; rrule.js `all(iterator)` yields RDATEs before the
  RRULE instances and reads a UTC UNTIL as wall clock; rrule-temporal's
  DTSTART and DST gap handling; rust-rrule and libical return an RDATE
  equal to an RRULE instance twice; libical ignores BYSETPOS with
  FREQ=WEEKLY and loops on an unbounded HOURLY rule across Lord Howe's
  fold). Expansion results are unchanged.
- Documented (owner decision of 2026-12-03): `to_jscal` rejects a UTC
  UNTIL on a bare RRULE with no DTSTART, because there is no zone to
  convert into (docs/compat.md).
- `docs/verification/kani-run.txt` is the per-harness Kani run of build
  step 5: 6 of 11 harnesses verified (now including
  `time_of_day_cycle_is_minimal`, 119.45 s), 0 failures, 5 with no verdict
  within 900 s each. ADR-0034 is amended. `scripts/kani_run.sh` still
  requires all 11, so it fails on this tree. (Superseded by the Kani
  rework above: 7 of 11 properties proven over their full domains; 4 not
  bounded; 25 of 25 gate harnesses verified, 5 weakened.)

### Owner decisions of 2026-12-03 (build step 5a)

- ADR-0023 is decided: the YEARLY period is the calendar year, and the
  late-December days of the next year's week 1 belong to the December
  year (RFC 5545 §3.3.10 "weeks of the year", as python-dateutil reads
  it). This was already the behaviour; it is no longer an open question.
- `occur::options::WeekPolicy` (Layer 2), a `Compat` field with
  `Compat::with_week` and `Compat::week`: `CalendarYear` (the default) or
  the opt-in `WeekNumberingYear`, under which FREQ=YEARLY with BYWEEKNO
  counts its periods, and INTERVAL, in week-numbering years from the one
  holding DTSTART, as libical and Ical.Net do. `Compat::libical()` sets
  it; no other preset does (there is no Ical.Net preset). Under it `nth`,
  `contains` and `between` take the step-budgeted walk for such rules.
  Corpus: Ical.Net 74 to 77 and libical 182 to 183 under `libical`
  (`libical-140` and `-141`, from libical issue 1223, now fail: they need
  DTSTART's calendar year as the first period), every other count
  unchanged. Tests: `tests/week_policy.rs`; the `compat` fuzz target has a
  20th configuration and a new seed.
- `jscal::to_jscal` no longer rejects every UTC UNTIL. RFC 8984 `until` is
  a LocalDateTime in the event's time zone, so with a DTSTART line before
  the RRULE (or `jscal::to_jscal_json_for(rule, dtstart)`, new) a UTC
  UNTIL is written as the local time of that instant in DTSTART's zone. It
  is still an error with a floating or DATE DTSTART, or with no DTSTART
  (`to_jscal_json` and a bare RRULE), since there is no time zone. The
  CLI's `--to-jscal` takes the same text. Tests in `tests/jscal.rs`,
  including a DST change and round trips through `from_jscal` under
  `Compat::rfc8984()`; an UNTIL in a repeated hour reads back as its first
  pass (documented, and tested).
- Docs: the `nth` and end-reason complexity statements in `src/set.rs` now
  give each path its bound (O(1) in `n` for floating, UTC and DATE closed
  forms; the zone transitions for TZID; O(log n) closed-form evaluations
  for the rank adjustment). SECURITY.md describes the old timing as "over
  a second on the build machine before the fix". docs/benchmark-rrule.md
  no longer reads as if `GapPolicy::Skip` matched rrule's DST-gap sequence.
- Test: `rank_answers_at_exdate_boundaries_without_walking`
  (`tests/closed_forms_corpus.rs`) checks that the rank adjustment answers
  at EXDATE boundaries itself, under a step budget no walk can meet.
- Scripts: `scripts/conformance.sh` regenerates and rechecks the
  generated README/docs blocks after it writes docs/CONFORMANCE.md, so
  docs/testing.md no longer lags the report by one run (a run whose
  opening `readme` check finds stale blocks still exits 1; the next run is
  clean). `scripts/gen_readme_examples.py` no longer fails when the
  report has no `py_test` or `wasm_test` section: the report lists such a
  step as "not run (tool not installed)", and docs/testing.md names the
  steps not run and says "not run in this conformance run" for the
  Python and WebAssembly bindings instead of a count.

### Compatibility policies and RFC 8984 (build step 4)

Additive: with no policy set, expansion results and parse errors are
unchanged (the frozen corpus test, the 8,000-case independent oracle and
the strict column of the per-preset corpus count check this).

- `occur::options::Compat`, a `#[non_exhaustive]` struct of policies with
  private fields, a `with_*` setter and a getter each, and seven presets:
  `strict()` (the `Default`), `libical()`, `dateutil()`, `rust_rrule()`,
  `rrule_js()`, `shipmonk()` and `rfc8984()`, plus `Compat::from_name` and
  `Compat::NAMES`. Policies: `DtstartPolicy` (`Always`, `OnlyIfMatching`),
  `spec::InferencePolicy` (`Rfc5545`, `Rfc8984`, Layer 3),
  `LeapSecondPolicy` (`ReadAs59`, `NoSecond60`), `UntilPolicy` (`Strict`,
  `LocalInStartZone`, `Lenient`), `ExrulePolicy` (`Reject`, `Exclude`),
  `EmptyPartsPolicy` (`Reject`, `Ignore`), `rscale_skip_without_rscale`,
  and the existing `GapPolicy` and `MultipleRrules`. What each one changes
  and what each preset sets: `docs/compat.md`.
- `Options::with_compat` and `Options::compat`. `Options::with_gap` and
  `Options::with_multiple_rrules` now set one field of the `Compat` value,
  so they compose with `with_compat` in either order (`with_compat`
  replaces both).
- `Rule::parse_with(s, &options)`: `Rule::parse` under the options'
  policies.
- `RecurrenceSet::exrules` and `RecurrenceSet::with_exrule`; EXRULE lines
  parse only under `ExrulePolicy::Exclude`.
- `occur::spec::codec::jscal` (Layer 3): `to_jscal`, `to_jscal_json`,
  `from_jscal` and `from_jscal_json` convert an RFC 8984 §4.3.3
  `RecurrenceRule` object to and from an RRULE value. A UTC UNTIL is
  written in DTSTART's zone when the DTSTART line is given (see the
  `to_jscal` bullet above).
- CLI: `--compat strict|libical|dateutil|rust-rrule|rrule-js|shipmonk|rfc8984`
  (an unknown name exits 2), and `--to-jscal RRULE` / `--from-jscal JSON`.
  `--gap` and `--union` apply on top of `--compat`.
- The `compat` fuzz target, a placeholder until now, runs every preset and
  every single opt-in policy on each input and checks that the policies
  only widen what parses, that `nth` and `between` agree with iteration,
  and the facts each policy guarantees; its replay in
  `tests/fuzz_regressions.rs` has three new seeds.
- Tests: `tests/compat.rs`, `tests/jscal.rs`,
  `crates/occur-icu/tests/corpus_compat.rs` (pass counts per vendored
  source and preset, frozen) and a CLI test in
  `crates/occur-cli/tests/exit_codes.rs`.
- Corpus, scored by `tools/shipmonk-corpus/score.py` with no rewrite of the
  cases (1,988 cases): strict 603 (unchanged), libical 862, dateutil,
  rust-rrule and rrule-js 845, shipmonk 1,615, rfc8984 1,616; before this
  step every preset name gave 603. `docs/incompatibilities.md` gives a reason
  for each of the 101 cases no preset matches for its source.
- Not implemented, with the reason in `docs/compat.md`:
  `GapEmission::DuplicatePreGap`, a lenient `MustNotPolicy`, `WeekPolicy`
  and `SetPosPolicy`. Occur does not emulate chrono-tz's cutoff after 2099
  (`docs/incompatibilities.md`).
- ADRs 0005, 0009, 0012, 0024, 0025, 0029, 0036, 0038 and 0039 are
  amended; ADR-0023 is unchanged.

### Security: work outside the step budget (SECURITY.md)

- The sub-daily emptiness analysis (ADR-0010) is charged to the step
  budget: one step per time of day and per day it examines, at most two
  passes over one day's units plus 146,097 days per cursor. It stops when
  the budget is spent, and the metered call returns
  `Error::StepBudgetExceeded`. A sub-daily rule with day-level parts can
  therefore cost up to that many steps before its first period, and a
  small `step_budget` that used to answer may now return the error. The
  analysis now visits only the reachable times of day (those congruent to
  DTSTART's unit modulo the gcd), which it used to visit and discard.
- `VTimeZone::onsets` and `VTimeZone::compile` walk all observance rules
  under one step budget: the default of 2,000,000 steps, or
  `Options::step_budget` for a VTIMEZONE read by
  `RecurrenceSet::parse_with`. A VTIMEZONE that needs more (for example an
  observance `FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29`, about 2.9 million
  periods to year 9999) returns `Error::StepBudgetExceeded` instead of
  compiling. A yearly STANDARD and DAYLIGHT pair costs about 16,000 steps,
  so a parse with a `step_budget` below that now fails.
- Failing-before tests: `tests/analysis_budget.rs` (3 of its 4 tests fail
  on the build step 3 tree). The step bound of
  `b6_rscale_sub_daily_empty_span_ends_at_once`
  (`crates/occur-icu/tests/adoption.rs`) is raised from 10 to the
  analysis's maximum plus 10, because the analysis is now counted.

### Allocation-free iteration and raw instances (build step 3c)

- A recurrence set with one RRULE and no RDATE, EXDATE or override is
  iterated by its cursor directly, without the merge of several streams.
  The set's plans are built once, when the set is built, and shared by its
  clones and calls; the step counter of a metered call is taken from a
  cell the set keeps (a fresh one only when another call holds it).
- Day-based periods are kept as day bitmasks where the calendar allows
  it; the forward cursor holds found instances in a fixed ring of 64,
  moving to a map only while more must wait at once (a zoned SECONDLY or
  dense MINUTELY rule within an hour of a DST transition); the BYSETPOS
  rank buffer is reserved once per cursor and reused period by period.
- A zoned cursor reads the zone's offset once per stretch of time in which
  it does not change (`TzCache`, src/tz.rs); the answer equals the zone
  lookup it replaces, for the reasons given in its rustdoc.
- Added Layer 3 `occur::spec::raw`: `RawOccurrence` (key, local time and
  offset, no `jiff` value), `RawIter` and `RawKeys`, returned by the new
  `RecurrenceSet::iter_parts`, `iter_keys`, `between_parts` and
  `between_keys_fast`. Each part equals what `Occurrence::key`,
  `Occurrence::local` and `Occurrence::offset_seconds` return for the same
  instance (`raw_parts_equal_the_occurrences`, tests/alloc_free.rs).
- Fixed: the last period the supported range allows is visited whole when
  the cursor materializes it in parts; the rule used to end after the
  first part (`the_last_period_is_visited_whole`, tests/range_end.rs,
  found by the limits differential).
- Test: tests/alloc_free.rs installs a counting global allocator and
  asserts zero allocations in steady-state `next()` after a warm-up, on 11
  rule shapes (floating, UTC, DATE and zoned across DST; DAILY to YEARLY,
  BYWEEKNO, BYSETPOS); zero for closed-form `nth`; and only the result (and
  the BYSETPOS buffer) for walking `nth`, `between_keys` and
  `between_keys_fast`. Parsing is excluded. Not covered: the map fallback
  near a DST transition described above.

### Collection limits (build step 3b)

- Added `RecurrenceSet::between_limited`, `between_keys_limited` and
  `between_instances_limited`: the first `limit` instances of the matching
  `between` call, with the walk stopped once `limit` are collected, so
  memory follows the limit rather than the window. They are metered like
  `between`. Tests: `tests/collection_limit.rs` (prefix equality on 7 sets,
  including moved, cancelled and THISANDFUTURE overrides, for limits 0 to
  `usize::MAX`).
- Added `occur::options::DEFAULT_COLLECTION_LIMIT` (100,000): the documented
  default list size for the language bindings (build steps 6 and 7) when
  the caller gives no limit. The library's own calls do not apply it.
- `occur-cli --between` collects at most `--limit` + 1 instances (default
  20) instead of the whole window, so a large window prints its first
  instances and the "stopped at --limit" note instead of exiting 3 when the
  whole window would exceed `--step-budget`. `--limit 0` still collects the
  whole window. `--rev` without `--before` still collects the bounded set
  under the step budget (unchanged). Failing-before test:
  `between_stops_collecting_at_the_limit`
  (`crates/occur-cli/tests/exit_codes.rs`).

### Security: one period with millions of candidates (SECURITY.md)

- The step budget counts each candidate a period materializes (a period
  still costs at least one step, so rules with one candidate per period
  cost what they did). `FREQ=YEARLY` with every BYMONTH, BYMONTHDAY,
  BYHOUR, BYMINUTE and BYSECOND value has about 32 million candidates per
  year, which used to cost one step. A metered call (`nth`, `between`,
  `contains`, `end_reason`, the collecting reverse iterators) on such a rule
  can now return `Error::StepBudgetExceeded` where it used to answer after
  building whole periods. Failing-before test:
  `a_window_inside_large_periods_costs_its_candidates`
  (tests/candidate_budget.rs).
- Day-based periods are never built as a whole: candidate `i` is computed
  from its rank (day `i / T`, time `i % T`), the forward and reverse cursors
  visit a period of more than 512 candidates lazily, 512 at a time, and skip
  by binary search the candidates before DTSTART or outside a `between`
  window.
- BYSETPOS picks ranks arithmetically before any date-time is built
  (ADR-0027, amended). The `cartesian_dos` replay of the full YEARLY
  product with BYSETPOS is no longer ignored; it failed its 500 ms bound
  before this change.

### Access tiers (ADR-0036, amended)

- Closed-form `nth` (and the COUNT-aware start of `between`) for
  `FREQ=DAILY` with a plain BYDAY and nothing else, under the same zone
  conditions as plain DAILY.
- The WEEKLY closed form uses a bitmask for the first week (no `Vec`).
- Build step 3b: closed-form `nth` (and the COUNT-aware start of `between`)
  for `FREQ=MONTHLY` whose BYMONTHDAY values, or DTSTART's day when there
  is none, all lie in 1..=28, with no other BYxxx part, under the same zone
  conditions (U4). Every month then holds the same days.
- Build step 3c, Tier 1 period forms: closed-form `nth` (and the
  COUNT-aware start of `between`) for `FREQ=MONTHLY` with BYDAY and/or
  BYMONTHDAY (`T1-MONTHLY`, for example `BYDAY=1MO,-1FR` or
  `BYMONTHDAY=-1`), the same with BYSETPOS (`T1-MONTHLY-SETPOS`, for
  example the last weekday of the month), `FREQ=YEARLY` without BYYEARDAY,
  BYWEEKNO or BYSETPOS (`T1-YEARLY`, for example `BYMONTH=11;BYDAY=4TH`)
  and `FREQ=YEARLY` with BYYEARDAY (`T1-YEARDAY`), whenever every period
  holds the same number of candidates, with DTSTART's time alone and the
  zone conditions of U4. The count is proved constant by running the
  engine's own period builder on one month of each of the 28 month shapes
  (length and first weekday), or one year of each of the 14 year shapes;
  `nth` then builds only the period that holds the answer. A rule whose
  count varies (`BYDAY=MO`, `BYDAY=FR;BYMONTHDAY=13`) is not claimed.
- Build step 3c, rank adjustment: one RRULE with a Tier 1 form plus up to
  64 RDATE, EXDATE and THISINSTANCE override values answers `nth` by
  binary search over the rule's closed form (O(log n) closed-form calls).
  Sets where an added value equals a member, or with THISANDFUTURE
  overrides, walk as before.
- Build step 3c, Tier 2: `nth` on one Gregorian RRULE of FREQ=DAILY or
  coarser with no closed form and no UNTIL counts the candidates of one
  400-year cycle of periods (each charged to the step budget as the walk
  charges it, the period holding the answer only up to the answer, so it
  never charges more than the walk to the same instance) and jumps whole
  cycles. It answers inside the first cycle as the walk would, and visits
  at most two cycles of periods however large `n` is. Zoned rules need
  DTSTART's time alone and the Shift gap policy.
- Build step 3c, Tier 3: everything else is the step-budgeted forward walk,
  as before.
- Build step 3c: `between` (and `between_instances`) on a set with a
  THISANDFUTURE override starts the base walk at the window's start minus
  the largest shift plus 52 hours instead of at DTSTART. It is still
  metered: the walk covers that margin, the window and the same margin
  after it.
- Behaviour change: `nth_or_end(n)` with `n` at or past COUNT on a rule
  with one of the new Tier 1 forms answers `Nth::End(EndReason::Count)`
  (or the reason that ended the set first), as the U1 to U4 forms always
  did, where it answered `Nth::Beyond`. `nth` still answers `None`.
- Fixed (found by `closed_forms_corpus_long` before release): the
  Gregorian month arithmetic of the period builder added a month count
  unchecked, so `nth` near `u64::MAX` on a Tier 1 MONTHLY form with UNTIL
  overflowed (a panic in debug builds; the sum wraps in release). It is
  checked now and such an index is past the supported range, so `nth`
  answers `None` with the set's end reason
  (`period_form_far_past_until_is_the_end`, tests/closed_forms_corpus.rs).
- Fixed: the `alloc`-only (no_std) build of `occur` and `occur-icu`,
  broken earlier in build step 3c by a missing `vec!` import in
  src/cursor.rs; found by the final no_std build check.
- `RecurrenceSet::access_form` (hidden, verification only) names the form
  or tier that answers `nth` for a set.
- Test: tests/closed_forms_corpus.rs checks every form against brute
  force on the vendored shipmonk corpus, the RFC 5545 and RFC 7529
  examples and seeded sets (docs/testing.md).

### Benchmarks (owner decision, 2026-12-03 06:01 IST)

- The Linux aarch64 VM run (ARM Neoverse-V2) is dropped: its section and
  numbers are removed from docs/reference/benchmarks.md,
  docs/benchmark-rrule.md, docs/BENCHMARKS.md and docs/CONFORMANCE.md, and
  its raw output, docs/verification/bench-rrule.txt, is deleted
  (scripts/conformance.sh no longer embeds it).
- No table is published under an Apple Silicon label until the Mac strict
  run exists; the empty Apple Silicon TODO table and the x86 TODO sentence
  are removed. The benchmark pages say "pending: Mac strict run" and how the
  numbers will be produced. Every speed claim is removed from the docs and
  the crate rustdoc until then. The harness (`crates/occur-bench`,
  `benches/expand.rs`, `scripts/bench_report.sh`) is unchanged.

### Breaking: three API layers (A-PD; ADR-0036, amended)

- Layer 1 at the crate root: `occur::parse(rule, dtstart)` returns the
  instances as a lazy iterator, `occur::next(rule, dtstart, n)` the first
  `n`. DTSTART is required (no default, nothing inferred) through the sealed
  `occur::IntoDtstart` trait: `&str` / `String` (a DTSTART line or value),
  `sets::Stamp`, `civil::Date`, `civil::DateTime`.
- Layer 2 modules: `occur::sets`, `occur::query`, `occur::builder`,
  `occur::options`, `occur::diagnostics`, `occur::tz` (now also
  `GapPolicy` and `tzdb_version`) and `occur::civil`.
- Layer 3: `occur::spec` (`Skip`, `spec::calendar`, `spec::codec`,
  `spec::vtimezone`, `spec::value`, `spec::range`).
- The root re-exports other than `Error`, `ErrorKind`, `Occurrence` and
  `jiff` are removed, and the modules `value`, `rule`, `range`, `calendar`,
  `codec` and `vtimezone` are no longer public: each item has one path.
  docs/API_LAYERS.md maps every item to its layer and its 0.1 path (for
  example `occur::RecurrenceSet` is `occur::sets::RecurrenceSet`,
  `occur::tzdb_version` is `occur::tz::tzdb_version`).

### Breaking: errors (A-PD; ADR-0029, amended)

- `Display` is one plain line without RFC, section or ADR references.
  `Error::details()` returns the kind, the full message, the property, the
  rule part position and the RFC section.
- `Error::Rule`, `Value`, `Unsupported` and `OutOfRange` hold an
  `occur::diagnostics::Message` (dereferences to the full text) instead of a
  `String`.
- The empty rule part error reads `invalid RRULE: empty part (two semicolons
  in a row?)`, or names a leading or trailing semicolon.

### `occur-cli` (A-PD; ADR-0047, amended)

- `occur next "<RRULE>" --start <DTSTART> [--count N]`, default count 10;
  the start is required.
- `--help` shows the common options only; `--help-all` shows every option
  (the old `--help` text). Earlier invocations keep working.

### Docs (A-PD; ADR-0044, ADR-0050, amended)

- The README is a front door: at most 15 lines before the first link,
  checked by `readme_front_door_is_short`; its Layer 1 example runs as a
  doc-test.
- New pages: Common tasks (docs/common-tasks.md), the Guide
  (docs/guide.md) and a Reference section (docs/reference/), in that order
  in the book. Content moved out of the README by depth; the benchmark
  section moved to docs/reference/benchmarks.md.
- Benchmarks (owner decision, 2026-12-03 05:29 IST): no per-OS matrix;
  published tables will be labelled "measured on Apple Silicon (M-series
  Mac)". Superseded in part by the 06:01 IST decision under Benchmarks
  above (no table and no x86 sentence until the Mac run exists).
- `every_public_item_is_in_the_layer_table` checks docs/API_LAYERS.md
  against a scan of the source.

### Breaking: parsing (ADR-0029, amended)

- Empty rule parts are rejected: `FREQ=DAILY;;COUNT=2`, a leading or
  trailing `;`, and an empty RRULE value, in `Rule::parse` and
  `RecurParts::from_ical` alike. 0.1.1 skipped them.
- Empty values in RDATE and EXDATE lists (`a,,b`, a trailing comma, an
  empty value) are rejected. 0.1.1 skipped them.
- A VTIMEZONE with an empty or repeated `TZID` is rejected.
- An observance RDATE or EXDATE with a parameter other than
  `VALUE=DATE-TIME` or an `X-` parameter (`TZID`, `VALUE=DATE`,
  `VALUE=PERIOD`, ...) is rejected. 0.1.1 ignored the parameters.
- BYDAY lists are kept in one canonical order (weekday, then a plain
  weekday before its ordinals, then ordinals ascending), so `Display` may
  print BYDAY in another order than written (`BYDAY=FR,MO` prints
  `BYDAY=MO,FR`).

### Fixed (ADR-0029, amended)

- A leading `RRULE:` is stripped in any letter case (`rrule:FREQ=DAILY`).
- RRULE lines are split with the content-line parser, so a ':' inside a
  quoted parameter value is no longer taken as the value separator.
- A BYSETPOS value out of range is reported as BYSETPOS (the message said
  BYYEARDAY).

### Breaking: API

- Private fields with getters (and checked constructors where there were
  none): `Options` (`calendars()`, `gap()`, `multiple_rrules()`,
  `step_budget()`, `tzdb()`), `Override`, `Instance`, `civil::Date`
  (`year()`, `month()`, `day()`), `civil::DateTime` (`date()`, `hour()`,
  `minute()`, `second()`), `MonthId` (`num()`, `is_leap()`), `ByDay`
  (`ByDay::every`, `ByDay::nth`, `ordinal()`, `weekday()`), `Observance`,
  `VTimeZone` (`tzid()`, `observances()`). `BuiltinCalendars` and
  `occur_icu::IcuCalendars` are built with `::new()` or `Default` instead of
  the unit-struct expression.
- `#[non_exhaustive]` added to `Override`, `Instance`, `Observance`,
  `VTimeZone` and `tz::Resolved` (held from 0.1.1), and removed from
  `Weekday`, so a `match` on a weekday can be exhaustive.
- `Override::start()` returns `Option<&Stamp>` (`None` for a cancelled
  instance).
- `iter_rev` and `iter_rev_from` return the concrete `RevIter` instead of
  `Box<dyn Iterator<Item = Occurrence>>`.
- Verification scaffolding is sealed (ADR-0011, amended): `Strategy` moved
  from the crate root to `occur::__internal::Strategy`; `expand`,
  `complete_below`, `nth_is_closed_form`, `value::ContentLine` and
  `tz::{key_floor, key_ceiling, civil_floor, civil_ceiling}` are
  `#[doc(hidden)]`; `kernels`, `steps`, `ContentLine` and the zone bounds
  are re-exported under the `#[doc(hidden)]` module `occur::__internal`.
  None of it is covered by semver.
- `Rule` equality is canonical: RSCALE is compared case-insensitively
  (`RSCALE=hebrew` equals `RSCALE=HEBREW`); `Rule` now implements `Hash`.

### Added

- `Error::kind()` and the `#[non_exhaustive]` `ErrorKind` (with `as_str`).
- `FromStr` for `Rule` (same as `Rule::parse`); `Display` was already there.
- `Rule::to_text()`: the rule in English. English only, for display; the
  wording is not an interface and may change.
- `Iter`, `Instances`, `SetIter`, `RevIter` and `InstancesRev` are
  `Send + Sync + Debug + FusedIterator`; a compile-time test checks it
  (ADR-0036, amended).
- `Override::cancelled(recurrence_id)` removes one instance (STATUS:CANCELLED
  on an overriding component), with `is_cancelled()` (ADR-0037, amended).
- `between_instances`, `nth_instance`, `instances_rev` and
  `instances_rev_from`: the access calls with each instance's
  RECURRENCE-ID. `Instance::is_moved()` and `into_parts()`.
- `RecurrenceSet::from_parts(dtstart, rrules, rdates, exdates, overrides,
  options)` with the parser's checks, `RecurrenceSet::to_ics_lines()`, and
  the getters `rdates()`, `exdates()`, `overrides()` (ADR-0001, amended).
- `Options::with_unknown_properties(UnknownProperties::Ignore)` skips
  properties other than DTSTART, RRULE, RDATE, EXDATE and VTIMEZONE; the
  default stays `UnknownProperties::Reject` (EXRULE is rejected either way).
- `ByDay` implements `Ord` (the canonical BYDAY order); `Until` implements
  `Hash`.

### no_std and the bundled tzdb (ADR-0002, ADR-0040, amended)

- New Cargo feature `bundled-tzdb` (jiff's bundled IANA tzdb and
  `tzdb_version()`), on by default and implied by `std`. A no_std build
  with `default-features = false, features = ["alloc"]` now leaves the
  bundle out; IANA TZIDs then resolve only through `Options::with_tzdb`.
  Add `bundled-tzdb` to keep it. `tzdb_version()` exists only with the
  feature.
- `occur-icu` is `no_std` + `alloc` and builds for thumbv7em-none-eabihf;
  its new `std` feature is opt-in and only forwards to `occur/std`. It now
  depends on `occur` with default features off.

### Optional `serde`, `chrono` and `time` features (ADR-0039, ADR-0002, amended)

- `serde`: `Serialize` and `Deserialize` for `Rule`, `Freq`, `Weekday`,
  `ByDay`, `MonthId`, `civil::Date`, `civil::DateTime` and `Stamp`, each as
  one string (`"FREQ=WEEKLY;COUNT=3;BYDAY=MO,FR"`, `"MO"`, `"-1FR"`,
  `"5L"`, `"1997-09-02"`, `"1997-09-02T09:00:00"`,
  `"TZID=America/New_York:19970902T090000"`). Deserializing runs the
  parser's checks. A `Stamp` whose zone is not the bundled IANA zone of its
  name (a VTIMEZONE zone, for example) does not serialize.
- `chrono`: `civil::Date` and `civil::DateTime` to and from `NaiveDate` and
  `NaiveDateTime`; `Stamp` from `DateTime<Utc>`, `NaiveDateTime` and
  `NaiveDate`; `TryFrom<&Stamp>` for `DateTime<Utc>`; `TryFrom<&Occurrence>`
  for `DateTime<FixedOffset>` and `NaiveDateTime`.
- `time`: the same set for `time::Date`, `PrimitiveDateTime` and
  `OffsetDateTime`.
- All three need no std. `THIRD_PARTY_LICENSES.md` now lists the runtime
  dependencies of the published crates with every optional feature on.

### `Eq` and `Hash` on the value types (ADR-0036, amended)

- `Stamp`, `value::Kind`, `Occurrence`, `Nth`, `Instance`, `Override` and
  `Range` implement `Eq` and `Hash`. Zoned occurrences compare and hash by
  instant, as jiff's `ZonedDateTime` does. The hash of a `Stamp` or `Kind`
  leaves the zone out (jiff's `TimeZone` has no `Hash`), so values that
  differ only in their zone collide but stay unequal. jiff is still part of
  the public enums.

### `occur-cli`

- `--json`: one JSON object per instance (NDJSON) with `start`,
  `recurrence_id`, `value_type`, `tzid`, `utc_offset_seconds` and `key`.
- `--text`: each RRULE in English (needs no DTSTART).
- `--ignore-unknown`: `UnknownProperties::Ignore`.
- A notice on stderr when `--limit` (default 20) cuts a finite set short:
  every RRULE has COUNT or UNTIL, a `--between` window, or `--rev`. An
  unbounded set cut at the limit gets no notice (ADR-0047, amended).
- `--between`, `--nth` and `--rev` print the RECURRENCE-ID-aware forms with
  `--json`.

### `occur-icu`

- Built against the new `occur`; `IcuCalendars` has a private field and
  `IcuCalendars::new()`.

### Corpus

- Three frozen shipmonk/rrule outcomes changed from accepted to rejected,
  now passes: `lib-recur-invalid-005`, `-006` and `-012` (empty rule parts).
  `docs/incompatibilities.md` updated.

### Fixed: closed forms across a skipped calendar day (ADR-0036, amended)

- A zone that skips a whole calendar day (a gap of 24 hours or more, such
  as Pacific/Apia and Pacific/Fakaofo on 2011-12-30) maps two days of a
  DAILY or WEEKLY rule onto one instant, which iteration keeps once. The
  O(1) `nth` and the COUNT-aware start of `between` / `contains` assumed
  one instant per day and were off by one after such a day (for
  `DTSTART;TZID=Pacific/Apia:20111227T190000` with `FREQ=DAILY;COUNT=33`,
  `nth(16)` returned 2012-01-12 instead of 2012-01-13, and
  `contains(2012-01-29 19:00)` returned false). The closed forms now check
  the zone's transitions between DTSTART and the answer and fall back to
  iteration when a gap of a day or more lies there. Found by the
  independent oracle; test `whole_day_gap_closed_forms_match_iteration`
  in `tests/dst.rs` (fails before the fix).
- The WEEKLY closed-form index arithmetic moved into
  `kernels::weekly_day_after_first_week` and
  `kernels::weekly_instances_before_week` (no behaviour change), so a Kani
  harness can prove it.

### Verification (ADR-0011, ADR-0034, ADR-0042, amended)

- Independent oracle: `tests/independent_oracle/` (a test target, not
  published) expands recurrence sets naively from the RFC 5545 text with its
  own parser, calendar arithmetic and expand/limit logic, sharing no code
  with the library (it uses jiff only for zone lookups and the
  local-to-instant step; a test fails if its files name the crate). It is
  compared with the cursor and every access call (`iter`, `instances`,
  `between`, `between_keys`, `between_instances`, `contains`, `nth`,
  `nth_instance`, `iter_rev`, `instances_rev`) on the 42 RFC 5545
  examples (where the oracle also matches the RFC's listed instances), the
  Gregorian RFC 7529 example, and 3,000 fixed-seed random sets (zoned
  DTSTARTs around DST transitions in twelve zones, UTC, floating and DATE
  values, every FREQ, BYxxx parts, BYSETPOS, COUNT or UNTIL, RDATE, EXDATE
  and RECURRENCE-ID overrides). RSCALE, SKIP, VTIMEZONE, `GapPolicy::Skip`,
  multiple RRULEs and the `Compat` presets (build step 4) are not covered;
  `docs/testing.md` lists why and every disagreement found.
- `fuzz/fuzz_targets/expand.rs` (and its stable replay) no longer skips the
  comparison when the internal oracle fails: an oracle error is a failure
  unless the cursor fails with the same `ErrorKind`.
- New fuzz targets: `cursor_parity` (the access calls against the cursor),
  `compat` (every combination of `GapPolicy`, `MultipleRrules` and
  `UnknownProperties`; a placeholder until `Compat` exists) and
  `cartesian_dos` (huge BYxxx products within the step budget; run
  without a sanitizer). Their checks are shared with
  `tests/fuzz_regressions.rs`, which replays their seeds on stable. The
  full YEARLY product (about 32 million candidates in one period) did not
  finish within the bound at build step 2; build step 3 fixed it (see
  Security above).
- `scripts/fuzz_run.sh` and `scripts/kani_run.sh` set `pipefail` where
  the shell has it; `fuzz_run.sh` runs the three new targets;
  `kani_run.sh` expects every `#[kani::proof]` under `src/`.
- Kani harnesses (algebraically tight): civil day round trip with the
  successor day and the 400-year cycle of 146,097 days, civil seconds round
  trip, minimality of the time-of-day cycle, and the WEEKLY closed-form
  index arithmetic and its inverse count. Each harness body is also run by
  a unit test over sampled or exhaustive inputs.
- The oracle walk (`src/oracle.rs`) keeps the month and year bounds it
  scans for a walk and reuses them for every candidate day of the
  period, instead of rescanning the whole month or year per candidate.
  This fixes the `range_end` timeout on a YEARLY `RSCALE=CHINESE` rule
  with `BYYEARDAY=-1` near the range end (seed
  `timeout-3c45a54fa5aa2e475baad464d1a5ced7e3499524`, regression test
  `chinese_yearly_byyearend_timeout_regression`). Expansion results and
  the step budget are unchanged.

### CI and replay fixes (2026-12-06)

- `scripts/c_smoke.sh` asks ASan for leak detection only where LeakSanitizer
  exists. On macOS the runtime reports that detect_leaks is unsupported and
  exits 1 after every check has passed; Linux and other platforms keep
  leak detection at 1. The C ABI suite itself is unchanged.
- The `test-cross` workflow step that compares the CLI DST-gap example read
  README.md, which has no `dst-gap` generated block, so it failed with an
  AttributeError on macOS and Windows. It now reads docs/guide.md, where
  `scripts/gen_readme_examples.py` actually writes the block.
- The `bindings` job pinned Python 3.9 while running on ubuntu-latest, which
  moved to Ubuntu 26.04; setup-python has no 3.9 build for 26.04. The job is
  pinned to ubuntu-24.04 so the requires-python floor is still tested.
- The stable replay tests in tests/fuzz_regressions.rs read only the
  committed fuzz/seeds/ files. They used to also walk the gitignored
  fuzz/corpus/ directory, so `compat_inputs` changed its exact expected
  count whenever fuzz_run.sh had run first. The expected value is unchanged;
  the tests now give the same result with or without a generated corpus.
- `tools/build_docs.py` required every Markdown file under docs/ to be a
  book page, including local gitignored notes. It now checks only tracked
  files, so restoring the developer notes does not fail the docs build.
- The Python 3.9 floor job installs icalendar 6.3.2: 7.3.2 requires Python
  3.10 or newer and cannot be installed at the declared floor. The other
  jobs keep 7.3.2, and the docs page was checked with both versions.

### Decisions

- ADR-0001, ADR-0011, ADR-0029, ADR-0036, ADR-0037 and ADR-0047: amended
  (the AMENDMENTS table in `tools/adr_data.py`; ADRs stay frozen at
  ADR-0063).
- Build step 2: ADR-0009 (candidates earlier than DTSTART's instant are
  dropped and COUNT counts by instant), ADR-0011 (the independent oracle),
  ADR-0023 (the reading of BYWEEKNO across year ends), ADR-0034 (new
  harnesses), ADR-0036 (skipped calendar days) and ADR-0042 (fuzz gates and
  targets): amended.
- Build step 3: ADR-0027 (arithmetic BYSETPOS, lazy periods), ADR-0034
  (Kani harnesses for arithmetic BYSETPOS and the DAILY BYDAY closed form),
  ADR-0036 (DAILY BYDAY closed form), ADR-0042 (the `cartesian_dos` replay is
  no longer ignored), ADR-0063 (a step also counts candidates inside a
  period); and, for the owner's benchmark decision of 2026-12-03 06:01 IST,
  ADR-0019, ADR-0043 and ADR-0044: amended.
- Kani harnesses (build step 3): `arithmetic_set_pos_is_exact` (the rank
  decomposition of a day x time product and the BYSETPOS index) and
  `daily_byday_closed_form_is_exact`; their bodies run as unit tests.

## 0.1.1 (2026-12-03)

A documentation and checks release. `occur`, `occur-icu` and `occur-cli`
are 0.1.1 on crates.io (no file in the `occur-icu` package changed).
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
