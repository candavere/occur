<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Occur for JavaScript (WebAssembly)

**Experimental, unpublished, and not supported yet.** Nothing is published
to npm. The package name is one setting, `"name"` in `package.json`; it is
`@occur/rrule` for now and is not decided (see "Package name" below).

```js
import { parse } from "@occur/rrule";

for (const t of parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000")) {
  console.log(String(t)); // first 2026-01-05T09:00:00+01:00[Europe/Berlin]
}
```

The start is required: Occur never assumes "now". In the browser and in
workers, call `await init()` once before anything else; in Node the module
is loaded when the package is imported.

## What it has

- `parse(rule, dtstart, options?)`: the Layer 1 call. `dtstart` is a
  DTSTART value string (`"20260105T090000"`, `"20260105T090000Z"`,
  `"TZID=Europe/Berlin:20260105T090000"`, `"VALUE=DATE:20260105"`), an RFC
  9557 string (`"2026-01-05T09:00:00+01:00[Europe/Berlin]"`, `"2026-01-05"`),
  a `Date` (read as UTC) or a Temporal `ZonedDateTime`, `PlainDateTime`,
  `PlainDate` or `Instant`.
- Advanced options are one object: `{ compat, gap, stepBudget, limit,
  ignoreUnknown }`.
- `RecurrenceSet` (content lines: DTSTART, RRULE, RDATE, EXDATE,
  VTIMEZONE): `[Symbol.iterator]`, `iterRev()`, `instances()`
  (RECURRENCE-IDs), `after` / `before` / `between` with `inc`,
  `contains`, `nth` and `nthOrEnd` (a number or a bigint up to 2^53 - 1),
  `endReason`, `withOverride` and `overrides`, `toArray`, `toText()`
  (English only), `toICS()`.
- Each instance is an `Occurrence`: `iso` (RFC 3339; zoned values end in
  `[Zone]`), `key`, `epochMs`, `offsetSeconds`, `zone`, the civil fields,
  `toDate()` and `toTemporal(Temporal?)`.
- `between` and `toArray` stop at the collection limit
  (`defaultCollectionLimit()` unless the `limit` option says otherwise) and
  throw an `OccurError` of kind `limit-exceeded` instead of returning a
  short list. Iteration is lazy and not limited.
- Query values that are numbers are keys (Unix seconds for UTC and zoned
  sets, civil seconds otherwise). `NaN`, the infinities, fractions and
  integers past 2^53 - 1 throw instead of being rounded or wrapped.
- Errors are `OccurError`: `kind`, a one-line `message`, and `details`
  (`message`, `property`, `position`, `rfc`).
- An rrule.js-style drop-in: `RRule`, `RRuleSet`, `rrulestr`, `Frequency`,
  `Weekday`, `datetime`, under the `rrule-js` compat preset. It returns
  `Date` values as rrule.js does. Its differences from rrule.js are listed
  in [docs/incompatibilities.md](../../docs/incompatibilities.md#rrulejs-drop-in).
- `ruleToText`, `toJcal` / `fromJcal`, `toXcal` / `fromXcal`,
  `tzdbVersion`, `compatPresets`.

Every call goes through `occur-bindings-core`, the Rust layer the Python
package uses too, so options, errors and limits mean the same in both.

## Entries (`package.json` "exports")

| Import | Condition | Loads |
|---|---|---|
| the package | `node` | `js/node.mjs`: the wasm-bindgen `--target nodejs` module, loaded synchronously |
| the package | `browser`, `worker`, `default` | `js/web.mjs`: the `--target web` module; `await init()` first, or `initSync(bytes)` |
| `/sync` | any | `js/node.mjs` |
| `/wasm` | any | `js/web.mjs` |

Types for every entry: `js/index.d.ts` (checked with `tsc --strict`).

Not built yet (end state, section 4): the native Node binaries (`napi-rs`,
`optionalDependencies` per platform), the slim `/gregorian` entry without
the ICU calendar data, and `wasm-opt -Oz`. The `node` condition uses the
WebAssembly module instead of a native binary.

## Package name

npm's unscoped `occur` is taken (version 0.1.3). `@occur/rrule` needs the
npm scope `occur`: a read-only registry check (2026-12-03 UTC) found no package
under either `@occur/rrule` or `occur-rrule`, and the registry answers for
the `occur` scope as for an existing one, not as for an unknown one, so the
scope looks held; who holds it was not checked. The fallback is
`occur-rrule`. Change `"name"` in `package.json`; the README quickstart and
its test read it from there.

## Building and testing

```sh
sh scripts/wasm_test.sh
```

builds the module (`cargo build --release -p occur-wasm --target
wasm32-unknown-unknown`), generates both glues with wasm-bindgen-cli
0.2.130 into `pkg/`, and runs the `node:test` suites, `tsc --strict` on
`tests/typecheck_sample.ts` (when TypeScript is installed),
conformance/v1 through the WebAssembly build, and the seeded comparison
with rrule.js (`tools/diff/run.py --occur-wasm`, when `NODE_PATH` holds
rrule.js 2.8.1; it also checks every answer against the command-line
tool's). `temporal-polyfill` on `NODE_PATH` adds a Temporal round-trip test.

Licensed under Apache-2.0, like the rest of Occur.
