// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// node:test suite for the rrule.js-style drop-in (js/rrule.mjs). When the
// rrule package (rrule.js 2.8.1) can be loaded from NODE_PATH, a few cases
// are also compared with it directly; the seeded comparison is
// tools/diff/run.py --occur-wasm (scripts/wasm_test.sh).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { RRule, RRuleSet, rrulestr, datetime, Weekday, Frequency, OccurError } from "../js/node.mjs";

const isoz = (ds) => ds.map((d) => d.toISOString());

function throwsKind(f, kind, re) {
  assert.throws(f, (e) => {
    assert.ok(e instanceof OccurError, `not an OccurError: ${e}`);
    assert.equal(e.kind, kind);
    if (re) assert.match(e.message, re);
    return true;
  });
}

const BERLIN = { freq: RRule.WEEKLY, dtstart: datetime(2026, 1, 5, 9), tzid: "Europe/Berlin", count: 3, byweekday: [RRule.MO, RRule.WE] };

test("RRule from options: content lines, instants, text", () => {
  const r = new RRule(BERLIN);
  assert.equal(r.toString(), "DTSTART;TZID=Europe/Berlin:20260105T090000\nRRULE:FREQ=WEEKLY;COUNT=3;BYDAY=MO,WE");
  // A TZID start gives the instants (09:00 in Berlin is 08:00 UTC in January).
  assert.deepEqual(isoz(r.all()), ["2026-01-05T08:00:00.000Z", "2026-01-07T08:00:00.000Z", "2026-01-12T08:00:00.000Z"]);
  assert.equal(r.toText(), "every week on Monday and Wednesday, 3 times");
  assert.equal(r.count(), 3);
  assert.equal(r.clone().toString(), r.toString());
  assert.deepEqual(r.origOptions.byweekday, [RRule.MO, RRule.WE]);
});

test("constants and weekdays", () => {
  assert.equal(RRule.YEARLY, 0);
  assert.equal(RRule.SECONDLY, 6);
  assert.equal(Frequency.DAILY, 3);
  assert.equal(RRule.FR.nth(-1).toString(), "-1FR");
  assert.equal(RRule.MO.nth(2).toString(), "+2MO");
  assert.equal(Weekday.fromStr("SU").getJsWeekday(), 0);
  assert.ok(RRule.TU.equals(new Weekday(1)));
  assert.throws(() => new Weekday(0, 0));
});

test("all, between, after, before with iterators", () => {
  const r = new RRule({ freq: RRule.DAILY, dtstart: datetime(2026, 1, 1) });
  assert.deepEqual(isoz(r.all((d, i) => i < 3)), ["2026-01-01T00:00:00.000Z", "2026-01-02T00:00:00.000Z", "2026-01-03T00:00:00.000Z"]);
  throwsKind(() => r.all(), "limit-exceeded");
  assert.deepEqual(isoz(r.between(datetime(2026, 1, 2), datetime(2026, 1, 4))), ["2026-01-03T00:00:00.000Z"]);
  assert.deepEqual(isoz(r.between(datetime(2026, 1, 2), datetime(2026, 1, 4), true)).length, 3);
  assert.deepEqual(isoz(r.between(datetime(2026, 1, 2), datetime(2026, 1, 9), true, (d, i) => i < 2)), ["2026-01-02T00:00:00.000Z", "2026-01-03T00:00:00.000Z"]);
  assert.equal(r.after(datetime(2026, 1, 2)).toISOString(), "2026-01-03T00:00:00.000Z");
  assert.equal(r.after(datetime(2026, 1, 2), true).toISOString(), "2026-01-02T00:00:00.000Z");
  assert.equal(r.before(datetime(2026, 1, 1)), null);
});

test("options Occur refuses", () => {
  throwsKind(() => new RRule({ freq: RRule.DAILY }), "usage", /dtstart/);
  throwsKind(() => new RRule({ freq: RRule.DAILY, dtstart: datetime(2026, 1, 1), byeaster: 0 }), "unsupported");
  throwsKind(() => new RRule({ freq: RRule.DAILY, dtstart: datetime(2026, 1, 1), bogus: 1 }), "usage", /bogus/);
  throwsKind(() => new RRule({ freq: 9, dtstart: datetime(2026, 1, 1) }), "usage", /freq/);
  // RFC 5545 forbids BYWEEKNO outside YEARLY.
  throwsKind(() => new RRule({ freq: RRule.MONTHLY, dtstart: datetime(2026, 1, 1), byweekno: 3 }).all(), "rule");
});

