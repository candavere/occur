// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Adoption regressions, B1 to B7. Each test names the blocker it
//! covers. Cost bounds are asserted in steps (periods visited, the
//! `step-count` feature), never in wall-clock time (S4).

use occur::Error;
use occur::builder::{ByDay, Freq, Rule};
use occur::civil::{Date, DateTime};
use occur::options::{DEFAULT_STEP_BUDGET, MultipleRrules, Options};
use occur::query::{EndReason, Nth};
use occur::sets::{Override, Range, RecurrenceSet, Stamp};
use occur_icu::IcuCalendars;
use std::sync::Arc;

fn opts() -> Options {
    Options::default().with_calendars(Arc::new(IcuCalendars::new()))
}

fn parse(text: &str) -> RecurrenceSet {
    RecurrenceSet::parse_with(text, &opts()).unwrap()
}

fn parse_budget(text: &str, budget: u64) -> RecurrenceSet {
    RecurrenceSet::parse_with(text, &opts().with_step_budget(budget)).unwrap()
}

fn floating(y: i32, m: u8, d: u8, h: u8) -> Stamp {
    Stamp::Floating(DateTime::new(Date::new(y, m, d).unwrap(), h, 0, 0).unwrap())
}

/// Run `f` with a test-level step budget; the library's own budget must
/// stop every walk well before it.
fn bounded<T>(steps: u64, f: impl FnOnce() -> T) -> T {
    occur::__internal::steps::reset(steps);
    let r = f();
    occur::__internal::steps::reset(u64::MAX);
    r
}

const B1_TEXT: &str = "DTSTART;TZID=America/New_York:20260101T090000\n\
                       RRULE:RSCALE=GREGORIAN;FREQ=SECONDLY;COUNT=4294967295";

/// B1: an index at or past COUNT is answered from COUNT, with zero periods
/// visited. The pre-0.1.0 code walked toward 2^32 instances here (over 30 s).
#[test]
fn b1_nth_at_or_past_count_visits_no_period() {
    let set = parse(B1_TEXT);
    for n in [u64::MAX, 1 << 63, 4_294_967_295] {
        let got = bounded(0, || set.nth_or_end(n).unwrap());
        assert_eq!(
            got,
            Nth::Beyond {
                bound: 4_294_967_295
            },
            "n={n}"
        );
        assert_eq!(bounded(0, || set.nth(n).unwrap()), None, "n={n}");
    }
}

/// B1: a walk that needs more than the budget is a typed error, never a
/// wrong answer, and costs at most the budget.
#[test]
fn b1_walk_past_the_budget_is_a_typed_error() {
    let text = "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=SECONDLY";
    let set = parse_budget(text, 10_000);
    assert!(!set.nth_is_closed_form());
    let o = bounded(10_100, || set.nth(5_000).unwrap().unwrap());
    assert_eq!(o.to_string(), "2026-01-01T10:23:20-05:00[America/New_York]");
    let e = bounded(10_100, || set.nth(20_000)).unwrap_err();
    assert_eq!(e, Error::StepBudgetExceeded { steps: 10_000 });
    // The same index within a larger budget is answered.
    let big = parse_budget(text, 30_000);
    assert!(bounded(30_100, || big.nth(20_000)).unwrap().is_some());
}

/// B1: the default budget is the documented one.
#[test]
fn b1_default_budget_is_documented() {
    assert_eq!(DEFAULT_STEP_BUDGET, 2_000_000);
    assert_eq!(Options::default().step_budget(), DEFAULT_STEP_BUDGET);
}

