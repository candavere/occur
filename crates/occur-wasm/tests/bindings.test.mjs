// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// node:test suite for the JavaScript API (end state, build step 7), through
// the Node entry js/node.mjs and the wasm-bindgen `--target nodejs` module
// that scripts/wasm_test.sh builds into pkg/node.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import * as occur from "../js/node.mjs";

const { parse, RecurrenceSet, OccurError } = occur;
const NY_DAILY = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5";
const iso = (it) => Array.from(it, String);
const utc = (s) => new Date(s);

function throwsKind(f, kind, re) {
  assert.throws(f, (e) => {
    assert.ok(e instanceof OccurError, `not an OccurError: ${e}`);
    assert.equal(e.kind, kind);
    if (re) assert.match(e.message, re);
    return true;
  });
}

test("Layer 1: parse(rule, dtstart) iterates the instances", () => {
  assert.deepEqual(iso(parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000")), [
    "2026-01-05T09:00:00+01:00[Europe/Berlin]",
    "2026-01-07T09:00:00+01:00[Europe/Berlin]",
    "2026-01-12T09:00:00+01:00[Europe/Berlin]",
    "2026-01-14T09:00:00+01:00[Europe/Berlin]",
  ]);
});

test("dtstart is required (A-PD 1)", () => {
  throwsKind(() => parse("FREQ=DAILY"), "usage", /needs a dtstart/);
  throwsKind(() => parse("FREQ=DAILY", null), "usage", /never assumes/);
});

test("the DST gap instance is shifted by default (ADR-0005)", () => {
  assert.deepEqual(iso(new RecurrenceSet(NY_DAILY)), [
    "2025-03-07T02:30:00-05:00[America/New_York]",
    "2025-03-08T02:30:00-05:00[America/New_York]",
    "2025-03-09T03:30:00-04:00[America/New_York]",
    "2025-03-10T02:30:00-04:00[America/New_York]",
    "2025-03-11T02:30:00-04:00[America/New_York]",
  ]);
});

test("gap: skip drops the gap instance, uncounted (ADR-0008)", () => {
  const s = new RecurrenceSet(NY_DAILY, { gap: "skip" });
  assert.deepEqual(iso(s).map((t) => t.slice(0, 10)), ["2025-03-07", "2025-03-08", "2025-03-10", "2025-03-11", "2025-03-12"]);
});

test("bad options throw usage errors", () => {
  throwsKind(() => new RecurrenceSet(NY_DAILY, { gap: "fold" }), "usage", /gap policy/);
  throwsKind(() => new RecurrenceSet(NY_DAILY, { compat: "nope" }), "usage", /compat preset/);
  throwsKind(() => new RecurrenceSet(NY_DAILY, { colour: "red" }), "usage", /unknown option 'colour'/);
  throwsKind(() => new RecurrenceSet(NY_DAILY, { limit: -1 }), "usage", /limit/);
  throwsKind(() => new RecurrenceSet(NY_DAILY, { stepBudget: 1.5 }), "usage", /stepBudget/);
});

test("errors: one plain line first, the detail in .details (A-PD 5)", () => {
  throwsKind(() => parse("FREQ=DAILY;;COUNT=2", "20260101T000000Z"), "rule");
  try {
    parse("FREQ=DAILY;;COUNT=2", "20260101T000000Z");
  } catch (e) {
    assert.equal(e.name, "OccurError");
    assert.ok(!e.message.includes("\n"));
    assert.equal(e.details.property, "RRULE");
    assert.equal(e.details.position, 2);
    assert.match(e.details.rfc, /^RFC 5545/);
    assert.ok(e.details.message.length > 0);
  }
  throwsKind(() => parse("FREQ=DAILY", "2026-13-01T00:00:00Z"), "value");
});

