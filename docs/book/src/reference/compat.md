<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Compatibility policies and presets

Occur is strict by default: RFC 5545 with RFC 7529 and verified erratum
4271. Where another library reads a recurrence differently, and the
difference is a documented reading rather than a bug, Occur can read it that
way too, one opt-in policy at a time. A preset bundles the policies one
library needs. Nothing here changes the default: with no policy, every
answer is the same as before the policies existed (the frozen corpus test
and the independent oracle check this).

The policies are fields of `occur::options::Compat` (Layer 2), passed with
`Options::with_compat`; `Rule::parse_with` and `RecurrenceSet::parse_with`
read them. On the command line, `--compat NAME` picks a preset.

```rust
use occur::options::{Compat, Options};
use occur::sets::RecurrenceSet;

let text = "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2";
let opts = Options::default().with_compat(Compat::dateutil());
let set = RecurrenceSet::parse_with(text, &opts)?;
// python-dateutil drops the Thursday DTSTART the rule does not produce.
assert_eq!(set.iter()?.next().unwrap().to_string(), "2026-01-05T09:00:00");
# Ok::<(), occur::Error>(())
```

```console
$ occur --compat dateutil --dtstart 20260101T090000 --rrule 'FREQ=WEEKLY;BYDAY=MO;COUNT=3'
2026-01-05T09:00:00
2026-01-12T09:00:00
2026-01-19T09:00:00
$ occur --compat rfc8984 --dtstart 20140430T080000 --rrule 'FREQ=YEARLY;BYMONTHDAY=-1;COUNT=3'
2014-04-30T08:00:00
2015-04-30T08:00:00
2016-04-30T08:00:00
$ occur --to-jscal 'FREQ=MONTHLY;BYDAY=-1FR;COUNT=3'
{"@type":"RecurrenceRule","frequency":"monthly","byDay":[{"@type":"NDay","day":"fr","nthOfPeriod":-1}],"count":3}
```

`Options::with_gap` and `Options::with_multiple_rrules` change one field of
the `Compat` value and nothing else, so they apply on top of a preset in
either order; `with_compat` replaces every field, including those two.

## The policies

| Field (`Compat::with_*`) | Default | Opt-in | Decision |
|---|---|---|---|
| `dtstart` | `DtstartPolicy::Always`: DTSTART is the first instance and counts toward COUNT | `OnlyIfMatching`: DTSTART is an instance only when the rule produces it, and COUNT counts only produced instances. A set with no RRULE keeps DTSTART (RFC 5545 §3.8.5.3: DTSTART and the RDATEs) | ADR-0009 |
| `inference` (`occur::spec::InferencePolicy`, Layer 3) | `Rfc5545`: no month or weekday is taken from DTSTART once the rule has a day-level part | `Rfc8984`: RFC 8984 §4.3.3.1 rule 3 for YEARLY without BYYEARDAY (DTSTART's month for BYMONTHDAY without BYMONTH or BYWEEKNO; DTSTART's weekday for BYWEEKNO without BYDAY or BYMONTHDAY) | ADR-0024 |
| `leap_second` | `ReadAs59`: BYSECOND=60 is second 59 | `NoSecond60`: BYSECOND=60 matches no second | ADR-0025 |
| `until` | `Strict`: UNTIL has DTSTART's value type | `LocalInStartZone` (RFC 8984: a floating UNTIL is local time in DTSTART's zone); `Lenient` (also a UTC UNTIL with a floating DTSTART, a DATE UNTIL with a DATE-TIME DTSTART, a UTC UNTIL with a DATE DTSTART) | ADR-0012 |
| `exrule` | `Reject` | `Exclude`: subtract each EXRULE's instances (RFC 2445, RFC 8984 `excludedRecurrenceRules`); an EXRULE never has a DTSTART it does not produce | ADR-0029 |
| `empty_parts` | `Reject`: `;;` or a leading or trailing `;` is an error | `Ignore`: skip empty parts (an empty value is still an error) | ADR-0029 |
| `rscale_skip_without_rscale` | `false`: SKIP without RSCALE is an error (RFC 7529 §4) | `true`: read it as `RSCALE=GREGORIAN` (RFC 8984: `rscale` defaults to `"gregorian"`) | ADR-0029 |
| `week` | `WeekPolicy::CalendarYear`: the YEARLY period is the calendar year, INTERVAL counts calendar years (decided 2026-12-03) | `WeekNumberingYear`: FREQ=YEARLY with BYWEEKNO counts its periods in week-numbering years from the one holding DTSTART (the ISO 8601 week-year when WKST is MO), as libical and Ical.Net do; BYSETPOS selects within that period; other rules are unchanged | ADR-0023 |
| `gap` (`Options::with_gap`) | `GapPolicy::Shift` | `Skip`: drop a nonexistent local time | ADR-0005 |
| `multiple_rrules` (`Options::with_multiple_rrules`) | `MultipleRrules::Reject` | `Union`: the union of every RRULE | ADR-0038 |

