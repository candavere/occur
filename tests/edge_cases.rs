// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Calendar edge cases (WKST, BYWEEKNO, month ends, leap days, BYSETPOS).
//! Expected values are hand-derived; derivations are in the comments.

mod common;
use common::{agree, strs};

/// WEEKLY;INTERVAL=2 with WKST=MO (ADR-0004, RFC "WKST ... significant
/// when a WEEKLY RRULE has an interval greater than 1"). DTSTART Monday
/// 2025-01-06. Weeks start Monday: Jan 6-12 (MO 6, SU 12), Jan 20-26,
/// Feb 3-9.
#[test]
fn wkst_weekly_interval_mo() {
    assert_eq!(
        agree(
            "DTSTART:20250106T090000\nRRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=6;BYDAY=MO,SU;WKST=MO",
            10
        ),
        strs(&[
            "2025-01-06T09:00:00",
            "2025-01-12T09:00:00",
            "2025-01-20T09:00:00",
            "2025-01-26T09:00:00",
            "2025-02-03T09:00:00",
            "2025-02-09T09:00:00",
        ])
    );
}

/// Same with WKST=SU: weeks start Sunday. Jan 5-11 (SU 5 precedes DTSTART,
/// MO 6), Jan 19-25 (19, 20), Feb 2-8 (2, 3), Feb 16-22 (16).
#[test]
fn wkst_weekly_interval_su() {
    assert_eq!(
        agree(
            "DTSTART:20250106T090000\nRRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=6;BYDAY=MO,SU;WKST=SU",
            10
        ),
        strs(&[
            "2025-01-06T09:00:00",
            "2025-01-19T09:00:00",
            "2025-01-20T09:00:00",
            "2025-02-02T09:00:00",
            "2025-02-03T09:00:00",
            "2025-02-16T09:00:00",
        ])
    );
}

/// YEARLY;BYWEEKNO=1 with WKST=MO. Week 1 is the week holding 4 January.
/// 2024: Jan 4 is Thu -> week 1 starts Mon 2024-01-01. 2025: Jan 4 is Sat
/// -> starts Mon 2024-12-30, a day of calendar year 2024 (ADR-0023).
/// 2026: Jan 4 is Sun -> starts Mon 2025-12-29 (calendar 2025). 2027: Jan 4
/// is Mon -> 2027-01-04. Calendar year 2026 contains no week-1 Monday.
#[test]
fn byweekno_monday_week_one_across_year_ends() {
    assert_eq!(
        agree(
            "DTSTART:20240101T000000\nRRULE:FREQ=YEARLY;COUNT=4;BYWEEKNO=1;BYDAY=MO",
            10
        ),
        strs(&[
            "2024-01-01T00:00:00",
            "2024-12-30T00:00:00",
            "2025-12-29T00:00:00",
            "2027-01-04T00:00:00",
        ])
    );
}

/// Non-Monday WKST. 2026: Jan 4 is a Sunday. WKST=SU -> week 1 is Sun Jan 4
/// to Sat Jan 10 (SU 4, MO 5). 2027: Jan 4 is Mon -> Sunday on or before is
/// Jan 3 -> week 1 is Jan 3-9 (SU 3, MO 4). DTSTART 2026-01-01 (Thu) does
/// not match and is emitted first (ADR-0009).
#[test]
fn byweekno_wkst_sunday() {
    assert_eq!(
        agree(
            "DTSTART:20260101T000000\nRRULE:FREQ=YEARLY;COUNT=5;BYWEEKNO=1;BYDAY=MO,SU;WKST=SU",
            10
        ),
        strs(&[
            "2026-01-01T00:00:00",
            "2026-01-04T00:00:00",
            "2026-01-05T00:00:00",
            "2027-01-03T00:00:00",
            "2027-01-04T00:00:00",
        ])
    );
}

/// Same rule with WKST=MO. 2026 week 1 = Mon 2025-12-29 .. Sun 2026-01-04:
/// in calendar 2026 only SU Jan 4 (MO Dec 29 is in 2025). 2027 week 1 =
/// Mon Jan 4 .. Sun Jan 10.
#[test]
fn byweekno_wkst_monday_same_rule() {
    assert_eq!(
        agree(
            "DTSTART:20260101T000000\nRRULE:FREQ=YEARLY;COUNT=4;BYWEEKNO=1;BYDAY=MO,SU;WKST=MO",
            10
        ),
        strs(&[
            "2026-01-01T00:00:00",
            "2026-01-04T00:00:00",
            "2027-01-04T00:00:00",
            "2027-01-10T00:00:00",
        ])
    );
}

