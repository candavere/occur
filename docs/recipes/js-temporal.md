<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# JavaScript: with Temporal

The C, Python and WebAssembly bindings in this repository are experimental,
unpublished, and not supported yet. The JavaScript package
(`crates/occur-wasm`, package name `occur-rrule`, `"private": true`; see
[crates/occur-wasm/README.md](../../crates/occur-wasm/README.md)) takes
Temporal values as the start and as query bounds, and returns instances
that convert to Temporal. It does not need a global `Temporal`: pass the
namespace you use to `toTemporal`. These examples use
[temporal-polyfill](https://github.com/fullcalendar/temporal-polyfill),
since Node 22 has no built-in Temporal. Every block runs in the package's
tests (`crates/occur-wasm/tests/docs.test.mjs`) and is skipped when the
polyfill is not installed.

In the browser and in workers, call `await init()` once before the first
call; in Node the module loads when the package is imported.

## A zoned start

A `Temporal.ZonedDateTime` start keeps its IANA zone, so the rule follows
the wall clock through DST changes:

```js
import assert from "node:assert/strict";
import { Temporal } from "temporal-polyfill";
import { parse } from "occur-rrule";

const start = Temporal.ZonedDateTime.from("2026-10-23T09:00:00[Europe/London]");
const weeks = [...parse("FREQ=WEEKLY;COUNT=3", start)].map((o) => o.toTemporal(Temporal));
assert.equal(weeks[0].offset, "+01:00");
assert.equal(weeks[1].toString(), "2026-10-30T09:00:00+00:00[Europe/London]");
assert.equal(weeks[1].hour, 9);
```

## An all-day rule

A `Temporal.PlainDate` start is a `VALUE=DATE` start; instances come back
as `PlainDate`:

```js
import assert from "node:assert/strict";
import { Temporal } from "temporal-polyfill";
import { parse } from "occur-rrule";

const birthdays = [...parse("FREQ=YEARLY;COUNT=3", Temporal.PlainDate.from("2026-02-19"))];
const dates = birthdays.map((o) => o.toTemporal(Temporal));
assert.ok(dates[2].equals(Temporal.PlainDate.from("2028-02-19")));
```

## A window with Temporal bounds

`between`, `after` and `before` take Temporal values as bounds; `between`
is strictly between (inclusive with `inc`):

```js
import assert from "node:assert/strict";
import { Temporal } from "temporal-polyfill";
import { RecurrenceSet } from "occur-rrule";

const set = new RecurrenceSet("DTSTART;TZID=America/New_York:20260105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR");
const lo = Temporal.ZonedDateTime.from("2026-03-01T00:00:00[America/New_York]");
const hi = Temporal.ZonedDateTime.from("2026-03-08T00:00:00[America/New_York]");
const week = set.between(lo, hi);
assert.deepEqual(week.map((o) => o.iso.slice(0, 10)), ["2026-03-02", "2026-03-04", "2026-03-06"]);
assert.equal(set.after(hi).toTemporal(Temporal).toString(), "2026-03-09T09:00:00-04:00[America/New_York]");
```

Each `Occurrence` also has `iso` (RFC 3339, with `[Zone]` for zoned
values), `epochMs`, `offsetSeconds`, `zone`, the civil fields and
`toDate()`, for code that does not use Temporal.