Under `OnlyIfMatching`, for a set with an EXRULE, and for a YEARLY rule
with BYWEEKNO under `WeekNumberingYear`, `nth`, `contains` and `between`
take the step-budgeted walk instead of the closed forms (ADR-0036). The other policies change the rule's plan itself (its implied
parts, its seconds, its UNTIL bound), which the closed forms read like any
other plan. The `compat` fuzz target compares `nth` and `between` with
iteration under every preset and every single policy.

## The presets

The contents follow the shipmonk/rrule corpus README's list of where its
sources differ, as far as Occur implements each difference.

| Preset | `dtstart` | `inference` | `until` | `exrule` | `multiple_rrules` | Other |
|---|---|---|---|---|---|---|
| `strict()` (default) | Always | Rfc5545 | Strict | Reject | Reject | |
| `libical()` | OnlyIfMatching | Rfc8984 | Lenient | Exclude | Union | `empty_parts: Ignore`, `week: WeekNumberingYear` |
| `dateutil()` | OnlyIfMatching | Rfc5545 | Lenient | Exclude | Union | |
| `rust_rrule()` | OnlyIfMatching | Rfc5545 | Lenient | Exclude | Union | |
| `rrule_js()` | OnlyIfMatching | Rfc5545 | Lenient | Exclude | Union | |
| `shipmonk()` | Always | Rfc8984 | Strict | Reject | Reject | `leap_second: NoSecond60`, `rscale_skip_without_rscale` |
| `rfc8984()` | Always | Rfc8984 | LocalInStartZone | Exclude | Union | `leap_second: NoSecond60`, `rscale_skip_without_rscale` |

`rust_rrule()` and `rrule_js()` are the same as `dateutil()`: both libraries
port python-dateutil's algorithm, and the one point where rust-rrule
differs in the corpus (the duplicate hourly instance in a DST gap) is not
implemented (below). They are separate names so that a later policy can
change one without changing the others. Every preset keeps the default
`GapPolicy::Shift`.

## The shipmonk/rrule corpus under each preset

`tools/shipmonk-corpus/score.py` runs every case of the corpus (commit
`7d02138`, 1,988 cases with the JSCalendar reference) through the `occur`
CLI under each preset, with no rewrite of the case: a case passes only when
the output is exactly the source's (or the input is rejected where the
source rejects it). Before the policies existed every preset name gave the
default's 603 passes. After:

| Source | Cases | `strict` | `libical` | `dateutil` | `rust-rrule` | `rrule-js` | `shipmonk` | `rfc8984` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| python-dateutil | 245 | 54 | 185 | 189 | 189 | 189 | 54 | 56 |
| python-dateutil, invalid rules | 15 | 9 | 8 | 8 | 8 | 8 | 9 | 8 |
| ical.js (MPL-2.0) | 115 | 48 | 113 | 112 | 112 | 112 | 49 | 49 |
| Ical.Net | 83 | 60 | 77 | 70 | 70 | 70 | 64 | 64 |
| Ical.Net, invalid rules | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| JSCalendar reference | 1000 | 0 | 0 | 0 | 0 | 0 | 1000 | 1000 |
| lib-recur, invalid rules | 32 | 32 | 29 | 32 | 32 | 32 | 32 | 32 |
| libical (MPL-2.0) | 191 | 124 | 183 | 166 | 166 | 166 | 128 | 128 |
| libical known bugs | 6 | 1 | 6 | 5 | 5 | 5 | 2 | 2 |
| Mozilla (MPL-2.0) | 35 | 23 | 24 | 23 | 23 | 23 | 24 | 24 |
| php-rrule, invalid rules | 66 | 66 | 62 | 62 | 62 | 62 | 66 | 65 |
| pycalendar | 15 | 11 | 14 | 14 | 14 | 14 | 11 | 11 |
| RFC 5545 examples | 42 | 42 | 42 | 42 | 42 | 42 | 42 | 42 |
| RFC 7529 examples | 5 | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| rust-rrule | 44 | 43 | 44 | 44 | 44 | 44 | 43 | 43 |
| sabre/vobject | 93 | 87 | 76 | 75 | 75 | 75 | 88 | 89 |
| **Total** | **1,988** | **603** | **866** | **845** | **845** | **845** | **1,615** | **1,616** |

