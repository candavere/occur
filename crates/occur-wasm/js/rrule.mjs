// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// An rrule.js-style drop-in (end state, build step 7): RRule, RRuleSet,
// rrulestr, Frequency and the weekdays, expanded by Occur under the
// `rrule-js` compat preset unless an option names another. Experimental
// and unpublished.
//
// Change `import { RRule, RRuleSet, rrulestr } from "rrule"` to an import
// from this package. Results are Date values as rrule.js gives them: the
// instant for a TZID or UTC start, the wall clock read as UTC for a
// floating one. Where it differs from rrule.js
// (docs/incompatibilities.md, "rrule.js drop-in"):
//
// - `dtstart` is required; rrule.js defaults it to the current time.
// - `all()` without an iterator throws `limit-exceeded` instead of running
//   forever on an unbounded rule; pass an iterator, or use `between`.
// - `byeaster`, `RRule.parseString`, `RRule.optionsToString` and the
//   `cache` argument are not supported.
// - Every rule of one RRuleSet shares one DTSTART (Occur's sets have one).
// - Rules RFC 5545 forbids throw an OccurError of kind "rule".

import { OccurError, RecurrenceSet, ruleToText, _internal } from "./occur.mjs";

const { usage, utcStamp } = _internal;

export const Frequency = Object.freeze({ YEARLY: 0, MONTHLY: 1, WEEKLY: 2, DAILY: 3, HOURLY: 4, MINUTELY: 5, SECONDLY: 6 });
const FREQ_NAMES = ["YEARLY", "MONTHLY", "WEEKLY", "DAILY", "HOURLY", "MINUTELY", "SECONDLY"];
const DAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

/** A weekday, optionally with an ordinal: MO, MO.nth(1), FR.nth(-1). */
export class Weekday {
  constructor(weekday, n) {
    if (n === 0) throw usage("Can't create weekday with n == 0");
    this.weekday = weekday;
    this.n = n;
    Object.freeze(this);
  }

  static fromStr(str) {
    const i = DAYS.indexOf(str);
    if (i < 0) throw usage(`unknown weekday '${str}'`);
    return new Weekday(i);
  }

  nth(n) {
    return this.n === n ? this : new Weekday(this.weekday, n);
  }

  equals(other) {
    return this.weekday === other.weekday && this.n === other.n;
  }

  /** Sunday = 0, as Date.getDay(). */
  getJsWeekday() {
    return this.weekday === 6 ? 0 : this.weekday + 1;
  }

  toString() {
    return (this.n ? (this.n > 0 ? "+" : "") + String(this.n) : "") + DAYS[this.weekday];
  }
}

const WD = DAYS.map((_, i) => new Weekday(i));

function list(v) {
  if (v === undefined || v === null) return null;
  return Array.isArray(v) ? v : [v];
}

function intList(name, v) {
  const l = list(v);
  if (l === null || l.length === 0) return null;
  for (const x of l) if (!Number.isInteger(x)) throw usage(`${name} must hold integers`);
  return `${name.slice(0, 2) === "by" ? name.toUpperCase() : name}=${l.join(",")}`;
}

function weekday(v) {
  if (typeof v === "number") {
    if (!Number.isInteger(v) || v < 0 || v > 6) throw usage("weekday numbers are 0 (MO) to 6 (SU)");
    return WD[v];
  }
  if (typeof v === "string") return Weekday.fromStr(v);
  if (v instanceof Weekday) return v;
  throw usage("byweekday holds numbers, weekday names or Weekday values");
}

const KNOWN = new Set([
  "freq", "dtstart", "interval", "wkst", "count", "until", "tzid", "bysetpos", "bymonth", "bymonthday",
  "byyearday", "byweekno", "byweekday", "byhour", "byminute", "bysecond", "byeaster", "compat", "gap",
]);

