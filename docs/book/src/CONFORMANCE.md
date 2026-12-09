<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Conformance report

Produced by `scripts/conformance.sh` (ADR-0043) on the machine below.

## Summary

| Step | Exit code |
|---|---|
| fmt | 0 |
| clippy | 0 |
| test | 0 |
| no_std_host | 0 |
| no_std_icu_host | 0 |
| no_std_thumbv7em | 0 |
| no_std_icu_thumbv7em | 0 |
| license | 0 |
| spdx | 0 |
| licenses | 0 |
| licenses_unit | 0 |
| gen_tests | 0 |
| rfc7529_fixtures | 0 |
| range_repros | 0 |
| c_smoke | 0 |
| c_conformance | 0 |
| py_test | 0 |
| wasm_test | 0 |
| leak_scan | 0 |
| leak_unit | 0 |
| readme | 0 |
| conformance_v1_sources | 0 |
| conformance_v1 | 0 |
| shellcheck | 0 |
| book | 0 |
| links | 0 |

## Test suites (`cargo test --workspace --all-features`)

```text
     Running unittests src/lib.rs (target/debug/build/occur/2dcf7ad7dd1b641a/out/occur-2dcf7ad7dd1b641a)
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/access.rs (target/debug/build/occur/0614ae302c718ad0/out/access-0614ae302c718ad0)
test result: ok. 11 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/alloc_free.rs (target/debug/build/occur/635d176393afd1d8/out/alloc_free-635d176393afd1d8)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/analysis_budget.rs (target/debug/build/occur/a683660b8fa85f3d/out/analysis_budget-a683660b8fa85f3d)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/api_end_state.rs (target/debug/build/occur/d80f29481db473f5/out/api_end_state-d80f29481db473f5)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/candidate_budget.rs (target/debug/build/occur/d6af3bb48e29f9e4/out/candidate_budget-d6af3bb48e29f9e4)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/closed_forms_corpus.rs (target/debug/build/occur/620bb87721f7ccc5/out/closed_forms_corpus-620bb87721f7ccc5)
test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/codecs.rs (target/debug/build/occur/ac8ad20f58e19478/out/codecs-ac8ad20f58e19478)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/collection_limit.rs (target/debug/build/occur/6da7bff091cf03b7/out/collection_limit-6da7bff091cf03b7)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/compat.rs (target/debug/build/occur/49970eb103b1cd75/out/compat-49970eb103b1cd75)
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/dst.rs (target/debug/build/occur/70b318eb7a6003eb/out/dst-70b318eb7a6003eb)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/edge_cases.rs (target/debug/build/occur/eb9e971ab62f4eea/out/edge_cases-eb9e971ab62f4eea)
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/fuzz_regressions.rs (target/debug/build/occur/0ae00f6f72e2ef33/out/fuzz_regressions-0ae00f6f72e2ef33)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/independent_oracle/main.rs (target/debug/build/occur/c5afddb24d08a5f9/out/independent_oracle-c5afddb24d08a5f9)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/interop.rs (target/debug/build/occur/817e932abde79960/out/interop-817e932abde79960)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/jscal.rs (target/debug/build/occur/860709b5c205adcf/out/jscal-860709b5c205adcf)
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/overrides.rs (target/debug/build/occur/f9d9cb0be8ff614d/out/overrides-f9d9cb0be8ff614d)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/properties.rs (target/debug/build/occur/204e7a35bfa074d1/out/properties-204e7a35bfa074d1)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/range_end.rs (target/debug/build/occur/8975e3a66d477001/out/range_end-8975e3a66d477001)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/regressions.rs (target/debug/build/occur/9f1f68187bf06670/out/regressions-9f1f68187bf06670)
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/repo_policy.rs (target/debug/build/occur/73c2c808e0c60979/out/repo_policy-73c2c808e0c60979)
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc7529_gregorian.rs (target/debug/build/occur/fc149451cbb23675/out/rfc7529_gregorian-fc149451cbb23675)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc_examples.rs (target/debug/build/occur/ac25a9f1c75870f8/out/rfc_examples-ac25a9f1c75870f8)
test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/set_semantics.rs (target/debug/build/occur/b1187ba54e68a770/out/set_semantics-b1187ba54e68a770)
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/slow_rules.rs (target/debug/build/occur/eefa64c2d0f0583f/out/slow_rules-eefa64c2d0f0583f)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/strict_parsing.rs (target/debug/build/occur/046ccf47f34eca26/out/strict_parsing-046ccf47f34eca26)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/termination.rs (target/debug/build/occur/85e22d413ccee78c/out/termination-85e22d413ccee78c)
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/vtimezone.rs (target/debug/build/occur/23b0d7ad197d8550/out/vtimezone-23b0d7ad197d8550)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/week_policy.rs (target/debug/build/occur/791c61a6d983e23d/out/week_policy-791c61a6d983e23d)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs (target/debug/build/occur-bench/3e709e7c7d46ad5a/out/occur_bench-3e709e7c7d46ad5a)
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/ab.rs (target/debug/build/occur-bench/ba3af33e49cf821b/out/ab-ba3af33e49cf821b)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/main.rs (target/debug/build/occur-bench/81089da28e97e0ee/out/compare-81089da28e97e0ee)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs (target/debug/build/occur-bindings-core/2466da00e830d65d/out/occur_bindings_core-2466da00e830d65d)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/main.rs (target/debug/build/occur-cli/5ca9ed4fd338e63b/out/occur-5ca9ed4fd338e63b)
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/exit_codes.rs (target/debug/build/occur-cli/d310ab9ff4b584e8/out/exit_codes-d310ab9ff4b584e8)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs (target/debug/build/occur-ffi/cc59a81e6f97657c/out/occur_ffi-cc59a81e6f97657c)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/abi.rs (target/debug/build/occur-ffi/a857d0515323ad38/out/abi-a857d0515323ad38)
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs (target/debug/build/occur-icu/569ea3564f129395/out/occur_icu-569ea3564f129395)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/adoption.rs (target/debug/build/occur-icu/6cdeab85eb1f7e8b/out/adoption-6cdeab85eb1f7e8b)
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/conformance_v1.rs (target/debug/build/occur-icu/d86c8c08a1b072b3/out/conformance_v1-d86c8c08a1b072b3)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/corpus_compat.rs (target/debug/build/occur-icu/166faebf5f388c3c/out/corpus_compat-166faebf5f388c3c)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/corpus_shipmonk.rs (target/debug/build/occur-icu/65d2358e9bc3f647/out/corpus_shipmonk-65d2358e9bc3f647)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/fuzz_range_end.rs (target/debug/build/occur-icu/35cf523380aa7c15/out/fuzz_range_end-35cf523380aa7c15)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/limits_differential.rs (target/debug/build/occur-icu/281693c1c39cd75a/out/limits_differential-281693c1c39cd75a)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/oracle_differential.rs (target/debug/build/occur-icu/990a05c33eed585f/out/oracle_differential-990a05c33eed585f)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/properties.rs (target/debug/build/occur-icu/168a0991e69cdf52/out/properties-168a0991e69cdf52)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/range_end.rs (target/debug/build/occur-icu/2f6791926adce358/out/range_end-2f6791926adce358)
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc7529.rs (target/debug/build/occur-icu/88f8dbfeadf91905/out/rfc7529-88f8dbfeadf91905)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc7529_examples.rs (target/debug/build/occur-icu/5d8f91c26be95400/out/rfc7529_examples-5d8f91c26be95400)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs (target/debug/build/occur-py/c995cc7ae2452475/out/_occur-c995cc7ae2452475)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs (target/debug/build/occur-wasm/7f727b81e4658fdf/out/occur_wasm-7f727b81e4658fdf)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_bench
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_bindings_core
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_ffi
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_icu
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_wasm
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
```