/// BYMONTHDAY=31 skips 30-day months and February (invalid dates are
/// omitted, ADR-0008); BYMONTHDAY=-1 is always the last day.
#[test]
fn monthday_31_vs_minus_1() {
    assert_eq!(
        agree(
            "DTSTART:20250131T000000\nRRULE:FREQ=MONTHLY;COUNT=4;BYMONTHDAY=31",
            10
        ),
        strs(&[
            "2025-01-31T00:00:00",
            "2025-03-31T00:00:00",
            "2025-05-31T00:00:00",
            "2025-07-31T00:00:00",
        ])
    );
    assert_eq!(
        agree(
            "DTSTART:20250131T000000\nRRULE:FREQ=MONTHLY;COUNT=4;BYMONTHDAY=-1",
            10
        ),
        strs(&[
            "2025-01-31T00:00:00",
            "2025-02-28T00:00:00",
            "2025-03-31T00:00:00",
            "2025-04-30T00:00:00",
        ])
    );
}

/// Implicit BYMONTHDAY from DTSTART (ADR-0024): MONTHLY from Jan 31.
#[test]
fn monthly_from_31st_implicit() {
    assert_eq!(
        agree("DTSTART:20250131T000000\nRRULE:FREQ=MONTHLY;COUNT=3", 10),
        strs(&[
            "2025-01-31T00:00:00",
            "2025-03-31T00:00:00",
            "2025-05-31T00:00:00",
        ])
    );
}

/// 29 February: YEARLY from a leap day only fires in leap years (2100 is
/// not one, but it is outside this window).
#[test]
fn feb_29_yearly() {
    assert_eq!(
        agree("DTSTART:20240229T120000\nRRULE:FREQ=YEARLY;COUNT=3", 10),
        strs(&[
            "2024-02-29T12:00:00",
            "2028-02-29T12:00:00",
            "2032-02-29T12:00:00",
        ])
    );
}

/// MONTHLY on the 29th skips February 2023 (not a leap year).
#[test]
fn monthday_29_common_year() {
    assert_eq!(
        agree("DTSTART:20230129T000000\nRRULE:FREQ=MONTHLY;COUNT=4", 10),
        strs(&[
            "2023-01-29T00:00:00",
            "2023-03-29T00:00:00",
            "2023-04-29T00:00:00",
            "2023-05-29T00:00:00",
        ])
    );
}

/// BYYEARDAY=366 exists only in leap years (Dec 31); -366 only in leap
/// years (Jan 1); 60 is Mar 1 in a common year, Feb 29 in a leap year.
#[test]
fn byyearday_leap_vs_common() {
    assert_eq!(
        agree(
            "DTSTART:20230101T000000\nRRULE:FREQ=YEARLY;COUNT=3;BYYEARDAY=366",
            10
        ),
        strs(&[
            "2023-01-01T00:00:00",
            "2024-12-31T00:00:00",
            "2028-12-31T00:00:00",
        ])
    );
    assert_eq!(
        agree(
            "DTSTART:20230101T000000\nRRULE:FREQ=YEARLY;COUNT=3;BYYEARDAY=-366",
            10
        ),
        strs(&[
            "2023-01-01T00:00:00",
            "2024-01-01T00:00:00",
            "2028-01-01T00:00:00",
        ])
    );
    assert_eq!(
        agree(
            "DTSTART:20230301T000000\nRRULE:FREQ=YEARLY;COUNT=2;BYYEARDAY=60",
            10
        ),
        strs(&["2023-03-01T00:00:00", "2024-02-29T00:00:00"])
    );
}

/// BYSETPOS is applied per interval to the whole period's set, after the
/// other BYxxx parts and before DTSTART filtering and COUNT (ADR-0027).
/// January 2025 weekdays: first is Wed Jan 1, last Fri Jan 31. Jan 1 is
/// before DTSTART and dropped; it is NOT replaced by Jan 15. February:
/// Feb 1 is a Saturday, so the first weekday is Mon Feb 3.
#[test]
fn bysetpos_per_period_before_count() {
    assert_eq!(
        agree(
            "DTSTART:20250115T090000\nRRULE:FREQ=MONTHLY;COUNT=3;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=1,-1",
            10
        ),
        strs(&[
            "2025-01-15T09:00:00",
            "2025-01-31T09:00:00",
            "2025-02-03T09:00:00",
        ])
    );
}

