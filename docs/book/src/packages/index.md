<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Packages

The Rust crate `occur` is the library; everything else is built on it.
Only the Rust crates are meant to be the supported surface. The Python,
JavaScript and C packages are **experimental, unpublished, and not
supported yet**: nothing is on PyPI or npm, and their names are not
decided.

| Package | Directory | What it is |
|---|---|---|
| `occur` | [repository root](../index.md) | the Rust library: `occur::parse(rule, dtstart)` |
| `occur-cli` | [crates/occur-cli](cli.md) | the `occur` command line: `occur next RULE --start DTSTART` |
| `occur-icu` | [crates/occur-icu](icu.md) | RFC 7529 `RSCALE` calendars through ICU4X |
| Python `occur` | [crates/occur-py](python.md) | PyO3 bindings and a python-dateutil drop-in |
| JavaScript | [crates/occur-wasm](javascript.md) | WebAssembly bindings and an rrule.js-style drop-in |
| C ABI | [crates/occur-ffi](c.md) | a C library and header (ABI version 4) |

Every binding calls the same internal Rust layer
(`occur-bindings-core`), so options, errors and limits mean the same in
each. Which name maps to which Rust item, per language, is
[API layers](../reference/api-layers.md).
