// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The access API (ADR-0036): `between`, `contains`, `nth`, `iter_rev` and
//! `iter_rev_from` must agree with forward iteration on the same window.

mod common;
use occur::Occurrence;
use occur::civil::DateTime;
use occur::sets::{RecurrenceSet, Stamp};
use proptest::prelude::*;

/// A query value of the set's kind for an occurrence's key.
fn stamp_at(o: &Occurrence, key: i64) -> Stamp {
    match o {
        Occurrence::Date(_) => Stamp::Date(DateTime::from_civil_seconds(key).date()),
        Occurrence::Floating(_) => Stamp::Floating(DateTime::from_civil_seconds(key)),
        Occurrence::Utc(_) | Occurrence::Zoned(_) => Stamp::Utc(DateTime::from_civil_seconds(key)),
        other => unreachable!("new Occurrence kind {other:?}"),
    }
}

fn s(v: &[Occurrence]) -> Vec<String> {
    v.iter().map(|o| o.to_string()).collect()
}

/// Seconds per candidate the oracle steps through for this rule: the finest
/// unit its FREQ and BY* parts name (ADR-0011).
fn oracle_unit(text: &str) -> i64 {
    if text.contains("SECONDLY") || text.contains("BYSECOND") {
        1
    } else if text.contains("MINUTELY") || text.contains("BYMINUTE") {
        60
    } else if text.contains("HOURLY") || text.contains("BYHOUR") {
        3600
    } else {
        86_400
    }
}

/// Oracle candidates the cross-check would visit before the cursor's n-th
/// instance. The default run checks cursor against oracle only below
/// `ORACLE_BUDGET`; above it the access paths are compared with forward
/// iteration alone, and the `*_full` tests (CI job `access-heavy`) run the
/// oracle on every case.
const ORACLE_BUDGET: i64 = 200_000;

fn oracle_cost(set: &RecurrenceSet, text: &str, n: usize) -> i64 {
    let start = set.dtstart().civil().civil_seconds();
    let last = set
        .iter()
        .unwrap()
        .take(n)
        .last()
        .map(|o| o.local().civil_seconds())
        .unwrap_or(start);
    (last - start).max(0) / oracle_unit(text)
}

fn check_access(set: &RecurrenceSet, n: usize) -> Result<(), TestCaseError> {
    check_access_with(set, n, true)
}

fn check_access_with(set: &RecurrenceSet, n: usize, oracle: bool) -> Result<(), TestCaseError> {
    let fwd = if oracle {
        common::agree_set(set, n)
    } else {
        set.iter().unwrap().take(n).collect()
    };
    if fwd.is_empty() {
        return Ok(());
    }
    // nth
    for (i, o) in fwd.iter().enumerate() {
        let got = set.nth(i as u64).unwrap();
        prop_assert_eq!(got.as_ref(), Some(o));
    }
    // contains: every instance; the next representable value (one second
    // later, or the next day for DATE sets) only if listed
    for o in &fwd {
        prop_assert!(set.contains(&stamp_at(o, o.key())).unwrap(), "contains {o}");
        let step = if matches!(o, Occurrence::Date(_)) {
            86_400
        } else {
            1
        };
        let k1 = o.key() + step;
        let listed = fwd.iter().any(|x| x.key() == k1);
        if !listed && fwd.last().map(|l| l.key()) > Some(k1) {
            prop_assert!(!set.contains(&stamp_at(o, k1)).unwrap());
        }
    }
    // between on every [i, j) window of a few shapes
    let len = fwd.len();
    let step = if matches!(fwd[0], Occurrence::Date(_)) {
        86_400
    } else {
        1
    };
    for (i, j) in [(0, len), (0, 1), (len / 3, 2 * len / 3), (len / 2, len)] {
        if i >= j || j > len {
            continue;
        }
        let lo = stamp_at(&fwd[0], fwd[i].key());
        let hi = stamp_at(
            &fwd[0],
            if j < len {
                fwd[j].key()
            } else {
                fwd[len - 1].key() + step
            },
        );
        prop_assert_eq!(
            s(&set.between(&lo, &hi).unwrap()),
            s(&fwd[i..j]),
            "between {} {}",
            i,
            j
        );
    }
    // iter_rev_from
    for j in [1, len / 2, len - 1] {
        if j == 0 || j >= len {
            continue;
        }
        let t = stamp_at(&fwd[0], fwd[j].key());
        let rev: Vec<Occurrence> = set.iter_rev_from(&t).unwrap().take(j).collect();
        let mut want = fwd[..j].to_vec();
        want.reverse();
        prop_assert_eq!(s(&rev), s(&want), "iter_rev_from {}", j);
    }
    Ok(())
}

