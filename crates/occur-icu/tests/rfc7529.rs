// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RFC 7529 §4.3 calendar-date columns and RSCALE edge cases. The examples
//! themselves run one per test in rfc7529_examples.rs (generated).

#[path = "../../../tests/common/mod.rs"]
mod common;

use occur::builder::MonthId;
use occur::options::Options;
use occur::sets::RecurrenceSet;
use occur::spec::calendar::CalendarProvider;
use occur_icu::IcuCalendars;
use std::sync::Arc;

fn opts() -> Options {
    Options::default().with_calendars(Arc::new(IcuCalendars::new()))
}

fn day_number(greg: &str) -> i64 {
    let y: i32 = greg[0..4].parse().unwrap();
    let m: u8 = greg[5..7].parse().unwrap();
    let d: u8 = greg[8..10].parse().unwrap();
    occur::civil::days_from_civil(y, m, d)
}

/// `{C}46500101` -> (prefix, year, month id, day).
fn cal_date(s: &str) -> (char, i32, MonthId, u8) {
    let p = s.chars().nth(1).unwrap();
    let body = &s[3..];
    let year: i32 = body[0..4].parse().unwrap();
    let leap = body.len() == 9;
    let num: u8 = body[4..6].parse().unwrap();
    let month = if leap {
        MonthId::leap(num)
    } else {
        MonthId::new(num)
    };
    let day: u8 = body[body.len() - 2..].parse().unwrap();
    (p, year, month, day)
}

/// The calendar-date column of each table: month, leap flag and day must
/// match ICU4X exactly. Years are compared up to a constant per table
/// because RFC 7529 §2 notes "the Chinese calendar years shown in the
/// examples are based on the Unicode (ICU) library's Chinese calendar
/// epoch" and "the choice of one over another does not impact the actual
/// calculation of the Gregorian equivalent dates". The offsets ICU4X uses
/// are asserted so a change would be noticed.
#[test]
fn rfc7529_calendar_columns() {
    let ex = common::load_examples(include_str!("../../../tests/fixtures/rfc7529_examples.txt"));
    for e in ex.iter().filter(|e| !e.title.starts_with("4.3.4")) {
        let mut offset = None;
        for row in &e.expected {
            let (cdate, greg) = row.split_once(' ').unwrap();
            let (p, y, m, d) = cal_date(cdate);
            let name = match p {
                'C' => "chinese",
                'E' => "ethiopic",
                'H' => "hebrew",
                _ => unreachable!(),
            };
            let cal = IcuCalendars::new().calendar(name).unwrap();
            let got = cal.date_from_days(day_number(greg)).unwrap();
            assert_eq!((got.month, got.day), (m, d), "{} {row}", e.title);
            let off = y - got.year;
            assert_eq!(
                *offset.get_or_insert(off),
                off,
                "{} year offset changes",
                e.title
            );
        }
        let expected_offset = match e.title.as_str() {
            // ICU4X's Chinese extended year is the related ISO year:
            // 4650 (ICU4C epoch) - 2013.
            t if t.contains("Chinese") => 2637,
            // Ethiopic (Amete Mihret) and Hebrew (Anno Mundi) years agree.
            _ => 0,
        };
        assert_eq!(offset, Some(expected_offset), "{}", e.title);
    }
}

/// RFC 7529 §4.2 (ADR-0032): ICU4C numbers Hebrew months 1..13 with 6 as
/// the leap month; iCalendar uses 5L. ICU4X month codes already use 5L.
/// Adar I 5774 (20140208, RFC table 4.3.3) is 5L; Adar 5775 is 6.
#[test]
fn hebrew_month_numbering() {
    let heb = IcuCalendars::new().calendar("hebrew").unwrap();
    let d = heb.date_from_days(day_number("2014-02-08")).unwrap();
    assert_eq!((d.year, d.month, d.day), (5774, MonthId::leap(5), 8));
    let d = heb.date_from_days(day_number("2015-02-27")).unwrap();
    assert_eq!((d.year, d.month, d.day), (5775, MonthId::new(6), 8));
    assert_eq!(heb.months(5774).unwrap().len(), 13);
    assert_eq!(heb.months(5775).unwrap().len(), 12);
    assert!(heb.months(5774).unwrap().contains(&MonthId::leap(5)));
    assert!(heb.leap_month_possible(5));
    assert!(!heb.leap_month_possible(6));
    assert_eq!(heb.max_month(), 12);
}

