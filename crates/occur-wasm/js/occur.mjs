// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// The JavaScript API of Occur's WebAssembly build (end state, build step 7).
// Experimental and unpublished. Types: index.d.ts.
//
// Every operation is a call into the wasm-bindgen module (src/lib.rs),
// which calls occur-bindings-core, the layer the Python package shares.
// This file only converts JavaScript values (Date, numbers, bigint, RFC 9557
// strings, Temporal objects) to and from that module's plain values.

let raw = null;

/** Internal: the entry files (node.mjs, web.mjs) install the module. */
export function _install(module) {
  raw = module;
}

function need() {
  if (raw === null) {
    throw usage("the WebAssembly module is not loaded yet: call `await init()` first");
  }
  return raw;
}

// ---- errors -------------------------------------------------------------

/** Every error Occur throws: `kind`, a one-line `message`, `details`. */
export class OccurError extends Error {
  constructor(kind, message, details) {
    super(message);
    this.name = "OccurError";
    this.kind = kind;
    this.details = details;
  }
}

function usage(message) {
  return new OccurError("usage", message, { message, property: null, position: null, rfc: null });
}

function wrap(e) {
  // A RawError thrown by the module: copy it out and free it.
  if (e !== null && typeof e === "object" && typeof e.kind === "string" && "detailMessage" in e) {
    const err = new OccurError(e.kind, e.message, {
      message: e.detailMessage,
      property: e.property ?? null,
      position: e.position ?? null,
      rfc: e.rfc ?? null,
    });
    if (typeof e.free === "function") e.free();
    return err;
  }
  return e;
}

function call(f) {
  try {
    return f();
  } catch (e) {
    throw wrap(e);
  }
}

// ---- values from the module -------------------------------------------

/** One instance of a set. */
export class Occurrence {
  constructor(record) {
    const f = record.split("\t");
    this.kind = f[0];
    this.key = Number(f[1]);
    this.offsetSeconds = f[3] === "" ? null : Number(f[3]);
    this.zone = f[4] === "" ? null : f[4];
    // A zone defined by a VTIMEZONE has no IANA name: the text keeps its
    // offset and drops the unknown bracket.
    this.iso = this.zone === null ? f[2].replace(/\[\?\]$/, "") : f[2];
    this.year = Number(f[5]);
    this.month = Number(f[6]);
    this.day = Number(f[7]);
    this.hour = Number(f[8]);
    this.minute = Number(f[9]);
    this.second = Number(f[10]);
    Object.freeze(this);
  }

  /** Milliseconds since the epoch for UTC and zoned values, else null. */
  get epochMs() {
    return this.kind === "utc" || this.kind === "zoned" ? this.key * 1000 : null;
  }

  /** RFC 3339 text; zoned values end in `[Zone]` (RFC 9557). */
  toString() {
    return this.iso;
  }

  toJSON() {
    return this.iso;
  }

  /**
   * A Date: the instant for UTC and zoned values; for dates and floating
   * times, the wall clock read as UTC (rrule.js's convention).
   */
  toDate() {
    return new Date(this.key * 1000);
  }

  /**
   * A Temporal value: PlainDate, PlainDateTime (floating) or
   * ZonedDateTime (UTC and zoned). `T` is the Temporal namespace, by
   * default `globalThis.Temporal`.
   */
  toTemporal(T = globalThis.Temporal) {
    if (T === undefined || T === null) {
      throw usage("no Temporal: pass the Temporal namespace (for example a polyfill's) to toTemporal");
    }
    switch (this.kind) {
      case "date":
        return T.PlainDate.from(this.iso);
      case "floating":
        return T.PlainDateTime.from(this.iso);
      case "utc":
        return T.Instant.from(this.iso).toZonedDateTimeISO("UTC");
      default:
        if (this.zone !== null) return T.ZonedDateTime.from(this.iso);
        return T.Instant.from(this.iso).toZonedDateTimeISO(this.iso.slice(19));
    }
  }
}

const occ = (r) => (r === undefined || r === null || r === "" ? null : new Occurrence(r));

// ---- values to the module ---------------------------------------------

