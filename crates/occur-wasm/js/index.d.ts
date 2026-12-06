// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Types of Occur's JavaScript API (end state, build step 7): one facade for
// every entry (node.mjs, web.mjs). Experimental and unpublished. Checked
// with `tsc --strict` by scripts/wasm_test.sh (tests/typecheck_sample.ts).

/** The Temporal types this package reads and returns, structurally. */
export interface TemporalPlainDateLike {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly [Symbol.toStringTag]: "Temporal.PlainDate";
}
export interface TemporalPlainDateTimeLike {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
  readonly millisecond: number;
  readonly microsecond: number;
  readonly nanosecond: number;
  readonly [Symbol.toStringTag]: "Temporal.PlainDateTime";
}
export interface TemporalZonedDateTimeLike {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
  readonly millisecond: number;
  readonly microsecond: number;
  readonly nanosecond: number;
  readonly timeZoneId: string;
  readonly epochMilliseconds: number;
  readonly [Symbol.toStringTag]: "Temporal.ZonedDateTime";
}
export interface TemporalInstantLike {
  readonly epochMilliseconds: number;
  readonly [Symbol.toStringTag]: "Temporal.Instant";
}
export type TemporalLike =
  | TemporalPlainDateLike
  | TemporalPlainDateTimeLike
  | TemporalZonedDateTimeLike
  | TemporalInstantLike;

/** The parts of the Temporal namespace `Occurrence.toTemporal` uses. */
export interface TemporalNamespace {
  PlainDate: { from(s: string): unknown };
  PlainDateTime: { from(s: string): unknown };
  ZonedDateTime: { from(s: string): unknown };
  Instant: { from(s: string): { toZonedDateTimeISO(zone: string): unknown } };
}

/**
 * A start or override value: a DTSTART value string
 * ("20260105T090000", "20260105T090000Z",
 * "TZID=Europe/Berlin:20260105T090000", "VALUE=DATE:20260105"), an RFC 9557
 * string ("2026-01-05T09:00:00+01:00[Europe/Berlin]", "2026-01-05"), a Date
 * (UTC) or a Temporal value.
 */
export type DtstartLike = string | Date | TemporalLike;

/**
 * A query value for `after`, `before`, `between` and `contains`: like
 * DtstartLike, or a key (Unix seconds for UTC and zoned sets, civil
 * seconds otherwise) as a safe integer number or bigint. NaN, the
 * infinities and non-integers throw.
 */
export type QueryValue = DtstartLike | number | bigint;

/** The kinds of OccurError. */
export type ErrorKind =
  | "rule"
  | "value"
  | "unsupported"
  | "unbounded"
  | "out-of-range"
  | "step-budget-exceeded"
  | "limit-exceeded"
  | "usage";

export interface ErrorDetails {
  /** The full technical message (RFC and ADR references included). */
  readonly message: string;
  /** The iCalendar property, when known. */
  readonly property: string | null;
  /** The 1-based rule part of an RRULE error, when known. */
  readonly position: number | null;
  /** The RFC section, when known. */
  readonly rfc: string | null;
}

/** Every error the package throws: a kind, one plain line, details. */
export class OccurError extends Error {
  readonly name: "OccurError";
  readonly kind: ErrorKind;
  readonly details: ErrorDetails;
}

export type CompatPreset = "strict" | "libical" | "dateutil" | "rust-rrule" | "rrule-js" | "shipmonk" | "rfc8984";

/** Advanced options, as one object. */
export interface Options {
  /** A compatibility preset (default "strict"). */
  compat?: CompatPreset | string;
  /** The DST gap policy (default "shift"). */
  gap?: "shift" | "skip";
  /** The step budget (default `defaultStepBudget()`). */
  stepBudget?: number | bigint;
  /** The most instances a collecting call returns before it throws `limit-exceeded` (default `defaultCollectionLimit()`). */
  limit?: number | bigint;
  /** Skip unknown properties instead of rejecting them. */
  ignoreUnknown?: boolean;
}

export type OccurrenceKind = "date" | "floating" | "utc" | "zoned";

