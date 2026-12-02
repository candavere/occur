// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RECURRENCE-ID overrides and RANGE=THISANDFUTURE (RFC 5545 §3.8.4.4,
//! §3.2.13; ADR-0037), and the multiple-RRULE policy (ADR-0038).

mod common;
use occur::civil::{Date, DateTime};
use occur::{MultipleRrules, Options, Override, Range, RecurrenceSet, Stamp};

fn ny(y: i32, m: u8, d: u8, h: u8, mi: u8) -> Stamp {
    let tz = occur::tz::lookup("America/New_York").unwrap();
    Stamp::Zoned(
        DateTime::new(Date::new(y, m, d).unwrap(), h, mi, 0).unwrap(),
        tz,
    )
}

fn strings(set: &RecurrenceSet) -> Vec<String> {
    set.iter().unwrap().map(|o| common::short(&o)).collect()
}

const DAILY: &str = "DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;COUNT=5";

/// A single instance moved later in its day keeps its RECURRENCE-ID and the
/// set stays ordered.
#[test]
fn single_override() {
    let set = common::set(DAILY)
        .with_override(Override {
            recurrence_id: ny(2025, 1, 3, 9, 0),
            start: ny(2025, 1, 3, 14, 0),
            range: Range::ThisInstance,
        })
        .unwrap();
    assert_eq!(
        strings(&set),
        [
            "2025-01-01T09:00:00-05:00",
            "2025-01-02T09:00:00-05:00",
            "2025-01-03T14:00:00-05:00",
            "2025-01-04T09:00:00-05:00",
            "2025-01-05T09:00:00-05:00",
        ]
    );
    let inst: Vec<_> = set.instances().unwrap().collect();
    assert_eq!(
        common::short(&inst[2].recurrence_id),
        "2025-01-03T09:00:00-05:00"
    );
}

/// "if the intent is to change a Friday meeting to Thursday, the DATE-TIME
/// is still set to the original Friday meeting" (§3.8.4.4): an instance
/// moved before earlier ones sorts first.
#[test]
fn single_override_moves_earlier() {
    let set = common::set(DAILY)
        .with_override(Override {
            recurrence_id: ny(2025, 1, 4, 9, 0),
            start: ny(2024, 12, 31, 8, 0),
            range: Range::ThisInstance,
        })
        .unwrap();
    let v = strings(&set);
    assert_eq!(v[0], "2024-12-31T08:00:00-05:00");
    assert_eq!(v.len(), 5);
    assert!(!v.contains(&"2025-01-04T09:00:00-05:00".to_string()));
}

/// THISANDFUTURE: "all subsequent instances are also rescheduled by the
/// same time difference". Occur applies the difference to the wall clock
/// in DTSTART's zone (ADR-0037), so after the 2025-03-09 change the
/// instances stay at 11:00 local.
#[test]
fn this_and_future_wall_clock() {
    let set =
        common::set("DTSTART;TZID=America/New_York:20250307T090000\nRRULE:FREQ=DAILY;COUNT=5")
            .with_override(Override {
                recurrence_id: ny(2025, 3, 8, 9, 0),
                start: ny(2025, 3, 8, 11, 0),
                range: Range::ThisAndFuture,
            })
            .unwrap();
    assert_eq!(
        strings(&set),
        [
            "2025-03-07T09:00:00-05:00",
            "2025-03-08T11:00:00-05:00",
            "2025-03-09T11:00:00-04:00",
            "2025-03-10T11:00:00-04:00",
            "2025-03-11T11:00:00-04:00",
        ]
    );
}

/// "Subsequent instances defined in separate components are not impacted
/// by the given recurrence instance": a later single override wins inside
/// a THISANDFUTURE range, and a later THISANDFUTURE takes over from an
/// earlier one.
#[test]
fn override_precedence() {
    let set =
        common::set("DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;COUNT=6")
            .with_override(Override {
                recurrence_id: ny(2025, 1, 2, 9, 0),
                start: ny(2025, 1, 2, 10, 0),
                range: Range::ThisAndFuture,
            })
            .unwrap()
            .with_override(Override {
                recurrence_id: ny(2025, 1, 3, 9, 0),
                start: ny(2025, 1, 3, 16, 0),
                range: Range::ThisInstance,
            })
            .unwrap()
            .with_override(Override {
                recurrence_id: ny(2025, 1, 5, 9, 0),
                start: ny(2025, 1, 5, 7, 0),
                range: Range::ThisAndFuture,
            })
            .unwrap();
    assert_eq!(
        strings(&set),
        [
            "2025-01-01T09:00:00-05:00",
            "2025-01-02T10:00:00-05:00",
            "2025-01-03T16:00:00-05:00",
            "2025-01-04T10:00:00-05:00",
            "2025-01-05T07:00:00-05:00",
            "2025-01-06T07:00:00-05:00",
        ]
    );
}