test("keys are Unix seconds for zoned sets, civil seconds otherwise", () => {
  const s = new RecurrenceSet(NY_DAILY);
  const first = s.dtstart;
  assert.equal(first.key, 1741332600);
  assert.equal(first.epochMs, 1741332600000);
  assert.equal(first.toDate().getTime(), 1741332600000);
  assert.equal(first.offsetSeconds, -18000);
  assert.equal(first.zone, "America/New_York");
  assert.equal(first.kind, "zoned");
  assert.deepEqual([first.year, first.month, first.day, first.hour, first.minute, first.second], [2025, 3, 7, 2, 30, 0]);
  assert.equal(JSON.stringify({ t: first }), '{"t":"2025-03-07T02:30:00-05:00[America/New_York]"}');
  const f = parse("FREQ=DAILY;COUNT=1", "20260105T090000").dtstart;
  assert.equal(f.kind, "floating");
  assert.equal(f.epochMs, null);
  assert.equal(f.offsetSeconds, null);
  assert.equal(f.toDate().toISOString(), "2026-01-05T09:00:00.000Z");
  const d = parse("FREQ=DAILY;COUNT=1", "2026-01-05").dtstart;
  assert.equal(d.kind, "date");
  assert.equal(String(d), "2026-01-05");
  assert.equal(d.key, 1767571200);
});

test("dtstart forms: iCalendar, RFC 9557, Date", () => {
  const forms = [
    "TZID=Europe/Berlin:20260105T090000",
    "2026-01-05T09:00:00+01:00[Europe/Berlin]",
    "2026-01-05T09:00[Europe/Berlin]",
  ];
  for (const f of forms) assert.equal(String(parse("FREQ=DAILY", f).dtstart), "2026-01-05T09:00:00+01:00[Europe/Berlin]", f);
  assert.equal(String(parse("FREQ=DAILY", new Date("2026-01-05T08:00:00Z")).dtstart), "2026-01-05T08:00:00Z");
  assert.equal(String(parse("FREQ=DAILY", "2026-01-05T08:00:00Z").dtstart), "2026-01-05T08:00:00Z");
  assert.equal(parse("FREQ=DAILY", "2026-01-05T09:00:00").kind, "floating");
  throwsKind(() => parse("FREQ=DAILY", "2026-01-05T09:00:00+02:00[Europe/Berlin]"), "usage", /offset/);
  throwsKind(() => parse("FREQ=DAILY", "2026-01-05T09:00:00+02:00"), "usage", /without a zone/);
  throwsKind(() => parse("FREQ=DAILY", new Date(NaN)), "usage", /invalid Date/);
  throwsKind(() => parse("FREQ=DAILY", new Date(1500)), "usage", /fraction/);
  throwsKind(() => parse("FREQ=DAILY", 42), "usage", /string, a Date or a Temporal/);
});

test("nth, nthOrEnd and endReason (ADR-0052)", () => {
  const s = new RecurrenceSet(NY_DAILY);
  assert.equal(String(s.nth(2)), "2025-03-09T03:30:00-04:00[America/New_York]");
  assert.equal(String(s.nth(2n)), String(s.nth(2)));
  assert.equal(s.nth(5), null);
  assert.deepEqual(s.nthOrEnd(5), { instance: null, end: "count" });
  assert.equal(String(s.nthOrEnd(0).instance), String(s.dtstart));
  assert.equal(s.nthOrEnd(0).end, null);
  assert.equal(s.endReason(), "count");
});

test("nth refuses bad indexes instead of wrapping (ADR-0060)", () => {
  const s = parse("FREQ=DAILY", "20260101T000000Z");
  for (const bad of [-1, 1.5, NaN, Infinity, -Infinity, 2 ** 53, -1n, 2n ** 53n]) {
    throwsKind(() => s.nth(bad), "usage", /nth index/);
  }
  throwsKind(() => s.nth("3"), "usage");
  // 2^32 would wrap to 0 in a wasm32 usize; it is far past the range instead.
  const r = s.nthOrEnd(2 ** 32);
  assert.equal(r.instance, null);
  assert.equal(r.end, "range-end");
  assert.equal(s.nth(Number.MAX_SAFE_INTEGER), null);
  assert.equal(s.nth(9007199254740991n), null);
});

