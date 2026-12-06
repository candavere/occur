// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! DST gaps and folds (ADR-0005, ADR-0006, ADR-0007, ADR-0008).

mod common;
use common::{agree, agree_with, strs};
use occur::tz::GapPolicy;

/// Fold: 2025-11-02 01:30 occurs twice in New York; §3.3.5 says it "refers
/// to the first occurrence", i.e. EDT (-04:00). Emitted once.
#[test]
fn fold_daily_first_occurrence() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20251101T013000\nRRULE:FREQ=DAILY;COUNT=3",
            10
        ),
        strs(&[
            "2025-11-01T01:30:00-04:00",
            "2025-11-02T01:30:00-04:00",
            "2025-11-03T01:30:00-05:00",
        ])
    );
}

/// HOURLY walks the civil wall clock (ADR-0007): 00:00, 01:00, 02:00, 03:00.
/// 01:00 resolves to its first occurrence (EDT) and is emitted once; the
/// second 01:00 (EST) is not an instance.
#[test]
fn fold_hourly_walks_wall_clock() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20251102T000000\nRRULE:FREQ=HOURLY;COUNT=4",
            10
        ),
        strs(&[
            "2025-11-02T00:00:00-04:00",
            "2025-11-02T01:00:00-04:00",
            "2025-11-02T02:00:00-05:00",
            "2025-11-02T03:00:00-05:00",
        ])
    );
}

#[test]
fn fold_hourly_from_0130() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20251102T013000\nRRULE:FREQ=HOURLY;COUNT=2",
            10
        ),
        strs(&["2025-11-02T01:30:00-04:00", "2025-11-02T02:30:00-05:00"])
    );
}

#[test]
fn fold_minutely_walks_wall_clock() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20251102T015800\nRRULE:FREQ=MINUTELY;COUNT=4",
            10
        ),
        strs(&[
            "2025-11-02T01:58:00-04:00",
            "2025-11-02T01:59:00-04:00",
            "2025-11-02T02:00:00-05:00",
            "2025-11-02T02:01:00-05:00",
        ])
    );
}

/// HOURLY across the spring-forward gap, Shift: civil 02:30 becomes 03:30
/// EDT, which equals the next civil 03:30; duplicates are one instance
/// (§3.8.5.3), counted once (ADR-0008).
#[test]
fn gap_hourly_shift_dedupes() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20250309T003000\nRRULE:FREQ=HOURLY;COUNT=4",
            10
        ),
        strs(&[
            "2025-03-09T00:30:00-05:00",
            "2025-03-09T01:30:00-05:00",
            "2025-03-09T03:30:00-04:00",
            "2025-03-09T04:30:00-04:00",
        ])
    );
}

/// A shifted gap instance can land after a later civil time of the same
/// period; output is still in instant order. Mar 8: DTSTART 02:15, then
/// BYSETPOS=2,3 of {02:15, 02:30, 03:15, 03:30} = 02:30, 03:15. Mar 9 (gap
/// 02:00-03:00): 02:30 -> 03:30 EDT and 03:15 EDT, emitted 03:15 then 03:30.
#[test]
fn gap_shift_reorders_within_period() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20250308T021500\n\
             RRULE:FREQ=DAILY;BYHOUR=2,3;BYMINUTE=15,30;BYSETPOS=2,3;COUNT=5",
            10
        ),
        strs(&[
            "2025-03-08T02:15:00-05:00",
            "2025-03-08T02:30:00-05:00",
            "2025-03-08T03:15:00-05:00",
            "2025-03-09T03:15:00-04:00",
            "2025-03-09T03:30:00-04:00",
        ])
    );
}

/// Europe/London: 2025-03-30 01:00 -> 02:00. 01:30 shifts to 02:30 BST.
#[test]
fn gap_london_shift() {
    assert_eq!(
        agree(
            "DTSTART;TZID=Europe/London:20250329T013000\nRRULE:FREQ=DAILY;COUNT=3",
            10
        ),
        strs(&[
            "2025-03-29T01:30:00+00:00",
            "2025-03-30T02:30:00+01:00",
            "2025-03-31T01:30:00+01:00",
        ])
    );
}