#[test]
fn override_errors() {
    // Not an instance.
    assert!(
        common::set(DAILY)
            .with_override(Override {
                recurrence_id: ny(2025, 1, 3, 10, 0),
                start: ny(2025, 1, 3, 11, 0),
                range: Range::ThisInstance
            })
            .is_err()
    );
    // Value type differs from DTSTART (§3.8.4.4 "MUST have the same value type").
    let floating = Stamp::Floating(DateTime::new(Date::new(2025, 1, 3).unwrap(), 9, 0, 0).unwrap());
    assert!(
        common::set(DAILY)
            .with_override(Override {
                recurrence_id: floating.clone(),
                start: floating,
                range: Range::ThisInstance
            })
            .is_err()
    );
    // A UTC RECURRENCE-ID matches the zoned instance by instant.
    let utc = Stamp::Utc(DateTime::new(Date::new(2025, 1, 3).unwrap(), 14, 0, 0).unwrap());
    assert!(
        common::set(DAILY)
            .with_override(Override {
                recurrence_id: utc,
                start: ny(2025, 1, 3, 15, 0),
                range: Range::ThisInstance
            })
            .is_ok()
    );
}

/// Access API on an overridden set agrees with forward iteration.
#[test]
fn access_with_overrides() {
    let set = common::set(DAILY)
        .with_override(Override {
            recurrence_id: ny(2025, 1, 4, 9, 0),
            start: ny(2024, 12, 31, 8, 0),
            range: Range::ThisInstance,
        })
        .unwrap()
        .with_override(Override {
            recurrence_id: ny(2025, 1, 2, 9, 0),
            start: ny(2025, 1, 2, 12, 0),
            range: Range::ThisAndFuture,
        })
        .unwrap();
    let fwd: Vec<String> = set.iter().unwrap().map(|o| o.to_string()).collect();
    let mut rev: Vec<String> = set.iter_rev().unwrap().map(|o| o.to_string()).collect();
    rev.reverse();
    assert_eq!(rev, fwd);
    for (i, f) in fwd.iter().enumerate() {
        assert_eq!(&set.nth(i as u64).unwrap().unwrap().to_string(), f);
    }
    let all = set
        .between(&ny(2024, 1, 1, 0, 0), &ny(2026, 1, 1, 0, 0))
        .unwrap();
    assert_eq!(all.iter().map(|o| o.to_string()).collect::<Vec<_>>(), fwd);
    assert!(set.contains(&ny(2025, 1, 3, 12, 0)).unwrap());
    assert!(!set.contains(&ny(2025, 1, 3, 9, 0)).unwrap());
}

/// ADR-0038: several RRULEs are rejected unless the caller opts in to the
/// union, in which each rule applies its own COUNT.
#[test]
fn multiple_rrules() {
    let text = "DTSTART:20250106T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=3\nRRULE:FREQ=WEEKLY;BYDAY=WE;COUNT=2";
    assert!(RecurrenceSet::parse(text).is_err());
    let opts = Options::default().with_multiple_rrules(MultipleRrules::Union);
    let set = RecurrenceSet::parse_with(text, &opts).unwrap();
    // Rule 1: Mon 6, 13, 20. Rule 2: DTSTART (Mon 6, counted by rule 2 too)
    // and Wed 8. Union, duplicates once.
    assert_eq!(
        common::agree_set(&set, 10)
            .iter()
            .map(common::short)
            .collect::<Vec<_>>(),
        [
            "2025-01-06T09:00:00",
            "2025-01-08T09:00:00",
            "2025-01-13T09:00:00",
            "2025-01-20T09:00:00"
        ]
    );
}
