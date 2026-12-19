// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! DTSTART, UNTIL, RDATE, EXDATE and value-type rules.

mod common;
use common::{agree, set, strs};
use occur::sets::RecurrenceSet;

/// UNTIL with a floating DTSTART is floating and compared on civil time,
/// inclusively (ADR-0012; erratum 4414 removed the sentence requiring UTC).
#[test]
fn until_floating_inclusive() {
    assert_eq!(
        agree(
            "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;UNTIL=20250103T090000",
            10
        ),
        strs(&[
            "2025-01-01T09:00:00",
            "2025-01-02T09:00:00",
            "2025-01-03T09:00:00",
        ])
    );
}

/// UNTIL with a zoned DTSTART is UTC and compared by instant, inclusively:
/// 09:00 EST = 14:00Z.
#[test]
fn until_utc_instant_inclusive() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;UNTIL=20250103T140000Z",
            10
        ),
        strs(&[
            "2025-01-01T09:00:00-05:00",
            "2025-01-02T09:00:00-05:00",
            "2025-01-03T09:00:00-05:00",
        ])
    );
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;UNTIL=20250103T135959Z",
            10
        )
        .len(),
        2
    );
}

#[test]
fn until_type_mismatch_rejected() {
    for bad in [
        // zoned DTSTART needs a UTC UNTIL
        "DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;UNTIL=20250103T090000",
        // floating DTSTART needs a floating UNTIL
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;UNTIL=20250103T090000Z",
        // DATE DTSTART needs a DATE UNTIL
        "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=DAILY;UNTIL=20250103T000000",
    ] {
        assert!(RecurrenceSet::parse(bad).is_err(), "{bad}");
    }
}

/// DTSTART is emitted even when UNTIL precedes it (ADR-0009).
#[test]
fn dtstart_survives_early_until() {
    assert_eq!(
        agree(
            "DTSTART:20250105T090000\nRRULE:FREQ=DAILY;UNTIL=20250101T000000",
            10
        ),
        strs(&["2025-01-05T09:00:00"])
    );
}

/// EXDATE matches by instant: 14:00Z and 14:00 London both equal 09:00 EST
/// in January (ADR-0013).
#[test]
fn exdate_matches_by_instant() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20250101T090000\n\
             RRULE:FREQ=DAILY;COUNT=4\n\
             EXDATE:20250102T140000Z\n\
             EXDATE;TZID=Europe/London:20250103T140000",
            10
        ),
        strs(&["2025-01-01T09:00:00-05:00", "2025-01-04T09:00:00-05:00"])
    );
}

/// EXDATE removes after COUNT is applied (COUNT bounds the RRULE).
#[test]
fn exdate_after_count() {
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE:20250102T000000",
            10
        ),
        strs(&["2025-01-01T00:00:00", "2025-01-03T00:00:00"])
    );
}

/// An EXDATE written as the nonexistent local time matches the shifted
/// instance, since both are resolved by §3.3.5.
#[test]
fn exdate_in_gap_matches_shifted_instance() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20250308T023000\nRRULE:FREQ=DAILY;COUNT=3\n\
             EXDATE;TZID=America/New_York:20250309T023000",
            10
        ),
        strs(&["2025-03-08T02:30:00-05:00", "2025-03-10T02:30:00-04:00"])
    );
}

/// RDATE adds instances; duplicates of RRULE instances count once.
#[test]
fn rdate_adds_and_dedupes() {
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRRULE:FREQ=DAILY;COUNT=2\n\
             RDATE:20250102T000000,20250110T120000",
            10
        ),
        strs(&[
            "2025-01-01T00:00:00",
            "2025-01-02T00:00:00",
            "2025-01-10T12:00:00",
        ])
    );
}

/// RDATE;VALUE=PERIOD contributes the period's start only (ADR-0014).
#[test]
fn rdate_period_uses_start() {
    assert_eq!(
        agree(
            "DTSTART:20250101T000000Z\n\
             RDATE;VALUE=PERIOD:20250105T120000Z/PT1H,20250106T120000Z/20250106T130000Z",
            10
        ),
        strs(&[
            "2025-01-01T00:00:00Z",
            "2025-01-05T12:00:00Z",
            "2025-01-06T12:00:00Z",
        ])
    );
}