/// B1: the budget covers between, unions, EXDATE sets, overrides and the
/// end reason, so no public call walks without bound.
#[test]
fn b1_budget_covers_every_query() {
    let budget = 5_000;
    let err = Error::StepBudgetExceeded { steps: budget };
    let zoned = "DTSTART;TZID=America/New_York:20260101T090000";
    // between with a COUNT the closed form cannot count (zoned SECONDLY).
    let s = parse_budget(
        &format!("{zoned}\nRRULE:FREQ=SECONDLY;COUNT=4000000000"),
        budget,
    );
    let (lo, hi) = (
        Stamp::Utc(DateTime::new(Date::new(2027, 1, 1).unwrap(), 0, 0, 0).unwrap()),
        Stamp::Utc(DateTime::new(Date::new(2027, 1, 2).unwrap(), 0, 0, 0).unwrap()),
    );
    assert_eq!(
        bounded(budget + 100, || s.between(&lo, &hi)),
        Err(err.clone())
    );
    assert_eq!(bounded(budget + 100, || s.end_reason()), Err(err.clone()));
    assert_eq!(
        bounded(budget + 100, || s.iter_rev().map(|_| ())).err(),
        Some(err.clone())
    );
    // A union of two rules.
    let u = RecurrenceSet::parse_with(
        "DTSTART:20260101T090000\nRRULE:FREQ=SECONDLY;BYSECOND=0,30\nRRULE:FREQ=MINUTELY",
        &opts()
            .with_multiple_rrules(MultipleRrules::Union)
            .with_step_budget(budget),
    )
    .unwrap();
    assert_eq!(bounded(budget + 100, || u.nth(100_000)), Err(err.clone()));
    // An EXDATE set whose rule has no closed form walks within the budget.
    let xw = parse_budget(
        "DTSTART:20260101T090000\nRRULE:FREQ=SECONDLY;BYMINUTE=0,30\nEXDATE:20260101T090001",
        budget,
    );
    assert_eq!(bounded(budget + 100, || xw.nth(100_000)), Err(err.clone()));
    // End state, build step 3c: with a closed-form rule the rank adjustment
    // answers `nth` without walking.
    let x = parse_budget(
        "DTSTART:20260101T090000\nRRULE:FREQ=SECONDLY\nEXDATE:20260101T090001",
        budget,
    );
    let want = x.iter().unwrap().nth(100_000);
    assert!(want.is_some());
    assert_eq!(bounded(budget + 100, || x.nth(100_000)), Ok(want));
    // contains without COUNT starts at the window, so it needs few steps.
    assert_eq!(
        bounded(100, || x.contains(&floating(2027, 1, 1, 0))),
        Ok(true)
    );
    // THISANDFUTURE overrides: the base walk starts near the window (end
    // state, build step 3c), not at DTSTART. It covers the largest shift
    // plus 52 hours on each side of the window, so an hour four years out
    // (over two million minutes from DTSTART) is answered within 20,000
    // steps (every minute, shifted one hour later)...
    let taf = |b: u64| {
        parse_budget("DTSTART:20260101T090000\nRRULE:FREQ=MINUTELY", b)
            .with_override(Override::new(
                floating(2026, 1, 1, 10),
                floating(2026, 1, 1, 11),
                Range::ThisAndFuture,
            ))
            .unwrap()
    };
    let wide = taf(20_000);
    let hour = bounded(20_100, || {
        wide.between(&floating(2030, 1, 1, 0), &floating(2030, 1, 1, 1))
    })
    .unwrap();
    assert_eq!(hour.len(), 60);
    assert_eq!(
        hour.first(),
        Some(&floating(2030, 1, 1, 0).to_occurrence().unwrap())
    );
    // ...while a window with more members than the budget still stops at it.
    let o = taf(budget);
    assert_eq!(
        bounded(budget + 100, || o
            .between(&floating(2030, 1, 1, 0), &floating(2030, 1, 8, 0))),
        Err(err)
    );
}

