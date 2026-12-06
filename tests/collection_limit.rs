// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Collection limits (end state, build step 3b): `between_limited` and its
//! variants return the first `limit` instances of `between` and stop the
//! walk there.

use occur::Error;
use occur::options::{DEFAULT_COLLECTION_LIMIT, Options};
use occur::sets::{Override, Range, RecurrenceSet, Stamp, parse_dtstart};

fn stamp(s: &str) -> Stamp {
    parse_dtstart(&format!("DTSTART:{s}")).unwrap()
}

fn sets() -> Vec<RecurrenceSet> {
    let mut v: Vec<RecurrenceSet> = [
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY",
        "DTSTART:20250101T090000Z\nRRULE:FREQ=HOURLY;INTERVAL=5\nEXDATE:20250101T190000Z\nRDATE:20250101T093000Z",
        "DTSTART;TZID=America/New_York:20250301T013000\nRRULE:FREQ=MINUTELY;INTERVAL=17;BYHOUR=1,2,3",
        "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,15,-1;COUNT=40",
        "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;UNTIL=20260101",
    ]
    .iter()
    .map(|t| RecurrenceSet::parse(t).unwrap())
    .collect();
    // Overrides: one moved instance, one cancelled, and a THISANDFUTURE.
    let base = RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=60").unwrap();
    let moved = base
        .clone()
        .with_override(Override::new(
            stamp("20250103T090000"),
            stamp("20250101T120000"),
            Range::ThisInstance,
        ))
        .unwrap()
        .with_override(Override::cancelled(stamp("20250102T090000")))
        .unwrap()
        .with_override(Override::new(
            stamp("20250110T090000"),
            stamp("20250201T080000"),
            Range::ThisInstance,
        ))
        .unwrap();
    let future = base
        .with_override(Override::new(
            stamp("20250105T090000"),
            stamp("20250105T110000"),
            Range::ThisAndFuture,
        ))
        .unwrap();
    v.push(moved);
    v.push(future);
    v
}

#[test]
fn limited_windows_are_prefixes_of_the_full_window() {
    let mut checked = 0;
    for set in sets() {
        let lo = set.dtstart().to_occurrence().unwrap().key();
        for (from, len) in [
            (0, 86_400),
            (-86_400, 10 * 86_400),
            (3_600, 40 * 86_400),
            (0, 0),
        ] {
            let (a, b) = (lo + from, lo + from + len);
            let all = set.between_keys(a, b).unwrap();
            for limit in [0, 1, 2, 3, 7, all.len(), all.len() + 1, usize::MAX] {
                let got = set.between_keys_limited(a, b, limit).unwrap();
                let want: Vec<_> = all.iter().take(limit).cloned().collect();
                assert_eq!(got, want, "{:?} [{a}, {b}) limit {limit}", set.rrules());
                checked += 1;
            }
        }
        let (a, b) = (stamp("20241231T000000"), stamp("20250215T000000"));
        if let (Ok(all), Ok(inst)) = (set.between(&a, &b), set.between_instances(&a, &b)) {
            for limit in [0, 1, 4, 30, usize::MAX] {
                assert_eq!(
                    set.between_limited(&a, &b, limit).unwrap(),
                    all.iter().take(limit).cloned().collect::<Vec<_>>()
                );
                assert_eq!(
                    set.between_instances_limited(&a, &b, limit).unwrap(),
                    inst.iter().take(limit).cloned().collect::<Vec<_>>()
                );
            }
        }
    }
    assert!(checked > 200, "{checked}");
}

/// The walk stops at the limit: a window the step budget cannot cover in
/// full answers its first instances within it.
#[test]
fn a_limit_stops_the_walk_within_the_budget() {
    let text = "DTSTART:20250301T000000Z\nRRULE:FREQ=MINUTELY";
    let set = RecurrenceSet::parse_with(text, &Options::default().with_step_budget(1_000)).unwrap();
    let lo = set.dtstart().to_occurrence().unwrap().key();
    let hi = lo + 40 * 86_400;
    assert!(matches!(
        set.between_keys(lo, hi),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    let got = set.between_keys_limited(lo, hi, 21).unwrap();
    assert_eq!(got.len(), 21);
    assert_eq!(got[20].key(), lo + 20 * 60);
}

#[test]
fn the_documented_default() {
    assert_eq!(DEFAULT_COLLECTION_LIMIT, 100_000);
}