const ZONES: &[&str] = &[
    "America/New_York",
    "Europe/London",
    "Australia/Lord_Howe",
    "Asia/Kolkata",
];

fn rule_text() -> impl Strategy<Value = String> {
    (
        0usize..7,
        1u32..4,
        (
            1995i32..2035,
            1u8..13,
            1u8..29,
            0u8..24,
            prop_oneof![Just(0u8), Just(30u8)],
        ),
        0usize..(ZONES.len() + 2),
        prop_oneof![
            Just(""),
            Just(";BYDAY=MO,WE,FR"),
            Just(";BYMONTHDAY=1,15,-1"),
            Just(";BYDAY=1MO,-1FR"),
            Just(";BYMONTH=2,3,10,11"),
            Just(";BYHOUR=1,2,3;BYMINUTE=0,30"),
            Just(";BYSETPOS=1,-1;BYDAY=MO,TU,WE,TH,FR"),
            Just(";BYYEARDAY=1,100,-1"),
            Just(";BYWEEKNO=1,20,-1;BYDAY=MO"),
            Just(";BYMINUTE=0,15,45"),
            Just(";BYSECOND=0,30"),
        ],
        prop_oneof![
            Just(String::new()),
            (1u32..25).prop_map(|c| format!(";COUNT={c}")),
            (1u32..800).prop_map(|d| format!(";UNTIL+{d}")),
        ],
    )
        .prop_filter_map("valid", |(f, i, (y, mo, d, h, mi), z, by, count)| {
            let freq = [
                "DAILY", "WEEKLY", "MONTHLY", "YEARLY", "HOURLY", "MINUTELY", "SECONDLY",
            ][f];
            let sub_daily = matches!(freq, "HOURLY" | "MINUTELY" | "SECONDLY");
            if (freq == "WEEKLY" || freq == "DAILY" || sub_daily)
                && (by.contains("1MO") || by.contains("MONTHDAY"))
            {
                return None;
            }
            // RFC 5545: BYWEEKNO only with YEARLY; BYYEARDAY not with
            // DAILY, WEEKLY or MONTHLY.
            if by.contains("BYWEEKNO") && freq != "YEARLY" {
                return None;
            }
            if by.contains("BYYEARDAY") && matches!(freq, "DAILY" | "WEEKLY" | "MONTHLY") {
                return None;
            }
            if sub_daily && by.contains("BYHOUR") {
                return None;
            }
            // Keep the expansion small enough to compare with the oracle.
            if freq == "SECONDLY" && (by.is_empty() || count.starts_with(";UNTIL")) {
                return None;
            }
            let civil = format!("{y:04}{mo:02}{d:02}T{h:02}{mi:02}00");
            let dt = if z < ZONES.len() {
                format!("DTSTART;TZID={}:{civil}", ZONES[z])
            } else if z == ZONES.len() {
                format!("DTSTART:{civil}")
            } else {
                format!("DTSTART:{civil}Z")
            };
            // ";UNTIL+d": UNTIL d days after DTSTART, in DTSTART's kind
            // (ADR-0012): UTC for zoned and UTC starts, local for floating.
            let count = match count.strip_prefix(";UNTIL+") {
                Some(days) => {
                    let start = DateTime::new(occur::civil::Date::new(y, mo, d)?, h, mi, 0)?;
                    let u = DateTime::from_civil_seconds(
                        start.civil_seconds() + days.parse::<i64>().ok()? * 86_400,
                    );
                    let z = if z == ZONES.len() { "" } else { "Z" };
                    format!(
                        ";UNTIL={:04}{:02}{:02}T{:02}{:02}{:02}{z}",
                        u.date().year(),
                        u.date().month(),
                        u.date().day(),
                        u.hour(),
                        u.minute(),
                        u.second()
                    )
                }
                None => count,
            };
            Some(format!("{dt}\nRRULE:FREQ={freq};INTERVAL={i}{by}{count}"))
        })
}

