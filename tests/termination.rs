// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Termination of rules with long or infinite empty stretches (ADR-0010).

mod common;
use common::{agree, strs};
use std::time::Instant;

/// February 30 never exists: only DTSTART, and the cursor stops after an
/// empty span of 400 x INTERVAL years instead of looping.
#[test]
fn impossible_rule_terminates() {
    let t = Instant::now();
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
            10
        ),
        strs(&["2025-01-01T00:00:00"])
    );
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRRULE:FREQ=MONTHLY;BYMONTH=2;BYMONTHDAY=30",
            10
        ),
        strs(&["2025-01-01T00:00:00"])
    );
    assert!(t.elapsed().as_secs() < 60);
}

/// The first match is 1500 years after DTSTART, more than one 400-year
/// cycle but within 400 x INTERVAL: years 2100 + 500k are leap only when
/// divisible by 400; 2100, 2600, 3100 are not, 3600 is.
#[test]
fn long_gap_beyond_one_cycle_is_found() {
    assert_eq!(
        agree(
            "DTSTART:21000228T000000\nRRULE:FREQ=YEARLY;INTERVAL=500;COUNT=2;BYMONTH=2;BYMONTHDAY=29",
            10
        ),
        strs(&["2100-02-28T00:00:00", "3600-02-29T00:00:00"])
    );
}

/// WEEKLY;INTERVAL=2 realigns with the Gregorian cycle only after 800
/// years (20871 weeks per 400 years is odd); a sparse rule still works.
#[test]
fn weekly_interval_two_sparse() {
    // Feb 29 that is a Monday, every other week from Mon 2016-02-29.
    // 2016-02-29 + 14k days: next Monday Feb 29 in the same parity class.
    let got = agree(
        "DTSTART:20160229T000000\nRRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=2;BYMONTH=2;BYDAY=MO",
        10,
    );
    assert_eq!(got[0], "2016-02-29T00:00:00");
    assert_eq!(got.len(), 2);
}

/// Instances stop at the end of jiff's civil range (year 9999).
#[test]
fn stops_at_year_9999() {
    let s = common::set("DTSTART:99981231T000000\nRRULE:FREQ=YEARLY");
    let v: Vec<_> = s.iter().unwrap().collect();
    assert_eq!(v.len(), 2);
}

/// Why the empty span is 400 x INTERVAL *years* expressed as a count of
/// FREQ periods, not 400 x INTERVAL FREQ units (ADR-0010). DAILY: Feb 29
/// after 2097 is in 2104 (2100 is not a leap year), 2555 days later, far
/// beyond 400 days. A literal "400 days" bound would stop early.
#[test]
fn daily_gap_longer_than_400_days() {
    assert_eq!(
        agree(
            "DTSTART:20970301T000000\nRRULE:FREQ=DAILY;COUNT=2;BYMONTH=2;BYMONTHDAY=29",
            3
        ),
        strs(&["2097-03-01T00:00:00", "2104-02-29T00:00:00"])
    );
}

/// MONTHLY: Feb 29 on a Monday falls in 2072, then 2112 (480 months later,
/// beyond 400 months).
#[test]
fn monthly_gap_longer_than_400_months() {
    assert_eq!(
        agree(
            "DTSTART:20720301T000000\nRRULE:FREQ=MONTHLY;COUNT=2;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            3
        ),
        strs(&["2072-03-01T00:00:00", "2112-02-29T00:00:00"])
    );
}

/// YEARLY;INTERVAL=3: 400 % 3 == 1, so the visited years only return to
/// the same position in the 400-year cycle after 1200 years; Feb 29 every
/// third year from 2001 first lands on 2004.
#[test]
fn yearly_interval_three_residues() {
    assert_eq!(
        agree(
            "DTSTART:20010228T000000\nRRULE:FREQ=YEARLY;INTERVAL=3;COUNT=3;BYMONTH=2;BYMONTHDAY=29",
            4
        ),
        strs(&[
            "2001-02-28T00:00:00",
            "2004-02-29T00:00:00",
            "2016-02-29T00:00:00"
        ])
    );
}