/// Same Hebrew rule with SKIP=BACKWARD and OMIT: month 5 instead of 6 in
/// common years, or nothing. Expected dates are ICU4X's own conversion of
/// the Hebrew dates the rule names, not literals.
#[test]
fn hebrew_backward_and_omit() {
    let heb = IcuCalendars::new().calendar("hebrew").unwrap();
    let to_greg = |y: i32, m: MonthId, d: u8| {
        let z = heb.to_days(y, m, d).unwrap().unwrap();
        occur::civil::Date::from_days(z).to_string()
    };
    let got = common::agree_opts(
        "DTSTART;VALUE=DATE:20140208\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=8;SKIP=BACKWARD;COUNT=3",
        &opts(),
        5,
    );
    assert_eq!(
        got,
        [
            to_greg(5774, MonthId::leap(5), 8),
            to_greg(5775, MonthId::new(5), 8),
            to_greg(5776, MonthId::leap(5), 8)
        ]
    );
    let got = common::agree_opts(
        "DTSTART;VALUE=DATE:20140208\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=8;COUNT=3",
        &opts(),
        5,
    );
    // 5774, 5776 and 5779 are the leap years among 5774..5779 per ICU4X.
    let leap_years: Vec<i32> = (5774..5790)
        .filter(|y| heb.months(*y).unwrap().len() == 13)
        .take(3)
        .collect();
    assert_eq!(
        got,
        leap_years
            .iter()
            .map(|y| to_greg(*y, MonthId::leap(5), 8))
            .collect::<Vec<_>>()
    );
}

/// Implicit BYMONTH from a DTSTART in a leap month: FREQ=YEARLY alone
/// derives BYMONTH=5L (RFC 7529 §4.1 case 2), which SKIP then handles.
#[test]
fn hebrew_implicit_leap_month() {
    let a = common::agree_opts(
        "DTSTART;VALUE=DATE:20140208\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;SKIP=FORWARD;COUNT=5",
        &opts(),
        6,
    );
    let b = common::agree_opts(
        "DTSTART;VALUE=DATE:20140208\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=8;SKIP=FORWARD;COUNT=5",
        &opts(),
        6,
    );
    assert_eq!(a, b);
}

/// Ethiopic month 13 has 5 or 6 days: BYMONTHDAY=6 with FORWARD lands on
/// the first day of the next year in common years.
#[test]
fn ethiopic_short_13th_month() {
    let eth = IcuCalendars::new().calendar("ethiopic").unwrap();
    let got = common::agree_opts(
        "DTSTART;VALUE=DATE:20130906\nRRULE:RSCALE=ETHIOPIC;FREQ=YEARLY;BYMONTH=13;BYMONTHDAY=6;SKIP=FORWARD;COUNT=4",
        &opts(),
        6,
    );
    for g in &got[1..] {
        let cd = eth.date_from_days(day_number(g)).unwrap();
        assert!(
            (cd.month == MonthId::new(13) && cd.day == 6)
                || (cd.month == MonthId::new(1) && cd.day == 1),
            "{g} -> {cd:?}"
        );
    }
}

/// RFC 7529 §5: "islamicc" is deprecated in favour of "islamic-civil".
#[test]
fn deprecated_islamicc() {
    let a = common::agree_opts(
        "DTSTART;VALUE=DATE:20250301\nRRULE:RSCALE=ISLAMICC;FREQ=MONTHLY;COUNT=6",
        &opts(),
        6,
    );
    let b = common::agree_opts(
        "DTSTART;VALUE=DATE:20250301\nRRULE:RSCALE=ISLAMIC-CIVIL;FREQ=MONTHLY;COUNT=6",
        &opts(),
        6,
    );
    assert_eq!(a, b);
}

#[test]
fn unsupported_and_invalid() {
    for (text, unsupported) in [
        // CLDR names ICU4X has no deterministic calendar for.
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=ISLAMIC;FREQ=YEARLY",
            true,
        ),
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=ISLAMIC-RGSA;FREQ=YEARLY",
            true,
        ),
        // BYWEEKNO is Gregorian only (ADR-0033).
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYWEEKNO=1",
            true,
        ),
        // Not a CLDR name.
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=JULIAN;FREQ=YEARLY",
            false,
        ),
        // Month out of the calendar's range / impossible leap month.
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=13",
            false,
        ),
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=6L",
            false,
        ),
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=ETHIOPIC;FREQ=YEARLY;BYMONTH=2L",
            false,
        ),
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTHDAY=31",
            false,
        ),
    ] {
        let e = RecurrenceSet::parse_with(text, &opts()).unwrap_err();
        assert_eq!(
            matches!(e, occur::Error::Unsupported(_)),
            unsupported,
            "{text}: {e}"
        );
    }
}

/// Chinese leap months: BYMONTH=6L only exists in some years; with OMIT
/// the rule fires only then, and each instance is in month 6L per ICU4X.
#[test]
fn chinese_leap_month() {
    let chi = IcuCalendars::new().calendar("chinese").unwrap();
    let got = common::agree_opts(
        "DTSTART;VALUE=DATE:20250101\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=6L;BYMONTHDAY=1;COUNT=3",
        &opts(),
        4,
    );
    assert_eq!(got.len(), 3);
    for g in &got[1..] {
        let cd = chi.date_from_days(day_number(g)).unwrap();
        assert_eq!((cd.month, cd.day), (MonthId::leap(6), 1), "{g}");
    }
}