/// Cases per property. The default run uses 16 so `cargo test` stays fast;
/// `PROPTEST_CASES` overrides it (ADR-0036).
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16)
}

fn rdate_exdate_variant(base: RecurrenceSet, extra: usize) -> Option<RecurrenceSet> {
    let fwd: Vec<Occurrence> = base.iter().unwrap().take(12).collect();
    if fwd.len() < 4 {
        return None;
    }
    // EXDATE the second instance; RDATE a time between the third and fourth.
    let ex = stamp_at(&fwd[0], fwd[1].key());
    let mid = (fwd[2].key() + fwd[3].key()) / 2;
    let set = base.with_exdate(ex).unwrap();
    Some(if extra > 0 {
        set.with_rdate(stamp_at(&fwd[0], mid)).unwrap()
    } else {
        set
    })
}

proptest! {
    #![proptest_config(common::proptest_config(cases()))]

    // Default run: the oracle cross-check only where it is cheap
    // (ORACLE_BUDGET); every case still checks nth, contains, between and
    // iter_rev_from against forward iteration.
    #[test]
    fn access_agrees_with_forward(text in rule_text()) {
        let set = RecurrenceSet::parse(&text).unwrap();
        let cheap = oracle_cost(&set, &text, 25) <= ORACLE_BUDGET;
        check_access_with(&set, 25, cheap)?;
    }

    #[test]
    fn access_with_rdate_exdate(text in rule_text(), extra in 0usize..3) {
        let base = RecurrenceSet::parse(&text).unwrap();
        let set = rdate_exdate_variant(base, extra);
        prop_assume!(set.is_some());
        let set = set.unwrap();
        let cheap = oracle_cost(&set, &text, 20) <= ORACLE_BUDGET;
        check_access_with(&set, 20, cheap)?;
    }

    // The full versions: the oracle on every case. Ignored by default and
    // run by CI's `access-heavy` job with PROPTEST_CASES=128:
    //   PROPTEST_CASES=128 cargo test --test access -- --ignored
    #[test]
    #[ignore = "slow: full oracle cross-check; CI job access-heavy"]
    fn access_agrees_with_forward_full(text in rule_text()) {
        let set = RecurrenceSet::parse(&text).unwrap();
        check_access(&set, 25)?;
    }

    #[test]
    #[ignore = "slow: full oracle cross-check; CI job access-heavy"]
    fn access_with_rdate_exdate_full(text in rule_text(), extra in 0usize..3) {
        let base = RecurrenceSet::parse(&text).unwrap();
        let set = rdate_exdate_variant(base, extra);
        prop_assume!(set.is_some());
        check_access(&set.unwrap(), 20)?;
    }
}