/// A sub-daily rule that can never match (the shape of a timeout found by
/// fuzzing). MINUTELY;INTERVAL=72 from 00:00 visits only the 20 times of day
/// that are multiples of 72 minutes; 04:00 (240 min) and 16:00 (960 min)
/// are not among them, so only DTSTART exists. The time-of-day cycle
/// (20 periods here) stops the walk long before the 400-year limit.
#[test]
fn sub_daily_time_of_day_cycle_terminates() {
    let t = Instant::now();
    let s = common::set(
        "DTSTART:20250101T000000\nRRULE:FREQ=MINUTELY;INTERVAL=72;BYHOUR=4,16;BYMINUTE=0",
    );
    let got: Vec<String> = s.iter().unwrap().map(|o| common::short(&o)).collect();
    assert_eq!(got, strs(&["2025-01-01T00:00:00"]));
    assert!(t.elapsed().as_secs() < 10);
}

// ADR-0010, ADR-0027: found by cargo-fuzz (timeout). A MINUTELY period
// holds one candidate, so BYSETPOS=3,15 can never select anything; the
// rule is only DTSTART and must end without walking the 400 x INTERVAL span.
#[test]
fn unreachable_bysetpos_terminates() {
    let t = Instant::now();
    let s = common::set(
        "DTSTART:20250309T013000\nRRULE:FREQ=MINUTELY;INTERVAL=2;BYHOUR=9,2,11,12,13;BYDAY=TU,WE,TH;BYSETPOS=3,15",
    );
    let got: Vec<String> = s.iter().unwrap().map(|o| common::short(&o)).collect();
    assert_eq!(got, strs(&["2025-03-09T01:30:00"]));
    assert!(t.elapsed().as_secs() < 10);
}

// The same rule with a reachable position still expands: BYSETPOS=1 of a
// one-candidate MINUTELY period is the candidate itself.
#[test]
fn reachable_bysetpos_on_minutely_expands() {
    let got = common::agree(
        "DTSTART:20250311T090000\nRRULE:FREQ=MINUTELY;INTERVAL=30;BYHOUR=9;BYSETPOS=1,15;COUNT=3",
        3,
    );
    assert_eq!(
        got,
        strs(&[
            "2025-03-11T09:00:00",
            "2025-03-11T09:30:00",
            "2025-03-12T09:00:00"
        ])
    );
}

/// Runs every access path on a rule whose time-of-day filter no reachable
/// period start can pass, and requires each to finish within one second
/// (ADR-0010). Returns the forward expansion.
fn empty_time_of_day(text: &str) -> Vec<String> {
    let s = common::set(text);
    let t = Instant::now();
    let fwd: Vec<String> = s.iter().unwrap().map(|o| common::short(&o)).collect();
    // Query values must have DTSTART's value type.
    let z = if matches!(s.dtstart(), occur::sets::Stamp::Floating(_)) {
        ""
    } else {
        "Z"
    };
    let lo = occur::sets::parse_dtstart(&format!("DTSTART:20200101T000000{z}")).unwrap();
    let hi = occur::sets::parse_dtstart(&format!("DTSTART:20300101T000000{z}")).unwrap();
    // No COUNT or UNTIL, so reverse iteration needs an upper bound.
    let rev: Vec<String> = s
        .iter_rev_from(&hi)
        .unwrap()
        .map(|o| common::short(&o))
        .collect();
    assert_eq!(fwd, rev);
    assert_eq!(s.nth(1).unwrap(), None);
    // Only DTSTART can fall in the window.
    let win: Vec<String> = s
        .between(&lo, &hi)
        .unwrap()
        .iter()
        .map(common::short)
        .collect();
    assert!(win.iter().all(|w| fwd.contains(w)), "{win:?}");
    assert!(!s.contains(&hi).unwrap());
    let el = t.elapsed();
    assert!(el.as_millis() < 1000, "{text}: took {el:?}");
    fwd
}

// Review item 1: SECONDLY;INTERVAL=2 from an even second never reaches
// second 59; the day-level part used to bypass the time-of-day stop.
#[test]
fn secondly_unreachable_bysecond_with_bymonthday() {
    let got = empty_time_of_day(
        "DTSTART;TZID=Asia/Kolkata:20140717T051512\nRRULE:FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15",
    );
    assert_eq!(got, strs(&["2014-07-17T05:15:12+05:30"]));
}