## fmt

```text
```

## clippy

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in <time>
```

## no_std_host

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in <time>
```

## no_std_icu_host

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in <time>
```

## no_std_thumbv7em

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in <time>
```

## no_std_icu_thumbv7em

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in <time>
```

## license

```text
license check passed: LICENSE sha256 cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30
```

## spdx

```text
SPDX and copyright check passed
```

## licenses

```text
```

## licenses_unit

```text
...........
----------------------------------------------------------------------
Ran 11 tests in <time>

OK
```

## gen_tests

```text
```

## rfc7529_fixtures

```text
5 examples, up to date
```

## range_repros

```text
  stderr: occur: the set has no instance 9223372036854775808: its COUNT allows at most 4294967295
$ occur '--nth' '1000000' 'DTSTART;TZID=America/New_York:20260101T090000' 'RRULE:FREQ=SECONDLY'
  exit 0, 1 instances, <time>
  first 2026-01-12T22:46:40-05:00[America/New_York]
  last  2026-01-12T22:46:40-05:00[America/New_York]
$ occur '--nth' '100000000' 'DTSTART;TZID=America/New_York:20260101T090000' 'RRULE:FREQ=SECONDLY'
  exit 3, 0 instances, <time>
  stderr: occur: step budget of 2000000 periods spent before the answer was found (raise Options::step_budget)