/// B2: a rule with INTERVAL=0 (or any value the parser rejects) cannot be
/// built. The pre-0.1.0 code had public fields, so `rule.interval = 0` reached a
/// division by zero in the period generator.
#[test]
fn b2_invalid_rules_are_unconstructible() {
    assert!(Rule::builder(Freq::Daily).interval(0).build().is_err());
    assert!(Rule::builder(Freq::Daily).by_hour(&[24]).build().is_err());
    assert!(
        Rule::builder(Freq::Daily)
            .by_month_day(&[0])
            .build()
            .is_err()
    );
    assert!(
        Rule::builder(Freq::Weekly)
            .by_month_day(&[1])
            .build()
            .is_err()
    );
    let built = Rule::builder(Freq::Weekly)
        .interval(2)
        .count(10)
        .by_day(&[
            ByDay::every(occur::civil::Weekday::Tu),
            ByDay::every(occur::civil::Weekday::Th),
        ])
        .build()
        .unwrap();
    assert_eq!(
        built,
        Rule::parse("FREQ=WEEKLY;INTERVAL=2;COUNT=10;BYDAY=TU,TH").unwrap()
    );
    let set = RecurrenceSet::new(floating(2026, 1, 6, 9))
        .with_rrule(built)
        .unwrap();
    assert_eq!(set.iter().unwrap().count(), 10);
}

fn vtimezone(observances: &str) -> String {
    format!(
        "BEGIN:VTIMEZONE\nTZID:Custom/Zone\n{observances}END:VTIMEZONE\n\
         DTSTART;TZID=Custom/Zone:20260101T090000\nRRULE:FREQ=DAILY;COUNT=2"
    )
}

/// B3: a VTIMEZONE observance RRULE finer than DAILY is a typed error.
/// The pre-0.1.0 code collected its onsets to year 9999 (out of memory for SECONDLY).
#[test]
fn b3_sub_daily_vtimezone_rule_is_rejected() {
    let text = vtimezone(
        "BEGIN:STANDARD\nDTSTART:19700101T000000\nRRULE:FREQ=SECONDLY\n\
         TZOFFSETFROM:+0100\nTZOFFSETTO:+0100\nEND:STANDARD\n",
    );
    let e = bounded(10, || RecurrenceSet::parse_with(&text, &opts())).unwrap_err();
    assert!(
        matches!(e, Error::Unsupported(ref m) if m.contains("finer than DAILY")),
        "{e}"
    );
}

/// B3: the onsets are capped, so a DAILY observance over centuries is a
/// typed error after at most MAX_ONSETS onsets.
#[test]
fn b3_onsets_are_capped() {
    let text = vtimezone(
        "BEGIN:STANDARD\nDTSTART:16010101T000000\nRRULE:FREQ=DAILY\n\
         TZOFFSETFROM:+0100\nTZOFFSETTO:+0100\nEND:STANDARD\n",
    );
    let cap = u64::try_from(occur::spec::vtimezone::MAX_ONSETS).unwrap();
    let e = bounded(cap + 10, || RecurrenceSet::parse_with(&text, &opts())).unwrap_err();
    assert!(
        matches!(e, Error::Unsupported(ref m) if m.contains("onsets")),
        "{e}"
    );
}

/// B3: more distinct local time types than TZif's one-byte index can hold
/// is a typed error. The pre-0.1.0 code wrapped the index with `as u8`.
#[test]
fn b3_tzif_type_index_overflow_is_typed() {
    let mut obs = String::new();
    for i in 0..300u32 {
        // 300 distinct offsets, one onset each, a day apart.
        let (h, m) = (i / 60, i % 60);
        let day = Date::from_days(Date::new(2000, 1, 1).unwrap().days() + i64::from(i));
        obs.push_str(&format!(
            "BEGIN:STANDARD\nDTSTART:{:04}{:02}{:02}T000000\nTZOFFSETFROM:+0000\n\
             TZOFFSETTO:+{h:02}{m:02}\nEND:STANDARD\n",
            day.year(),
            day.month(),
            day.day()
        ));
    }
    let e = RecurrenceSet::parse_with(&vtimezone(&obs), &opts()).unwrap_err();
    assert!(
        matches!(e, Error::Unsupported(ref m) if m.contains("local time types")),
        "{e}"
    );
}