/** The RRULE value and the DTSTART line for rrule.js-style options. */
function fromOptions(o) {
  for (const [k, v] of Object.entries(o)) {
    if (!KNOWN.has(k) && v !== undefined && v !== null) throw usage(`unknown RRule option '${k}'`);
  }
  if (o.byeaster !== undefined && o.byeaster !== null) throw new OccurError("unsupported", "byeaster is not supported", { message: "byeaster is a python-dateutil and rrule.js extension Occur does not implement", property: "RRULE", position: null, rfc: null });
  if (!(o.dtstart instanceof Date)) throw usage("RRule needs a dtstart Date; Occur never assumes one");
  if (!Number.isInteger(o.freq) || o.freq < 0 || o.freq > 6) throw usage("RRule needs freq (RRule.YEARLY ... RRule.SECONDLY)");
  const parts = [`FREQ=${FREQ_NAMES[o.freq]}`];
  if (o.interval !== undefined && o.interval !== null && o.interval !== 1) parts.push(`INTERVAL=${o.interval}`);
  if (o.wkst !== undefined && o.wkst !== null) parts.push(`WKST=${DAYS[weekday(o.wkst).weekday]}`);
  if (o.count !== undefined && o.count !== null) parts.push(`COUNT=${o.count}`);
  if (o.until !== undefined && o.until !== null) {
    if (!(o.until instanceof Date)) throw usage("until must be a Date");
    parts.push(`UNTIL=${utcStamp(o.until.getTime(), "until")}Z`);
  }
  for (const k of ["bysetpos", "bymonth", "bymonthday", "byyearday", "byweekno"]) {
    const p = intList(k, o[k]);
    if (p) parts.push(p);
  }
  const days = list(o.byweekday);
  if (days && days.length) parts.push(`BYDAY=${days.map((d) => weekday(d).toString()).join(",")}`);
  for (const k of ["byhour", "byminute", "bysecond"]) {
    const p = intList(k, o[k]);
    if (p) parts.push(p);
  }
  const st = utcStamp(o.dtstart.getTime(), "dtstart");
  // rrule.js reads a TZID start's UTC fields as the wall clock in that zone.
  const dtline = o.tzid ? (/^(utc|etc\/utc)$/i.test(o.tzid) ? `DTSTART:${st}Z` : `DTSTART;TZID=${o.tzid}:${st}`) : `DTSTART:${st}Z`;
  return { rule: parts.join(";"), dtline };
}

function setOptions(o) {
  return { compat: o.compat ?? "rrule-js", ...(o.gap ? { gap: o.gap } : {}) };
}

class Base {
  /** Iterate with `iterator(date, i)`, stopping when it returns a falsy value. */
  _iterate(source, iterator) {
    const out = [];
    let i = 0;
    for (const occ of source) {
      const d = occ.toDate();
      if (!iterator(d, i++)) break;
      out.push(d);
    }
    return out;
  }

  /**
   * Every instance. With `iterator(date, i)`, until it returns a falsy
   * value; without one, at most the collection limit (else an OccurError
   * of kind "limit-exceeded").
   */
  all(iterator) {
    const s = this._set();
    if (typeof iterator === "function") return this._iterate(s, iterator);
    return s.toArray().map((o) => o.toDate());
  }

  between(after, before, inc = false, iterator) {
    const got = this._set().between(after, before, inc).map((o) => o.toDate());
    if (typeof iterator !== "function") return got;
    const out = [];
    for (let i = 0; i < got.length; i++) {
      if (!iterator(got[i], i)) break;
      out.push(got[i]);
    }
    return out;
  }

  after(dt, inc = false) {
    const o = this._set().after(dt, inc);
    return o === null ? null : o.toDate();
  }

  before(dt, inc = false) {
    const o = this._set().before(dt, inc);
    return o === null ? null : o.toDate();
  }

  count() {
    return this.all().length;
  }
}

/** One rule, as rrule.js's RRule. */
export class RRule extends Base {
  #text;
  #set;
  #opts;

  constructor(options = {}, _noCache = false) {
    super();
    if (typeof options === "string") {
      // Internal: built by rrulestr from content lines.
      this.#text = options;
      this.#opts = setOptions(_noCache || {});
      this.options = {};
      this.origOptions = {};
      return;
    }
    const { rule, dtline } = fromOptions(options);
    this.#text = `${dtline}\nRRULE:${rule}`;
    this.#opts = setOptions(options);
    this.options = { ...options };
    this.origOptions = { ...options };
  }