const pad = (n, w = 2) => String(n).padStart(w, "0");
const stamp = (y, mo, d, h, mi, s) => `${pad(y, 4)}${pad(mo)}${pad(d)}T${pad(h)}${pad(mi)}${pad(s)}`;
const RX_9557 =
  /^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2}))?)?(Z|[+-]\d{2}:?\d{2})?(?:\[!?([^\]=]+)\])?$/i;
const tag = (v) => (v !== null && typeof v === "object" ? v[Symbol.toStringTag] : undefined);

function parseOffset(o) {
  const m = /^([+-])(\d{2}):?(\d{2})$/.exec(o);
  return (m[1] === "-" ? -1 : 1) * (Number(m[2]) * 3600 + Number(m[3]) * 60);
}

function utcStamp(ms, what) {
  if (Number.isNaN(ms)) throw usage(`${what} is an invalid Date`);
  if (ms % 1000 !== 0) throw usage(`${what} has a fraction of a second; instances are whole seconds`);
  const d = new Date(ms);
  const y = d.getUTCFullYear();
  if (y < 1 || y > 9999) throw usage(`${what} is outside the years 1 to 9999`);
  return stamp(y, d.getUTCMonth() + 1, d.getUTCDate(), d.getUTCHours(), d.getUTCMinutes(), d.getUTCSeconds());
}

/**
 * A DTSTART-style value string and the UTC offset the caller stated (or
 * null) for a string, Date or Temporal value.
 */
function icalValue(v, what) {
  if (typeof v === "string") {
    const m = RX_9557.exec(v.trim());
    if (m === null) return { text: v, offset: null }; // iCalendar form
    const [, y, mo, d, h, mi, s, off, zone] = m;
    if (h === undefined) {
      if (off !== undefined || zone !== undefined) throw usage(`${what}: a date has no offset or zone`);
      return { text: `VALUE=DATE:${y}${mo}${d}`, offset: null };
    }
    const st = stamp(y, mo, d, h, mi, s ?? "00");
    if (zone !== undefined) {
      if (/^(utc|etc\/utc|z)$/i.test(zone)) return { text: `${st}Z`, offset: off === undefined ? null : parseOffset(off === "Z" || off === "z" ? "+00:00" : off) };
      const offset = off === undefined ? null : off.toUpperCase() === "Z" ? 0 : parseOffset(off);
      return { text: `TZID=${zone}:${st}`, offset };
    }
    if (off === undefined) return { text: st, offset: null };
    if (off.toUpperCase() === "Z" || parseOffset(off) === 0) return { text: `${st}Z`, offset: null };
    throw usage(`${what}: a UTC offset without a zone name; add the zone, as in ${v}[Europe/Berlin], or use Z`);
  }
  if (v instanceof Date) return { text: `${utcStamp(v.getTime(), what)}Z`, offset: null };
  switch (tag(v)) {
    case "Temporal.ZonedDateTime": {
      const st = stamp(v.year, v.month, v.day, v.hour, v.minute, v.second);
      if (v.millisecond || v.microsecond || v.nanosecond) throw usage(`${what} has a fraction of a second`);
      const z = v.timeZoneId;
      if (/^(utc|etc\/utc)$/i.test(z)) return { text: `${st}Z`, offset: null };
      if (/^[+-]/.test(z)) throw usage(`${what}: a fixed-offset time zone has no IANA name; use a named zone or UTC`);
      return { text: `TZID=${z}:${st}`, offset: null };
    }
    case "Temporal.PlainDateTime":
      if (v.millisecond || v.microsecond || v.nanosecond) throw usage(`${what} has a fraction of a second`);
      return { text: stamp(v.year, v.month, v.day, v.hour, v.minute, v.second), offset: null };
    case "Temporal.PlainDate":
      return { text: `VALUE=DATE:${pad(v.year, 4)}${pad(v.month)}${pad(v.day)}`, offset: null };
    case "Temporal.Instant":
      return { text: `${utcStamp(v.epochMilliseconds, what)}Z`, offset: null };
    default:
      throw usage(`${what} must be a string, a Date or a Temporal value`);
  }
}

const ABSOLUTE = new Set(["utc", "zoned"]);

/**
 * The key of a query value for a set of this kind, and whether it had a
 * fraction of a second. Numbers and bigints are keys already; the module
 * refuses NaN, the infinities and non-integers.
 */
