// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Type-checked (never run) by scripts/wasm_test.sh with `tsc --strict
// --noEmit` against js/index.d.ts: every public name is used once, and the
// lines marked as expected errors must stay errors.
import {
  parse, RecurrenceSet, Occurrence, OccurError, RRule, RRuleSet, rrulestr, datetime, Weekday, Frequency,
  ruleToText, toJcal, fromJcal, toXcal, fromXcal, tzdbVersion, compatPresets, defaultCollectionLimit,
  defaultStepBudget, init, initSync,
} from "../js/index.js";
import type { Options, NthOrEnd, ErrorKind, Instance, Override, TemporalNamespace } from "../js/index.js";

export async function sample(T: TemporalNamespace): Promise<string[]> {
  await init();
  initSync();
  const opts: Options = { compat: "rrule-js", gap: "skip", stepBudget: 10n, limit: 50, ignoreUnknown: false };
  const s: RecurrenceSet = parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000", opts);
  const out: string[] = [];
  for (const t of s) out.push(t.iso, String(t.key), t.toDate().toISOString(), String(t.epochMs ?? ""));
  const first: Occurrence | null = s.nth(0n);
  const r: NthOrEnd = s.nthOrEnd(4);
  if (r.instance === null) out.push(r.end);
  else out.push(r.instance.iso);
  const between: Occurrence[] = s.between(new Date(0), 1_800_000_000, true);
  const inst: Instance[] = Array.from(s.instances());
  const ov: Override[] = s.withOverride("20260107T090000", null, { thisAndFuture: true }).overrides;
  const set = new RecurrenceSet("DTSTART:20260101T000000Z\nRRULE:FREQ=DAILY;COUNT=2");
  out.push(set.kind, set.compat, String(set.limit), String(set.stepBudget), set.toText(), set.toICS(), set.endReason());
  out.push(String(set.contains("2026-01-01T00:00:00Z")), String(set.after(new Date(0))), String(set.before(0, true)));
  out.push(...Array.from(set.iterRev(), String), ...set.toArray().map(String), String(set.dtstart.toTemporal(T)));
  set.free();
  try {
    parse("FREQ=DAILY;;COUNT=1", "20260101T000000Z");
  } catch (e) {
    if (e instanceof OccurError) {
      const k: ErrorKind = e.kind;
      out.push(k, e.message, e.details.message, String(e.details.position ?? ""), e.details.rfc ?? "", e.details.property ?? "");
    }
  }
  out.push(ruleToText("FREQ=DAILY"), fromJcal(toJcal("FREQ=DAILY")), fromXcal(toXcal("FREQ=DAILY")), tzdbVersion());
  out.push(...compatPresets(), String(defaultCollectionLimit() + defaultStepBudget()));
  out.push(String(first), String(between.length), String(inst.length), String(ov.length));

  const rule = new RRule({ freq: RRule.WEEKLY, dtstart: datetime(2026, 1, 5, 9), tzid: "Europe/Berlin", count: 3, byweekday: [RRule.MO, "WE", 4] });
  const dates: Date[] = rule.all((d: Date, i: number) => i < 10);
  const rs = new RRuleSet();
  rs.rrule(rule);
  rs.rdate(new Date());
  rs.exdate(new Date());
  const parsed: RRule | RRuleSet = rrulestr("FREQ=DAILY;COUNT=2", { dtstart: new Date(0), forceset: true });
  const w: Weekday = RRule.FR.nth(-1);
  const f: Frequency = Frequency.DAILY;
  out.push(rule.toString(), rule.toText(), String(dates.length), rs.toString(), String(parsed.count()), w.toString(), String(f));
  out.push(String(rule.between(new Date(0), new Date(), true).length), String(rule.after(new Date())), String(rule.before(new Date())));

  // @ts-expect-error dtstart is required (A-PD 1)
  parse("FREQ=DAILY");
  // @ts-expect-error a string is not an index
  s.nth("3");
  // @ts-expect-error unknown option
  parse("FREQ=DAILY", "20260101T000000Z", { colour: "red" });
  // @ts-expect-error RRule needs dtstart
  new RRule({ freq: RRule.DAILY });
  return out;
}
