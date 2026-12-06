<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# API layers

Every public item of the `occur` crate and the layer it belongs to
(amendment A-PD 1). Layer 1 is the crate root, Layer 2 is the named
modules, Layer 3 is `occur::spec`. Each item has exactly one public path.

`tests/repo_policy.rs` (`every_public_item_is_in_the_layer_table`) fails
when an item is missing here, listed twice, listed but not public, or in
the wrong layer. It finds the items by scanning `src/lib.rs` and the file
modules it declares public (`civil`, `tz`), because rustdoc's JSON output
needs a nightly toolchain. Methods, enum variants and trait implementations
are not listed: they belong to the layer of their type.

Not in any layer: the `#[doc(hidden)]` verification scaffolding
(`occur::__internal`, `occur::kernels`, `occur::steps`, and the hidden zone
key bounds in `occur::tz`), used by Occur's own tests, fuzz targets,
benchmarks and command line and exempt from semver.

The "Before 0.2" column is the path in 0.1.x: "same" is unchanged, "new" did
not exist. The 0.1 root re-exports and the 0.1 public modules `value`,
`rule`, `range`, `calendar`, `codec` and `vtimezone` are gone; each item
has the one path below.

## Modules

| Module | Layer | For |
|---|---|---|
| `occur` (root) | 1 | `parse`, `next` and what they return |
| `occur::builder` | 2 | build a rule in code |
| `occur::sets` | 2 | whole recurrence sets: RDATE, EXDATE, overrides |
| `occur::query` | 2 | `nth`, `between`, reverse iteration, end reasons |
| `occur::options` | 2 | options, compatibility modes, the step budget |
| `occur::diagnostics` | 2 | the parts of an error |
| `occur::tz` | 2 | time zones, the DST-gap policy, the tzdb version |
| `occur::civil` | 2 | dates and times without a zone |
| `occur::spec` | 3 | raw property types, raw instances, RFC 7529, codecs, VTIMEZONE, range constants |

## Items