/// B5: two overrides moved to the same start are both kept, in
/// RECURRENCE-ID order. The pre-0.1.0 code kept one and silently dropped the other.
#[test]
fn b5_colliding_overrides_are_kept_in_rid_order() {
    let base = parse("DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=5");
    let moved = |rid: Stamp| Override::new(rid, floating(2026, 1, 8, 12), Range::ThisInstance);
    // Given in reverse RECURRENCE-ID order on purpose.
    let set = base
        .with_override(moved(floating(2026, 1, 7, 9)))
        .unwrap()
        .with_override(moved(floating(2026, 1, 6, 9)))
        .unwrap();
    let got: Vec<(String, String)> = set
        .instances()
        .unwrap()
        .map(|i| (i.start().to_string(), i.recurrence_id().to_string()))
        .collect();
    let want = [
        ("2026-01-05T09:00:00", "2026-01-05T09:00:00"),
        ("2026-01-08T09:00:00", "2026-01-08T09:00:00"),
        ("2026-01-08T12:00:00", "2026-01-06T09:00:00"),
        ("2026-01-08T12:00:00", "2026-01-07T09:00:00"),
        ("2026-01-09T09:00:00", "2026-01-09T09:00:00"),
    ];
    let want: Vec<(String, String)> = want
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, want);
    // between seeks and must agree with iteration, collisions included.
    let w = set
        .between(&floating(2026, 1, 8, 0), &floating(2026, 1, 9, 0))
        .unwrap();
    let w: Vec<String> = w.iter().map(|o| o.to_string()).collect();
    assert_eq!(
        w,
        [
            "2026-01-08T09:00:00",
            "2026-01-08T12:00:00",
            "2026-01-08T12:00:00"
        ]
    );
}

/// B6: `between` on a COUNT rule with a closed form starts at the window.
/// The pre-0.1.0 code walked every member from DTSTART (about 720,000 here).
#[test]
fn b6_between_with_count_seeks_to_the_window() {
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=1000000");
    let w = bounded(100, || {
        set.between(&floating(4000, 1, 1, 0), &floating(4000, 1, 8, 0))
            .unwrap()
    });
    assert_eq!(w.len(), 7);
    assert_eq!(w[0].to_string(), "4000-01-01T09:00:00");
    // The window where COUNT ends: instance 999,999 is the last.
    let last = set.nth(999_999).unwrap().unwrap();
    let lo = Stamp::Floating(last.local());
    let hi = floating(last.year() + 1, 1, 1, 0);
    let w = bounded(100, || set.between(&lo, &hi).unwrap());
    assert_eq!(w, vec![last]);
}

/// B6: the seek agrees with iteration for weekly BYDAY rules with COUNT,
/// at every window start in a range of weeks.
#[test]
fn b6_weekly_count_seek_agrees_with_iteration() {
    let text = "DTSTART:20260107T090000\nRRULE:FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,WE,FR;COUNT=300";
    let set = parse(text);
    let all: Vec<_> = set.iter().unwrap().collect();
    let first = Date::new(2026, 1, 1).unwrap().days();
    for d in (0..2200).step_by(5) {
        let a = Date::from_days(first + d);
        let b = Date::from_days(first + d + 9);
        let lo = Stamp::Date(a);
        let (lo_k, hi_k) = (a.days() * 86_400, b.days() * 86_400);
        let want: Vec<_> = all
            .iter()
            .filter(|o| (lo_k..hi_k).contains(&o.key()))
            .cloned()
            .collect();
        let got = set.between_keys(lo_k, hi_k).unwrap();
        assert_eq!(got, want, "window from {lo:?}");
    }
}