/// Bounded sets: `iter_rev` is forward iteration reversed (UNTIL and COUNT).
#[test]
fn iter_rev_bounded() {
    for text in [
        "DTSTART;TZID=America/New_York:20250301T013000\nRRULE:FREQ=DAILY;UNTIL=20250315T000000Z",
        "DTSTART;TZID=America/New_York:20251101T000000\nRRULE:FREQ=HOURLY;UNTIL=20251103T000000Z",
        "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYDAY=1MO,-1FR;COUNT=9",
        "DTSTART;VALUE=DATE:20240229\nRRULE:FREQ=YEARLY;UNTIL=20400101",
        "DTSTART:20250101T000000\nRDATE:20250105T000000,20250103T000000",
    ] {
        let set = RecurrenceSet::parse(text).unwrap();
        let mut fwd: Vec<String> = set.iter().unwrap().map(|o| o.to_string()).collect();
        fwd.reverse();
        let rev: Vec<String> = set.iter_rev().unwrap().map(|o| o.to_string()).collect();
        assert_eq!(rev, fwd, "{text}");
    }
    let unbounded = RecurrenceSet::parse("DTSTART:20250101T000000\nRRULE:FREQ=DAILY").unwrap();
    assert!(matches!(unbounded.iter_rev(), Err(occur::Error::Unbounded)));
}