#[test]
fn gap_london_skip() {
    assert_eq!(
        agree_with(
            "DTSTART;TZID=Europe/London:20250329T013000\nRRULE:FREQ=DAILY;COUNT=3",
            GapPolicy::Skip,
            10
        ),
        strs(&[
            "2025-03-29T01:30:00+00:00",
            "2025-03-31T01:30:00+01:00",
            "2025-04-01T01:30:00+01:00",
        ])
    );
}

/// Australia/Lord_Howe moves 30 minutes (02:00 -> 02:30 on 2025-10-05).
/// 02:15 that day is shifted by the 30-minute gap to 02:45 (+11:00).
#[test]
fn gap_lord_howe_half_hour() {
    assert_eq!(
        agree(
            "DTSTART;TZID=Australia/Lord_Howe:20251004T021500\nRRULE:FREQ=DAILY;COUNT=3",
            10
        ),
        strs(&[
            "2025-10-04T02:15:00+10:30",
            "2025-10-05T02:45:00+11:00",
            "2025-10-06T02:15:00+11:00",
        ])
    );
}

/// Control: Asia/Kolkata has no DST; nothing moves.
#[test]
fn control_kolkata() {
    let got = agree(
        "DTSTART;TZID=Asia/Kolkata:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5",
        10,
    );
    assert!(
        got.iter().all(|s| s.ends_with("T02:30:00+05:30")),
        "{got:?}"
    );
    assert_eq!(got.len(), 5);
}

/// An explicit DTSTART in a gap is always resolved per §3.3.5, even under
/// Skip, because Skip only governs rule-generated instances (ADR-0005).
#[test]
fn dtstart_in_gap_is_shifted_even_under_skip() {
    assert_eq!(
        agree_with(
            "DTSTART;TZID=America/New_York:20250309T023000\nRRULE:FREQ=DAILY;COUNT=2",
            GapPolicy::Skip,
            10
        ),
        strs(&["2025-03-09T03:30:00-04:00", "2025-03-10T02:30:00-04:00"])
    );
}

/// A whole skipped calendar day (Pacific/Apia, 2011-12-30: 23:59:59 -10:00
/// was followed by 00:00:00 +14:00 on 2011-12-31). Under Shift the
/// 2011-12-30 19:00 candidate resolves with the offset before the gap to
/// 2011-12-31 19:00 +14:00, the same instant as the 2011-12-31 candidate,
/// so the two are one member and the set has one member per day except
/// there. Found by the independent oracle (tests/independent_oracle/,
/// random case 2135 of 8000): the closed-form `nth` of ADR-0036 assumed a
/// gap shift stays inside its own day and returned 2012-01-12 for index
/// 16 (iteration gives 2012-01-13), and `contains` / `between` with COUNT
/// counted one member too many before the window.
#[test]
fn whole_day_gap_closed_forms_match_iteration() {
    use occur::sets::RecurrenceSet;
    use occur::sets::parse_dtstart;
    for rule in [
        "FREQ=DAILY;COUNT=33",
        "FREQ=DAILY",
        "FREQ=WEEKLY;BYDAY=FR,SA;COUNT=9",
        "FREQ=WEEKLY;BYDAY=TH,FR,SA,SU",
    ] {
        let text = format!("DTSTART;TZID=Pacific/Apia:20111227T190000\nRRULE:{rule}");
        let set = RecurrenceSet::parse(&text).unwrap();
        let walk: Vec<_> = set.iter().unwrap().take(40).collect();
        for (i, o) in walk.iter().enumerate() {
            assert_eq!(
                set.nth(i as u64).unwrap().as_ref(),
                Some(o),
                "{rule}: nth({i})"
            );
            let s = parse_dtstart(&format!(
                "TZID=Pacific/Apia:{:04}{:02}{:02}T{:02}{:02}{:02}",
                o.year(),
                o.month(),
                o.day(),
                o.hour(),
                o.minute(),
                o.second()
            ))
            .unwrap();
            assert!(set.contains(&s).unwrap(), "{rule}: contains({o})");
        }
        if walk.len() < 40 {
            assert_eq!(
                set.nth(walk.len() as u64).unwrap(),
                None,
                "{rule}: past the end"
            );
        }
        let (lo, hi) = (walk[2].key(), walk[walk.len() - 1].key());
        let got = set.between_keys(lo, hi).unwrap();
        assert_eq!(got[..], walk[2..walk.len() - 1], "{rule}: between_keys");
    }
}