function keyOf(kind, v, what) {
  if (typeof v === "number") return [v, false];
  if (typeof v === "bigint") return [safeBig(v, what), false];
  if (v instanceof Date) {
    const ms = v.getTime();
    if (Number.isNaN(ms)) throw usage(`${what} is an invalid Date`);
    return [Math.floor(ms / 1000), ms % 1000 !== 0];
  }
  const t = tag(v);
  if (t === "Temporal.Instant" || t === "Temporal.ZonedDateTime") {
    if (ABSOLUTE.has(kind)) {
      const ms = v.epochMilliseconds;
      return [Math.floor(ms / 1000), ms % 1000 !== 0 || (t === "Temporal.ZonedDateTime" && (v.microsecond || v.nanosecond))];
    }
    if (t === "Temporal.Instant") throw usage(`${what}: an instant can't be compared with a floating or date set`);
  } else if ((t === "Temporal.PlainDateTime" || t === "Temporal.PlainDate") && ABSOLUTE.has(kind)) {
    throw usage(`${what}: a plain date or time can't be compared with a UTC or zoned set`);
  }
  if (t !== undefined && t.startsWith("Temporal.")) {
    const s = Date.UTC(v.year, v.month - 1, v.day, v.hour ?? 0, v.minute ?? 0, v.second ?? 0);
    // Date.UTC maps years 0 to 99 onto 1900 to 1999.
    const fix = v.year >= 0 && v.year < 100 ? new Date(s).setUTCFullYear(v.year) : s;
    return [Math.floor(fix / 1000), Boolean(v.millisecond || v.microsecond || v.nanosecond)];
  }
  if (typeof v === "string") {
    // The module reads the string, as it reads a DTSTART.
    const { text, offset } = icalValue(v, what);
    const s = call(() => need().RawSet.fromRule("FREQ=DAILY;COUNT=1", text));
    try {
      const o = new Occurrence(call(() => s.dtstart()));
      checkOffset(o, offset, what);
      if (ABSOLUTE.has(kind) !== ABSOLUTE.has(o.kind)) {
        throw usage(`${what}: ${o.kind} value can't be compared with a ${kind} set`);
      }
      return [o.key, false];
    } finally {
      s.free();
    }
  }
  throw usage(`${what} must be a Date, a string, a Temporal value or a number of seconds`);
}

function checkOffset(o, offset, what) {
  if (offset !== null && o.offsetSeconds !== null && o.offsetSeconds !== offset) {
    throw usage(`${what}: the offset ${o.iso.slice(19, 25)} is the zone's at that time, not the one given`);
  }
}

function safeBig(v, what) {
  if (v < -9007199254740991n || v > 9007199254740991n) throw usage(`${what} is outside -(2^53 - 1) to 2^53 - 1`);
  return Number(v);
}

function index(n, what) {
  if (typeof n === "bigint") {
    if (n < 0n || n > 9007199254740991n) throw usage(`${what} must be from 0 to 2^53 - 1`);
    return Number(n);
  }
  if (typeof n !== "number") throw usage(`${what} must be a number or a bigint`);
  return n;
}

const OPTION_KEYS = new Set(["compat", "gap", "stepBudget", "limit", "ignoreUnknown"]);

function optionArgs(options) {
  if (options === undefined || options === null) return [undefined, undefined, undefined, undefined, undefined];
  if (typeof options !== "object") throw usage("options must be an object");
  for (const k of Object.keys(options)) {
    if (!OPTION_KEYS.has(k)) throw usage(`unknown option '${k}' (one of: ${[...OPTION_KEYS].join(", ")})`);
  }
  const num = (v, what) => (v === undefined || v === null ? undefined : index(v, what));
  return [
    options.compat ?? undefined,
    options.gap ?? undefined,
    num(options.stepBudget, "stepBudget"),
    num(options.limit, "limit"),
    options.ignoreUnknown ?? undefined,
  ];
}

const BATCH = 256;

function* batches(it, convert) {
  try {
    for (;;) {
      const batch = it.nextBatch(BATCH);
      for (const r of batch) yield convert(r);
      if (batch.length < BATCH) return;
    }
  } finally {
    it.free();
  }
}