/// Uniform rules get a closed-form `nth` (ADR-0036); it equals forward
/// iteration even far out, and non-uniform rules do not claim it.
#[test]
fn nth_closed_form() {
    for (text, closed) in [
        ("DTSTART:20250101T090000\nRRULE:FREQ=DAILY;INTERVAL=3", true),
        (
            "DTSTART:20250101T090000Z\nRRULE:FREQ=MINUTELY;INTERVAL=7",
            true,
        ),
        (
            "DTSTART;TZID=America/New_York:20250101T023000\nRRULE:FREQ=DAILY",
            true,
        ),
        (
            "DTSTART;TZID=Europe/London:20250102T013000\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH,SA;WKST=SU",
            true,
        ),
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=WEEKLY;BYDAY=TU,FR;COUNT=40",
            true,
        ),
        // End state, build step 3: DAILY with a plain BYDAY (U3).
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;BYDAY=MO,WE,FR",
            true,
        ),
        (
            "DTSTART:20250104T090000\nRRULE:FREQ=DAILY;INTERVAL=3;BYDAY=TU,SA",
            true,
        ),
        (
            "DTSTART;TZID=America/New_York:20250301T023000\nRRULE:FREQ=DAILY;INTERVAL=5;BYDAY=SU,MO,TH",
            true,
        ),
        (
            "DTSTART;TZID=Pacific/Apia:20111220T190000\nRRULE:FREQ=DAILY;BYDAY=FR,SA,SU",
            true,
        ),
        (
            "DTSTART:20250101T090000Z\nRRULE:FREQ=DAILY;INTERVAL=14;BYDAY=WE,TH",
            true,
        ),
        (
            "DTSTART;VALUE=DATE:20250102\nRRULE:FREQ=DAILY;INTERVAL=2;BYDAY=SA;COUNT=30",
            true,
        ),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;INTERVAL=7;BYDAY=TH",
            false,
        ),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;BYDAY=MO;BYMONTH=3",
            false,
        ),
        (
            "DTSTART;TZID=America/New_York:20250101T023000\nRRULE:FREQ=HOURLY",
            false,
        ),
        ("DTSTART:20250131T000000\nRRULE:FREQ=MONTHLY", false),
        // End state, build step 3b: MONTHLY with days 1..=28 (U4).
        ("DTSTART:20250115T090000\nRRULE:FREQ=MONTHLY", true),
        (
            "DTSTART:20250110T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,10,28,5;INTERVAL=5",
            true,
        ),
        (
            "DTSTART:20250131T083000Z\nRRULE:FREQ=MONTHLY;BYMONTHDAY=3,17",
            true,
        ),
        (
            "DTSTART;TZID=America/New_York:20250309T023000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=9,2,20;INTERVAL=7",
            true,
        ),
        (
            "DTSTART;TZID=Pacific/Apia:20111102T190000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=30,1",
            false,
        ),
        (
            "DTSTART;TZID=Pacific/Apia:20111105T190000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,28",
            true,
        ),
        (
            "DTSTART;VALUE=DATE:20250120\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,21,22;COUNT=50",
            true,
        ),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,15;BYMONTH=3",
            false,
        ),
        // Not U4, but the build step 3c period form (T1-MONTHLY): every
        // month has a last day.
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-1",
            true,
        ),
        // End state, build step 3c: MONTHLY BYDAY with a constant count per
        // month (T1-MONTHLY), and shapes that must not claim it.
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYDAY=1MO,-1FR",
            true,
        ),
        (
            "DTSTART;TZID=America/New_York:20250110T020000\nRRULE:FREQ=MONTHLY;INTERVAL=3;BYDAY=2SU,-4SA",
            true,
        ),
        (
            "DTSTART;VALUE=DATE:20250131\nRRULE:FREQ=MONTHLY;BYDAY=4TH;COUNT=30",
            true,
        ),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYDAY=5MO",
            false,
        ),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYDAY=MO",
            false,
        ),
        (
            "DTSTART:20250113T090000\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13",
            false,
        ),
        // End state, build step 3c: MONTHLY BYSETPOS (T1-MONTHLY-SETPOS).
        (
            "DTSTART:20250101T170000\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
            true,
        ),
        (
            "DTSTART;TZID=Europe/London:20250105T010000\nRRULE:FREQ=MONTHLY;INTERVAL=2;BYDAY=SA,SU;BYSETPOS=1,-1",
            true,
        ),
        (
            "DTSTART:20250101T170000\nRRULE:FREQ=MONTHLY;BYDAY=MO;BYSETPOS=5",
            false,
        ),
        // End state, build step 3c: fixed YEARLY (T1-YEARLY) and YEARLY
        // BYYEARDAY (T1-YEARDAY).
        ("DTSTART:20250315T090000\nRRULE:FREQ=YEARLY", true),
        (
            "DTSTART;TZID=America/New_York:20251127T090000\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=4TH;INTERVAL=2",
            true,
        ),
        (
            "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=YEARLY;BYYEARDAY=1,-1,200;COUNT=40",
            true,
        ),
        ("DTSTART:20240229T090000\nRRULE:FREQ=YEARLY", false),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=YEARLY;BYYEARDAY=366",
            false,
        ),
        ("DTSTART:20250101T090000\nRRULE:FREQ=YEARLY;BYDAY=MO", false),
        (
            "DTSTART:20250101T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,15;BYHOUR=9,10",
            false,
        ),
        (
            "DTSTART:20250101T000000\nRRULE:FREQ=DAILY;BYHOUR=1,2",
            false,
        ),
    ] {
        let set = RecurrenceSet::parse(text).unwrap();
        assert_eq!(set.nth_is_closed_form(), closed, "{text}");
        let fwd: Vec<Occurrence> = set.iter().unwrap().take(400).collect();
        for (i, o) in fwd.iter().enumerate() {
            assert_eq!(set.nth(i as u64).unwrap().as_ref(), Some(o), "{text} n={i}");
        }
        if closed {
            let far = set.iter().unwrap().nth(5000);
            assert_eq!(set.nth(5000).unwrap(), far, "{text} n=5000");
        }
    }
    // Under Skip, zoned DAILY is not uniform (a gap day is dropped).
    let skip =
        RecurrenceSet::parse("DTSTART;TZID=America/New_York:20250101T023000\nRRULE:FREQ=DAILY")
            .unwrap()
            .with_gap_policy(occur::tz::GapPolicy::Skip);
    assert!(!skip.nth_is_closed_form());
}

