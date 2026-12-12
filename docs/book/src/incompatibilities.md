<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Where Occur's answers differ from other libraries

Every item below has a command you can run and the output it gave when this
page was written (December 2026). `occur` is the CLI built from this
tree (`cargo build --release -p occur-cli`, binary `target/release/occur`).

## libical 4.0.9

`tools/libical-diff/run.sh` expands 600 random floating rules (seed 7, first
12 instances each) with Occur and with libical 4.0.9 (`tools/libical-diff/libical_expand.c`
supports both libical 3.x and 4.x) and classifies every
disagreement ([verification/libical-diff.txt](https://github.com/candavere/occur/blob/main/docs/verification/libical-diff.txt)):

| Outcome | Rules |
|---|---|
| Same instances | 147 |
| Differ only because libical drops a DTSTART that does not match the rule (next section) | 358 |
| Differ otherwise, each traced to an ADR (23 checked on the outputs, 3 by rule shape) | 26 |
| Occur rejects the rule (a typed error, ADR-0029) | 19 |
| libical errors | 50 |
| Total | 600 |

So of the 531 rules where both produced output, 505 agree once the DTSTART
convention is taken into account. The 26 other differences come from the
week-numbering rules of BYWEEKNO (ADR-0023), which parts are derived from
DTSTART (ADR-0024), and BYSETPOS ordering (ADR-0027); the per-rule
classification is in `docs/verification/libical-diff.txt`.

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
is emulated. RFC 5545 leaves these sets undefined, so ADR-0009 stands as
the default. 0.2.0 adds the opt-in
`DtstartPolicy::OnlyIfMatching`, part of the `libical`, `dateutil`,
`rust-rrule` and `rrule-js` [presets](reference/compat.md):

```console
$ occur --compat dateutil --dtstart 20260101T090000 --rrule 'FREQ=WEEKLY;BYDAY=MO;COUNT=3'
2026-01-05T09:00:00
2026-01-12T09:00:00
2026-01-19T09:00:00
```

## DST gaps: GapPolicy against python-dateutil

Occur's default `GapPolicy::Shift` reads a local time in a spring-forward gap
with the offset from before the gap (RFC 5545 §3.3.5 and erratum 4271), so
02:30 becomes 03:30 EDT; `GapPolicy::Skip` (`--gap skip`) drops it
([ADR-0005](adr/0005-gap-policy-shift-default.md)). A recurrence set holds
each instant once.

The dateutil documentation says that "recurrence instances falling on invalid
dates and times are ignored rather than coerced". With python-dateutil 4.0.0
and Python's `zoneinfo`, that is not what happens for a nonexistent local
time: [`tools/compat/dateutil_gap.py`](https://github.com/candavere/occur/blob/main/tools/compat/dateutil_gap.py) prints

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
instants ([benchmark-rrule.md](reference/benchmark-rrule.md)):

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

No [preset](reference/compat.md) emulates either difference. Occur never reproduces
chrono-tz's table ending in 2099: an instance after it would be an hour off
the tz database's rule for that zone, so the `rust-rrule` preset gives the
same instants as the default there. The duplicate gap instant
(`GapEmission::DuplicatePreGap`) is not
implemented, because two instances with one key would break the
one-member-per-key invariant that `nth`, `between`, `contains`, EXDATE and
overrides rely on ([ADR-0005](adr/0005-gap-policy-shift-default.md)). Were
it added, the second copy would have to keep a valid `Occurrence::Zoned`
value, whose printed offset is the one for its wall-clock time.

## Chinese and Dangi dates after 2100

Occur's Chinese and Dangi calendars are ICU4X's. Up to 2100 ICU4X uses a
precomputed table, and Occur's New Years and leap months agree with sxtwl
for every year from 1901; after 2100 ICU4X calculates, and 72 of 100 New
Years agree with sxtwl in 2101..2200, the first difference being 2104
([ADR-0058](adr/0058-chinese-calendar-after-2100.md),
[verification/calendar-crosscheck.txt](https://github.com/candavere/occur/blob/main/docs/verification/calendar-crosscheck.txt)):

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
reason alone. ADR-0024 stays the default; 0.2.0 adds the
opt-in `InferencePolicy::Rfc8984`, part of the `libical`, `shipmonk` and
`rfc8984` [presets](reference/compat.md). Without it, write the month or weekday in
the rule:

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

RFC 5545's `recur` grammar has no empty rule part. Occur 0.1.x skipped them,
so `FREQ=DAILY;;COUNT=2` and a leading or trailing `;` parsed as if the empty
part were not there. Occur 0.2 rejects them, in `Rule::parse`
and in `RecurParts::from_ical` alike, as lib-recur does in its strict mode
([ADR-0029](adr/0029-strict-parsing.md)).

```console
$ occur --dtstart 20260101T090000 --rrule 'FREQ=DAILY;;COUNT=2'
occur: invalid RRULE: empty rule part (';;', or a leading or trailing ';'); RFC 5545 §3.3.10 has none
```

libical skips empty parts, and Google Calendar has written a trailing `;`
(shipmonk case `libical-043`). The opt-in `EmptyPartsPolicy::Ignore` skips
them too; the `libical` [preset](reference/compat.md) sets it, and no other preset
does. An RRULE value that is empty or only semicolons is still an error.

## The shipmonk/rrule corpus

[shipmonk/rrule](https://github.com/shipmonk-rnd/rrule) 1.0.0 (a PHP library,
MIT) collects about 950 recurrence test cases from eleven other libraries
and the RFC examples, plus a JSCalendar reference expander and a list of
libical bugs. Occur was run against all of it on 2 December 2026, at corpus
commit `7d02138af277eefe95f8751228997f43efb90184` and Occur commit
`d7aee7918dca23e95b8de1afb5f0c62792c7c3a6` (0.1.0), through the `occur`
CLI with its default options (`--union` for the three cases with two
RRULEs). The tools are in
[tools/shipmonk-corpus/](https://github.com/candavere/occur/blob/main/tools/shipmonk-corpus/run.py). The MIT, BSD-3-Clause
and Apache-2.0 sets are vendored, with their NOTICE and licence files, in
`crates/occur-icu/tests/corpus/shipmonk/`, and
`crates/occur-icu/tests/corpus_shipmonk.rs` fails if Occur's output on any of
those 1,647 cases changes. The MPL-2.0 sets (libical, Mozilla, ical.js) are
run from a checkout and not vendored.

Pass is the source's output (or rejection); fail is a different output;
unsupported is a rule Occur rejects that the source expands. The run was on
0.1.0; the one change since is the 0.2.0 parser, which rejects lib-recur's
three invalid rules with empty rule parts (`lib-recur-invalid-005`, `-006`
and `-012`, [above](#empty-rule-parts)) as the source does, so they are
counted as passes here and are frozen as rejected in `outcomes.tsv`.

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
| lib-recur, invalid rules | Apache-2.0 | 32 | 32 | 0 | 0 |
| php-rrule, invalid rules | MIT | 66 | 66 | 0 | 0 |
| **Corpus** | | **982** | **607** | **260** | **115** |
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

The tables above are the 0.1.0 run with its rewrites. The 0.2.0
[presets](reference/compat.md) score the corpus with no rewrite; what they still do
not emulate is in the next section.

## Differential harnesses (tools/diff)

`tools/diff/run.py` draws seeded random sets (zoned DTSTARTs near DST
changes, RDATE, EXDATE, UNTIL, BYSETPOS) and runs them through Occur and
through python-dateutil, rrule.js, rrule-temporal, the rrule crate, libical
and Occur's own RFC 8984 round trip, each under the preset that emulates it.
Every disagreement is counted and listed by case id; the classes, the
counts of one 200-case batch (seed 20261203) and how to run it are in
[tools/diff/README.md](https://github.com/candavere/occur/blob/main/tools/diff/README.md). What the harness found
beyond the sections above:

- **python-dateutil** rejects an RDATE with a TZID parameter
  (`ValueError: unsupported RDATE parm: TZID=...`), while it accepts EXDATE
  with one. Those cases count as rejects by dateutil, not as agreement.
- **rrule.js 2.8.1**: `RRuleSet.all(iterator)` passes the RDATE values to
  the iterator before the RRULE instances and sorts only the array it
  returns. A caller that stops the iterator after N values, the only way to
  take N values of an unbounded set, gets RDATEs out of order and can miss
  earlier instances. The adapter takes N plus the number of RDATEs, sorts
  and keeps N, and counts the cases where the raw order was not sorted.
  With a TZID DTSTART, rrule.js compares a UTC UNTIL with the wall clock
  (the UTC digits read as local time). On the local date of an offset
  change it can convert a time with the offset from the other side of the
  change (gap and repeated times, and Lord Howe's 30-minute change).
- **rrule-temporal 2.3.0** has no preset, so it is compared under `strict`:
  it drops a DTSTART the rule does not match (Occur under
  `DtstartPolicy::OnlyIfMatching` gives its answer on those cases). An
  instance whose wall clock falls in a DST gap is dropped, where Occur's
  default `GapPolicy::Shift` moves it forward; when DTSTART itself is in a
  gap it is moved forward and the later wall clock is kept for the
  instances after it.
- **rust-rrule 0.14.0** rejects a DTSTART in a gap or a repeated hour
  ("not a valid datetime in local timezone"), returns the hourly gap instant
  twice ([above](#the-rrule-crate-rust-rrule-0140)), and returns an RDATE
  that equals an RRULE instance twice. RFC 5545 section 3.8.5.2 says the
  set has no duplicates; Occur returns it once.
- **libical 4.0.9**, beyond the floating differential above: in the seeded
  zoned batch (seed 20261203, 200 cases) 198 cases agree, one differs in a
  wall clock near a DST change (a heuristic, not an output check) and one
  rule is rejected by libical. The seed-5 batch (300 cases) has 296
  agreements, one checked DST gap shift, one other DST difference and one
  unexplained difference. libical still moves some wall clocks forward by
  the zone's DST gap where RFC 5545 gives the plain time; the harness checks
  the size of the move, not its cause. The behaviours recorded for libical
  3.0.20, an RDATE equal to an RRULE instance returned twice, BYSETPOS not
  applied with FREQ=WEEKLY, the second pass of a repeated hour and an
  unbounded HOURLY rule repeating one Lord Howe instant without end, did
  not occur in these 4.0.9 batches.
- **RFC 8984 round trip** (`--to-jscal`, then `--from-jscal`): every case
  of the batch gives the strict answer.

python-dateutil, rrule.js and the rrule crate also select BYSETPOS from
DTSTART on in the first period (`SetPosPolicy`, [below](#what-the-presets-do-not-emulate)).
None of these is emulated by a preset.

## python-dateutil drop-in (occur.dateutil)

The Python package (experimental, unpublished) has a module
`occur.dateutil` with `rrule`, `rruleset`, `rrulestr`, the frequency
constants and the weekdays, meant to replace `dateutil.rrule` with a
changed import. It reads rules with the `dateutil` compatibility preset.
Where it still differs from python-dateutil:

- `dtstart` is required. python-dateutil defaults it to the current time;
  Occur never assumes a start.
- Zoned instances carry `zoneinfo.ZoneInfo` (or `datetime.timezone.utc`)
  whatever tzinfo the start had; they are the same instants. A tzinfo with
  no IANA name (a fixed offset other than UTC) is rejected.
- DST gaps follow Occur's `gap` policy (`"shift"` by default;
  [above](#dst-gaps-gappolicy-against-python-dateutil)).
- Rules RFC 5545 forbids raise `occur.RuleError`; python-dateutil expands
  some of them.
- `byeaster` is not supported, nor are `rrulestr`'s `ignoretz`, `tzids` and
  `tzinfos` (TZIDs are read from Occur's bundled tz database).
- All rules of one `rruleset` share one DTSTART, since an Occur set has one.

`crates/occur-py/tests/test_dateutil_compat.py` runs the cases of
conformance/v1 (the JSCalendar reference set as a seeded sample of 100;
777 cases in all) through both libraries with python-dateutil 4.0.0 and
compares up to the first 50 instances. python-dateutil can search
until year 9999 for a rule with no further instance, so each run stops
after 5 seconds and counts the instances it gave by then. 147 cases
differ, each listed with its class in
`crates/occur-py/tests/dateutil_differences.json`; the test fails on a
difference that is not listed and on a listed one that no longer happens.

| Class | Cases | What differs |
|---|---|---|
| rfc5545-must-not | 81 | a rule part RFC 5545 forbids with this FREQ (or BYSETPOS alone, UNTIL with COUNT): python-dateutil expands it, Occur rejects it (ADR-0029) |
| invalid-value | 29 | a rule part value outside the RFC 5545 grammar: python-dateutil accepts it, Occur rejects it (ADR-0029) |
| until-not-utc | 12 | a floating UNTIL with a zoned DTSTART: python-dateutil rejects it, the `dateutil` preset reads it in DTSTART's zone |
| never-matches | 6 | a rule with no instance after DTSTART: python-dateutil rejects it, Occur ends the set (ADR-0010) |
| datetime-syntax | 7 | a DATE-TIME that is not RFC 5545 syntax: python-dateutil's free-form parser reads it, Occur rejects it |
| rscale | 5 | RFC 7529 RSCALE: python-dateutil has no calendar scales |
| byweekno-year | 3 | BYWEEKNO near a year boundary: the YEARLY period is the calendar year (ADR-0023) |
| mixed-byday-ordinals | 3 | MONTHLY BYDAY mixing plain weekdays and ordinals: python-dateutil returns no instance, Occur expands both kinds (RFC 5545 section 3.3.10) |
| setpos-first-period | 1 | BYSETPOS in a first period that starts before DTSTART: python-dateutil counts from DTSTART on (`SetPosPolicy`, not implemented) |

By outcome: Occur rejects the case in 117, python-dateutil rejects it in
23, and both expand it with different instances in 7.

## rrule.js drop-in

The JavaScript package (`crates/occur-wasm`, experimental and unpublished)
has `RRule`, `RRuleSet`, `rrulestr`, `Frequency`, `Weekday` and
`datetime` shaped like rrule.js 2.8.1's, expanded by Occur under the
`rrule-js` preset (another preset can be named with the `compat` option).
They return `Date` values as rrule.js does: the instant for a TZID or UTC
start, the wall clock read as UTC for a floating one. Where they differ:

- `dtstart` is required. rrule.js defaults it to the current time; Occur
  never assumes a start. `rrulestr` on a text without DTSTART needs the
  `dtstart` option.
- `all()` without an iterator returns at most the collection limit
  (`defaultCollectionLimit()`) and throws an `OccurError` of kind
  `limit-exceeded` on a longer or unbounded set; rrule.js runs until
  memory runs out. `between` has the same limit. Pass an iterator to
  `all` to stop early.
- A `Date` with a fraction of a second as `dtstart`, `until`, an RDATE or
  an EXDATE is refused; instances are whole seconds.
- `byeaster` throws an `OccurError` of kind `unsupported`;
  `RRule.parseString` and `RRule.optionsToString` are not provided; the
  `noCache` argument is accepted and ignored; unknown `RRule` options
  throw.
- Every rule of one `RRuleSet` shares one DTSTART (Occur's sets have one);
  rules with different starts throw.
- RDATE and EXDATE values from `rdate()` and `exdate()` are written as UTC
  instants.
- Rules RFC 5545 forbids (for example BYWEEKNO with MONTHLY) throw an
  `OccurError` of kind `rule`; rrule.js accepts some of them.
- DST gaps follow Occur's `gap` policy (`shift` by default).
- `toText()` is Occur's English text (English only; the wording may
  change), not rrule.js's.

The seeded comparison with rrule.js 2.8.1 (`tools/diff/run.py
--occur-wasm --only rrule.js --seed 20261203 --cases 200`) uses the same
classes as the CLI runs above; in the WebAssembly comparison run, every WebAssembly
answer was identical to the command-line tool's (244 of 244), so its
classification is the CLI's.

## What the presets do not emulate

The [compatibility presets](reference/compat.md) read a recurrence the way another
library does, for the differences listed there. `tools/shipmonk-corpus/score.py`
scores the whole shipmonk/rrule corpus under each preset with no rewrite of
the cases (the counts per source are in [compat.md](reference/compat.md)). Taking for
each source the preset that passes most of its cases (python-dateutil:
`dateutil`; rust-rrule: `rust-rrule`; libical, Ical.Net, ical.js, Mozilla,
pycalendar and the libical bug list: `libical`; sabre and the JSCalendar
reference: `rfc8984`; python-dateutil's invalid rules: `shipmonk`; the RFC
examples and the other invalid-rule sets: `strict`), 1,891 of 1,988 cases
pass. The other 97, by reason:

| Cases | Reason |
|---:|---|
| 62 | The source accepts rule parts RFC 5545 §3.3.10 says MUST NOT appear with the frequency, BYSETPOS without another BYxxx part, or a BYDAY ordinal of 0: python-dateutil (56: BYYEARDAY, BYWEEKNO or an ordinal BYDAY below YEARLY, BYMONTHDAY with WEEKLY), Ical.Net (5) and sabre (1). A lenient policy for these is not implemented: it needs a meaning for every N/A cell of the expand/limit table, which the RFC does not give ([ADR-0029](adr/0029-strict-parsing.md)) |
| 7 | Mozilla returns a DTSTART the rule does not match on top of COUNT (COUNT+1 instances); the corpus marks these as suspicious, and neither DTSTART policy gives it ([ADR-0009](adr/0009-dtstart-first-instance.md)) |
| 6 | python-dateutil rejects rules that can never match after DTSTART; RFC 5545 allows them, and Occur yields DTSTART only (or nothing under `OnlyIfMatching`) |
| 2 | `INTERVAL` with `BYWEEKNO` from a DTSTART in week 53 of the year before (`libical-140`, `-141`, libical issue 1223): libical starts counting at DTSTART's calendar year there, but at its week-numbering year in `libical-149`; `WeekPolicy::WeekNumberingYear` (in the `libical` preset) always takes the week-numbering year, and the default the calendar year ([ADR-0023](adr/0023-byweekno-week-years.md), decided) |
| 4 | Mozilla's `EXDATE;VALUE=DATE` with a DATE-TIME DTSTART removes every instance on that day; RFC 5545 matches EXDATE by value type ([ADR-0013](adr/0013-exdate-rdate-by-instant.md)) |
| 4 | libical applies `SKIP` to `BYYEARDAY=366` and `-366`; RFC 7529 applies it to the day of the month only ([ADR-0031](adr/0031-skip-processing-points.md)) |
| 3 | The RFC 7529 Chinese, Ethiopic and Hebrew examples: the corpus expects an "unsupported calendar scale" error; Occur with `occur-icu` gives the RFC's own instance lists |
| 3 | sabre, marked suspicious by the corpus: it drops a DST-gap instance, puts `BYWEEKNO=-20` a week early and returns 31 December for `BYYEARDAY=-366` in a common year |
| 2 | ical.js keeps a DATE DTSTART the rule does not match and counts it (`ical.js-096`, `-097`). Both pass under `strict`; the `libical` preset drops it, as libical does |
| 1 | Ical.Net takes the month from DTSTART and still counts an ordinal BYDAY within the year (`ical.net-036`). Under `Rfc8984` inference the month is explicit, so the ordinal counts within the month (RFC 5545 §3.3.10); under `Rfc5545` inference every month is used. Neither gives Ical.Net's list |
| 1 | libical's BYWEEKNO with BYMONTH and BYMONTHDAY (`libical-086`): the corpus expects libical's error; the rule is valid and Occur expands it |
| 1 | pycalendar's weekday for BYWEEKNO without BYDAY (1 January of each year), marked suspicious by the corpus |
| 1 | A Chinese leap month in 2109 (`libical-178`): libical's ICU gives 2109-11-02, Occur's ICU4X 2139-11-01 ([below](#chinese-and-dangi-dates-after-2100)) |

These were classified from the case, the corpus notes and the scores of
the other presets; `ical.net-036` was also re-run under `dateutil`
(2026-06-01, 2026-09-08, 2027-06-08, 2032-06-08) to confirm its reason.

The design also names python-dateutil's selection of
BYSETPOS from DTSTART on in the first WEEKLY period (`SetPosPolicy`). No
case above fails for it under the preset chosen for its source; the
`dateutil` preset does not emulate it.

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
Kani proofs (all 11 original properties and all 46 gate harnesses
verified over their full domains; 0 weakened), a libical
differential and calendar cross-checks; fuzzing adds
robustness evidence. See the [conformance report](CONFORMANCE.md).

### Can I use Occur from Python, JavaScript/WASM or C?

The C, Python and WebAssembly bindings in this repository are experimental,
unpublished, and not supported yet. See
[ADR-0041](adr/0041-bindings.md). The Python package's `occur.dateutil`
stands in for `dateutil.rrule`; its differences are listed
[above](#python-dateutil-drop-in-occurdateutil). The JavaScript package's
`RRule`, `RRuleSet` and `rrulestr` stand in for rrule.js; see
[rrule.js drop-in](#rrulejs-drop-in).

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
as each project documents them. The answers Occur and the rrule crate
give on the same queries are compared in [benchmark-rrule.md](reference/benchmark-rrule.md)
(timings pending); the sections above show where the answers differ.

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
[^d4]: Observed by running [`tools/compat/dateutil_gap.py`](https://github.com/candavere/occur/blob/main/tools/compat/dateutil_gap.py) with python-dateutil 4.0.0 and Python's `zoneinfo`; the instances are not ignored as the documentation says. Output in the [DST gaps](#dst-gaps-gappolicy-against-python-dateutil) section above.
[^j1]: rrule.js README, <https://github.com/jkbrzt/rrule>: "rrule.js is implemented in Typescript" and supports "mixing multiple rules, dates, exclusion rules, and exclusion dates".
[^j2]: rrule.js license file, <https://raw.githubusercontent.com/jkbrzt/rrule/master/LICENCE>: the three-clause BSD text ("Redistribution and use in source and binary forms, with or without modification, are permitted").
