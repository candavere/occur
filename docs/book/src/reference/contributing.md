<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Contributing to Occur

Occur is maintained by Deep Mehta ([@candavere](https://github.com/candavere)). Occur is licensed under the
[Apache License, Version 2.0](https://github.com/candavere/occur/blob/main/LICENSE) ([ADR-0022](../adr/0022-license.md)).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you,
as defined in the Apache-2.0 license, shall be licensed under Apache-2.0 as above, without any additional terms or conditions.

## Decisions

The architecture decision records in [docs/adr/](../adr/index.md) are
frozen at ADR-0063. Existing ADRs are kept accurate by editing them in
place. New decisions go in [CHANGELOG.md](changelog.md) with a sentence or two
on why. The ADR text lives in `tools/adr_data.py`; `python3 tools/build_docs.py`
renders `docs/adr/`, `docs/DESIGN.md` and the mdBook sources from it.

## Building and testing

A fresh clone builds with plain Cargo, fetching crates from crates.io:

```sh
cargo build
cargo test --workspace
```

Every crate needs Rust 1.88 or newer. CI runs the tests on 1.88 and on
current stable; there is no pinned toolchain.

`tests/access.rs` runs 16 proptest cases per property by default, with the
oracle cross-check where it is cheap. The full version, with the oracle on
every case, is ignored by default and runs in CI's `access-heavy` job:

```sh
PROPTEST_CASES=128 cargo test --test access -- --include-ignored
```

### Offline builds

`vendor/` is not committed ([ADR-0020](../adr/0020-vendored-dependencies.md)).
`sh scripts/vendor.sh` fills it from `Cargo.lock` and `fuzz/Cargo.lock`;
then:

```sh
cargo --config .cargo/config.vendored.toml test --offline --workspace
```

"Offline" covers crate dependencies only; the tools some checks use
(cargo-fuzz, Kani, wasm-bindgen-cli, mdBook, lychee, pytest, Node.js,
libical) are installed separately. The scripts in `scripts/` use the
vendored config automatically when `vendor/` exists.

## Checks

CI runs these; run them before sending a change:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
python3 scripts/check_spdx.py         # SPDX and copyright headers
python3 scripts/leak_scan.py          # paths, identifiers, credentials, tool names
python3 scripts/gen_readme_examples.py --check   # README output is current
python3 tools/gen_example_tests.py --check       # one test per RFC example
sh scripts/check_links.sh             # relative links and anchors (offline)
sh scripts/c_smoke.sh && sh scripts/py_test.sh && sh scripts/wasm_test.sh
sh scripts/conformance.sh             # all of the above, writes docs/CONFORMANCE.md
```

The gate scripts are POSIX `sh` and use only tools and flags that BSD
(macOS) and GNU agree on. CI runs on Linux, macOS and Windows. `test-cross`
([ADR-0051](../adr/0051-cross-platform-ci.md)) covers `cargo test`, clippy,
the Python unit tests, the byte-identical generator checks and the README CLI
example; `bindings-cross` runs the Python, WASM and C smoke tests (clang on
macOS, MSVC on Windows); `gate-macos` runs the whole gate with macOS's
`/bin/sh`. Kani, fuzzing, the libical differential, the MSRV job, no-std,
access-heavy and the link checks stay on Linux because they need Linux-only
tools or targets.

Generated files are never edited by hand ([ADR-0043](../adr/0043-reports-from-real-runs.md),
[ADR-0050](../adr/0050-readme-generation-and-repo-checks.md)):
`docs/CONFORMANCE.md` (`scripts/conformance.sh`), `docs/BENCHMARKS.md`
(`scripts/bench_report.sh`), `THIRD_PARTY_LICENSES.md`
(`scripts/third_party_licenses.py`), `docs/verification/`
(`scripts/msrv_run.sh`, `scripts/kani_run.sh`, `scripts/fuzz_run.sh`,
`tools/libical-diff/run.sh`), the README's generated blocks
(`scripts/gen_readme_examples.py`) and the banner in `docs/assets/`
(`tools/gen_banner.py`, run by hand; no longer checked in CI).

Optional checks that need extra tools: `scripts/fuzz_run.sh` (nightly and
cargo-fuzz), `scripts/kani_run.sh` (Kani), `tools/libical-diff/run.sh`
(libical), `scripts/build_book.sh` (mdBook) and
`sh scripts/check_links.sh --external` (network).

## Releasing

The owner publishes. `.github/workflows/release.yml` runs on a `v*` tag
push: the gate, then `cargo publish --dry-run` for `occur`, `occur-icu`
and `occur-cli` in that order. The real publish runs only from a manual
`workflow_dispatch` and needs a `CARGO_REGISTRY_TOKEN` repository secret,
which the owner adds.

## Bindings

The C, Python and WebAssembly bindings in this repository are experimental,
unpublished, and not supported yet: keep them compiling and their tests
green, but add no API. The C ABI is tested through its symbols in
`crates/occur-ffi/tests/abi.rs` and from C by `scripts/c_smoke.sh` (the C
suite against the static and the shared library, with sanitizers and
Valgrind when available, pkg-config and CMake, plus `scripts/c_smoke_msvc.ps1`
on Windows MSVC); its header is generated by cbindgen
(`sh scripts/gen_c_header.sh`, `--check` in CI); `scripts/py_test.sh` runs
the pytest suite of the Python module and `scripts/wasm_test.sh` the
`node:test` suites of the JavaScript package, `tsc` on its types and
conformance/v1 through it ([ADR-0041](../adr/0041-bindings.md)).