/// Windows that hold nothing: before DTSTART, between two instances,
/// empty or inverted ranges, and past the end of a COUNT rule.
#[test]
fn empty_windows() {
    let set = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:20250301T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,TH;COUNT=6",
    )
    .unwrap();
    let fwd: Vec<Occurrence> = set.iter().unwrap().collect();
    assert_eq!(fwd.len(), 6);
    let at = |k: i64| stamp_at(&fwd[0], k);
    let first = fwd[0].key();
    let last = fwd[5].key();
    assert!(
        set.between(&at(first - 86_400 * 30), &at(first))
            .unwrap()
            .is_empty()
    );
    assert!(
        set.between(&at(fwd[1].key() + 1), &at(fwd[2].key()))
            .unwrap()
            .is_empty()
    );
    assert!(set.between(&at(first), &at(first)).unwrap().is_empty());
    assert!(set.between(&at(last), &at(first)).unwrap().is_empty());
    assert!(
        set.between(&at(last + 1), &at(last + 86_400 * 365))
            .unwrap()
            .is_empty()
    );
    assert!(!set.contains(&at(first - 1)).unwrap());
    assert!(!set.contains(&at(last + 7 * 86_400)).unwrap());
    assert_eq!(set.nth(6).unwrap(), None);
    assert_eq!(set.nth(u64::MAX).unwrap(), None);
    // iter_rev_from a point that is not an instance starts at the instance
    // before it; from before DTSTART it is empty.
    let mid = (fwd[3].key() + fwd[4].key()) / 2;
    let rev: Vec<Occurrence> = set.iter_rev_from(&at(mid)).unwrap().collect();
    let mut want = fwd[..4].to_vec();
    want.reverse();
    assert_eq!(s(&rev), s(&want));
    assert_eq!(set.iter_rev_from(&at(first)).unwrap().count(), 0);
}

/// A query value of another kind than DTSTART is an error, not "no match"
/// (ADR-0012).
#[test]
fn query_kind_must_match_dtstart() {
    let floating = RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE:FREQ=DAILY").unwrap();
    let utc = Stamp::Utc(DateTime::from_civil_seconds(1_735_722_000));
    assert!(floating.contains(&utc).is_err());
    assert!(floating.between(&utc, &utc).is_err());
    assert!(floating.iter_rev_from(&utc).is_err());
}

/// The repeated hour at the end of DST: each of the two 01:30 instants is
/// its own instance, and access by UTC key finds each one (ADR-0006).
#[test]
fn fold_instants_are_distinct() {
    let set = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:20251102T003000\nRRULE:FREQ=MINUTELY;INTERVAL=30;COUNT=5",
    )
    .unwrap();
    let fwd: Vec<Occurrence> = set.iter().unwrap().collect();
    let keys: Vec<i64> = fwd.iter().map(|o| o.key()).collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]), "{keys:?}");
    for (i, o) in fwd.iter().enumerate() {
        assert!(set.contains(&stamp_at(o, o.key())).unwrap());
        assert_eq!(set.nth(i as u64).unwrap().as_ref(), Some(o));
    }
    let lo = stamp_at(&fwd[0], keys[1]);
    let hi = stamp_at(&fwd[0], keys[4]);
    assert_eq!(s(&set.between(&lo, &hi).unwrap()), s(&fwd[1..4]));
}

/// With RECURRENCE-ID overrides, every access path sees the rescheduled
/// instance where it now is (ADR-0036, ADR-0037).
#[test]
fn access_with_overrides() {
    use occur::civil::Date;
    use occur::sets::{Override, Range};
    let tz = occur::tz::lookup("America/New_York").unwrap();
    let ny = |d: u8, h: u8| {
        Stamp::Zoned(
            DateTime::new(Date::new(2025, 1, d).unwrap(), h, 0, 0).unwrap(),
            tz.clone(),
        )
    };
    let set = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;COUNT=5",
    )
    .unwrap()
    // The Jan 2 instance moves after Jan 3.
    .with_override(Override::new(ny(2, 9), ny(3, 15), Range::ThisInstance))
    .unwrap();
    let fwd: Vec<Occurrence> = set.iter().unwrap().collect();
    assert_eq!(fwd.len(), 5);
    assert!(fwd.windows(2).all(|w| w[0].key() < w[1].key()));
    for (i, o) in fwd.iter().enumerate() {
        assert_eq!(set.nth(i as u64).unwrap().as_ref(), Some(o));
        assert!(set.contains(&stamp_at(o, o.key())).unwrap());
    }
    // The old slot is gone; the new one is there.
    let old = fwd[0].key() + 86_400;
    assert!(!set.contains(&stamp_at(&fwd[0], old)).unwrap());
    let lo = stamp_at(&fwd[0], fwd[1].key());
    let hi = stamp_at(&fwd[0], fwd[3].key());
    assert_eq!(s(&set.between(&lo, &hi).unwrap()), s(&fwd[1..3]));
    let mut rev: Vec<Occurrence> = set.iter_rev().unwrap().collect();
    rev.reverse();
    assert_eq!(s(&rev), s(&fwd));
}