/// ... and before UNTIL: the last weekday of February 2025 is Fri Feb 28
/// 09:00, which is after UNTIL; BYSETPOS does not fall back to Feb 27.
#[test]
fn bysetpos_before_until() {
    assert_eq!(
        agree(
            "DTSTART:20250131T090000\nRRULE:FREQ=MONTHLY;UNTIL=20250228T000000;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
            10
        ),
        strs(&["2025-01-31T09:00:00"])
    );
}

/// WEEKLY with BYSETPOS: second of {MO, WE, FR} each week = Wednesday.
#[test]
fn bysetpos_weekly() {
    assert_eq!(
        agree(
            "DTSTART:20250106T000000\nRRULE:FREQ=WEEKLY;COUNT=3;BYDAY=MO,WE,FR;BYSETPOS=2",
            10
        ),
        strs(&[
            "2025-01-06T00:00:00",
            "2025-01-08T00:00:00",
            "2025-01-15T00:00:00",
        ])
    );
}

/// YEARLY;BYDAY=1MO without BYMONTH: the first Monday of the YEAR
/// (erratum 3779); with BYMONTH: the first Monday of each listed month.
#[test]
fn yearly_ordinal_scope_errata_1913_3779() {
    assert_eq!(
        agree(
            "DTSTART:20250106T000000\nRRULE:FREQ=YEARLY;COUNT=2;BYDAY=1MO",
            10
        ),
        strs(&["2025-01-06T00:00:00", "2026-01-05T00:00:00"])
    );
    assert_eq!(
        agree(
            "DTSTART:20250106T000000\nRRULE:FREQ=YEARLY;COUNT=3;BYMONTH=1,2;BYDAY=1MO",
            10
        ),
        strs(&[
            "2025-01-06T00:00:00",
            "2025-02-03T00:00:00",
            "2026-01-05T00:00:00",
        ])
    );
    // Last Friday of the year 2025 is Dec 26.
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRRULE:FREQ=YEARLY;COUNT=2;BYDAY=-1FR",
            10
        ),
        strs(&["2025-01-01T00:00:00", "2025-12-26T00:00:00"])
    );
}

/// Erratum 3747 (Note 2 applies to YEARLY only): with BYMONTHDAY present,
/// YEARLY BYDAY is a limit: Friday the 13ths of 2026 are Feb, Mar, Nov.
#[test]
fn yearly_byday_limited_by_monthday_erratum_3747() {
    assert_eq!(
        agree(
            "DTSTART:20260213T000000\nRRULE:FREQ=YEARLY;COUNT=3;BYDAY=FR;BYMONTHDAY=13",
            10
        ),
        strs(&[
            "2026-02-13T00:00:00",
            "2026-03-13T00:00:00",
            "2026-11-13T00:00:00",
        ])
    );
}

/// BYWEEKNO without BYDAY: every day of the week (ADR-0023). 2026 week 10
/// with WKST=MO: week 1 starts Mon 2025-12-29, so week 10 starts
/// 2025-12-29 + 63 days = Mon 2026-03-02.
#[test]
fn byweekno_without_byday_is_whole_week() {
    let got = agree(
        "DTSTART:20260302T000000\nRRULE:FREQ=YEARLY;COUNT=8;BYWEEKNO=10",
        10,
    );
    assert_eq!(got.len(), 8);
    assert_eq!(got[0], "2026-03-02T00:00:00");
    assert_eq!(got[6], "2026-03-08T00:00:00");
    // 2027: week 1 starts Mon 2027-01-04, week 10 starts Mon 2027-03-08.
    assert_eq!(got[7], "2027-03-08T00:00:00");
}

/// BYSECOND=60 is read as 59 (§3.3.5 leap second rule, ADR-0025).
#[test]
fn leap_second_60_is_59() {
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRRULE:FREQ=MINUTELY;COUNT=2;BYSECOND=60",
            10
        ),
        strs(&["2025-01-01T00:00:00", "2025-01-01T00:00:59"])
    );
}

/// ADR-0049: WEEKLY periods are WKST-started weeks counted from the one
/// containing DTSTART. From Friday 2023-02-03 (WKST=MO) the first period
/// is Mon 2023-01-30 to Sun 2023-02-05, so its Sunday is an instance.
#[test]
fn weekly_interval_periods_start_on_wkst() {
    let got = common::agree(
        "DTSTART:20230203T090000\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=SU;COUNT=4",
        4,
    );
    assert_eq!(
        got,
        common::strs(&[
            "2023-02-03T09:00:00",
            "2023-02-05T09:00:00",
            "2023-02-19T09:00:00",
            "2023-03-05T09:00:00"
        ])
    );
    // With WKST=SU the week holding DTSTART is Sun 2023-01-29 to Sat
    // 2023-02-04, so the first Sunday after DTSTART starts period 1 and is
    // skipped; the next period with a Sunday is period 2.
    let got = common::agree(
        "DTSTART:20230203T090000\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=SU;WKST=SU;COUNT=3",
        3,
    );
    assert_eq!(
        got,
        common::strs(&[
            "2023-02-03T09:00:00",
            "2023-02-12T09:00:00",
            "2023-02-26T09:00:00"
        ])
    );
}

