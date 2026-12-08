// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RSCALE rules at the end of the supported range (ADR-0052) and RSCALE
//! termination (ADR-0054). Every case here panicked, or ended early, before
//! those decisions. Each must end in values, a typed error or a reported
//! range end.

#[path = "../../../tests/common/mod.rs"]
mod common;

use occur::Occurrence;
use occur::builder::MonthId;
use occur::options::Options;
use occur::query::{EndReason, Nth};
use occur::sets::RecurrenceSet;
use occur::spec::calendar::{CalDate, CalResult, Calendar, CalendarProvider};
use occur_icu::IcuCalendars;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

fn opts() -> Options {
    Options::default().with_calendars(Arc::new(IcuCalendars::new()))
}

fn parse(dtstart: &str, rule: &str) -> RecurrenceSet {
    common::set_opts(&format!("DTSTART;{dtstart}\nRRULE:{rule}"), &opts())
}

/// Every instance and the end reason.
fn run(dtstart: &str, rule: &str) -> (Vec<String>, EndReason) {
    let set = parse(dtstart, rule);
    let mut it = set.iter().unwrap();
    let v: Vec<String> = it.by_ref().map(|o| o.to_string()).collect();
    (v, it.end_reason().expect("ended"))
}

#[test]
fn unbounded_rscale_rules_end_at_the_range_in_every_calendar() {
    // ICU4X builds dates only for years -9999..=9999 of each calendar's own
    // numbering, so some calendars reach their end before Gregorian 9999.
    // (calendar, instances of BYMONTH=1;BYMONTHDAY=1 from 2026-02-17, last)
    let cases = [
        ("HEBREW", 4214, "6238-10-08"),
        ("ETHIOAA", 2482, "4506-09-30"),
        ("BUDDHIST", 7431, "9456-01-01"),
        ("CHINESE", 7974, "9999-02-08"),
        ("DANGI", 7974, "9999-02-09"),
        ("JAPANESE", 7974, "9999-01-01"),
        ("ETHIOPIC", 7975, "9999-11-11"),
        ("COPTIC", 7975, "9999-11-11"),
        ("PERSIAN", 7975, "9999-03-21"),
        ("INDIAN", 7975, "9999-03-22"),
        ("ROC", 7974, "9999-01-01"),
        ("ISLAMIC-CIVIL", 8220, "9999-10-02"),
        ("GREGORIAN", 7974, "9999-01-01"),
    ];
    for (cal, n, last) in cases {
        let (v, why) = run(
            "VALUE=DATE:20260217",
            &format!("RSCALE={cal};FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1"),
        );
        assert_eq!((v.len(), v.last().unwrap().as_str()), (n, last), "{cal}");
        assert_eq!(why, EndReason::RangeEnd, "{cal}");
    }
}

#[test]
fn count_and_until_past_the_calendar_range() {
    let r = "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1";
    let (v, why) = run("VALUE=DATE:20260217", &format!("{r};COUNT=8000"));
    assert_eq!((v.len(), why), (7974, EndReason::RangeEnd));
    // An UNTIL inside the range ends the rule as UNTIL, not as a range end.
    let (v, why) = run("VALUE=DATE:20260217", &format!("{r};UNTIL=99991231"));
    assert_eq!((v.len(), why), (7974, EndReason::Until));
}

#[test]
fn a_first_period_past_the_calendar_range_leaves_dtstart() {
    // These panicked on the first period even with COUNT=1. The number is
    // how many instances the unbounded rule has: 96000 Chinese months
    // (about 7760 years) still reach one more instance before 9999.
    for (r, total) in [
        ("RSCALE=HEBREW;FREQ=YEARLY;INTERVAL=5000", 1),
        ("RSCALE=CHINESE;FREQ=YEARLY;INTERVAL=8000", 1),
        ("RSCALE=ETHIOAA;FREQ=YEARLY;INTERVAL=2500", 1),
        ("RSCALE=CHINESE;FREQ=MONTHLY;INTERVAL=96000", 2),
    ] {
        let (v, why) = run("VALUE=DATE:20260217", &format!("{r};COUNT=1"));
        assert_eq!(
            (v, why),
            (vec!["2026-02-17".to_string()], EndReason::Count),
            "{r}"
        );
        let (v, why) = run("VALUE=DATE:20260217", r);
        assert_eq!((v.len(), why), (total, EndReason::RangeEnd), "{r}");
        let set = parse("VALUE=DATE:20260217", r);
        assert_eq!(
            set.nth_or_end(total as u64).unwrap(),
            Nth::End(EndReason::RangeEnd),
            "{r}"
        );
    }
}