/// DATE-valued sets: keys are civil seconds of midnight, and access agrees.
#[test]
fn access_on_date_sets() {
    let set = RecurrenceSet::parse(
        "DTSTART;VALUE=DATE:20240229\nRRULE:FREQ=YEARLY;COUNT=4\nRDATE;VALUE=DATE:20250301",
    )
    .unwrap();
    check_access(&set, 10).unwrap();
    let fwd: Vec<Occurrence> = set.iter().unwrap().collect();
    assert!(fwd.iter().all(|o| o.key().rem_euclid(86_400) == 0));
}

/// An RDATE at the same instant as a rule instance counts once, and
/// forward and reverse iteration report the same (rule) form (ADR-0013).
/// Minimised from a proptest failure of `access_with_rdate_exdate`.
#[test]
fn coinciding_rdate_has_one_form_both_ways() {
    let set = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:19950102T000000\nRRULE:FREQ=SECONDLY;COUNT=3\nRDATE:19950102T050001Z",
    )
    .unwrap();
    let fwd: Vec<String> = set.iter().unwrap().map(|o| o.to_string()).collect();
    assert_eq!(fwd.len(), 3);
    let mut rev: Vec<String> = set.iter_rev().unwrap().map(|o| o.to_string()).collect();
    rev.reverse();
    assert_eq!(rev, fwd);
    let t = stamp_at(&set.iter().unwrap().next().unwrap(), 789_022_802);
    let mut rev_from: Vec<String> = set
        .iter_rev_from(&t)
        .unwrap()
        .map(|o| o.to_string())
        .collect();
    rev_from.reverse();
    assert_eq!(rev_from, fwd[..2]);
    assert_eq!(fwd[1], "1995-01-02T00:00:01-05:00[America/New_York]");
}

/// Reverse iteration over a sub-daily rule whose days mostly fail a
/// day-level part jumps over the failing days (ADR-0036); stepping one
/// SECONDLY period at a time took seconds even in release builds.
#[test]
fn iter_rev_jumps_over_failing_days() {
    for text in [
        "DTSTART;TZID=Europe/London:20250108T230000\nRRULE:FREQ=SECONDLY;BYMONTH=2,3,10,11",
        "DTSTART;TZID=Europe/London:20230722T023000\nRRULE:FREQ=SECONDLY;INTERVAL=3;BYYEARDAY=1,100,-1",
        "DTSTART:20170426T123000\nRRULE:FREQ=SECONDLY;BYHOUR=3;BYMINUTE=7",
    ] {
        let set = RecurrenceSet::parse(text).unwrap();
        let fwd: Vec<Occurrence> = set.iter().unwrap().take(40).collect();
        let t = std::time::Instant::now();
        let top = stamp_at(&fwd[0], fwd[39].key());
        let rev: Vec<Occurrence> = set.iter_rev_from(&top).unwrap().collect();
        let mut want = fwd[..39].to_vec();
        want.reverse();
        assert_eq!(s(&rev), s(&want), "{text}");
        // Generous for debug builds; release takes milliseconds.
        assert!(t.elapsed().as_secs() < 5, "{text}: {:?}", t.elapsed());
    }
}