/** One instance of a set. */
export class Occurrence {
  private constructor();
  readonly kind: OccurrenceKind;
  /** Unix seconds for UTC and zoned values, civil seconds since 1970 otherwise. */
  readonly key: number;
  /** RFC 3339 text; zoned values end in `[Zone]` (RFC 9557). */
  readonly iso: string;
  /** The UTC offset in seconds; null for dates and floating times. */
  readonly offsetSeconds: number | null;
  /** The IANA zone name of a zoned value, when it has one. */
  readonly zone: string | null;
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
  /** Milliseconds since the epoch for UTC and zoned values, else null. */
  readonly epochMs: number | null;
  toString(): string;
  toJSON(): string;
  /** The instant; for dates and floating times the wall clock read as UTC. */
  toDate(): Date;
  /** PlainDate, PlainDateTime or ZonedDateTime; `T` defaults to globalThis.Temporal. */
  toTemporal(T?: TemporalNamespace): unknown;
}

export interface Instance {
  readonly start: Occurrence;
  readonly recurrenceId: Occurrence;
}

export interface Override {
  readonly recurrenceId: Occurrence;
  /** null for a cancelled instance. */
  readonly start: Occurrence | null;
  readonly thisAndFuture: boolean;
}

export type EndReason = "count" | "until" | "range-end" | "empty-span" | "exhausted";

export type NthOrEnd =
  | { readonly instance: Occurrence; readonly end: null }
  | { readonly instance: null; readonly end: EndReason | "beyond-count" };

/** A recurrence set: DTSTART, RRULE, RDATE, EXDATE (and VTIMEZONE) content lines, plus overrides. */
export class RecurrenceSet implements Iterable<Occurrence> {
  constructor(text: string, options?: Options);
  [Symbol.iterator](): Generator<Occurrence, void, undefined>;
  /** Descending order; needs COUNT or UNTIL on every RRULE. */
  iterRev(): Generator<Occurrence, void, undefined>;
  instances(): Generator<Instance, void, undefined>;
  /** The whole set; throws `limit-exceeded` past `limit`. */
  toArray(): Occurrence[];
  after(dt: QueryValue, inc?: boolean): Occurrence | null;
  before(dt: QueryValue, inc?: boolean): Occurrence | null;
  /** Strictly between (inclusive with `inc`); throws `limit-exceeded` past `limit`. */
  between(after: QueryValue, before: QueryValue, inc?: boolean): Occurrence[];
  contains(dt: QueryValue): boolean;
  /** 0-based; a number or bigint up to 2^53 - 1. */
  nth(n: number | bigint): Occurrence | null;
  nthOrEnd(n: number | bigint): NthOrEnd;
  endReason(): EndReason;
  withOverride(recurrenceId: DtstartLike, start?: DtstartLike | null, options?: { thisAndFuture?: boolean }): RecurrenceSet;
  readonly overrides: Override[];
  readonly dtstart: Occurrence;
  readonly kind: OccurrenceKind;
  readonly compat: string;
  readonly stepBudget: number;
  readonly limit: number;
  /** English only; the wording may change. */
  toText(): string;
  toICS(): string;
  toString(): string;
  /** Free the WebAssembly memory now instead of at garbage collection. */
  free(): void;
}

/** Layer 1: one RRULE value and its required start. */
export function parse(rule: string, dtstart: DtstartLike, options?: Options): RecurrenceSet;

export function ruleToText(rule: string): string;
export function toJcal(rule: string): string;
export function fromJcal(json: string): string;
export function toXcal(rule: string): string;
export function fromXcal(xml: string): string;
export function tzdbVersion(): string;
export function compatPresets(): string[];
export function defaultCollectionLimit(): number;
export function defaultStepBudget(): number;

/**
 * Load the WebAssembly module. Required once in the browser and worker
 * builds before any other call; a no-op in Node.
 */
export function init(input?: string | URL | Request | Response | BufferSource | WebAssembly.Module): Promise<void>;
/** Load the module synchronously from bytes or a WebAssembly.Module (no-op in Node). */
export function initSync(bytes?: BufferSource | WebAssembly.Module): void;

// ---- rrule.js-style drop-in ----------------------------------------------