#[test]
fn hebrew_daily_runs_into_the_end_of_hebrew_year_9999() {
    // Panicked at cursor.rs:192 before ADR-0052.
    let (v, why) = run(
        "VALUE=DATE:62300101",
        "RSCALE=HEBREW;FREQ=DAILY;BYMONTHDAY=1",
    );
    assert_eq!(why, EndReason::RangeEnd);
    assert_eq!(v.len(), 121);
    assert_eq!(v.last().unwrap(), "6239-08-28");
}

#[test]
fn a_dtstart_outside_the_calendar_range_is_a_one_instance_set() {
    // ADR-0052: a representable DTSTART is valid. Gregorian 9000 is
    // Ethiopian Amete Alem year 14492, outside ICU4X's years.
    let (v, why) = run("VALUE=DATE:90000101", "RSCALE=ETHIOAA;FREQ=YEARLY");
    assert_eq!(
        (v, why),
        (vec!["9000-01-01".to_string()], EndReason::RangeEnd)
    );
    let set = parse("VALUE=DATE:90000101", "RSCALE=ETHIOAA;FREQ=YEARLY;COUNT=3");
    assert_eq!(set.iter_rev().unwrap().count(), 1);
}

/// Cursor and oracle over the whole range, with end reasons.
fn agree_to_range_end(dtstart: &str, rule: &str) -> Vec<Occurrence> {
    let set = parse(dtstart, rule);
    let mut it = set.iter().unwrap();
    let cursor: Vec<Occurrence> = it.by_ref().collect();
    let horizon = occur::spec::range::MAX_CIVIL;
    let oracle = set
        .expand(occur::__internal::Strategy::Oracle, horizon, usize::MAX)
        .unwrap();
    assert_eq!(cursor, oracle, "{dtstart} {rule}");
    cursor
}

#[test]
fn leap_month_rules_with_a_weekday_are_not_cut_by_a_heuristic() {
    // ADR-0054: the cursor must not stop after 400 empty Chinese years.
    let rule = "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;BYDAY=WE;COUNT=4";
    let v = agree_to_range_end("VALUE=DATE:20260217", rule);
    let s: Vec<String> = v.iter().map(|o| o.to_string()).collect();
    assert_eq!(s, ["2026-02-17", "2039-06-22", "2066-06-23", "2191-06-22"]);
    // 592-year gap between 2194-04-21 and 2786-04-21 (both 3L-01 on Monday).
    let long_gap = agree_to_range_end(
        "VALUE=DATE:21940421",
        "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=3L;BYMONTHDAY=1;BYDAY=MO;COUNT=2",
    );
    let s2: Vec<String> = long_gap.iter().map(|o| o.to_string()).collect();
    assert_eq!(s2, ["2194-04-21", "2786-04-21"]);
    let v = agree_to_range_end(
        "VALUE=DATE:92780524",
        "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=4L;BYDAY=TU",
    );
    assert!(v.len() > 2);
}

#[test]
fn hebrew_adar_i_with_skip_forward() {
    // Checked against convertdate and pyluach (1 Adar 5786, 1 Adar I 5787,
    // 1 Adar 5788).
    let v = common::agree_opts(
        "DTSTART;VALUE=DATE:20260101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;SKIP=FORWARD;COUNT=4",
        &opts(),
        10,
    );
    assert_eq!(v, ["2026-01-01", "2026-02-18", "2027-02-08", "2028-02-28"]);
}

#[test]
fn backward_skip_before_the_period_start_is_inside_the_oracle_bound() {
    // A property-test seed: the oracle had not visited the period that
    // produced 2000-07-01 (the day before its own start), so the harness
    // compared 12 cursor dates with 11 oracle dates. complete_below now
    // allows for the one-day reach of SKIP=BACKWARD.
    let v = common::agree_opts(
        "DTSTART;VALUE=DATE:19990811\nRRULE:RSCALE=CHINESE;FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=-30;SKIP=BACKWARD",
        &opts(),
        12,
    );
    assert_eq!(v.len(), 12);
    assert_eq!(v.last().unwrap(), "2000-07-01");
}