test("between, after, before (python-dateutil and rrule.js semantics)", () => {
  const s = parse("FREQ=DAILY", "20260101T000000Z");
  const day = (d) => utc(`2026-01-0${d}T00:00:00Z`);
  assert.deepEqual(iso(s.between(day(2), day(4))), ["2026-01-03T00:00:00Z"]);
  assert.deepEqual(iso(s.between(day(2), day(4), true)), ["2026-01-02T00:00:00Z", "2026-01-03T00:00:00Z", "2026-01-04T00:00:00Z"]);
  // A fraction of a second: an inclusive bound past an instance does not include it.
  assert.deepEqual(iso(s.between(utc("2026-01-02T00:00:00.500Z"), day(4), true)), ["2026-01-03T00:00:00Z", "2026-01-04T00:00:00Z"]);
  assert.deepEqual(iso(s.between(day(2), utc("2026-01-04T00:00:00.500Z"))), ["2026-01-03T00:00:00Z", "2026-01-04T00:00:00Z"]);
  // Keys as numbers and bigints, RFC 9557 strings.
  const k2 = day(2).getTime() / 1000;
  assert.deepEqual(iso(s.between(k2, k2 + 2 * 86400, true)), iso(s.between(day(2), day(4), true)));
  assert.deepEqual(iso(s.between(BigInt(k2), BigInt(k2 + 2 * 86400))), ["2026-01-03T00:00:00Z"]);
  assert.deepEqual(iso(s.between("2026-01-02T00:00:00Z", "2026-01-04T00:00:00Z")), ["2026-01-03T00:00:00Z"]);
  assert.deepEqual(s.between(day(4), day(2)), []);
  assert.equal(String(s.after(day(2))), "2026-01-03T00:00:00Z");
  assert.equal(String(s.after(day(2), true)), "2026-01-02T00:00:00Z");
  assert.equal(String(s.before(day(2))), "2026-01-01T00:00:00Z");
  assert.equal(String(s.before(day(2), true)), "2026-01-02T00:00:00Z");
  assert.equal(s.before(day(1)), null);
  assert.equal(String(s.before(utc("2026-01-02T00:00:00.500Z"))), "2026-01-02T00:00:00Z");
  assert.equal(s.contains(day(3)), true);
  assert.equal(s.contains(utc("2026-01-03T00:00:00.500Z")), false);
  assert.equal(s.contains(k2), true);
  assert.equal(s.contains(k2 + 1), false);
});

test("between and contains refuse NaN, the infinities and non-integers", () => {
  const s = parse("FREQ=DAILY", "20260101T000000Z");
  for (const bad of [NaN, Infinity, -Infinity, 0.5, 2 ** 53 + 2]) {
    throwsKind(() => s.between(bad, 1767225600 + 864000), "usage", /integer number of seconds/);
    throwsKind(() => s.between(1767225600, bad), "usage", /integer number of seconds/);
    throwsKind(() => s.contains(bad), "usage", /integer number of seconds/);
    throwsKind(() => s.after(bad), "usage", /integer number of seconds/);
  }
  throwsKind(() => s.between(2n ** 60n, 2n ** 61n), "usage");
  throwsKind(() => s.between(new Date(NaN), new Date()), "usage", /invalid Date/);
  throwsKind(() => s.between("20260101T000000", "20260105T000000"), "usage", /floating value/);
});