The vendored sources (MIT, BSD-3-Clause, Apache-2.0) are frozen per preset
by `crates/occur-icu/tests/corpus_compat.rs`; the MPL-2.0 sets (libical,
Mozilla, ical.js) are scored from a checkout only. A preset can lose cases
of another source: `libical()` accepts the three empty-part rules that
lib-recur lists as invalid, because libical accepts them too. Its
`week: WeekNumberingYear` gains the six cases that count INTERVAL in
week-numbering years (three Ical.Net, three libical) and loses
`libical-140` and `libical-141` (libical issue 1223): with DTSTART on
Sunday 3 January 2027, in week 53 of 2026, libical takes 2027 as the
first period there, but 2009 for DTSTART 2 January 2010 in `libical-149`.
No single reading gives both, so the policy counts from DTSTART's
week-numbering year throughout.

Taking for each source the preset that passes most of its cases, 97 cases
still differ. Each has a reason in
[incompatibilities.md](../incompatibilities.md#what-the-presets-do-not-emulate).

## Not implemented

These policies are in the end-state specification and are not implemented:

- `GapEmission::DuplicatePreGap` (python-dateutil and rust-rrule return the
  instant of a nonexistent hourly time twice). Emitting it would give two
  instances one key, which breaks the one-member-per-key invariant that
  `nth`, `between`, `contains`, EXDATE and overrides rely on.
- A lenient `MustNotPolicy` (accept the rule parts RFC 5545 says MUST NOT
  appear with a frequency, as python-dateutil does). It needs a meaning for
  every N/A cell of the RFC 5545 expand/limit table, which the RFC does not
  give.
- `SetPosPolicy` (python-dateutil selects BYSETPOS only from DTSTART on in
  the first WEEKLY period). Not emulated.

## JSCalendar RecurrenceRule objects

`occur::spec::codec::jscal` (Layer 3) converts one RFC 8984 §4.3.3
`RecurrenceRule` object to and from an RRULE value; `occur --to-jscal` and
`occur --from-jscal` do the same on the command line. It reads no
JSCalendar `Event` or `Task`. `until` is a `LocalDateTime` read in the
event's `timeZone` (RFC 8984 §4.3.3), which is DTSTART's zone: given the
DTSTART line before the RRULE (or through `to_jscal_json_for`), `to_jscal`
writes a UTC UNTIL as the local time of that instant in DTSTART's zone
(`Etc/UTC` digits for a UTC DTSTART). With a floating or DATE DTSTART, or
with no DTSTART, there is no time zone and a UTC UNTIL is rejected. This
is deliberate (owner decision of 2026-12-03): a bare RRULE with a UTC UNTIL
has no zone to convert into, so `to_jscal` does not guess one. An
UNTIL in the second pass of a repeated hour gets the local time both passes
share, which reads back as the first pass. A DATE UNTIL becomes midnight of
that day.

```console
$ occur --to-jscal $'DTSTART;TZID=America/New_York:20260301T090000\nRRULE:FREQ=DAILY;UNTIL=20260310T130000Z'
{"@type":"RecurrenceRule","frequency":"daily","until":"2026-03-10T09:00:00"}
```
 A decoded rule is read as RFC 8984 says under
`Compat::rfc8984()`.