#[test]
fn secondly_unreachable_bysecond_with_bymonthday_and_byday() {
    let got = empty_time_of_day(
        "DTSTART;TZID=Asia/Kolkata:20140717T051512\nRRULE:FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15;BYDAY=MO",
    );
    assert_eq!(got, strs(&["2014-07-17T05:15:12+05:30"]));
}

// MINUTELY;INTERVAL=4 from minute 1 only reaches odd minutes 1, 5, 9, ...
// (gcd(4, 1440) = 4), so BYMINUTE=2 never matches, with or without day parts.
#[test]
fn minutely_unreachable_byminute_with_day_parts() {
    for parts in [
        "BYMONTHDAY=15",
        "BYDAY=MO",
        "BYMONTH=2;BYYEARDAY=40",
        "BYMONTH=3",
    ] {
        let rule =
            format!("DTSTART:20250101T000100\nRRULE:FREQ=MINUTELY;INTERVAL=4;BYMINUTE=2;{parts}");
        assert_eq!(
            empty_time_of_day(&rule),
            strs(&["2025-01-01T00:01:00"]),
            "{parts}"
        );
    }
}

// The joint case (ADR-0010 (2)): MINUTELY;INTERVAL=7 reaches every minute
// of the day, but 7 x 1440 minutes is one week, so each time of day falls on
// one weekday only. From 2025-01-01 00:01 (a Wednesday) the six BYHOUR x
// BYMINUTE times land on Mon, Tue, Wed, Sat and Sun, never on a Friday.
#[test]
fn minutely_time_of_day_and_weekday_jointly_unreachable() {
    let got = empty_time_of_day(
        "DTSTART:20250101T000100\nRRULE:FREQ=MINUTELY;INTERVAL=7;BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR",
    );
    assert_eq!(got, strs(&["2025-01-01T00:01:00"]));
    // From minute 0 the same times reach Thursday, Friday and others, so
    // the rule is not empty: the check must not over-approximate.
    let s = common::set(
        "DTSTART:20250101T000000\nRRULE:FREQ=MINUTELY;INTERVAL=7;BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR;COUNT=3",
    );
    let v: Vec<String> = s.iter().unwrap().map(|o| common::short(&o)).collect();
    assert_eq!(v.len(), 3);
    assert!(
        v[1..].iter().all(|t| t.contains("T06:55")
            || t.contains("T06:57")
            || t.contains("T14:5")
            || t.contains("T16:5")),
        "{v:?}"
    );
}

// MINUTELY;INTERVAL=7 is coprime to 1440 minutes, so every minute of the
// day is reachable; HOURLY;INTERVAL=5 is coprime to 24 hours. Neither may
// be declared empty.
#[test]
fn coprime_intervals_stay_reachable() {
    let got = common::agree(
        "DTSTART:20250101T000100\nRRULE:FREQ=MINUTELY;INTERVAL=7;BYHOUR=3;BYMINUTE=2;BYMONTHDAY=15;COUNT=2",
        2,
    );
    assert_eq!(got[0], "2025-01-01T00:01:00");
    assert_eq!(got.len(), 2);
    let got = common::agree(
        "DTSTART:20250101T010000\nRRULE:FREQ=HOURLY;INTERVAL=5;BYHOUR=2;BYDAY=FR;COUNT=2",
        2,
    );
    assert_eq!(got.len(), 2);
}

// Control: the same review rule from an odd second does reach second 59.
#[test]
fn secondly_reachable_bysecond_with_bymonthday() {
    let t = Instant::now();
    let got = common::agree(
        "DTSTART;TZID=Asia/Kolkata:20140717T051513\nRRULE:FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15;COUNT=3",
        3,
    );
    assert_eq!(
        got,
        strs(&[
            "2014-07-17T05:15:13+05:30",
            "2014-08-15T00:00:59+05:30",
            "2014-08-15T00:01:59+05:30"
        ])
    );
    assert!(t.elapsed().as_secs() < 30);
}
