// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RFC 7529 with RSCALE=GREGORIAN, which Occur implements natively: the
//! §4.3.4 example (transcribed in tests/fixtures/rfc7529_examples.txt) and
//! the SKIP processing points of §4.1 (ADR-0031). Non-Gregorian examples
//! run in crates/occur-icu/tests.

mod common;
use common::{agree, strs};
use occur::sets::RecurrenceSet;

#[test]
fn rfc7529_4_3_4_gregorian_examples() {
    let ex = common::load_examples(include_str!("fixtures/rfc7529_examples.txt"));
    let greg: Vec<_> = ex.iter().filter(|e| e.title.starts_with("4.3.4")).collect();
    assert_eq!(greg.len(), 2);
    for e in greg {
        let want: Vec<String> = e
            .expected
            .iter()
            .map(|r| r.split(' ').nth(1).unwrap().to_string())
            .collect();
        let got = agree(&e.lines.join("\n"), want.len());
        assert_eq!(got, want, "{}", e.title);
    }
}

/// SKIP=BACKWARD on the same rule: Feb 28 in common years.
#[test]
fn leap_day_backward() {
    assert_eq!(
        agree(
            "DTSTART;VALUE=DATE:20120229\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;SKIP=BACKWARD;COUNT=3",
            10
        ),
        strs(&["2012-02-29", "2013-02-28", "2014-02-28"])
    );
}

/// SKIP=OMIT (the default) is RFC 5545 behaviour.
#[test]
fn omit_is_rfc5545() {
    assert_eq!(
        agree(
            "DTSTART;VALUE=DATE:20120229\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;SKIP=OMIT;COUNT=2",
            10
        ),
        strs(&["2012-02-29", "2016-02-29"])
    );
}

/// MONTHLY from the 31st with FORWARD: invalid days move to the 1st of
/// the next month (Feb 31 -> Mar 1, Apr 31 -> May 1). The moved Mar 1 and
/// the real Mar 31 are both instances.
#[test]
fn monthly_31_forward() {
    assert_eq!(
        agree(
            "DTSTART:20250131T090000\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;SKIP=FORWARD;COUNT=5",
            10
        ),
        strs(&[
            "2025-01-31T09:00:00",
            "2025-03-01T09:00:00",
            "2025-03-31T09:00:00",
            "2025-05-01T09:00:00",
            "2025-05-31T09:00:00",
        ])
    );
}

/// ... and BACKWARD: the last day of the short month.
#[test]
fn monthly_31_backward() {
    assert_eq!(
        agree(
            "DTSTART:20250131T090000\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;SKIP=BACKWARD;COUNT=4",
            10
        ),
        strs(&[
            "2025-01-31T09:00:00",
            "2025-02-28T09:00:00",
            "2025-03-31T09:00:00",
            "2025-04-30T09:00:00"
        ])
    );
}

/// Two invalid days that SKIP onto the same date are one instance
/// (BYMONTHDAY=29,30,31 BACKWARD in February 2025 -> Feb 28 once).
#[test]
fn skip_duplicates_collapse() {
    assert_eq!(
        agree(
            "DTSTART:20250129T000000\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;BYMONTHDAY=29,30,31;SKIP=BACKWARD;COUNT=4",
            10
        ),
        strs(&[
            "2025-01-29T00:00:00",
            "2025-01-30T00:00:00",
            "2025-01-31T00:00:00",
            "2025-02-28T00:00:00"
        ])
    );
}

/// The skipped date is still subject to BYDAY (it follows SKIP in the
/// §4.1 order): Mar 1 2025 is a Saturday, so BYDAY=SA keeps it; in 2026
/// (Mar 1 is a Sunday) it is dropped.
#[test]
fn byday_applies_after_skip() {
    assert_eq!(
        agree(
            "DTSTART:20250131T000000\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;BYMONTHDAY=31;BYDAY=SA;SKIP=FORWARD;COUNT=3",
            10
        )[..2],
        strs(&["2025-01-31T00:00:00", "2025-03-01T00:00:00"])[..]
    );
}

/// When BYMONTHDAY is a limit (YEARLY with BYYEARDAY), SKIP never applies:
/// limits do not produce dates (ADR-0031).
#[test]
fn no_skip_when_monthday_limits() {
    assert_eq!(
        agree(
            "DTSTART:20230101T000000\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;BYYEARDAY=60;BYMONTHDAY=29;SKIP=FORWARD;COUNT=2",
            10
        ),
        strs(&["2023-01-01T00:00:00", "2024-02-29T00:00:00"])
    );
}

/// Negative BYMONTHDAY out of range (ADR-0031): -30 in a 28-day February
/// names the position before day 1. FORWARD -> Feb 1, BACKWARD -> Jan 31.
#[test]
fn negative_out_of_range() {
    assert_eq!(
        agree(
            "DTSTART:20250201T000000\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;BYMONTH=2;BYMONTHDAY=-30;SKIP=FORWARD;COUNT=2",
            10
        ),
        strs(&["2025-02-01T00:00:00", "2026-02-01T00:00:00"])
    );
    assert_eq!(
        agree(
            "DTSTART:20250201T000000\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-30;SKIP=BACKWARD;COUNT=2",
            10
        ),
        strs(&["2025-02-01T00:00:00", "2026-01-31T00:00:00"])
    );
}

/// RFC 7529 MUST NOTs and RSCALE names (ADR-0030).
#[test]
fn rscale_names_and_errors() {
    // Case-insensitive, alias "gregorian" -> CLDR "gregory".
    assert!(
        RecurrenceSet::parse("DTSTART:20250101T000000\nRRULE:RSCALE=gregorian;FREQ=DAILY").is_ok()
    );
    assert!(
        RecurrenceSet::parse("DTSTART:20250101T000000\nRRULE:RSCALE=GREGORY;FREQ=DAILY").is_ok()
    );
    for bad in [
        "DTSTART:20250101T000000\nRRULE:FREQ=YEARLY;SKIP=FORWARD",
        "DTSTART:20250101T000000\nRRULE:RSCALE=MARTIAN;FREQ=YEARLY",
        "DTSTART:20250101T000000\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;BYMONTH=5L",
        "DTSTART:20250101T000000\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;BYMONTH=13",
        "DTSTART:20250101T000000\nRRULE:FREQ=YEARLY;BYMONTH=2L",
    ] {
        assert!(RecurrenceSet::parse(bad).is_err(), "{bad}");
    }
    // Known CLDR calendar without a provider: Unsupported, not Rule.
    let e = RecurrenceSet::parse("DTSTART:20250101T000000\nRRULE:RSCALE=HEBREW;FREQ=YEARLY")
        .unwrap_err();
    assert!(matches!(e, occur::Error::Unsupported(_)), "{e}");
}