test("collecting calls stop at the collection limit (DEFAULT_COLLECTION_LIMIT)", () => {
  assert.equal(occur.defaultCollectionLimit(), parse("FREQ=DAILY", "20260101T000000Z").limit);
  assert.ok(occur.defaultCollectionLimit() > 0);
  const s = parse("FREQ=DAILY", "20260101T000000Z", { limit: 3 });
  assert.equal(s.limit, 3);
  throwsKind(() => s.between(utc("2026-01-01T00:00:00Z"), utc("2026-01-10T00:00:00Z"), true), "limit-exceeded", /more than 3 instances/);
  assert.equal(s.between(utc("2026-01-01T00:00:00Z"), utc("2026-01-03T00:00:00Z"), true).length, 3);
  throwsKind(() => s.toArray(), "limit-exceeded");
  throwsKind(() => parse("FREQ=DAILY", "20260101T000000Z").toArray(), "limit-exceeded");
  assert.equal(parse("FREQ=DAILY;COUNT=3", "20260101T000000Z", { limit: 3 }).toArray().length, 3);
  // Iteration is lazy and is not limited.
  let n = 0;
  for (const _ of s) if (++n === 10) break;
  assert.equal(n, 10);
});

test("iterRev needs COUNT or UNTIL", () => {
  const s = parse("FREQ=DAILY;COUNT=3", "20260101T000000Z");
  assert.deepEqual(iso(s.iterRev()), ["2026-01-03T00:00:00Z", "2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z"]);
  throwsKind(() => parse("FREQ=DAILY", "20260101T000000Z").iterRev(), "unbounded");
});

test("overrides and instances (RECURRENCE-ID)", () => {
  const s = parse("FREQ=DAILY;COUNT=3", "20260101T000000Z");
  const moved = s.withOverride("20260102T000000Z", "2026-01-02T10:00:00Z");
  assert.deepEqual(iso(moved), ["2026-01-01T00:00:00Z", "2026-01-02T10:00:00Z", "2026-01-03T00:00:00Z"]);
  const inst = Array.from(moved.instances(), (i) => [String(i.start), String(i.recurrenceId)]);
  assert.deepEqual(inst[1], ["2026-01-02T10:00:00Z", "2026-01-02T00:00:00Z"]);
  assert.equal(moved.overrides.length, 1);
  assert.equal(String(moved.overrides[0].recurrenceId), "2026-01-02T00:00:00Z");
  assert.equal(moved.overrides[0].thisAndFuture, false);
  const cancelled = s.withOverride(new Date("2026-01-02T00:00:00Z"));
  assert.deepEqual(iso(cancelled), ["2026-01-01T00:00:00Z", "2026-01-03T00:00:00Z"]);
  assert.equal(cancelled.overrides[0].start, null);
  // The original set is unchanged.
  assert.equal(iso(s).length, 3);
});

test("compat presets, step budget, text and content lines", () => {
  assert.deepEqual(occur.compatPresets(), ["strict", "libical", "dateutil", "rust-rrule", "rrule-js", "shipmonk", "rfc8984"]);
  const s = parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000", { compat: "rrule-js", stepBudget: 1000000 });
  assert.equal(s.compat, "rrule-js");
  assert.equal(s.stepBudget, 1000000);
  assert.equal(parse("FREQ=DAILY", "20260101T000000Z").compat, "strict");
  assert.equal(parse("FREQ=DAILY", "20260101T000000Z").stepBudget, occur.defaultStepBudget());
  assert.equal(s.toText(), "every week on Monday and Wednesday, 4 times");
  assert.equal(occur.ruleToText("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4"), "every week on Monday and Wednesday, 4 times");
  assert.equal(s.toICS(), "DTSTART;TZID=Europe/Berlin:20260105T090000\nRRULE:FREQ=WEEKLY;COUNT=4;BYDAY=MO,WE");
  // DTSTART is the only instance; the search for a second one spends the budget (ADR-0063).
  const never = parse("FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30", "20260101T000000Z", { stepBudget: 10 });
  throwsKind(() => never.nth(1), "step-budget-exceeded");
  throwsKind(() => never.endReason(), "step-budget-exceeded");
});

test("jCal / xCal round-trip and tzdb version", () => {
  const r = "FREQ=WEEKLY;COUNT=4;BYDAY=MO,WE";
  assert.equal(occur.fromJcal(occur.toJcal(r)), r);
  assert.equal(occur.fromXcal(occur.toXcal(r)), r);
  assert.match(occur.tzdbVersion(), /^\d{4}[a-z]$/);
  throwsKind(() => occur.fromJcal("{"), "value");
});