export enum Frequency {
  YEARLY = 0,
  MONTHLY = 1,
  WEEKLY = 2,
  DAILY = 3,
  HOURLY = 4,
  MINUTELY = 5,
  SECONDLY = 6,
}

export class Weekday {
  constructor(weekday: number, n?: number);
  readonly weekday: number;
  readonly n: number | undefined;
  static fromStr(str: "MO" | "TU" | "WE" | "TH" | "FR" | "SA" | "SU"): Weekday;
  nth(n: number): Weekday;
  equals(other: Weekday): boolean;
  getJsWeekday(): number;
  toString(): string;
}

type WeekdayLike = Weekday | number | "MO" | "TU" | "WE" | "TH" | "FR" | "SA" | "SU";
type OneOrMany<T> = T | T[] | null;

/** rrule.js options. `dtstart` is required (Occur never assumes one). */
export interface RRuleOptions {
  freq: Frequency | number;
  dtstart: Date;
  interval?: number;
  wkst?: WeekdayLike | null;
  count?: number | null;
  until?: Date | null;
  tzid?: string | null;
  bysetpos?: OneOrMany<number>;
  bymonth?: OneOrMany<number>;
  bymonthday?: OneOrMany<number>;
  byyearday?: OneOrMany<number>;
  byweekno?: OneOrMany<number>;
  byweekday?: OneOrMany<WeekdayLike>;
  byhour?: OneOrMany<number>;
  byminute?: OneOrMany<number>;
  bysecond?: OneOrMany<number>;
  /** Occur's preset (default "rrule-js"). */
  compat?: CompatPreset | string;
  gap?: "shift" | "skip";
}

export type IterCallback = (d: Date, i: number) => boolean;

declare abstract class RRuleBase {
  /** With an iterator, until it returns false; without, at most the collection limit (else `limit-exceeded`). */
  all(iterator?: IterCallback): Date[];
  between(after: QueryValue, before: QueryValue, inc?: boolean, iterator?: IterCallback): Date[];
  after(dt: QueryValue, inc?: boolean): Date | null;
  before(dt: QueryValue, inc?: boolean): Date | null;
  count(): number;
}

export class RRule extends RRuleBase {
  constructor(options: RRuleOptions, noCache?: boolean);
  readonly options: Partial<RRuleOptions>;
  readonly origOptions: Partial<RRuleOptions>;
  static readonly YEARLY: Frequency.YEARLY;
  static readonly MONTHLY: Frequency.MONTHLY;
  static readonly WEEKLY: Frequency.WEEKLY;
  static readonly DAILY: Frequency.DAILY;
  static readonly HOURLY: Frequency.HOURLY;
  static readonly MINUTELY: Frequency.MINUTELY;
  static readonly SECONDLY: Frequency.SECONDLY;
  static readonly MO: Weekday;
  static readonly TU: Weekday;
  static readonly WE: Weekday;
  static readonly TH: Weekday;
  static readonly FR: Weekday;
  static readonly SA: Weekday;
  static readonly SU: Weekday;
  static fromString(str: string): RRule;
  toString(): string;
  /** English only; the wording may change. */
  toText(): string;
  clone(): RRule;
}

export class RRuleSet extends RRuleBase {
  constructor(noCache?: boolean);
  rrule(r: RRule): void;
  exrule(r: RRule): void;
  rdate(d: Date): void;
  exdate(d: Date): void;
  rrules(): RRule[];
  exrules(): RRule[];
  rdates(): Date[];
  exdates(): Date[];
  valueOf(): string[];
  toString(): string;
  clone(): RRuleSet;
}

export interface RRuleStrOptions {
  dtstart?: Date | null;
  tzid?: string | null;
  forceset?: boolean;
  compatible?: boolean;
  unfold?: boolean;
  compat?: CompatPreset | string;
  gap?: "shift" | "skip";
}

export function rrulestr(s: string, options?: RRuleStrOptions): RRule | RRuleSet;

/** A Date whose UTC fields are the arguments (rrule.js's `datetime`). */
export function datetime(y: number, m: number, d: number, h?: number, i?: number, s?: number): Date;