/// ADR-0029 (amended for the end state): empty rule parts are rejected.
/// RFC 5545 §3.3.10 `recur` is `recur-rule-part *( ";" recur-rule-part )`,
/// so `;;` and a leading or trailing `;` are not RRULE values. 0.1.1
/// skipped them (found by the shipmonk/rrule corpus, lib-recur's invalid
/// rules 005, 006 and 012); this reverses `empty_rule_parts_are_skipped`.
/// The rule without the empty part still parses.
#[test]
fn empty_rule_parts_are_rejected() {
    let plain = agree("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3", 5);
    assert_eq!(
        plain,
        strs(&[
            "2026-01-01T09:00:00",
            "2026-01-02T09:00:00",
            "2026-01-03T09:00:00",
        ])
    );
    for rule in [
        "FREQ=DAILY;;COUNT=3",
        ";FREQ=DAILY;COUNT=3",
        "FREQ=DAILY;COUNT=3;",
        "FREQ=DAILY; ;COUNT=3",
        ";;",
        "",
    ] {
        let text = format!("DTSTART:20260101T090000\nRRULE:{rule}");
        assert!(
            occur::sets::RecurrenceSet::parse(&text).is_err(),
            "{rule:?}"
        );
        assert!(occur::builder::Rule::parse(rule).is_err(), "{rule:?}");
        assert!(
            occur::spec::codec::RecurParts::from_ical(rule).is_err(),
            "{rule:?}"
        );
    }
}

/// ADR-0023, ADR-0024 (amended in 0.1.1): BYWEEKNO=-53 without BYDAY.
/// Week -53 exists only in an ISO year with 53 weeks, where it is week 1.
/// 2026 and 2032 have 53 weeks (1 January is a Thursday in both); 2027 to
/// 2031 have 52. Week 1 of 2026 is Mon 2025-12-29 to Sun 2026-01-04 (the
/// December days precede DTSTART); week 1 of 2032 is Mon 2031-12-29 to Sun
/// 2032-01-04. With no BYDAY nothing else is derived (ADR-0024), so every
/// day of those weeks is an instance. RFC 8984 would take the weekday from
/// DTSTART instead; that is the next test. libical's known bug (the last
/// week of every year: 2026-12-31, 2027-12-30, ...) does not occur.
#[test]
fn byweekno_minus_53_is_week_one_of_53_week_years() {
    assert_eq!(
        agree(
            "DTSTART:20260101T000000\nRRULE:FREQ=YEARLY;BYWEEKNO=-53",
            11
        ),
        strs(&[
            "2026-01-01T00:00:00",
            "2026-01-02T00:00:00",
            "2026-01-03T00:00:00",
            "2026-01-04T00:00:00",
            "2031-12-29T00:00:00",
            "2031-12-30T00:00:00",
            "2031-12-31T00:00:00",
            "2032-01-01T00:00:00",
            "2032-01-02T00:00:00",
            "2032-01-03T00:00:00",
            "2032-01-04T00:00:00",
        ])
    );
}

/// The same weeks with BYDAY=TH (the weekday of DTSTART, as RFC 8984
/// §4.3.3.1 would infer): the Thursday of week 1 of each 53-week ISO year.
/// 53-week years from 2026: 2026, 2032, 2037, 2043, 2048 (1 January a
/// Thursday, or a Wednesday in a leap year: 2032 and 2048 are leap years
/// starting on Thursday and Wednesday). The Thursday of week 1 is
/// 2026-01-01, 2032-01-01, 2037-01-01, 2043-01-01 and 2048-01-02. This is
/// the result shipmonk/rrule records for libical's BYWEEKNO=-53 bug.
#[test]
fn byweekno_minus_53_with_byday() {
    assert_eq!(
        agree(
            "DTSTART:20260101T000000\nRRULE:FREQ=YEARLY;BYWEEKNO=-53;BYDAY=TH",
            5
        ),
        strs(&[
            "2026-01-01T00:00:00",
            "2032-01-01T00:00:00",
            "2037-01-01T00:00:00",
            "2043-01-01T00:00:00",
            "2048-01-02T00:00:00",
        ])
    );
}