function* pairs(it) {
  try {
    for (;;) {
      const b = it.nextBatch(BATCH);
      for (let i = 0; i < b.length; i += 2) {
        yield Object.freeze({ start: new Occurrence(b[i]), recurrenceId: new Occurrence(b[i + 1]) });
      }
      if (b.length < 2 * BATCH) return;
    }
  } finally {
    it.free();
  }
}

// ---- the public API ----------------------------------------------------

/**
 * A recurrence set: DTSTART, RRULE, RDATE, EXDATE (and VTIMEZONE)
 * content lines, plus overrides. Options: `compat` (a preset name),
 * `gap` ("shift", the default, or "skip"), `stepBudget`, `limit` (the
 * most instances a collecting call returns before it throws
 * `limit-exceeded`; default DEFAULT_COLLECTION_LIMIT), `ignoreUnknown`.
 */
export class RecurrenceSet {
  #s;

  constructor(text, options) {
    if (text === RecurrenceSet.#token) return;
    if (typeof text !== "string") throw usage("RecurrenceSet needs the content lines as a string");
    const args = optionArgs(options);
    this.#s = call(() => need().RawSet.parse(text, ...args));
  }

  static #token = Symbol("wrap");

  static _wrap(s) {
    const set = new RecurrenceSet(RecurrenceSet.#token);
    set.#s = s;
    return set;
  }

  /** The instances in order (lazily; unbounded sets never end). */
  [Symbol.iterator]() {
    return batches(call(() => this.#s.iter()), (r) => new Occurrence(r));
  }

  /** The set in descending order. Needs COUNT or UNTIL on every RRULE. */
  iterRev() {
    return batches(call(() => this.#s.iterRev()), (r) => new Occurrence(r));
  }

  /** The set in order, each with its RECURRENCE-ID. */
  instances() {
    return pairs(call(() => this.#s.instances()));
  }

  /** The whole set as an array; throws `limit-exceeded` past `limit`. */
  toArray() {
    return call(() => this.#s.collect()).map((r) => new Occurrence(r));
  }

  /** The first instance after `dt` (at or after it with `inc`), or null. */
  after(dt, inc = false) {
    const [k, frac] = keyOf(this.#s.kind, dt, "after");
    return occ(call(() => this.#s.after(k, Boolean(inc) && !frac)));
  }

  /** The last instance before `dt` (at or before it with `inc`), or null. */
  before(dt, inc = false) {
    const [k, frac] = keyOf(this.#s.kind, dt, "before");
    return occ(call(() => this.#s.before(k, Boolean(inc) || frac)));
  }

  /**
   * The instances strictly between `after` and `before` (including them
   * with `inc`), as rrule.js and python-dateutil's `between`. Throws
   * `limit-exceeded` past `limit` instances.
   */
  between(after, before, inc = false) {
    const kind = this.#s.kind;
    let [lo, loFrac] = keyOf(kind, after, "after");
    let [hi, hiFrac] = keyOf(kind, before, "before");
    if (!loFrac && !hiFrac) {
      // Whole seconds: the shared layer's between, which also checks the numbers.
      return call(() => this.#s.between(lo, hi, Boolean(inc))).map((r) => new Occurrence(r));
    }
    lo = inc && !loFrac ? lo : lo + 1;
    hi = inc || hiFrac ? hi + 1 : hi;
    if (hi <= lo) return [];
    return call(() => this.#s.betweenHalfOpen(lo, hi)).map((r) => new Occurrence(r));
  }

  /** True when an instance starts exactly at `dt`. */
  contains(dt) {
    const [k, frac] = keyOf(this.#s.kind, dt, "contains");
    if (frac) return false;
    return call(() => this.#s.contains(k));
  }

  /** The `n`-th instance (0-based; a number or bigint up to 2^53 - 1), or null. */
  nth(n) {
    const i = index(n, "nth index");
    return occ(call(() => this.#s.nth(i)));
  }

  /**
   * `{ instance, end: null }`, or `{ instance: null, end }` when the set
   * ends first: `count`, `until`, `range-end`, `empty-span`, `exhausted`
   * or `beyond-count`.
   */
  nthOrEnd(n) {
    const i = index(n, "nth index");
    const [what, v] = call(() => this.#s.nthOrEnd(i));
    return what === "instance" ? { instance: new Occurrence(v), end: null } : { instance: null, end: what === "end" ? v : "beyond-count" };
  }

  /** Why the set ends (within the step budget). */
  endReason() {
    return call(() => this.#s.endReason());
  }

  /**
   * A copy with an override: the instance at `recurrenceId` moves to
   * `start`, or is cancelled when `start` is null or undefined.
   */
  withOverride(recurrenceId, start, { thisAndFuture = false } = {}) {
    const rid = icalValue(recurrenceId, "recurrenceId").text;
    const st = start === undefined || start === null ? undefined : icalValue(start, "start").text;
    return RecurrenceSet._wrap(call(() => this.#s.withOverride(rid, st, Boolean(thisAndFuture))));
  }

  /** The overrides, in the order they were added. */
  get overrides() {
    const t = call(() => this.#s.overrides());
    const out = [];
    for (let i = 0; i < t.length; i += 3) {
      out.push(Object.freeze({ recurrenceId: new Occurrence(t[i]), start: occ(t[i + 1]), thisAndFuture: t[i + 2] === "1" }));
    }
    return out;
  }

  get dtstart() {
    return new Occurrence(call(() => this.#s.dtstart()));
  }

  /** DTSTART's value type: "date", "floating", "utc" or "zoned". */
  get kind() {
    return this.#s.kind;
  }

  /** The compatibility preset name ("strict" by default). */
  get compat() {
    return this.#s.compat;
  }

  get stepBudget() {
    return this.#s.stepBudget;
  }

  get limit() {
    return this.#s.limit;
  }

  /** The RRULEs in English (English only; the wording may change). */
  toText() {
    return this.#s.toText().join("; ");
  }

  /** The set as content lines (DTSTART, RRULE, RDATE, EXDATE). */
  toICS() {
    return call(() => this.#s.toIcsLines()).join("\n");
  }

  toString() {
    return this.toICS();
  }

  /** Free the WebAssembly memory now instead of at garbage collection. */
  free() {
    this.#s.free();
  }
}

/**
 * Layer 1: one RRULE value and its start. `dtstart` is required: a
 * DTSTART value string ("20260105T090000", "20260105T090000Z",
 * "TZID=Europe/Berlin:20260105T090000", "VALUE=DATE:20260105"), an RFC
 * 9557 string ("2026-01-05T09:00:00+01:00[Europe/Berlin]"), a Date (UTC)
 * or a Temporal value. Iterate the result for the instances.
 */
export function parse(rule, dtstart, options) {
  if (dtstart === undefined || dtstart === null) {
    throw usage("parse() needs a dtstart; Occur never assumes one");
  }
  if (typeof rule !== "string") throw usage("parse() needs the RRULE value as a string");
  const { text, offset } = icalValue(dtstart, "dtstart");
  const args = optionArgs(options);
  const s = call(() => need().RawSet.fromRule(rule, text, ...args));
  const set = RecurrenceSet._wrap(s);
  checkOffset(set.dtstart, offset, "dtstart");
  return set;
}

/** An RRULE value in English (English only; the wording may change). */
export const ruleToText = (rule) => call(() => need().ruleToText(rule));
/** The jCal (RFC 7265) JSON of an RRULE value. */
export const toJcal = (rule) => call(() => need().toJcal(rule));
/** An RRULE value from its jCal JSON. */
export const fromJcal = (json) => call(() => need().fromJcal(json));
/** The xCal (RFC 6321) XML of an RRULE value. */
export const toXcal = (rule) => call(() => need().toXcal(rule));
/** An RRULE value from its xCal XML. */
export const fromXcal = (xml) => call(() => need().fromXcal(xml));
/** The IANA tz database version bundled into the module. */
export const tzdbVersion = () => need().tzdbVersion();
/** The compatibility preset names. */
export const compatPresets = () => need().compatNames();
/** The default collection limit (between, toArray, all). */
export const defaultCollectionLimit = () => need().defaultCollectionLimit();
/** The default step budget. */
export const defaultStepBudget = () => need().defaultStepBudget();

/** Internal: for rrule.mjs. */
export const _internal = { icalValue, usage, utcStamp };
