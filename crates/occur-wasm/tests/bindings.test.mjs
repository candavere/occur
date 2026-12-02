// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// node:test suite for the wasm-bindgen module (ADR-0041); run by
// scripts/wasm_test.sh with OCCUR_WASM pointing at the nodejs glue.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const occur = createRequire(import.meta.url)(process.env.OCCUR_WASM);
const NY_DAILY = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5";

test("list shifts the DST gap instance (ADR-0005)", () => {
  const s = new occur.RecurrenceSet(NY_DAILY);
  assert.deepEqual(s.list(10), [
    "2025-03-07T02:30:00-05:00[America/New_York]",
    "2025-03-08T02:30:00-05:00[America/New_York]",
    "2025-03-09T03:30:00-04:00[America/New_York]",
    "2025-03-10T02:30:00-04:00[America/New_York]",
    "2025-03-11T02:30:00-04:00[America/New_York]",
  ]);
});

test("skip gap policy drops the gap instance, uncounted (ADR-0008)", () => {
  const s = new occur.RecurrenceSet(NY_DAILY, "skip");
  assert.deepEqual(s.list(10).map((t) => t.slice(0, 10)),
    ["2025-03-07", "2025-03-08", "2025-03-10", "2025-03-11", "2025-03-12"]);
});

test("unknown gap policy throws", () => {
  assert.throws(() => new occur.RecurrenceSet(NY_DAILY, "fold"), /gap policy/);
});

test("keys are Unix seconds for zoned sets", () => {
  const s = new occur.RecurrenceSet(NY_DAILY);
  assert.equal(s.keys(1)[0], 1741332600);
  assert.equal(s.keys(10).length, 5);
});

test("nth matches iteration and returns undefined past the end", () => {
  const s = new occur.RecurrenceSet(NY_DAILY);
  const v = s.list(10);
  v.forEach((t, i) => assert.equal(s.nth(i), t));
  assert.equal(s.nth(5), undefined);
});

test("between is half-open", () => {
  const s = new occur.RecurrenceSet(NY_DAILY);
  const k = s.keys(10);
  const v = s.list(10);
  assert.deepEqual(s.between(k[1], k[4]), v.slice(1, 4));
  assert.deepEqual(s.between(k[1], k[1]), []);
});

test("contains matches exact keys only", () => {
  const s = new occur.RecurrenceSet(NY_DAILY);
  const k = s.keys(10);
  assert.equal(s.contains(k[2]), true);
  assert.equal(s.contains(k[2] + 1), false);
});

test("RDATE and EXDATE", () => {
  const s = new occur.RecurrenceSet(
    "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=3\nRDATE:20250110T090000\nEXDATE:20250102T090000");
  assert.deepEqual(s.list(10), ["2025-01-01T09:00:00", "2025-01-03T09:00:00", "2025-01-10T09:00:00"]);
});

test("RSCALE=CHINESE through ICU4X", () => {
  const c = new occur.RecurrenceSet("DTSTART;VALUE=DATE:20130210\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;COUNT=2");
  assert.deepEqual(c.list(5), ["2013-02-10", "2014-01-31"]);
});

test("provably empty SECONDLY rule returns DTSTART only (review item 1)", () => {
  const s = new occur.RecurrenceSet(
    "DTSTART;TZID=Asia/Kolkata:20140717T051512\nRRULE:FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15");
  assert.deepEqual(s.list(5), ["2014-07-17T05:15:12+05:30[Asia/Kolkata]"]);
});

test("invalid input throws with a message", () => {
  assert.throws(() => new occur.RecurrenceSet("RRULE:FREQ=DAILY"), /DTSTART/);
  assert.throws(() => new occur.RecurrenceSet("DTSTART:20250101T000000\nRRULE:FREQ=DAILY;BYMONTHDAY=32"), /BYMONTHDAY/);
});

test("jCal and xCal codecs", () => {
  assert.equal(occur.toJcal("FREQ=YEARLY;BYMONTH=10"), '{"freq":"YEARLY","bymonth":10}');
  assert.equal(occur.fromJcal('{"freq":"YEARLY","bymonth":10}'), "FREQ=YEARLY;BYMONTH=10");
  assert.equal(occur.fromXcal(occur.toXcal("FREQ=WEEKLY;BYDAY=MO,FR")), "FREQ=WEEKLY;BYDAY=MO,FR");
  assert.throws(() => occur.fromJcal("not json"));
});

test("end reason: count, range end, and undefined when cut (ADR-0052)", () => {
  const s = new occur.RecurrenceSet(NY_DAILY);
  assert.equal(s.endReason(10), "count");
  assert.equal(s.endReason(2), undefined);
  assert.equal(s.nthEndReason(9), "count");
  assert.equal(s.nthEndReason(0), undefined);
  const r = new occur.RecurrenceSet("DTSTART:99991230T000000\nRRULE:FREQ=DAILY");
  assert.equal(r.list(10).length, 2);
  assert.equal(r.endReason(10), "range-end");
  assert.equal(r.nthEndReason(2), "range-end");
});

test("tzdb version is reported (ADR-0053)", () => {
  assert.match(occur.tzdbVersion(), /^\d{4}[a-z]$/);
});

test("huge nth indexes throw or report the range end, never wrap (F2)", () => {
  const s = new occur.RecurrenceSet("DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE");
  for (const n of [2 ** 63, 2 ** 64, 5567833553318]) {
    assert.throws(() => s.nth(n), /largest index/);
    assert.throws(() => s.nthEndReason(n), /largest index/);
  }
  assert.throws(() => s.nth(-1), /non-negative integer/);
  assert.throws(() => s.nth(1.5), /non-negative integer/);
  // The largest addressable index is past 9999 for a weekly rule.
  assert.equal(s.nth(4294967295), undefined);
  assert.equal(s.nthEndReason(4294967295), "range-end");
});