| Path | Layer | Kind | What | Before 0.2 |
|---|---|---|---|---|
| `occur::parse` | 1 | fn | the instances of one RRULE from a DTSTART, lazily | new |
| `occur::next` | 1 | fn | the first n instances of one RRULE from a DTSTART | new |
| `occur::IntoDtstart` | 1 | trait | what `parse` and `next` accept as DTSTART (sealed) | new |
| `occur::Error` | 1 | enum | every error; one-line `Display`, `details()` for the rest | same |
| `occur::ErrorKind` | 1 | enum | the kind of an error, for branching | same |
| `occur::Occurrence` | 1 | enum | one instance (what the iterators yield) | also `occur::value::Occurrence` |
| `occur::jiff` | 1 | crate re-export | the jiff version Occur's zoned values use | same |
| `occur::builder::Rule` | 2 | struct | a parsed or built RRULE | `occur::Rule`, `occur::rule::Rule` |
| `occur::builder::RuleBuilder` | 2 | struct | builds a `Rule` in code | `occur::RuleBuilder`, `occur::rule::RuleBuilder` |
| `occur::builder::Freq` | 2 | enum | FREQ | `occur::Freq`, `occur::rule::Freq` |
| `occur::builder::ByDay` | 2 | struct | one BYDAY value | `occur::ByDay`, `occur::rule::ByDay` |
| `occur::builder::Until` | 2 | enum | UNTIL | `occur::Until`, `occur::rule::Until` |
| `occur::builder::MonthId` | 2 | struct | one BYMONTH value (with an RFC 7529 leap flag) | `occur::MonthId`, `occur::calendar::MonthId` |
| `occur::sets::RecurrenceSet` | 2 | struct | DTSTART, RRULE, RDATE, EXDATE and overrides together | `occur::RecurrenceSet` |
| `occur::sets::Override` | 2 | struct | a RECURRENCE-ID override | `occur::Override` |
| `occur::sets::Range` | 2 | enum | an override's RANGE (THISANDFUTURE) | `occur::Range` |
| `occur::sets::Instance` | 2 | struct | an instance with its RECURRENCE-ID | `occur::Instance` |
| `occur::sets::Stamp` | 2 | enum | a DATE or DATE-TIME value (DTSTART, RDATE, EXDATE) | `occur::Stamp`, `occur::value::Stamp` |
| `occur::sets::Kind` | 2 | enum | the value type of DTSTART | `occur::value::Kind` |
| `occur::sets::parse_dtstart` | 2 | fn | parse a DTSTART line or value | `occur::value::parse_dtstart` |
| `occur::sets::parse_date_list` | 2 | fn | parse an RDATE or EXDATE line | `occur::value::parse_date_list` |
| `occur::query::Iter` | 2 | struct | the set in order | `occur::Iter` |
| `occur::query::Instances` | 2 | struct | the set in order, with RECURRENCE-IDs | `occur::Instances` |
| `occur::query::InstancesRev` | 2 | struct | the set in reverse, with RECURRENCE-IDs | `occur::InstancesRev` |
| `occur::query::RevIter` | 2 | struct | the set in reverse | `occur::RevIter` |
| `occur::query::SetIter` | 2 | struct | the rule's own occurrences | `occur::SetIter` |
| `occur::query::Nth` | 2 | enum | the answer of `nth_or_end` | `occur::Nth` |
| `occur::query::EndReason` | 2 | enum | why a set ended | `occur::EndReason`, `occur::range::EndReason` |
| `occur::options::Options` | 2 | struct | parsing and expansion options | `occur::Options` |
| `occur::options::Compat` | 2 | struct | the compatibility policies and their presets (`strict`, `libical`, `dateutil`, `rust_rrule`, `rrule_js`, `shipmonk`, `rfc8984`) | new |
| `occur::options::DtstartPolicy` | 2 | enum | compat: DTSTART always an instance, or only when the rule produces it | new |
| `occur::options::EmptyPartsPolicy` | 2 | enum | compat: reject or skip empty rule parts (`;;`) | new |
| `occur::options::ExrulePolicy` | 2 | enum | compat: reject EXRULE, or subtract its instances | new |
| `occur::options::LeapSecondPolicy` | 2 | enum | compat: BYSECOND=60 read as 59, or matching no second | new |
| `occur::options::UntilPolicy` | 2 | enum | compat: how an UNTIL of another value type than DTSTART is read | new |
| `occur::options::WeekPolicy` | 2 | enum | compat: YEARLY with BYWEEKNO counted in calendar years (default) or week-numbering years | new |
| `occur::options::MultipleRrules` | 2 | enum | compat: reject or unite several RRULEs | `occur::MultipleRrules` |
| `occur::options::UnknownProperties` | 2 | enum | compat: reject or ignore other properties | `occur::UnknownProperties` |
| `occur::options::DEFAULT_STEP_BUDGET` | 2 | const | the default step budget | `occur::DEFAULT_STEP_BUDGET` |
| `occur::options::DEFAULT_COLLECTION_LIMIT` | 2 | const | the default list size of the CLI and the bindings | new |
| `occur::diagnostics::Details` | 2 | struct | property, position and RFC reference of an error | new |
| `occur::diagnostics::Message` | 2 | struct | the message inside an error | new (was `String`) |
| `occur::tz::GapPolicy` | 2 | enum | what to do with a nonexistent local time | `occur::GapPolicy` |
| `occur::tz::tzdb_version` | 2 | fn | the bundled tzdb's version (`bundled-tzdb` feature) | `occur::tzdb_version`, `occur::range::tzdb_version` |
| `occur::tz::lookup` | 2 | fn | look up an IANA zone | same |
| `occur::tz::Zones` | 2 | struct | a TZID table (IANA and VTIMEZONE) | same |
| `occur::tz::Transition` | 2 | enum | gap, fold or neither | same |
| `occur::tz::Resolved` | 2 | struct | a local time resolved in a zone | same |
| `occur::tz::resolve` | 2 | fn | resolve a local time in a zone | same |
| `occur::tz::is_gap` | 2 | fn | is a local time in a DST gap | same |
| `occur::civil::Date` | 2 | struct | a calendar date | same |
| `occur::civil::DateTime` | 2 | struct | a date and time of day without a zone | same |
| `occur::civil::Weekday` | 2 | enum | a day of the week | same |
| `occur::civil::is_leap` | 2 | fn | Gregorian leap year | same |
| `occur::civil::days_in_month` | 2 | fn | days in a Gregorian month | same |
| `occur::civil::days_in_year` | 2 | fn | days in a Gregorian year | same |
| `occur::civil::days_from_civil` | 2 | fn | day number of a date | same |
| `occur::civil::civil_from_days` | 2 | fn | date of a day number | same |
| `occur::civil::weekday_of_days` | 2 | fn | weekday of a day number | same |
| `occur::spec::Skip` | 3 | enum | RFC 7529 SKIP | `occur::Skip`, `occur::rule::Skip` |
| `occur::spec::calendar::Calendar` | 3 | trait | an RFC 7529 calendar system | `occur::Calendar`, `occur::calendar::Calendar` |
| `occur::spec::calendar::CalendarProvider` | 3 | trait | finds a calendar for an RSCALE name | `occur::CalendarProvider`, `occur::calendar::CalendarProvider` |
| `occur::spec::calendar::BuiltinCalendars` | 3 | struct | the built-in provider (Gregorian) | `occur::BuiltinCalendars`, `occur::calendar::BuiltinCalendars` |
| `occur::spec::calendar::Gregorian` | 3 | struct | the Gregorian calendar | `occur::Gregorian`, `occur::calendar::Gregorian` |
| `occur::spec::calendar::CalDate` | 3 | struct | a date in a calendar | `occur::CalDate`, `occur::calendar::CalDate` |
| `occur::spec::calendar::CalResult` | 3 | type | a calendar result | `occur::CalResult`, `occur::calendar::CalResult` |
| `occur::spec::calendar::OutOfRange` | 3 | struct | a date outside a calendar's range | `occur::OutOfRange`, `occur::calendar::OutOfRange` |
| `occur::spec::calendar::CldrCalendar` | 3 | struct | one CLDR calendar name and its aliases | `occur::calendar::CldrCalendar` |
| `occur::spec::calendar::CLDR_CALENDARS` | 3 | const | the CLDR calendar names | `occur::calendar::CLDR_CALENDARS` |
| `occur::spec::calendar::GREGORIAN_YEARS` | 3 | const | the Gregorian calendar's years | `occur::calendar::GREGORIAN_YEARS` |
| `occur::spec::calendar::canonical_rscale` | 3 | fn | the canonical name of an RSCALE value | `occur::calendar::canonical_rscale` |
| `occur::spec::calendar::resolve` | 3 | fn | the calendar for an RSCALE value | `occur::calendar::resolve` |
| `occur::spec::InferencePolicy` | 3 | enum | missing rule parts from DTSTART: ADR-0024 or RFC 8984 §4.3.3.1 | new |
| `occur::spec::codec::RecurParts` | 3 | struct | RECUR parts, for the codecs | `occur::codec::RecurParts` |
| `occur::spec::codec::jcal::Json` | 3 | enum | a JSON value | `occur::codec::jcal::Json` |
| `occur::spec::codec::jcal::to_jcal` | 3 | fn | RRULE to jCal | `occur::codec::jcal::to_jcal` |
| `occur::spec::codec::jcal::to_jcal_property` | 3 | fn | RRULE to a jCal property | `occur::codec::jcal::to_jcal_property` |
| `occur::spec::codec::jcal::from_jcal` | 3 | fn | jCal to RRULE | `occur::codec::jcal::from_jcal` |
| `occur::spec::codec::jcal::to_json` | 3 | fn | RECUR parts to JSON | `occur::codec::jcal::to_json` |
| `occur::spec::codec::jcal::from_json` | 3 | fn | JSON to RECUR parts | `occur::codec::jcal::from_json` |
| `occur::spec::codec::jscal::to_jscal` | 3 | fn | RRULE to an RFC 8984 RecurrenceRule object | new |
| `occur::spec::codec::jscal::to_jscal_json` | 3 | fn | a `Rule` to an RFC 8984 RecurrenceRule `Json` value | new |
| `occur::spec::codec::jscal::to_jscal_json_for` | 3 | fn | a `Rule` with its DTSTART to an RFC 8984 RecurrenceRule `Json` value (a UTC UNTIL in DTSTART's zone) | new |
| `occur::spec::codec::jscal::from_jscal` | 3 | fn | an RFC 8984 RecurrenceRule object to RRULE | new |
| `occur::spec::codec::jscal::from_jscal_json` | 3 | fn | an RFC 8984 RecurrenceRule `Json` value to a `Rule` | new |
| `occur::spec::codec::xcal::to_xcal` | 3 | fn | RRULE to xCal | `occur::codec::xcal::to_xcal` |
| `occur::spec::codec::xcal::from_xcal` | 3 | fn | xCal to RRULE | `occur::codec::xcal::from_xcal` |
| `occur::spec::codec::xcal::NS` | 3 | const | the xCal namespace | `occur::codec::xcal::NS` |
| `occur::spec::raw::RawOccurrence` | 3 | struct | one instance as key, local time and offset, with no jiff value | new |
| `occur::spec::raw::RawIter` | 3 | struct | the set in order as raw parts (`iter_parts`) | new |
| `occur::spec::raw::RawKeys` | 3 | struct | the set's keys in order (`iter_keys`) | new |
| `occur::spec::vtimezone::VTimeZone` | 3 | struct | a parsed VTIMEZONE | `occur::vtimezone::VTimeZone` |
| `occur::spec::vtimezone::Observance` | 3 | struct | a STANDARD or DAYLIGHT observance | `occur::vtimezone::Observance` |
| `occur::spec::vtimezone::MAX_ONSETS` | 3 | const | the VTIMEZONE onset bound | `occur::vtimezone::MAX_ONSETS` |
| `occur::spec::value::parse_date` | 3 | fn | parse a raw DATE | `occur::value::parse_date` |
| `occur::spec::value::parse_date_time_raw` | 3 | fn | parse a raw DATE-TIME | `occur::value::parse_date_time_raw` |
| `occur::spec::range::MAX_CIVIL` | 3 | const | the last supported civil time | `occur::range::MAX_CIVIL` |
| `occur::spec::range::MAX_YEAR` | 3 | const | the last supported year | `occur::range::MAX_YEAR` |
| `occur::spec::range::max_instant` | 3 | fn | the last supported instant | `occur::range::max_instant` |

## Python (`occur` package)

The Python package (`crates/occur-py`; experimental, unpublished) follows
the same layers (amendment A-PD 4): its first documented call is Layer 1,
`occur.parse(rule, dtstart)` with DTSTART required, and options are
keyword arguments. It calls the internal crate `occur-bindings-core`, never
`occur-ffi`. These rows are not part of the Rust table above and are not
checked by `every_public_item_is_in_the_layer_table`; the stubs
(`python/occur/__init__.pyi`) are checked by mypy and pyright through
`scripts/py_test.sh`, and `tests/test_docs.py` checks that every name of
`occur.__all__` has a row below.

| Python | Layer | Kind | What | Rust counterpart |
|---|---|---|---|---|
| `occur.parse` | 1 | function | one RRULE and its DTSTART; iterate the result; keyword options `compat`, `gap`, `step_budget`, `limit`, `ignore_unknown` | `occur::parse` |
| `occur.OccurError` | 1 | exception | every error (a `ValueError`); `str(e)` is one line, `e.details()` the rest | `occur::Error` |
| `occur.RecurrenceSet` | 2 | class | DTSTART, RRULE, RDATE, EXDATE content lines and overrides; `__iter__`, `iter_rev`, `instances`, `after`, `before`, `between` (with `inc`), `nth`, `nth_or_end`, `end_reason`, `in`, `with_override`, `overrides`, `dtstart`, `compat`, `step_budget`, `limit`, `to_text`, `to_ics` | `occur::sets::RecurrenceSet` |
| `occur.Instance` | 2 | named tuple | an instance with its RECURRENCE-ID | `occur::sets::Instance` |
| `occur.Override` | 2 | named tuple | a RECURRENCE-ID override | `occur::sets::Override` |
| `occur.RuleError`, `occur.InvalidValueError`, `occur.UnsupportedError`, `occur.UnboundedError`, `occur.OutOfRangeError`, `occur.StepBudgetExceeded`, `occur.LimitExceeded`, `occur.UsageError` | 2 | exception | the kinds of an error, for `except` | `occur::ErrorKind` |
| `occur.COMPAT_PRESETS` | 2 | tuple | the compatibility preset names | `occur::options::Compat` |
| `occur.DEFAULT_STEP_BUDGET` | 2 | int | the default step budget | `occur::options::DEFAULT_STEP_BUDGET` |
| `occur.DEFAULT_COLLECTION_LIMIT` | 2 | int | the default limit of `between` | `occur::options::DEFAULT_COLLECTION_LIMIT` |
| `occur.rule_to_text` | 2 | function | an RRULE in English (English only) | `occur::builder::Rule::to_text` |
| `occur.tzdb_version` | 2 | function | the bundled tz database version | `occur::tz::tzdb_version` |
| `occur.dateutil.rrule`, `occur.dateutil.rruleset`, `occur.dateutil.rrulestr` | 2 | class, function | drop-in replacements for `dateutil.rrule` (also importable from `occur`) | the `dateutil` preset |
| `occur.to_jcal`, `occur.from_jcal`, `occur.to_xcal`, `occur.from_xcal` | 3 | function | RECUR value codecs | `occur::spec::codec` |

## JavaScript (`crates/occur-wasm` package)

The JavaScript package (`crates/occur-wasm`; experimental, unpublished;
its npm name is the one `"name"` setting in `package.json` and is not
decided) follows the same layers (amendment A-PD 4): its first documented
call is Layer 1, `parse(rule, dtstart)` with DTSTART required, and
advanced options are one object. It calls the internal crate
`occur-bindings-core`, never `occur-ffi`. These rows are not part of the
Rust table above and are not checked by
`every_public_item_is_in_the_layer_table`; `js/index.d.ts` declares them,
`tsc --strict` checks `tests/typecheck_sample.ts` against it, and a
`node:test` case checks that both entries export exactly the declared
names (`scripts/wasm_test.sh`). `tests/docs.test.mjs` checks that every
export of the Node entry has a row below, except the two names that start
with `_` (`_install`, `_internal`), which wire the module files together,
are not declared in `index.d.ts` and are not API.

| JavaScript | Layer | Kind | What | Rust counterpart |
|---|---|---|---|---|
| `parse` | 1 | function | one RRULE and its DTSTART (a DTSTART string, an RFC 9557 string, a `Date` or a Temporal value); iterate the result; options object `{ compat, gap, stepBudget, limit, ignoreUnknown }` | `occur::parse` |
| `OccurError` | 1 | class | every error: `kind`, a one-line `message`, `details` (`message`, `property`, `position`, `rfc`) | `occur::Error` |
| `Occurrence` | 1 | class | one instance: `iso`, `key`, `epochMs`, `offsetSeconds`, `zone`, civil fields, `toDate()`, `toTemporal()` | `occur::Occurrence` |
| `init`, `initSync` | 1 | function | load the WebAssembly module (browser and worker entry; no-ops in Node) | none |
| `RecurrenceSet` | 2 | class | DTSTART, RRULE, RDATE, EXDATE content lines and overrides; `[Symbol.iterator]`, `iterRev`, `instances`, `toArray`, `after`, `before`, `between` (with `inc`), `contains`, `nth`, `nthOrEnd`, `endReason`, `withOverride`, `overrides`, `dtstart`, `kind`, `compat`, `stepBudget`, `limit`, `toText`, `toICS`, `free` | `occur::sets::RecurrenceSet` |
| `compatPresets` | 2 | function | the compatibility preset names | `occur::options::Compat` |
| `defaultStepBudget` | 2 | function | the default step budget | `occur::options::DEFAULT_STEP_BUDGET` |
| `defaultCollectionLimit` | 2 | function | the default limit of `between` and `toArray` | `occur::options::DEFAULT_COLLECTION_LIMIT` |
| `ruleToText` | 2 | function | an RRULE in English (English only) | `occur::builder::Rule::to_text` |
| `tzdbVersion` | 2 | function | the bundled tz database version | `occur::tz::tzdb_version` |
| `RRule`, `RRuleSet`, `rrulestr`, `Frequency`, `Weekday`, `datetime` | 2 | class, function, enum | an rrule.js-style drop-in, read with the `rrule-js` preset | the `rrule-js` preset |
| `toJcal`, `fromJcal`, `toXcal`, `fromXcal` | 3 | function | RECUR value codecs | `occur::spec::codec` |

## C (`crates/occur-ffi`)

The C ABI (`crates/occur-ffi`; experimental, unpublished; ABI version 4)
follows the same layers (amendment A-PD 4): its first documented call is
Layer 1, `occur_parse(rule, dtstart, opts, &set)` with DTSTART required,
and advanced options are one `OccurOptions` handle. It calls the internal
crate `occur-bindings-core`. These rows are not part of the Rust table
above and are not checked by `every_public_item_is_in_the_layer_table`;
`include/occur.h` is generated from the crate by cbindgen and checked by
`scripts/gen_c_header.sh --check`, `tests/c/abi_test.c` calls every
function (`scripts/c_smoke.sh`), and `tests/repo_policy.rs`
(`every_c_name_is_in_the_layer_table`) checks that every function and
constant of `occur.h` has a row below.

| C | Layer | Kind | What | Rust counterpart |
|---|---|---|---|---|
| `occur_parse` | 1 | function | one RRULE and its DTSTART into a new `OccurSet` (status code; `opts` may be NULL) | `occur::parse` |
| `occur_iter_new`, `occur_iter_next`, `occur_iter_next_string`, `occur_iter_free` | 1 | function | iterate a set: `OccurInstance` structs or RFC 3339 text in a caller buffer | `occur::sets::RecurrenceSet::iter` |
| `occur_set_free` | 1 | function | free a set | none |
| `occur_last_error_message` | 1 | function | the last error on this thread as one line | `occur::Error` (`Display`) |
| `OccurSet`, `OccurIter`, `OccurInstance` | 1 | type | the set and iterator handles; one instance (key, kind, offset, wall-clock fields) | `occur::sets::RecurrenceSet`, `occur::Occurrence` |
| `OCCUR_OK`, `OCCUR_SOME`, `OCCUR_NONE`, `OCCUR_ERR_*`, `OCCUR_STRING_ERR` | 1 | constant, macro | status codes | `occur::ErrorKind` |
| `OccurOptions`, `occur_options_new`, `occur_options_set_compat`, `occur_options_set_gap`, `occur_options_set_step_budget`, `occur_options_set_limit`, `occur_options_set_ignore_unknown`, `occur_options_free` | 2 | type, function | the options builder (preset and gap by name) | `occur::options::Options` |
| `occur_set_parse` | 2 | function | DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE content lines | `occur::sets::RecurrenceSet::parse_with` |
| `occur_set_add_override` | 2 | function | move or cancel an instance (RECURRENCE-ID) | `occur::sets::RecurrenceSet::with_override` |
| `occur_set_iter_rev`, `occur_iter_end_reason` | 2 | function | reverse iteration; why an iterator ended (`OCCUR_END_*`) | `occur::sets::RecurrenceSet::iter_rev`, `occur::query::EndReason` |
| `occur_set_between`, `occur_set_between_instances`, `OccurInstancePair` | 2 | function, type | `lo <= key < hi` into a caller array, up to the collection limit; with RECURRENCE-IDs | `occur::sets::RecurrenceSet::between_keys_limited`, `between_instances_limited` |
| `occur_set_after`, `occur_set_before`, `occur_set_contains` | 2 | function | the first instance after, the last before (`inclusive` flag), membership | the dateutil-style queries of `occur-bindings-core` |
| `occur_set_nth`, `occur_set_nth_or_end` | 2 | function | the n-th instance, or why the set ends first | `occur::sets::RecurrenceSet::nth_or_end` |
| `occur_set_dtstart`, `occur_parse_key` | 2 | function | DTSTART as an instance; the key of a DTSTART-style string | `occur::sets::parse_dtstart` |
| `occur_rule_to_text`, `occur_set_to_ics`, `occur_string_free` | 2 | function | an RRULE in English (English only); the set as content lines; free a returned string | `occur::builder::Rule::to_text`, `occur::sets::RecurrenceSet::to_ics_lines` |
| `occur_last_error_code`, `occur_last_error_kind`, `occur_last_error_detail`, `occur_last_error_property`, `occur_last_error_position`, `occur_last_error_rfc`, `occur_last_error_clear` | 2 | function | the rest of the last error on this thread | `occur::Error::details` |
| `occur_abi_version`, `OCCUR_ABI_VERSION`, `occur_tzdb_version`, `occur_default_collection_limit`, `occur_default_step_budget` | 2 | function, constant | the ABI version (4), the bundled tz database version, the defaults | `occur::tz::tzdb_version`, `occur::options::DEFAULT_COLLECTION_LIMIT`, `occur::options::DEFAULT_STEP_BUDGET` |
| `OCCUR_END_*`, `OCCUR_DATE`, `OCCUR_FLOATING`, `OCCUR_UTC`, `OCCUR_ZONED` | 2 | constant | end reasons; value kinds | `occur::query::EndReason`, `occur::Occurrence` |