/// RDATE / EXDATE value type must match DTSTART (ADR-0013).
#[test]
fn value_type_mismatch_rejected() {
    for bad in [
        "DTSTART;TZID=America/New_York:20250101T090000\nEXDATE;VALUE=DATE:20250102",
        "DTSTART;VALUE=DATE:20250101\nEXDATE:20250102T000000",
        "DTSTART:20250101T090000\nRDATE:20250102T090000Z",
        "DTSTART:20250101T090000\nEXDATE;TZID=America/New_York:20250102T090000",
    ] {
        assert!(RecurrenceSet::parse(bad).is_err(), "{bad}");
    }
}

/// DATE DTSTART: BYHOUR/BYMINUTE/BYSECOND "MUST be ignored" (§3.3.10);
/// sub-daily FREQ is rejected (ADR-0026).
#[test]
fn date_dtstart() {
    assert_eq!(
        agree(
            "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=WEEKLY;COUNT=3;BYHOUR=9",
            10
        ),
        strs(&["2025-01-01", "2025-01-08", "2025-01-15"])
    );
    assert!(RecurrenceSet::parse("DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=HOURLY").is_err());
}

/// Issue #7 with the required VALUE=DATE: weekly Mondays stay dates,
/// including after serialization. The issue's zoned example still works.
#[test]
fn issue_7_date_only_weekly_mondays() {
    let text = "DTSTART;VALUE=DATE:20261207\nRRULE:FREQ=WEEKLY;BYDAY=MO";
    let s = set(text);
    let dates = common::agree_set(&s, 3);
    assert!(
        dates
            .iter()
            .all(|d| matches!(d, occur::Occurrence::Date(_)))
    );
    let want = strs(&["2026-12-07", "2026-12-14", "2026-12-21"]);
    assert_eq!(
        dates.iter().map(ToString::to_string).collect::<Vec<_>>(),
        want
    );
    assert_eq!(agree(&s.to_ics_lines().unwrap().join("\n"), 3), want);
    assert_eq!(
        agree(
            "DTSTART;TZID=America/Chicago:20261207T100000\nRRULE:FREQ=WEEKLY;BYDAY=MO",
            3,
        ),
        strs(&[
            "2026-12-07T10:00:00-06:00",
            "2026-12-14T10:00:00-06:00",
            "2026-12-21T10:00:00-06:00",
        ])
    );
}

/// No RRULE: the set is DTSTART plus RDATEs minus EXDATEs.
#[test]
fn no_rrule() {
    assert_eq!(
        agree(
            "DTSTART:20250101T000000\nRDATE:20250103T000000,20250102T000000\nEXDATE:20250101T000000",
            10
        ),
        strs(&["2025-01-02T00:00:00", "2025-01-03T00:00:00"])
    );
}

/// Strict parsing (ADR-0029).
#[test]
fn strict_parsing() {
    for bad in [
        "RRULE:FREQ=DAILY",
        "DTSTART:20250101T000000\nRRULE:FREQ=DAILY\nRRULE:FREQ=WEEKLY",
        "DTSTART:20250101T000000\nDTSTART:20250102T000000",
        "DTSTART:20250101T000000\nRRULE:FREQ=DAILY;COUNT=0",
        "DTSTART:20250101T000000\nRRULE:FREQ=DAILY;X-FOO=1",
        "DTSTART:20250230T000000",
        "DTSTART;TZID=Not/AZone:20250101T000000",
        "DTSTART;TZID=America/New_York:20250101T000000Z",
        "DTSTART:20250101T000000\nSUMMARY:hello",
    ] {
        assert!(RecurrenceSet::parse(bad).is_err(), "{bad}");
    }
}

/// Folded content lines are unfolded (§3.1).
#[test]
fn folded_lines() {
    let s = set(
        "DTSTART;TZID=America/New_York:19970902T090000\nRRULE:FREQ=MONTHLY;COUNT=2;BYMONTHDAY=10,\n 11",
    );
    assert_eq!(s.iter().unwrap().count(), 2);
}