/// Counts every calendar operation, so a cost bound is a number of steps
/// rather than wall-clock time (S3).
struct Counting {
    inner: Arc<dyn Calendar>,
    calls: Arc<AtomicU64>,
}

impl std::fmt::Debug for Counting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Counting({})", self.inner.cldr_name())
    }
}

impl Counting {
    fn tick(&self) {
        self.calls.fetch_add(1, Ordering::Relaxed);
    }
}

impl Calendar for Counting {
    fn cldr_name(&self) -> &'static str {
        self.inner.cldr_name()
    }
    fn date_from_days(&self, days: i64) -> CalResult<CalDate> {
        self.tick();
        self.inner.date_from_days(days)
    }
    fn months(&self, year: i32) -> CalResult<Vec<MonthId>> {
        self.tick();
        self.inner.months(year)
    }
    fn month_start(&self, year: i32, month: MonthId) -> CalResult<Option<i64>> {
        self.tick();
        self.inner.month_start(year, month)
    }
    fn days_in_month(&self, year: i32, month: MonthId) -> CalResult<Option<u8>> {
        self.tick();
        self.inner.days_in_month(year, month)
    }
    fn max_month(&self) -> u8 {
        self.inner.max_month()
    }
    fn leap_month_possible(&self, num: u8) -> bool {
        self.inner.leap_month_possible(num)
    }
    fn max_days_in_month(&self) -> u8 {
        self.inner.max_days_in_month()
    }
    fn max_days_in_year(&self) -> u16 {
        self.inner.max_days_in_year()
    }
    fn is_native_gregorian(&self) -> bool {
        self.inner.is_native_gregorian()
    }
    fn to_days(&self, year: i32, month: MonthId, day: u8) -> CalResult<Option<i64>> {
        self.tick();
        self.inner.to_days(year, month, day)
    }
    fn year_start(&self, year: i32) -> CalResult<i64> {
        self.tick();
        self.inner.year_start(year)
    }
    fn year_len(&self, year: i32) -> CalResult<i64> {
        self.tick();
        self.inner.year_len(year)
    }
    fn all_month_ids(&self) -> Vec<MonthId> {
        self.inner.all_month_ids()
    }
}

struct CountingProvider(Arc<AtomicU64>);

impl CalendarProvider for CountingProvider {
    fn calendar(&self, cldr_name: &str) -> Option<Arc<dyn Calendar>> {
        let inner = IcuCalendars::new().calendar(cldr_name)?;
        Some(Arc::new(Counting {
            inner,
            calls: self.0.clone(),
        }))
    }
}

/// Calendar operations the cursor uses to run `rule` to the range end.
fn calendar_calls(dtstart: &str, rule: &str) -> (u64, EndReason) {
    let calls = Arc::new(AtomicU64::new(0));
    let opts = Options::default().with_calendars(Arc::new(CountingProvider(calls.clone())));
    let set = common::set_opts(&format!("DTSTART;{dtstart}\nRRULE:{rule}"), &opts);
    calls.store(0, Ordering::Relaxed);
    let mut it = set.iter().unwrap();
    let n = it.by_ref().count();
    assert!(n > 0);
    (calls.load(Ordering::Relaxed), it.end_reason().unwrap())
}

#[test]
fn monthly_leap_month_rule_reaches_the_range_end_in_linear_steps() {
    // ADR-0055: the walk was quadratic in the span (120 s with no output).
    // S3: the bound is a count of calendar operations, not wall-clock time,
    // so it cannot fail on a slow runner. The linear walk makes 404,143
    // calls over the roughly 95,000 months from 2026 to 9999 (about 4 per
    // month); the bound is three times that, rounded.
    let (calls, why) = calendar_calls(
        "VALUE=DATE:20260217",
        "RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L",
    );
    assert_eq!(why, EndReason::RangeEnd);
    assert!(calls < 1_250_000, "{calls} calendar operations");
    let (_, why) = run(
        "VALUE=DATE:90000101",
        "RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L",
    );
    assert_eq!(why, EndReason::RangeEnd);
}