test("rrulestr: RRule, RRuleSet, forceset and the dtstart option", () => {
  const r = rrulestr("DTSTART:20260101T000000Z\nRRULE:FREQ=DAILY;COUNT=3");
  assert.ok(r instanceof RRule);
  assert.equal(r.all().length, 3);
  const s = rrulestr("DTSTART:20260101T000000Z\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE:20260102T000000Z");
  assert.ok(s instanceof RRuleSet);
  assert.deepEqual(isoz(s.all()), ["2026-01-01T00:00:00.000Z", "2026-01-03T00:00:00.000Z"]);
  assert.ok(rrulestr("DTSTART:20260101T000000Z\nRRULE:FREQ=DAILY;COUNT=3", { forceset: true }) instanceof RRuleSet);
  throwsKind(() => rrulestr("FREQ=DAILY;COUNT=3"), "usage", /DTSTART/);
  const bare = rrulestr("FREQ=DAILY;COUNT=2", { dtstart: datetime(2026, 1, 5, 9), tzid: "Europe/Berlin" });
  assert.deepEqual(isoz(bare.all()), ["2026-01-05T08:00:00.000Z", "2026-01-06T08:00:00.000Z"]);
  assert.equal(RRule.fromString("DTSTART:20260101T000000Z\nRRULE:FREQ=DAILY;COUNT=2").count(), 2);
  throwsKind(() => rrulestr("DTSTART:20260101T000000Z\nRRULE:FREQ=DAILY;;COUNT=2"), "rule");
});

test("RRuleSet built with rrule, rdate and exdate", () => {
  const set = new RRuleSet();
  set.rrule(new RRule({ freq: RRule.DAILY, dtstart: datetime(2026, 1, 1), count: 3 }));
  set.rdate(datetime(2026, 1, 10, 12));
  set.exdate(datetime(2026, 1, 2));
  assert.deepEqual(isoz(set.all()), ["2026-01-01T00:00:00.000Z", "2026-01-03T00:00:00.000Z", "2026-01-10T12:00:00.000Z"]);
  assert.deepEqual(set.valueOf(), ["DTSTART:20260101T000000Z", "RRULE:FREQ=DAILY;COUNT=3", "RDATE:20260110T120000Z", "EXDATE:20260102T000000Z"]);
  assert.equal(set.rdates().length, 1);
  assert.equal(set.clone().toString(), set.toString());
  const other = new RRuleSet();
  other.rrule(new RRule({ freq: RRule.DAILY, dtstart: datetime(2026, 1, 1) }));
  other.rrule(new RRule({ freq: RRule.DAILY, dtstart: datetime(2026, 1, 2) }));
  throwsKind(() => other.all(), "usage", /same dtstart/);
});

test("same answers as rrule.js 2.8.1 on a few plain rules, when installed", (t) => {
  let rr;
  try {
    rr = createRequire(import.meta.url)("rrule");
  } catch {
    t.skip("rrule (rrule.js) not installed (NODE_PATH)");
    return;
  }
  const cases = [
    { freq: RRule.WEEKLY, dtstart: datetime(2026, 1, 5, 9), count: 6, byweekday: [RRule.MO, RRule.FR] },
    { freq: RRule.MONTHLY, dtstart: datetime(2026, 1, 31, 10), count: 6, bymonthday: [-1] },
    { freq: RRule.MONTHLY, dtstart: datetime(2026, 1, 1), count: 6, byweekday: [RRule.TU], bysetpos: [-1] },
    { freq: RRule.YEARLY, dtstart: datetime(2024, 2, 29), count: 4 },
    { freq: RRule.DAILY, dtstart: datetime(2026, 3, 1, 9), until: datetime(2026, 3, 9, 9), interval: 2 },
  ];
  const day = { 0: rr.RRule.MO, 1: rr.RRule.TU, 4: rr.RRule.FR };
  for (const o of cases) {
    const theirs = new rr.RRule({ ...o, ...(o.byweekday ? { byweekday: o.byweekday.map((w) => day[w.weekday]) } : {}) }).all();
    assert.deepEqual(isoz(new RRule(o).all()), isoz(theirs), JSON.stringify(o));
  }
});
