<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Where Occur's answers differ from other libraries

Every item below has a command you can run and the output it gave when this
page was written (December 2026). `occur` is the CLI built from this
tree (`cargo build --release -p occur-cli`, binary `target/release/occur`).

## libical 3.0.20

`tools/libical-diff/run.sh` expands 600 random floating rules (seed 7, first
12 instances each) with Occur and with libical 3.0.20 and classifies every
disagreement ([verification/libical-diff.txt](verification/libical-diff.txt)):

| Outcome | Rules |
|---|---|
| Same instances | 146 |
| Differ only because libical drops a DTSTART that does not match the rule (next section) | 347 |
| Differ otherwise, each traced to an ADR (22 checked on the outputs, 6 by rule shape) | 28 |
| Occur rejects the rule (a typed error, ADR-0029) | 19 |
| libical errors | 60 |
| Total | 600 |

So of the 521 rules where both produced output, 493 agree once the DTSTART
convention is taken into account. The 28 other differences come from the
week-numbering rules of BYWEEKNO (ADR-0023), which parts are derived from
DTSTART (ADR-0024), BYSETPOS ordering (ADR-0027) and WEEKLY periods
(ADR-0049); the per-rule classification is in
`docs/verification/libical-diff.txt`.

## DTSTART is always the first instance

RFC 5545 §3.8.5.3: "The "DTSTART" property defines the first instance in
the recurrence set. The "DTSTART" property value SHOULD be synchronized with
the recurrence rule, if specified. The recurrence set generated with a
"DTSTART" property value not synchronized with the recurrence rule is
undefined." Occur makes DTSTART instance 0 and counts it toward COUNT
([ADR-0009](adr/0009-dtstart-first-instance.md)); libical and python-dateutil
drop a DTSTART the rule does not match.

```console
$ occur --dtstart 20260101T090000 --rrule 'FREQ=WEEKLY;BYDAY=MO;COUNT=3'
2026-01-01T09:00:00
2026-01-05T09:00:00
2026-01-12T09:00:00
$ target/libical_expand 20260101T090000 'FREQ=WEEKLY;BYDAY=MO;COUNT=3' 5
2026-01-05T09:00:00
2026-01-12T09:00:00
2026-01-19T09:00:00
```

(`target/libical_expand` is built by `tools/libical-diff/run.sh`.)
1 January 2026 is a Thursday. python-dateutil gives the same three Mondays as
libical (last block of the script output in the next section).