/// B6: with single-instance overrides `between` starts at the window.
#[test]
fn b6_between_with_overrides_seeks_to_the_window() {
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY")
        .with_override(Override::new(
            floating(2026, 1, 2, 9),
            floating(5000, 6, 1, 7),
            Range::ThisInstance,
        ))
        .unwrap();
    let w = bounded(100, || {
        set.between(&floating(5000, 6, 1, 0), &floating(5000, 6, 2, 0))
            .unwrap()
    });
    let w: Vec<String> = w.iter().map(|o| o.to_string()).collect();
    assert_eq!(w, ["5000-06-01T07:00:00", "5000-06-01T09:00:00"]);
}

/// B6: an RSCALE sub-daily rule whose reachable times never fall on a BYDAY
/// weekday ends at once. The pre-0.1.0 code walked it period by period toward 9999.
///
/// Since build step 3b of the end state the analysis that proves it is
/// metered: one step per time of day and per day it examines, at most
/// 2 x 1,440 + 146,097 for a MINUTELY rule (two passes over the times of
/// day, then one Gregorian cycle of days; SECURITY.md). It measured
/// 147,953 here. The bound is that maximum plus 10 periods, far below the
/// hundreds of millions of periods the walk to 9999 would take.
#[test]
fn b6_rscale_sub_daily_empty_span_ends_at_once() {
    for cal in ["HEBREW", "CHINESE", "ETHIOPIC"] {
        let text = format!(
            "DTSTART:20260101T090000\nRRULE:RSCALE={cal};FREQ=MINUTELY;INTERVAL=7;\
             BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR"
        );
        let set = parse(&text);
        let (n, why) = bounded(2 * 1_440 + 146_097 + 10, || {
            let mut it = set.iter().unwrap();
            let n = it.by_ref().count();
            (n, it.end_reason())
        });
        assert_eq!((n, why), (1, Some(EndReason::EmptySpan)), "{cal}");
    }
}

/// B7: indexes are u64 end to end; nothing narrows them to usize, so a
/// 32-bit build answers u64::MAX the same way.
#[test]
fn b7_indexes_are_u64_end_to_end() {
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;BYMONTH=1,7");
    assert!(!set.nth_is_closed_form());
    assert_eq!(
        bounded(10_000, || set.nth_or_end(u64::MAX).unwrap()),
        Nth::End(EndReason::RangeEnd)
    );
}

/// S3: primitive getters and jiff conversions.
#[test]
fn s3_getters_and_jiff_conversions() {
    let set = parse("DTSTART;TZID=Europe/Paris:20260329T023000\nRRULE:FREQ=DAILY;COUNT=1");
    let o = set.iter().unwrap().next().unwrap();
    // 02:30 does not exist in Paris that night; Shift moves it to 03:30.
    assert_eq!(
        (
            o.year(),
            o.month(),
            o.day(),
            o.hour(),
            o.minute(),
            o.second()
        ),
        (2026, 3, 29, 3, 30, 0)
    );
    assert_eq!(o.zone_name(), Some("Europe/Paris"));
    assert_eq!(o.offset_seconds(), Some(7200));
    let z = occur::jiff::ZonedDateTime::try_from(&o).unwrap();
    assert_eq!(z.timestamp(), o.timestamp().unwrap());
    let back = Stamp::from(z);
    assert_eq!(back.to_occurrence().unwrap(), o);
    let d = occur::jiff::civil::date(2026, 2, 28);
    assert_eq!(Date::from(d), Date::new(2026, 2, 28).unwrap());
    assert_eq!(
        occur::jiff::civil::Date::try_from(Date::from(d)).unwrap(),
        d
    );
}

/// S3: a caller-supplied tz database is the one TZIDs are read from.
#[test]
fn s3_injected_tzdb_is_used() {
    let empty = occur::jiff::tz::TimeZoneDatabase::none();
    let text = "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=DAILY;COUNT=2";
    assert!(RecurrenceSet::parse_with(text, &opts()).is_ok());
    let e = RecurrenceSet::parse_with(text, &opts().with_tzdb(empty)).unwrap_err();
    assert!(e.to_string().contains("unknown TZID"), "{e}");
}