test("RSCALE calendars come from occur-icu", () => {
  const s = parse("RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;COUNT=2", "VALUE=DATE:20240310");
  assert.equal(s.toArray().length, 2);
});

// A structural stand-in for Temporal values, so input conversion is tested
// without a Temporal implementation.
const fake = (tag, fields) => ({ ...fields, [Symbol.toStringTag]: tag });

test("Temporal-shaped inputs", () => {
  const zdt = fake("Temporal.ZonedDateTime", {
    year: 2026, month: 1, day: 5, hour: 9, minute: 0, second: 0,
    millisecond: 0, microsecond: 0, nanosecond: 0, timeZoneId: "Europe/Berlin", epochMilliseconds: Date.UTC(2026, 0, 5, 8),
  });
  assert.equal(String(parse("FREQ=DAILY", zdt).dtstart), "2026-01-05T09:00:00+01:00[Europe/Berlin]");
  assert.equal(String(parse("FREQ=DAILY", fake("Temporal.PlainDate", { year: 2026, month: 1, day: 5 })).dtstart), "2026-01-05");
  const pdt = fake("Temporal.PlainDateTime", { year: 2026, month: 1, day: 5, hour: 9, minute: 0, second: 0, millisecond: 0, microsecond: 0, nanosecond: 0 });
  assert.equal(parse("FREQ=DAILY", pdt).kind, "floating");
  const s = parse("FREQ=DAILY", zdt);
  assert.equal(String(s.after(zdt)), "2026-01-06T09:00:00+01:00[Europe/Berlin]");
  throwsKind(() => s.after(pdt), "usage", /plain date or time/);
  throwsKind(() => parse("FREQ=DAILY", fake("Temporal.ZonedDateTime", { ...zdt, timeZoneId: "+01:00" })), "usage", /fixed-offset/);
});

test("Temporal round trip with temporal-polyfill, when installed", (t) => {
  let Temporal;
  try {
    ({ Temporal } = createRequire(import.meta.url)("temporal-polyfill"));
  } catch {
    t.skip("temporal-polyfill not installed (NODE_PATH)");
    return;
  }
  const start = Temporal.ZonedDateTime.from("2025-03-07T02:30:00-05:00[America/New_York]");
  const s = parse("FREQ=DAILY;COUNT=5", start);
  const out = Array.from(s, (o) => o.toTemporal(Temporal));
  assert.equal(out[2].toString(), "2025-03-09T03:30:00-04:00[America/New_York]");
  assert.equal(out[2].epochMilliseconds, s.nth(2).epochMs);
  assert.equal(String(s.after(out[1])), String(out[2]));
  assert.equal(parse("FREQ=DAILY;COUNT=1", "2026-01-05").dtstart.toTemporal(Temporal).toString(), "2026-01-05");
  assert.equal(parse("FREQ=DAILY;COUNT=1", "20260105T090000").dtstart.toTemporal(Temporal).toString(), "2026-01-05T09:00:00");
  assert.equal(parse("FREQ=DAILY;COUNT=1", "20260105T090000Z").dtstart.toTemporal(Temporal).toString(), "2026-01-05T09:00:00+00:00[UTC]");
  throwsKind(() => s.dtstart.toTemporal(null), "usage", /no Temporal/);
});

test("index.d.ts declares exactly the names the Node entry exports", () => {
  const dts = readFileSync(new URL("../js/index.d.ts", import.meta.url), "utf8");
  const declared = new Set(Array.from(dts.matchAll(/^export (?:declare )?(?:function|class|enum|const) (\w+)/gm), (m) => m[1]));
  const exported = new Set(Object.keys(occur).filter((k) => !k.startsWith("_")));
  assert.deepEqual([...exported].sort(), [...declared].sort());
});