$ occur '--limit' '0' 'DTSTART:20260101T090000' 'RRULE:RSCALE=HEBREW;FREQ=MINUTELY;INTERVAL=7;BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR'
  exit 0, 1 instances, <time>
  first 2026-01-01T09:00:00
  last  2026-01-01T09:00:00
```

## c_smoke

```text
2026-01-14T09:00:00+01:00[Europe/Berlin]
C ABI tests: 187 checks, 0 failed
C ABI tests: 187 checks, 0 failed
20260130T170000 (UTC+01:00)
20260227T170000 (UTC+01:00)
20260327T170000 (UTC+01:00)
20260424T170000 (UTC+02:00)
first on or after 2026-03-01: 2026-03-27
C ABI tests: 187 checks, 0 failed
c_smoke: valgrind skipped (not installed)
    Finished `release` profile [optimized] target(s) in <time>
C tests passed; ran: header static shared libical_example c_cli asan_ubsan pkg_config cmake; skipped: valgrind
```

## c_conformance

```text
B pycalendar                 15         11         14         14         14         14         11         11
B rust-rrule                 44         43         44         44         44         44         43         43
B sabre                      93         87         76         75         75         75         88         89
C dateutil/invalid            9          9          8          8          8          8          9          8
C ical.net/invalid            1          1          1          1          1          1          1          1
C lib-recur/invalid          32         32         29         32         32         32         32         32
C occur                      15         15         10         10         10         10         15         15
C php-rrule/invalid          66         66         62         62         62         62         66         65
A TOTAL                      62         62         59         60         60         60         61         61
B TOTAL                    1492        256        402        397        397        397       1262       1265
C TOTAL                     123        123        110        113        113        113        123        121
ALL                        1677        441        571        570        570        570       1446       1447
```

## py_test

```text
crates/occur-py/tests/test_occur.py::test_overrides_and_instances PASSED [ 82%]
crates/occur-py/tests/test_occur.py::test_rdate_exdate_and_ics PASSED    [ 85%]
crates/occur-py/tests/test_occur.py::test_text_and_codecs PASSED         [ 88%]
crates/occur-py/tests/test_occur.py::test_rscale PASSED                  [ 91%]
crates/occur-py/tests/test_occur.py::test_threads_share_a_set PASSED     [ 94%]
crates/occur-py/tests/test_readme.py::test_readme_python_quickstart_runs PASSED [ 97%]
crates/occur-py/tests/test_readme.py::test_package_readme_examples_run PASSED [100%]

======================== 34 passed, 1 skipped in <time> ========================
Success: no issues found in 4 source files
Success: no issues found in 1 source file
py_test: pyright not installed; stubs not checked with it
```

## wasm_test

```text
C ical.net/invalid            1          1          1          1          1          1          1          1
C lib-recur/invalid          32         32         29         32         32         32         32         32
C occur                      15         15         10         10         10         10         15         15
C php-rrule/invalid          66         66         62         62         62         62         66         65
A TOTAL                      62         62         59         60         60         60         61         61
B TOTAL                    1492        256        402        397        397        397       1262       1265
C TOTAL                     123        123        110        113        113        113        123        121
ALL                        1677        441        571        570        570        570       1446       1447
wasm_test: rrule (rrule.js) not on NODE_PATH; seeded rrule.js comparison not run
wasm_test: node:test totals (repeated from above):
# pass 36
# fail 0
```

## leak_scan

```text
leak scan: 540 files, 0 findings
```

## leak_unit

```text
........
----------------------------------------------------------------------
Ran 8 tests in <time>