This is the largest single source of disagreement in the
[shipmonk/rrule corpus](#the-shipmonkrrule-corpus): 221 cases from
python-dateutil, ical.js, libical, Ical.Net, pycalendar and rust-rrule drop a
non-matching DTSTART, and every one of them matches Occur once that policy
is emulated. RFC 5545 leaves these sets undefined, so ADR-0009 stands; Occur
0.1.x documents the difference and adds no option for it.

## DST gaps: GapPolicy against python-dateutil

Occur's default `GapPolicy::Shift` reads a local time in a spring-forward gap
with the offset from before the gap (RFC 5545 §3.3.5 and erratum 4271), so
02:30 becomes 03:30 EDT; `GapPolicy::Skip` (`--gap skip`) drops it
([ADR-0005](adr/0005-gap-policy-shift-default.md)). A recurrence set holds
each instant once.

The dateutil documentation says that "recurrence instances falling on invalid
dates and times are ignored rather than coerced". With python-dateutil 4.0.0
and Python's `zoneinfo`, that is not what happens for a nonexistent local
time: [`tools/compat/dateutil_gap.py`](../tools/compat/dateutil_gap.py) prints

```console
$ python3 -m pip install python-dateutil
$ python3 tools/compat/dateutil_gap.py
python-dateutil 4.0.0
DAILY at 02:30 from 2026-03-07 (02:30 on 03-08 does not exist):
  2026-03-07T02:30:00-05:00  ->  2026-03-07T07:30:00Z
  2026-03-08T02:30:00-05:00  ->  2026-03-08T07:30:00Z
  2026-03-09T02:30:00-04:00  ->  2026-03-09T06:30:00Z
  2026-03-10T02:30:00-04:00  ->  2026-03-10T06:30:00Z
HOURLY from 2026-03-08 00:00 (02:00 does not exist):
  2026-03-08T00:00:00-05:00  ->  2026-03-08T05:00:00Z
  2026-03-08T01:00:00-05:00  ->  2026-03-08T06:00:00Z
  2026-03-08T02:00:00-05:00  ->  2026-03-08T07:00:00Z
  2026-03-08T03:00:00-04:00  ->  2026-03-08T07:00:00Z
  2026-03-08T04:00:00-04:00  ->  2026-03-08T08:00:00Z
WEEKLY;BYDAY=MO from Thursday 2026-01-01 (DTSTART does not match):
  2026-01-05T09:00:00  ->  2026-01-05T09:00:00Z
  2026-01-12T09:00:00  ->  2026-01-12T09:00:00Z
  2026-01-19T09:00:00  ->  2026-01-19T09:00:00Z
```

- DAILY: dateutil keeps the nonexistent 02:30 of 8 March, with the EST offset
  (`02:30:00-05:00`), which is 07:30 UTC. Occur's Shift gives the same instant
  written as 03:30 EDT; Occur's Skip drops the day.
- HOURLY: dateutil returns 07:00 UTC twice (the nonexistent 02:00 with the EST
  offset, then 03:00 EDT). Occur returns it once.

```console
$ occur --dtstart TZID=America/New_York:20260307T023000 --rrule 'FREQ=DAILY;COUNT=4'
2026-03-07T02:30:00-05:00[America/New_York]
2026-03-08T03:30:00-04:00[America/New_York]
2026-03-09T02:30:00-04:00[America/New_York]
2026-03-10T02:30:00-04:00[America/New_York]
$ occur --dtstart TZID=America/New_York:20260307T023000 --rrule 'FREQ=DAILY;COUNT=4' --gap skip
2026-03-07T02:30:00-05:00[America/New_York]
2026-03-09T02:30:00-04:00[America/New_York]
2026-03-10T02:30:00-04:00[America/New_York]
2026-03-11T02:30:00-04:00[America/New_York]
$ occur --dtstart TZID=America/New_York:20260308T000000 --rrule 'FREQ=HOURLY;COUNT=5'
2026-03-08T00:00:00-05:00[America/New_York]
2026-03-08T01:00:00-05:00[America/New_York]
2026-03-08T03:00:00-04:00[America/New_York]
2026-03-08T04:00:00-04:00[America/New_York]
2026-03-08T05:00:00-04:00[America/New_York]
```

## The rrule crate (rust-rrule 0.14.0)

`crates/occur-bench` runs the same queries on both libraries and compares the
instants ([benchmark-rrule.md](benchmark-rrule.md)):

```console
$ cargo run --release -p occur-bench --bin compare
agree   list daily (1000): 1000 values
agree   list weekly BYDAY (1000): 1000 values
agree   list monthly BYSETPOS (500): 500 values
DIFFER  list yearly BYWEEKNO (200): occur 200 values, rrule 200 values, 126 positions differ, first at Some(74)
        occur 4114242000 (2100-05-17T13:00:00Z), rrule 4114245600 (2100-05-17T14:00:00Z)
DIFFER  list zoned DST-crossing hourly (1000): occur 1000 values, rrule 1000 values, 973 positions differ, first at Some(27)
        occur 1772956800 (2026-03-08T08:00:00Z), rrule 1772953200 (2026-03-08T07:00:00Z)
agree   nth daily [10000]: 1 values
agree   nth weekly BYDAY [5000]: 1 values
agree   between daily [1898571600, 1901246400): 31 values
agree   between zoned DST-crossing hourly [1825545600, 1825632000): 23 values
2 queries differ
```

- **After 2099 in New York.** rrule takes its time zones from chrono-tz
  0.10.4, whose prebuilt New York table ends with the transition at Unix
  4097214000 (2099-11-01). From then on rrule stays on EST, so
  2100-05-17 09:00 is 14:00 UTC there and 13:00 UTC (EDT) in Occur, which
  applies the tz database's rule for future years through jiff. All 126
  instances from 2100 on differ by that hour; the 74 before agree.
- **The hourly spring-forward gap.** Both put the nonexistent 02:00 at
  07:00 UTC, the same instant as 03:00 EDT. rrule returns that instant twice
  (indexes 26 and 27); Occur returns it once, so from index 27 on Occur is one
  instance ahead.

## Chinese and Dangi dates after 2100

Occur's Chinese and Dangi calendars are ICU4X's. Up to 2100 ICU4X uses a
precomputed table, and Occur's New Years and leap months agree with sxtwl
for every year from 1901; after 2100 ICU4X calculates, and 72 of 100 New
Years agree with sxtwl in 2101..2200, the first difference being 2104
([ADR-0058](adr/0058-chinese-calendar-after-2100.md),
[verification/calendar-crosscheck.txt](verification/calendar-crosscheck.txt)):

```console
$ occur --dtstart VALUE=DATE:21030601 --rrule 'RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=3'
2103-06-01
2104-01-27
2105-02-14
```

sxtwl puts New Year 2104 on 2104-01-28, one day after Occur's 2104-01-27.
Occur treats Chinese and Dangi dates after 2100 as an approximation, not an
astronomical result.

## Islamic calendars

RFC 7529 names calendars by their CLDR identifiers. Occur supports the
deterministic Hijri calendars ICU4X provides: `islamic-civil` (also spelled
`islamicc`), `islamic-tbla` and `islamic-umalqura`. The observational
`islamic` calendar and `islamic-rgsa` depend on moon sightings and have no
deterministic implementation, so a rule using them is an error rather than a
guess:

```console
$ for c in ISLAMIC ISLAMIC-RGSA ISLAMIC-CIVIL ISLAMIC-UMALQURA ISLAMIC-TBLA; do
>   echo "== $c"
>   occur --dtstart VALUE=DATE:20260101 --rrule "RSCALE=$c;FREQ=YEARLY;BYMONTH=9;BYMONTHDAY=1;COUNT=2"
>   echo "exit $?"
> done
== ISLAMIC
occur: unsupported: RSCALE 'ISLAMIC' (CLDR 'islamic') is a known calendar but no provider for it is installed; use occur-icu
exit 2
== ISLAMIC-RGSA
occur: unsupported: RSCALE 'ISLAMIC-RGSA' (CLDR 'islamic-rgsa') is a known calendar but no provider for it is installed; use occur-icu
exit 2
== ISLAMIC-CIVIL
2026-01-01
2026-02-18
exit 0
== ISLAMIC-UMALQURA
2026-01-01
2026-02-18
exit 0
== ISLAMIC-TBLA
2026-01-01
2026-02-17
exit 0
```

The second line of each successful run is 1 Ramadan 1447 (the first is
DTSTART, ADR-0009). `islamic-tbla` counts from the Thursday epoch, one day
before the Friday epoch of `islamic-civil`, so its dates come a day earlier.

## Missing month or weekday: RFC 8984 against ADR-0024

RFC 5545 says information not in the rule comes from DTSTART, but not which
parts count as missing when another day-level part is present. Occur derives
nothing once a day-level part is present ([ADR-0024](adr/0024-dtstart-derived-defaults.md)),
so the expand/limit table applies as written. RFC 8984 (JSCalendar) section
4.3.3.1 step 3 decides two of these cases the other way, for `FREQ=YEARLY`
without `BYYEARDAY`:

- `BYMONTHDAY` with no `BYMONTH` (and no `BYWEEKNO`): RFC 8984 takes the
  month from DTSTART. Occur uses every month.
- `BYWEEKNO` with no `BYDAY` or `BYMONTHDAY`: RFC 8984 takes the weekday
  from DTSTART. Occur uses every day of the selected weeks.

libical, Ical.Net, sabre/vobject, Mozilla and ical.js follow RFC 8984 here;
python-dateutil follows Occur. In the
[shipmonk/rrule corpus](#the-shipmonkrrule-corpus) 58 cases differ for this
reason alone. Occur 0.1.x keeps ADR-0024; an opt-in RFC 8984 mode is
planned for 0.2.0. Until then, write the month or weekday in the rule:

```console
$ occur --dtstart 20140430T080000 --rrule 'FREQ=YEARLY;BYMONTHDAY=-1;COUNT=3'
2014-04-30T08:00:00
2014-05-31T08:00:00
2014-06-30T08:00:00
$ occur --dtstart 20140430T080000 --rrule 'FREQ=YEARLY;BYMONTHDAY=-1;BYMONTH=4;COUNT=3'
2014-04-30T08:00:00
2015-04-30T08:00:00
2016-04-30T08:00:00
```

`BYWEEKNO=-53` is one of these cases. Week -53 exists only in an ISO year
with 53 weeks, where it is week 1, and Occur picks those weeks (libical
instead takes the last week of every year). Without `BYDAY` it returns every
day of them; with the weekday written in, it gives the RFC 8984 result:

```console
$ occur --dtstart 20260101T000000 --rrule 'FREQ=YEARLY;BYWEEKNO=-53;COUNT=5'
2026-01-01T00:00:00
2026-01-02T00:00:00
2026-01-03T00:00:00
2026-01-04T00:00:00
2031-12-29T00:00:00
$ occur --dtstart 20260101T000000 --rrule 'FREQ=YEARLY;BYWEEKNO=-53;BYDAY=TH;COUNT=3'
2026-01-01T00:00:00
2032-01-01T00:00:00
2037-01-01T00:00:00
```

## Empty rule parts

RFC 5545's `recur` grammar has no empty rule part, but Occur 0.1.x skips
them, so `FREQ=DAILY;;COUNT=2` and a leading or trailing `;` parse as if the
empty part were not there ([ADR-0029](adr/0029-strict-parsing.md)). lib-recur
rejects these rules in its strict mode. Occur 0.2.0 will reject them too.

```console
$ occur --dtstart 20260101T090000 --rrule 'FREQ=DAILY;;COUNT=2'
2026-01-01T09:00:00
2026-01-02T09:00:00
```

## The shipmonk/rrule corpus

[shipmonk/rrule](https://github.com/shipmonk-rnd/rrule) 1.0.0 (a PHP library,
MIT) collects about 950 recurrence test cases from eleven other libraries
and the RFC examples, plus a JSCalendar reference expander and a list of
libical bugs. Occur was run against all of it on 2 December 2026, at corpus
commit `7d02138af277eefe95f8751228997f43efb90184` and Occur commit
`d7aee7918dca23e95b8de1afb5f0c62792c7c3a6` (0.1.0), through the `occur`
CLI with its default options (`--union` for the three cases with two
RRULEs). The tools are in
[tools/shipmonk-corpus/](../tools/shipmonk-corpus/run.py). The MIT, BSD-3-Clause
and Apache-2.0 sets are vendored, with their NOTICE and licence files, in
`crates/occur-icu/tests/corpus/shipmonk/`, and
`crates/occur-icu/tests/corpus_shipmonk.rs` fails if Occur's output on any of
those 1,647 cases changes. The MPL-2.0 sets (libical, Mozilla, ical.js) are
run from a checkout and not vendored.

Pass is the source's output (or rejection); fail is a different output;
unsupported is a rule Occur rejects that the source expands.

| Source | Licence | Cases | Pass | Fail | Unsupported |
|---|---|---:|---:|---:|---:|
| RFC 5545 examples | BSD-3-Clause (IETF TLP) | 42 | 42 | 0 | 0 |
| RFC 7529 examples | BSD-3-Clause (IETF TLP) | 5 | 5 | 0 | 0 |
| rust-rrule | MIT | 44 | 43 | 1 | 0 |
| sabre/vobject | BSD-3-Clause | 93 | 87 | 4 | 2 |
| pycalendar | Apache-2.0 | 15 | 11 | 4 | 0 |
| Ical.Net | MIT | 83 | 60 | 12 | 11 |
| libical | MPL-2.0 | 191 | 126 | 30 | 35 |
| Mozilla | MPL-2.0 | 35 | 23 | 8 | 4 |
| ical.js | MPL-2.0 | 115 | 48 | 63 | 4 |
| python-dateutil | Apache-2.0 AND BSD-3-Clause | 245 | 54 | 132 | 59 |
| python-dateutil, invalid rules | Apache-2.0 AND BSD-3-Clause | 15 | 9 | 6 | 0 |
| Ical.Net, invalid rules | MIT | 1 | 1 | 0 | 0 |
| lib-recur, invalid rules | Apache-2.0 | 32 | 29 | 3 | 0 |
| php-rrule, invalid rules | MIT | 66 | 66 | 0 | 0 |
| **Corpus** | | **982** | **604** | **263** | **115** |
| JSCalendar reference | MIT | 1000 | 940 | 60 | 0 |
| libical known bugs | MIT | 6 | 5 | 1 | 0 |

The three RFC 7529 cases that the corpus marks as an unsupported calendar
scale (Chinese, Ethiopic, Hebrew) count as passes: Occur matches the RFC's
own instance lists. The JSCalendar reference writes `SKIP` without `RSCALE`,
which RFC 7529 forbids, so each of its rules was scored with
`RSCALE=GREGORIAN` added. Every fail and unsupported case, by reason, each
confirmed by re-running the case with the difference removed:

| Cases | Reason |
|---:|---|
| 221 | DTSTART policy: the source drops a DTSTART that does not match the rule and does not count it ([below](#dtstart-is-always-the-first-instance), ADR-0009) |
| 58 | Missing month or weekday, RFC 8984 against ADR-0024 ([above](#missing-month-or-weekday-rfc-8984-against-adr-0024)) |
| 14 | `BYSECOND=60` is read as 59 ([ADR-0025](adr/0025-leap-second.md)); the reference finds no second 60 |
| 11 | The corpus itself marks the source's expectation as suspicious (Mozilla counts a non-matching DTSTART on top of COUNT; sabre drops a DST-gap instance, misplaces `BYWEEKNO=-20` and `BYYEARDAY=-366`; pycalendar's weekday for `BYWEEKNO`) |
| 6 | python-dateutil rejects rules that can never match after DTSTART; RFC 5545 allows them, and Occur yields DTSTART only |
| 4 | libical applies `SKIP` to `BYYEARDAY=366`; RFC 7529 applies it to the day of the month only ([ADR-0031](adr/0031-skip-processing-points.md)) |
| 3 | Two RRULEs (opt-in union) together with the DTSTART policy |
| 3 | Empty rule parts accepted ([above](#empty-rule-parts)) |
| 2 | `INTERVAL` with `BYWEEKNO`: libical and Ical.Net count ISO week-numbering years, Occur calendar years |
| 1 | A Chinese leap month after 2100 ([below](#chinese-and-dangi-dates-after-2100)) |
| 1 | `BYWEEKNO=-53` without `BYDAY` (the right weeks, every day of them) |
| 62 | Unsupported: the source accepts a rule RFC 5545 forbids ([ADR-0029](adr/0029-strict-parsing.md)) |
| 47 | Unsupported: `UNTIL` of another value type than DTSTART, mostly UTC with a floating DTSTART (ADR-0029) |
| 4 | Unsupported: `EXDATE;VALUE=DATE` with a DATE-TIME DTSTART ([ADR-0013](adr/0013-exdate-rdate-by-instant.md)) |
| 2 | Unsupported: `EXRULE`, removed in RFC 5545 (ADR-0029) |

On the libical bug list, Occur gives the RFC result for `DAILY` with
`BYSETPOS` beyond the period, for the first day, hour or minute of `HOURLY`,
`MINUTELY` and `SECONDLY` rules, and for `SKIP=FORWARD` with `BYDAY`.

## FAQ

### What is Occur?

Occur is a Rust library and CLI that expands iCalendar recurrence rules
(RRULE, RDATE, EXDATE; RFC 5545) and RFC 7529 RSCALE rules into the list of
recurring events. See [design](DESIGN.md).

### How does Occur handle DST gaps and overlaps?

A local time in a spring-forward gap is shifted using the UTC offset from
before the gap (RFC 5545 erratum 4271), and a Skip mode is opt-in. In a
fall-back overlap Occur uses the first occurrence. See
[ADR-0005](adr/0005-gap-policy-shift-default.md) and
[ADR-0006](adr/0006-fold-first-occurrence.md).

### Does Occur support Chinese, Hebrew or Ethiopic calendars?

Yes. RFC 7529 `RSCALE` and `SKIP` cover the Chinese, Hebrew and Ethiopic
calendars and other non-Gregorian calendars, through ICU4X. Hebrew dates
agree with convertdate and pyluach, and Chinese dates with sxtwl up to 2100.
Chinese dates after 2100 are ICU4X's approximation, not astronomical, and
are not claimed to be correct. See
[ADR-0030](adr/0030-calendars-and-rscale.md) and
[ADR-0058](adr/0058-chinese-calendar-after-2100.md).

### Is Occur RFC 5545 compliant? How is that verified?

All 42 RFC 5545 §3.8.5.3 examples and all RFC 7529 §4.3 examples pass, each
as its own test, and verified errata are applied. A lazy cursor and a
brute-force oracle are cross-checked (they share the parsed plan and the
calendar module, so that check covers the expansion strategy), alongside
Kani proofs, a libical differential and calendar cross-checks; fuzzing adds
robustness evidence. See the [conformance report](CONFORMANCE.md).

### Can I use Occur from Python, JavaScript/WASM or C?

The C ABI, Python and WebAssembly bindings are built on the same Rust core and
live in this repository, but they are experimental, unpublished, and not
supported yet. See
[ADR-0041](adr/0041-bindings.md).

### Does Occur work in no_std?

The core library builds as `no_std` with `alloc`. See
[ADR-0040](adr/0040-no-std-alloc.md).

### What happens with an RRULE that can never match?

Rules that can never match are detected and ended. For Gregorian rules, an
empty span of one full 400-year cycle proves exhaustion. RSCALE rules run to
the end of the supported range. Unbounded rules end at the range end
(Gregorian 9999-12-31, or the last day of an RSCALE calendar's own range when
that comes first, as `calendar_range_end()` reports), which is reported as a
distinct end reason: `end_reason()` on the iterator, a note on standard error
from the CLI that names the actual range end. See
[ADR-0010](adr/0010-termination-400-interval-years.md),
[ADR-0052](adr/0052-supported-range-and-end-reasons.md),
[ADR-0054](adr/0054-rscale-termination.md) and
[ADR-0059](adr/0059-calendar-range-end-per-rule.md).

### How does Occur compare to the rrule crate, python-dateutil or rrule.js?

The [comparison table](#comparison-with-other-recurrence-libraries) lists
language, license, supported properties, RSCALE, VTIMEZONE and DST policy
as each project documents them. A head-to-head run against the rrule crate
on one machine is in [benchmark-rrule.md](benchmark-rrule.md); the sections
above show where the answers differ.

## Comparison with other recurrence libraries

This table compares documented features; every non-Occur cell comes from
that project's own README or documentation (sources below), and "not
documented" means we found no statement there. It reflects their
documentation as checked on 2026-11-30. The DST row also says what the
library was observed to do where we ran it; the commands are in the
[DST gaps](#dst-gaps-gappolicy-against-python-dateutil) section above.

| | Occur | [rrule crate](https://github.com/fmeringdal/rust-rrule) | [python-dateutil rrule](https://dateutil.readthedocs.io/en/stable/rrule.html) | [rrule.js](https://github.com/jkbrzt/rrule) |
|---|---|---|---|---|
| Language | Rust | Rust [^r1] | Python [^d1] | TypeScript [^j1] |
| License | Apache-2.0 | MIT or Apache-2.0 [^r1] | Apache-2.0 or BSD-3-Clause [^d2] | BSD-3-Clause [^j2] |
| RRULE / RDATE / EXDATE | Yes | Yes [^r2] | Yes [^d1] | Yes [^j1] |
| RSCALE / RFC 7529 | Yes | not documented | not documented | not documented |
| VTIMEZONE parsing | Yes | not documented | not in `rrule`; `dateutil.tz.tzical` parses VTIMEZONE [^d3] | not documented |
| DST gap: documented | Shift by default (erratum 4271), Skip opt-in | not documented | Instances at nonexistent local times are ignored [^d1] | not documented |
| DST gap: observed in New York, 2026-03-08 | 02:30 daily is 03:30 EDT (07:30 UTC); hourly gives 07:00 UTC once | rrule 0.14.0: hourly gives 07:00 UTC twice | python-dateutil 4.0.0: 02:30 daily is kept as 02:30-05:00 (07:30 UTC); hourly gives 07:00 UTC twice [^d4] | not run |
| Bindings | C, Python, WebAssembly (experimental, unpublished) | not documented | n/a (native Python library) | n/a (native JavaScript/TypeScript library) |

[^r1]: rust-rrule README, <https://github.com/fmeringdal/rust-rrule>: "licensed under the MIT or Apache 2.0 license".
[^r2]: rrule on docs.rs, <https://docs.rs/rrule/latest/rrule/>: "a collection of `DTSTART`, `RRULE`s, `EXRULE`s, `RDATE`s and `EXDATE`s".
[^d1]: dateutil rrule documentation, <https://dateutil.readthedocs.io/en/stable/rrule.html>: "recurrence instances falling on invalid dates and times are ignored rather than coerced".
[^d2]: dateutil README, <https://github.com/dateutil/dateutil>: "dual license - either Apache 2.0 License or the BSD 3-Clause License".
[^d3]: dateutil tz documentation, <https://dateutil.readthedocs.io/en/stable/tz.html>: `tzical` is "designed to parse an iCalendar-style `VTIMEZONE` structure".
[^d4]: Observed by running [`tools/compat/dateutil_gap.py`](../tools/compat/dateutil_gap.py) with python-dateutil 4.0.0 and Python's `zoneinfo`; the instances are not ignored as the documentation says. Output in the [DST gaps](#dst-gaps-gappolicy-against-python-dateutil) section above.
[^j1]: rrule.js README, <https://github.com/jkbrzt/rrule>: "rrule.js is implemented in Typescript" and supports "mixing multiple rules, dates, exclusion rules, and exclusion dates".
[^j2]: rrule.js license file, <https://raw.githubusercontent.com/jkbrzt/rrule/master/LICENCE>: the three-clause BSD text ("Redistribution and use in source and binary forms, with or without modification, are permitted").