  _set() {
    if (this.#set === undefined) this.#set = new RecurrenceSet(this.#text, this.#opts);
    return this.#set;
  }

  /** Content lines, as rrule.js: DTSTART, then RRULE. */
  toString() {
    return this.#text;
  }

  /** English text (English only; the wording may change). */
  toText() {
    const m = /^RRULE:(.*)$/m.exec(this.#text);
    return m ? ruleToText(m[1]) : this._set().toText();
  }

  clone() {
    return new RRule(this.#text, this.#opts);
  }

  static fromString(str) {
    const r = rrulestr(str);
    if (!(r instanceof RRule)) throw usage("RRule.fromString: the text holds more than one rule; use rrulestr");
    return r;
  }
}

for (const [i, n] of FREQ_NAMES.entries()) RRule[n] = i;
for (const [i, d] of DAYS.entries()) RRule[d] = WD[i];

/** RRULEs, RDATEs and EXDATEs sharing one DTSTART, as rrule.js's RRuleSet. */
export class RRuleSet extends Base {
  #rrules = [];
  #exrules = [];
  #rdates = [];
  #exdates = [];
  #lines = null;
  #opts;

  constructor(_noCache = false, _options = undefined) {
    super();
    this.#opts = setOptions(_options || {});
  }

  rrule(r) {
    this.#rrules.push(r);
  }

  exrule(r) {
    this.#exrules.push(r);
  }

  rdate(d) {
    this.#rdates.push(d);
  }

  exdate(d) {
    this.#exdates.push(d);
  }

  rrules() {
    return this.#rrules.slice();
  }

  exrules() {
    return this.#exrules.slice();
  }

  rdates() {
    return this.#rdates.slice();
  }

  exdates() {
    return this.#exdates.slice();
  }

  /** Internal: rrulestr's content lines. */
  _fromLines(text) {
    this.#lines = text;
    return this;
  }

  valueOf() {
    return this.toString().split("\n");
  }

  toString() {
    if (this.#lines !== null) return this.#lines;
    if (this.#rrules.length === 0) throw usage("an RRuleSet needs at least one rrule (for its DTSTART)");
    const texts = this.#rrules.map((r) => r.toString().split("\n"));
    const dtline = texts[0].find((l) => l.startsWith("DTSTART"));
    for (const t of texts) {
      if (t.find((l) => l.startsWith("DTSTART")) !== dtline) {
        throw usage("every rule of an RRuleSet must have the same dtstart and tzid");
      }
    }
    const out = [dtline];
    for (const t of texts) out.push(...t.filter((l) => l.startsWith("RRULE:")));
    for (const r of this.#exrules) out.push(...r.toString().split("\n").filter((l) => l.startsWith("RRULE:")).map((l) => "EX" + l));
    const date = (d) => `${utcStamp(d.getTime(), "rdate")}Z`;
    for (const d of this.#rdates) out.push(`RDATE:${date(d)}`);
    for (const d of this.#exdates) out.push(`EXDATE:${date(d)}`);
    return out.join("\n");
  }

  _set() {
    return new RecurrenceSet(this.toString(), this.#opts);
  }

  clone() {
    const c = new RRuleSet(false, this.#opts);
    c.#rrules = this.#rrules.slice();
    c.#exrules = this.#exrules.slice();
    c.#rdates = this.#rdates.slice();
    c.#exdates = this.#exdates.slice();
    c.#lines = this.#lines;
    return c;
  }
}

/**
 * Content lines (or a bare RRULE value) to an RRule, or an RRuleSet with
 * `forceset` or when the text holds more than one rule, an RDATE or an
 * EXDATE. A text without DTSTART needs the `dtstart` option (a Date,
 * read with `tzid` as rrule.js does).
 */
export function rrulestr(s, options = {}) {
  if (typeof s !== "string") throw usage("rrulestr needs a string");
  let text = s.replace(/\r\n?/g, "\n");
  if (options.unfold) text = text.replace(/\n[ \t]/g, "");
  let lines = text.split("\n").map((l) => l.trim()).filter((l) => l !== "");
  // A bare RRULE value ("FREQ=DAILY;COUNT=3") on its own line.
  lines = lines.map((l) => (/^FREQ=/i.test(l) ? `RRULE:${l}` : l));
  if (!lines.some((l) => /^DTSTART[;:]/i.test(l))) {
    if (!(options.dtstart instanceof Date)) {
      throw usage("rrulestr: the text has no DTSTART; pass the dtstart option (Occur never assumes one)");
    }
    const st = utcStamp(options.dtstart.getTime(), "dtstart");
    lines.unshift(options.tzid ? `DTSTART;TZID=${options.tzid}:${st}` : `DTSTART:${st}Z`);
  } else if (options.tzid) {
    // rrule.js: the tzid option applies when the DTSTART has none.
    lines = lines.map((l) => (/^DTSTART:/i.test(l) && !/Z$/i.test(l) ? `DTSTART;TZID=${options.tzid}:${l.slice(8)}` : l));
  }
  const body = lines.join("\n");
  const opts = { compat: options.compat ?? "rrule-js", ...(options.gap ? { gap: options.gap } : {}) };
  const rules = lines.filter((l) => /^RRULE[;:]/i.test(l)).length;
  const others = lines.some((l) => /^(RDATE|EXDATE|EXRULE)[;:]/i.test(l));
  if (options.forceset || options.compatible || rules !== 1 || others) {
    const set = new RRuleSet(false, opts)._fromLines(body);
    set._set(); // reject bad input now, as rrule.js does
    return set;
  }
  const r = new RRule(body, opts);
  r._set();
  return r;
}

// Re-exported for `import { datetime } from "rrule"` users.
/** A Date whose UTC fields are the arguments (rrule.js's `datetime`). */
export function datetime(y, m, d, h = 0, i = 0, s = 0) {
  const t = new Date(Date.UTC(y, m - 1, d, h, i, s));
  if (y >= 0 && y < 100) t.setUTCFullYear(y);
  return t;
}