/// F1: the oracle dropped the last in-range month or year when the period
/// after it lay outside the calendar's range; the cursor was right.
#[test]
fn oracle_keeps_the_last_period_before_a_calendar_range_end() {
    let v = agree_to_range_end("VALUE=DATE:99991101", "RSCALE=JAPANESE;FREQ=MONTHLY");
    let days: Vec<String> = v.iter().map(|o| o.to_string()).collect();
    assert_eq!(days, ["9999-11-01", "9999-12-01"]);
    agree_to_range_end(
        "VALUE=DATE:94330421",
        "RSCALE=BUDDHIST;FREQ=MONTHLY;INTERVAL=252",
    );
    agree_to_range_end(
        "VALUE=DATE:62000101",
        "RSCALE=HEBREW;FREQ=MONTHLY;BYMONTHDAY=1",
    );
}

/// B2 (ADR-0059, ADR-0061): a SKIP=FORWARD day past ETHIOAA's range that a
/// plain BYDAY rules out is not a candidate, in the cursor as in the
/// oracle. Before 0.1.0 the cursor stopped after 4507-08-26.
#[test]
fn skip_forward_day_ruled_out_by_byday_does_not_end_the_rule() {
    let rule = "RSCALE=ETHIOAA;FREQ=MONTHLY;BYMONTHDAY=1,30;BYDAY=SU;SKIP=FORWARD";
    let (v, why) = run("VALUE=DATE:45070826", rule);
    assert_eq!(v, ["4507-08-26", "4507-09-25"]);
    assert_eq!(why, EndReason::RangeEnd);
    let set = parse("VALUE=DATE:45070826", rule);
    let oracle: Vec<String> = set
        .expand(
            occur::__internal::Strategy::Oracle,
            occur::spec::range::MAX_CIVIL,
            usize::MAX,
        )
        .unwrap()
        .iter()
        .map(|o| o.to_string())
        .collect();
    assert_eq!(oracle, v);
}

/// B4 (ADR-0061): an index past every possible member answers in a bounded
/// number of steps (periods visited) on sets with no closed form: zoned
/// sub-daily rules, RSCALE rules, and sets with EXDATE or RDATE. Before 0.1.0
/// the first one walked one second at a time (still running after 30 s).
#[test]
fn huge_nth_without_a_closed_form_takes_bounded_steps() {
    let cases = [
        "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=SECONDLY",
        "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=MINUTELY;INTERVAL=7",
        "DTSTART:20260101T090000\nRRULE:RSCALE=GREGORIAN;FREQ=SECONDLY",
        "DTSTART:20260101T090000\nRRULE:RSCALE=HEBREW;FREQ=MINUTELY",
        "DTSTART:20260101T090000\nRRULE:FREQ=SECONDLY\nEXDATE:20260101T090001",
        "DTSTART:20260101T090000\nRRULE:FREQ=HOURLY\nRDATE:20260101T093000",
        "DTSTART:20260101T090000\nRRULE:RSCALE=CHINESE;FREQ=SECONDLY;BYMONTH=11L",
        "DTSTART:20260101T090000\nRRULE:FREQ=SECONDLY;BYSECOND=0,30\n\
         RRULE:FREQ=MINUTELY;UNTIL=20260102T000000",
    ];
    for text in cases {
        let o = opts().with_multiple_rrules(occur::options::MultipleRrules::Union);
        let set = common::set_opts(text, &o);
        for n in [u64::MAX, 1 << 63, (1 << 63) - 1] {
            occur::__internal::steps::reset(10_000);
            let got = set.nth_or_end(n).unwrap();
            let steps = occur::__internal::steps::steps();
            assert_eq!(got, Nth::End(EndReason::RangeEnd), "{text}");
            assert!(steps < 10_000, "{steps} steps: {text}");
        }
    }
    occur::__internal::steps::reset(u64::MAX);
}

/// S6: the range end is found when DTSTART lies past it. Before 0.1.0 the
/// CLI printed 9999-12-31 here.
#[test]
fn calendar_range_end_when_dtstart_is_past_it() {
    let set = parse("VALUE=DATE:70000101", "RSCALE=HEBREW;FREQ=YEARLY");
    assert_eq!(
        set.calendar_range_end().unwrap().map(|d| d.to_string()),
        Some("6239-09-25".to_string())
    );
}
