<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# From rrule.js or rrule-temporal

For code that uses [rrule.js](https://github.com/jkbrzt/rrule) or
[rrule-temporal](https://github.com/ggaabe/rrule-temporal). The
JavaScript package (`crates/occur-wasm`) is **experimental and
unpublished**: nothing is on npm, and its name is not decided (the one
`"name"` setting in `package.json`, `@occur/rrule` for now, with
`occur-rrule` as the fallback; see
[crates/occur-wasm/README.md](../../crates/occur-wasm/README.md)). Every
JavaScript block on this page runs in the package's tests
(`crates/occur-wasm/tests/docs.test.mjs`), each block as its own module,
with this checkout's Node entry in place of the package name.

## rrule.js: change the import

`RRule`, `RRuleSet`, `rrulestr`, `Frequency`, `Weekday` and `datetime`
are shaped like rrule.js 2.8.1's and read rules with the `rrule-js`
compatibility preset. They return `Date` values as rrule.js does.

```js
import assert from "node:assert/strict";
import { RRule, datetime } from "@occur/rrule"; // was: from "rrule"

const rule = new RRule({
  freq: RRule.WEEKLY,
  byweekday: [RRule.MO, RRule.WE],
  dtstart: datetime(2026, 1, 5, 9, 0),
  count: 4,
});
assert.deepEqual(
  rule.all().map((d) => d.toISOString()),
  ["2026-01-05T09:00:00.000Z", "2026-01-07T09:00:00.000Z", "2026-01-12T09:00:00.000Z", "2026-01-14T09:00:00.000Z"],
);
assert.equal(rule.between(datetime(2026, 1, 6), datetime(2026, 1, 13)).length, 2);
```

`rrulestr` reads DTSTART, RRULE, RDATE and EXDATE text. For a TZID start
the `Date` values are the instants:

```js
import assert from "node:assert/strict";
import { rrulestr } from "@occur/rrule";

const set = rrulestr("DTSTART;TZID=Europe/Berlin:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3");
assert.equal(set.all()[0].toISOString(), "2026-01-05T08:00:00.000Z");
```

## Where rrule.js answers differ

Measured by the seeded comparison in
[tools/diff](https://github.com/candavere/occur/blob/main/tools/diff/README.md)
and listed in [Incompatibilities](../incompatibilities.md#rrulejs-drop-in):

- `dtstart` is required (rrule.js uses the current time).
- `all()` without an iterator stops at the collection limit and throws an
  `OccurError` of kind `limit-exceeded` instead of running until memory
  runs out; `between` has the same limit.
- With a TZID start, rrule.js compares a UTC UNTIL with the wall clock and
  converts some times on the day of a DST change with the other side's
  offset; Occur uses the instant and its gap policy.
- `byeaster`, `RRule.parseString` and `RRule.optionsToString` are not
  provided; rules RFC 5545 forbids throw an `OccurError` of kind `rule`.
- `toText()` is Occur's English text (English only), not rrule.js's.

## The native API, with Temporal

The native API takes a DTSTART string, an RFC 9557 string, a `Date` or a
Temporal value, and gives each instance as an `Occurrence` that converts
to Temporal with `toTemporal(Temporal)`. Node 22 has no global
`Temporal`, so this example passes the
[temporal-polyfill](https://github.com/fullcalendar/temporal-polyfill)
namespace (it is skipped when the polyfill is not installed):

```js
import assert from "node:assert/strict";
import { Temporal } from "temporal-polyfill";
import { parse } from "@occur/rrule";

const start = Temporal.ZonedDateTime.from("2026-03-07T02:30:00[America/New_York]");
const days = [...parse("FREQ=DAILY;COUNT=3", start)].map((o) => o.toTemporal(Temporal));
// 02:30 does not exist on 8 March in New York; Occur moves it to 03:30.
assert.equal(days[1].toString(), "2026-03-08T03:30:00-04:00[America/New_York]");
```

## rrule-temporal

rrule-temporal also works in Temporal values. Occur's native API above is
the closest match: give the start as a `Temporal.ZonedDateTime` and read
instances with `toTemporal`. Two answers differ in the seeded comparison
(rrule-temporal 2.3.0, compared under `strict`; no preset emulates it):
rrule-temporal drops a DTSTART the rule does not match, which Occur does
under the `dateutil` preset (`{ compat: "dateutil" }`), and it drops an
instance whose wall clock is in a DST gap, where Occur's default moves it
forward (`{ gap: "skip" }` drops it).

## Errors

An `OccurError` has a `kind`, a one-line `message` and `details` with the
property, the rule part and the RFC section:

```js
import assert from "node:assert/strict";
import { parse, OccurError } from "@occur/rrule";

try {
  parse("FREQ=DAILY;;COUNT=2", "20260105T090000");
  assert.fail("the empty rule part should be an error");
} catch (e) {
  assert.ok(e instanceof OccurError);
  assert.equal(e.kind, "rule");
  assert.equal(e.details.position, 2);
}
```