OK
```

## readme

```text
README.md, docs/common-tasks.md, docs/guide.md, docs/testing.md, docs/recipes/c-libical.md and docs/ics-recipe.md generated blocks are up to date
```

## conformance_v1_sources

```text
conformance/v1: 13 generated files and every sha256 up to date
```

## conformance_v1

```text
conformance/v1: 1677 cases; implementation: python3 conformance/v1/adapters/occur_cli.py --bin target/debug/occur
tier source               cases     strict    libical   dateutil rust-rrule   rrule-js   shipmonk    rfc8984
A occur                      15         15         12         13         13         13         14         14
A rfc5545-examples           42         42         42         42         42         42         42         42
A rfc7529-examples            5          5          5          5          5          5          5          5
B dateutil                  245         54        185        189        189        189         54         56
B dateutil/invalid            6          0          0          0          0          0          0          0
B ical.net                   83         60         77         70         70         70         64         64
B jscalendar-reference     1000          0          0          0          0          0       1000       1000
B libical-known-bugs          6          1          6          5          5          5          2          2
B pycalendar                 15         11         14         14         14         14         11         11
B rust-rrule                 44         43         44         44         44         44         43         43
B sabre                      93         87         76         75         75         75         88         89
C dateutil/invalid            9          9          8          8          8          8          9          8
C ical.net/invalid            1          1          1          1          1          1          1          1
C lib-recur/invalid          32         32         29         32         32         32         32         32
C occur                      15         15         10         10         10         10         15         15
C php-rrule/invalid          66         66         62         62         62         62         66         65
A TOTAL                      62         62         59         60         60         60         61         61
B TOTAL                    1492        256        402        397        397        397       1262       1265
C TOTAL                     123        123        110        113        113        113        123        121
ALL                        1677        441        571        570        570        570       1446       1447
```

## shellcheck

```text
```

## book

```text
wrote 63 ADRs, docs/DESIGN.md and docs/book/src
 INFO Book building has started
 INFO Running the html backend
 INFO HTML book written to `./docs/book/book`
```

## links

```text
4124 Total (in <time>)  1278 Unique  3336 OK  0 Errors  788 Excluded

```

## msrv-run

Recorded in `docs/verification/msrv-run.txt`:

```text
MSRV checks (Rust 1.88)
== core, default features: cargo +1.88 build -p occur
   rustc 1.88.0 (6b00bc388 2025-06-23)
   exit code 0
== core, no_std + alloc: cargo +1.88 build -p occur --no-default-features --features alloc
   rustc 1.88.0 (6b00bc388 2025-06-23)
   exit code 0
== occur-icu, no_std + alloc: cargo +1.88 build -p occur-icu --no-default-features
   rustc 1.88.0 (6b00bc388 2025-06-23)
   exit code 0
== workspace tests: cargo +1.88 test --workspace --all-features
   rustc 1.88.0 (6b00bc388 2025-06-23)
     Running unittests src/lib.rs
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/access.rs
test result: ok. 11 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/alloc_free.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/analysis_budget.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/api_end_state.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/candidate_budget.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/closed_forms_corpus.rs
test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/codecs.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/collection_limit.rs
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/compat.rs
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/dst.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/edge_cases.rs
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/fuzz_regressions.rs
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/independent_oracle/main.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/interop.rs
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/jscal.rs
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/overrides.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/properties.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/range_end.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/regressions.rs
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/repo_policy.rs
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc7529_gregorian.rs
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc_examples.rs
test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/set_semantics.rs
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/slow_rules.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/strict_parsing.rs
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/termination.rs
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/vtimezone.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/week_policy.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/ab.rs
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/main.rs
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/main.rs
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/exit_codes.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/abi.rs
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/adoption.rs
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/conformance_v1.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/corpus_compat.rs
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/corpus_shipmonk.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/fuzz_range_end.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/limits_differential.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/oracle_differential.rs
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/properties.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/range_end.rs
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc7529.rs
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running tests/rfc7529_examples.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
     Running unittests src/lib.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_bench
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_bindings_core
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_ffi
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_icu
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   Doc-tests occur_wasm
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in <time>
   exit code 0
```

## kani-run

Recorded in `docs/verification/kani-run.txt`:

```text
Per-harness Kani run (scripts/kani_run.sh).
Each harness ran alone: cargo kani -p occur --harness kernels::proofs::<name> --exact (plus -Z stubbing for stubbed harnesses)
No *_weakened harnesses remain; all 9 non-multiplier properties and the full-domain indexing/cycle/inverse/addition parts of weekly and daily_byday are verified.
Not in this run (CBMC SAT multiplier miter scaling on native u64 * u64): the full-domain multiplier checks ((a + 1) * b == a * b + b and (a * b) mod 7) in weekly_closed_form_is_exact and daily_byday_closed_form_is_exact.
Checking harness kernels::proofs::valid_dates_have_days_in_range...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::month_index_round_trips...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::skip_day_lands_in_month_or_neighbour...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::time_of_day_cycle_is_bounded...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::empty_limit_spans_whole_cycles...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part01...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part02...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part03...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part04...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part05...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part06...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part07...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part08...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part09...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part10...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part11...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part12...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_day_round_trip_and_cycle_part13...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::time_of_day_cycle_is_minimal...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::arithmetic_set_pos_is_exact_set_pos_index_part...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_seconds_round_trip_non_negative...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::civil_seconds_round_trip_negative...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_01_08...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_09_16...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_17_20...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_21_24...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_25_28...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_29_32...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_33_36...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_37_40...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_41_44...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_45_48...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_49_52...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_53_55...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_56_58...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_59_61...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_le_61_dispatch...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::arithmetic_set_pos_product_split_exact...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::arithmetic_set_pos_radix_step_mono...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::div_rem_1_to_7_is_exact...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::weekly_empty_mask_is_none...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::weekly_closed_form_step_full...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::weekly_closed_form_inverse_full...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::daily_byday_empty_cycle_is_none...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::daily_byday_cycle_full...
VERIFICATION:- SUCCESSFUL
Checking harness kernels::proofs::daily_byday_hits_through_full...
VERIFICATION:- SUCCESSFUL
Summary: 46 of 46 harnesses verified, 0 failures, 0 not finished within 900 s
```

## fuzz-run

Recorded in `docs/verification/fuzz-run.txt`:

```text
cargo-fuzz smoke (mode runs, seed 20240317); fresh runs per target are fixed in scripts/fuzz_run.sh (FUZZ_MODE=time gives the time-boxed nightly run).

== parse (seeds skipped (no committed seeds), fresh exit 0)
Done 1000000 runs in <time>
== expand (seeds exit 0, fresh exit 0)
Done 800002 runs in <time>
== codec (seeds skipped (no committed seeds), fresh exit 0)
Done 1000000 runs in <time>
== slow (seeds skipped (no committed seeds), fresh exit 0)
Done 1000000 runs in <time>
== range_end (seeds exit 0, fresh exit 0)
Done 3027 runs in <time>
== limits (seeds exit 0, fresh exit 0)
Done 63 runs in <time>
== cursor_parity (seeds exit 0, fresh exit 0)
Done 100005 runs in <time>
== compat (seeds exit 0, fresh exit 0)
Done 50007 runs in <time>
== cartesian_dos (seeds exit 0, fresh exit 0)
Done 100007 runs in <time>
```

## libical-diff

Recorded in `docs/verification/libical-diff.txt`:

```text
libical differential, seed 7, 600 random floating rules, first 12 instances each
Every non-agreeing case is classified by ADR in docs/verification/libical-diff.txt.
{"cases": 600, "agree": 147, "first_only": 358, "differ": 26, "occur_error": 19, "libical_error": 50}
  differ -> ADR-0023 (rule shape): 1
  differ -> ADR-0024 (checked): 23
  differ -> ADR-0027 (rule shape): 2
  first_only -> ADR-0009 (checked): 358
  libical_error -> ADR-0042 (libical exit code and message): 50
  occur_error -> ADR-0029 (error message): 19
```

## calendar-crosscheck

Recorded in `docs/verification/calendar-crosscheck.txt`:

```text
tools/calendar_crosscheck.py, exit 0
sxtwl 2.0.7
convertdate 2.5.1
pyluach 2.3.0

Chinese New Year (sxtwl): 200 of 200 years agree in 1901..2100
Chinese New Year (sxtwl, 2101..2200): 100 of 100 years agree in 2101..2200
Chinese leap months 1900..2100 (sxtwl): 74 identical, Occur 74, reference 74
Chinese leap months 2101..2200 (sxtwl): 37 identical, Occur 37, reference 37
Chinese New Year 2100..9999 (sxtwl): 7900 years, exact=True
1 Tishrei (convertdate): 4300 of 4300 years agree in 1900..6199
1 Adar or Adar I (convertdate): 4300 of 4300 years agree in 1900..6199
1 Tishrei (pyluach): 4300 of 4300 years agree in 1900..6199
1 Adar or Adar I (pyluach): 4300 of 4300 years agree in 1900..6199
```
