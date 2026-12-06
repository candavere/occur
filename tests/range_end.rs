// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The end of the supported range and end reasons (ADR-0052), override
//! shifts past the range (ADR-0056), and sparse rules whose counts were
//! checked against a brute-force walk (ADR-0010).

mod common;

use occur::Error;
use occur::query::{EndReason, Nth};
use occur::sets::parse_dtstart;
use occur::sets::{Override, Range, RecurrenceSet};

fn parse(text: &str) -> RecurrenceSet {
    common::set(text)
}

/// Every instance (as text) and the end reason.
fn all(text: &str) -> (Vec<String>, EndReason) {
    let set = parse(text);
    let mut it = set.iter().unwrap();
    let v: Vec<String> = it.by_ref().map(|o| o.to_string()).collect();
    (v, it.end_reason().expect("ended"))
}

#[test]
fn unbounded_yearly_ends_at_the_range_and_says_so() {
    let (v, why) = all("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY");
    assert_eq!(
        (v.len(), v.last().unwrap().as_str()),
        (7974, "9999-01-01T09:00:00")
    );
    assert_eq!(why, EndReason::RangeEnd);
    // COUNT=10000 is cut by the range, not met.
    let (v, why) = all("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY;COUNT=10000");
    assert_eq!((v.len(), why), (7974, EndReason::RangeEnd));
    // COUNT met inside the range is COUNT.
    let (v, why) = all("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY;COUNT=7974");
    assert_eq!((v.len(), why), (7974, EndReason::Count));
    // UNTIL inside the range is UNTIL, even though the next year is past it.
    let (v, why) = all("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY;UNTIL=99991231T235959");
    assert_eq!((v.len(), why), (7974, EndReason::Until));
}

#[test]
fn nth_between_and_contains_at_the_boundary() {
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY");
    assert_eq!(
        set.nth(7973).unwrap().unwrap().to_string(),
        "9999-01-01T09:00:00"
    );
    assert_eq!(set.nth(7974).unwrap(), None);
    assert_eq!(set.nth_or_end(7974).unwrap(), Nth::End(EndReason::RangeEnd));
    assert_eq!(
        set.nth_or_end(1_000_000).unwrap(),
        Nth::End(EndReason::RangeEnd)
    );
    let at = |s: &str| parse_dtstart(s).unwrap();
    let w = set
        .between(&at("99980101T000000"), &at("99991231T235959"))
        .unwrap();
    assert_eq!(w.len(), 2);
    assert!(set.contains(&at("99990101T090000")).unwrap());
    assert!(!set.contains(&at("99991231T235959")).unwrap());
    // A counted closed-form rule reports COUNT, a daily one the range.
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3");
    assert!(set.nth_is_closed_form());
    assert_eq!(set.nth_or_end(3).unwrap(), Nth::End(EndReason::Count));
    let set = parse("DTSTART:99991230T090000\nRRULE:FREQ=DAILY");
    assert!(set.nth_is_closed_form());
    assert_eq!(
        set.nth_or_end(1).unwrap().clone(),
        set.iter().unwrap().nth(1).map(Nth::Instance).unwrap()
    );
    assert_eq!(set.nth_or_end(2).unwrap(), Nth::End(EndReason::RangeEnd));
    // Reverse iteration from past the range starts at the last instance.
    let v: Vec<String> = set
        .iter_rev_from(&at("99991231T235959"))
        .unwrap()
        .map(|o| o.to_string())
        .collect();
    assert_eq!(v, ["9999-12-31T09:00:00", "9999-12-30T09:00:00"]);
}

#[test]
fn zoned_values_stop_at_jiffs_largest_instant() {
    // Honolulu (-10:00): 9999-12-30T12:00-10:00 is 9999-12-30T22:00:00Z.
    let (v, why) = all("DTSTART;TZID=Pacific/Honolulu:99991230T000000\nRRULE:FREQ=HOURLY");
    assert_eq!(v.len(), 13);
    assert!(v.last().unwrap().starts_with("9999-12-30T12:00:00-10:00"));
    assert_eq!(why, EndReason::RangeEnd);
    // Kiritimati (+14:00) reaches later on its own wall clock.
    let (v, why) = all("DTSTART;TZID=Pacific/Kiritimati:99991230T000000\nRRULE:FREQ=HOURLY");
    assert_eq!((v.len(), why), (37, EndReason::RangeEnd));
    // DTSTART at the last instant is a valid one-instance set ...
    let (v, why) = all("DTSTART;TZID=Pacific/Honolulu:99991230T120000\nRRULE:FREQ=HOURLY");
    assert_eq!((v.len(), why), (1, EndReason::RangeEnd));
    // ... and one past it is a typed error, not a parse error.
    let e =
        RecurrenceSet::parse("DTSTART;TZID=Pacific/Honolulu:99991230T130000\nRRULE:FREQ=HOURLY")
            .unwrap_err();
    assert!(matches!(e, Error::OutOfRange(_)), "{e:?}");
    // Floating and UTC values run to 9999-12-31T23:59:59 in their own frame.
    let (v, why) = all("DTSTART:99991231T235959Z\nRRULE:FREQ=SECONDLY");
    assert_eq!(
        (v, why),
        (
            vec!["9999-12-31T23:59:59Z".to_string()],
            EndReason::RangeEnd
        )
    );
}

#[test]
fn other_end_reasons() {
    let (_, why) = all("DTSTART:20260101T090000\nRDATE:20260105T090000");
    assert_eq!(why, EndReason::Exhausted);
    // ADR-0010: provably empty Gregorian rules end with EmptySpan.
    let (v, why) = all("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30");
    assert_eq!((v.len(), why), (1, EndReason::EmptySpan));
    let (_, why) = all("DTSTART:20260101T090000\nRRULE:FREQ=MINUTELY;BYDAY=TU;BYSETPOS=3");
    assert_eq!(why, EndReason::EmptySpan);
    // With overrides, the base set's reason passes through.
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3")
        .with_override(Override::new(
            parse_dtstart("20260102T090000").unwrap(),
            parse_dtstart("20260102T100000").unwrap(),
            Range::ThisInstance,
        ))
        .unwrap();
    let mut it = set.iter().unwrap();
    assert_eq!(it.by_ref().count(), 3);
    assert_eq!(it.end_reason(), Some(EndReason::Count));
}

#[test]
fn thisandfuture_shift_past_the_range_ends_the_set() {
    // ADR-0056: panicked at set.rs:736 ("range") before.
    let set = parse(
        "DTSTART;TZID=Pacific/Honolulu:20260102T100000\nRRULE:FREQ=DAILY;COUNT=3\nRDATE:99991231T230000Z",
    )
    .with_override(Override::new(parse_dtstart("20260102T200000Z").unwrap(), parse_dtstart("20260102T210000Z").unwrap(), Range::ThisAndFuture))
    .unwrap();
    let mut it = set.iter().unwrap();
    assert_eq!(it.by_ref().count(), 3);
    assert_eq!(it.end_reason(), Some(EndReason::RangeEnd));
    // An override whose own value has no local time in DTSTART's zone is a
    // typed error where it is built.
    let set = parse("DTSTART;TZID=Pacific/Honolulu:20260102T100000\nRRULE:FREQ=DAILY;COUNT=3")
        .with_override(Override::new(
            parse_dtstart("20260102T200000Z").unwrap(),
            parse_dtstart("99991231T230000Z").unwrap(),
            Range::ThisAndFuture,
        ))
        .unwrap();
    assert!(matches!(set.iter().err(), Some(Error::OutOfRange(_))));
}

/// Year (or date) of every instance after DTSTART, through the agreement
/// harness (cursor and oracle) at the full count.
fn after_dtstart(rule: &str, n: usize) -> Vec<String> {
    let v = common::agree(&format!("DTSTART:20240226T090000\nRRULE:{rule}"), n + 2);
    assert_eq!(v[0], "2024-02-26T09:00:00");
    v[1..].iter().map(|s| s[..10].to_string()).collect()
}

#[test]
fn sparse_non_yearly_rules_match_a_brute_force_walk() {
    // Counts exclude DTSTART (which does not match these rules) and were
    // checked against a day-by-day walk to 9999-12-31. The 2072 -> 2112 gap
    // is 479 empty months, longer than 400 periods.
    let cases: &[(&str, usize, &[&str])] = &[
        (
            "FREQ=MONTHLY;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            299,
            &["2044-02-29", "2072-02-29", "2112-02-29"],
        ),
        (
            "FREQ=MONTHLY;INTERVAL=5;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            60,
            &[],
        ),
        (
            "FREQ=MONTHLY;INTERVAL=13;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            23,
            &[],
        ),
        (
            "FREQ=MONTHLY;INTERVAL=400;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            0,
            &[],
        ),
        (
            "FREQ=MONTHLY;INTERVAL=401;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            0,
            &[],
        ),
        (
            "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29",
            1934,
            &["2024-02-29", "2028-02-29", "2032-02-29"],
        ),
        ("FREQ=DAILY;INTERVAL=7;BYMONTH=2;BYMONTHDAY=29", 299, &[]),
        ("FREQ=DAILY;INTERVAL=365;BYMONTH=2;BYMONTHDAY=29", 5, &[]),
        ("FREQ=DAILY;INTERVAL=1000;BYMONTH=2;BYMONTHDAY=29", 2, &[]),
        ("FREQ=DAILY;INTERVAL=1461;BYMONTH=2;BYMONTHDAY=29", 49, &[]),
        (
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            299,
            &["2044-02-29", "2072-02-29", "2112-02-29"],
        ),
        (
            "FREQ=YEARLY;INTERVAL=3;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO",
            98,
            &["2072-02-29", "2168-02-29"],
        ),
    ];
    for (rule, n, first) in cases {
        let v = after_dtstart(rule, *n);
        assert_eq!(v.len(), *n, "{rule}");
        assert_eq!(&v[..first.len()], *first, "{rule}");
        let (_, why) = all(&format!("DTSTART:20240226T090000\nRRULE:{rule}"));
        // INTERVAL=400 and 401 months: one empty cycle (4,800 periods) is
        // 160,000 years, so the range end comes first.
        assert_eq!(why, EndReason::RangeEnd, "{rule}");
    }
    // INTERVAL=1461 ends in 2496: 1461 days is four years less one day on
    // average, so later steps miss February 29.
    let v = after_dtstart("FREQ=DAILY;INTERVAL=1461;BYMONTH=2;BYMONTHDAY=29", 49);
    assert_eq!(v.last().unwrap(), "2496-02-29");
}

/// F2: huge indexes through the direct-access path. Before the fix,
/// `n as i64` went negative for n >= 2^63 (a panic indexing `offs` for
/// WEEKLY, a date before DTSTART otherwise), and 5567833553318 wrapped the
/// year into i32 (year -1935656659 with exit 0).
#[test]
fn huge_nth_is_the_range_end_for_every_direct_frequency() {
    let rules = [
        "FREQ=SECONDLY",
        "FREQ=MINUTELY",
        "FREQ=HOURLY",
        "FREQ=DAILY",
        "FREQ=WEEKLY;BYDAY=MO,WE",
        "FREQ=WEEKLY",
    ];
    let indexes: [u64; 4] = [(1 << 63) - 1, 1 << 63, u64::MAX, 5_567_833_553_318];
    for rule in rules {
        let set = parse(&format!("DTSTART:20260101T090000\nRRULE:{rule}"));
        // Only the closed form answers these without iterating to 9999.
        assert!(set.nth_is_closed_form(), "{rule}");
        for n in indexes {
            assert_eq!(
                set.nth_or_end(n).unwrap(),
                Nth::End(EndReason::RangeEnd),
                "{rule} nth({n})"
            );
            assert_eq!(set.nth(n).unwrap(), None, "{rule} nth({n})");
        }
    }
    // The last in-range index still answers: DAILY from 2026-01-01 has
    // 2,912,443 instances up to 9999-12-31.
    let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY");
    let last = set.nth(2_912_442).unwrap().unwrap();
    assert_eq!(last.to_string(), "9999-12-31T09:00:00");
    assert_eq!(set.nth(2_912_443).unwrap(), None);
}

/// Cursor and oracle (to the range end) on one rule, plus the end reason.
fn both(text: &str) -> (Vec<String>, Vec<String>, EndReason) {
    let set = parse(text);
    let (cursor, why) = all(text);
    let oracle = set
        .expand(
            occur::__internal::Strategy::Oracle,
            occur::spec::range::MAX_CIVIL,
            usize::MAX,
        )
        .unwrap()
        .iter()
        .map(|o| o.to_string())
        .collect();
    (cursor, oracle, why)
}

/// B1 (ADR-0061): an INTERVAL too large to step from period 0 still emits
/// period 0, in both strategies, and then ends at the range. Before 0.1.0 the
/// oracle dropped 2026-06-01 at 2^31 - 1, the cursor dropped it at 2^31 and
/// above, and the oracle walked backwards at 2^32 - 1.
#[test]
fn huge_yearly_interval_keeps_period_zero() {
    for i in [2_147_483_647u32, 2_147_483_648, 4_294_967_295] {
        let text = format!("DTSTART;VALUE=DATE:20260101\nRRULE:FREQ=YEARLY;INTERVAL={i};BYMONTH=6");
        let (cursor, oracle, why) = both(&text);
        assert_eq!(cursor, ["2026-01-01", "2026-06-01"], "{text}");
        assert_eq!(oracle, cursor, "{text}");
        assert_eq!(why, EndReason::RangeEnd, "{text}");
    }
}

/// B1: the other frequencies with an INTERVAL past the range agree too:
/// DTSTART and whatever period 0 holds, then the range end.
#[test]
fn huge_interval_every_frequency_agrees() {
    for (freq, parts, want) in [
        (
            "MONTHLY",
            ";BYMONTHDAY=1,15",
            vec!["2026-01-01", "2026-01-15"],
        ),
        ("WEEKLY", ";BYDAY=TH,FR", vec!["2026-01-01", "2026-01-02"]),
        ("DAILY", "", vec!["2026-01-01"]),
    ] {
        for i in [2_147_483_647u32, 2_147_483_648, 4_294_967_295] {
            let text =
                format!("DTSTART;VALUE=DATE:20260101\nRRULE:FREQ={freq};INTERVAL={i}{parts}");
            let (cursor, oracle, why) = both(&text);
            assert_eq!(cursor, want, "{text}");
            assert_eq!(oracle, cursor, "{text}");
            assert_eq!(why, EndReason::RangeEnd, "{text}");
        }
    }
}

/// B3 (ADR-0061): COUNT is the end reason only when COUNT instances fit in
/// the range. Before 0.1.0 `--nth 10000` said COUNT here while iteration said
/// RangeEnd.
#[test]
fn count_past_the_range_end_is_the_range_end() {
    let text = "DTSTART:99991230T090000\nRRULE:FREQ=DAILY;COUNT=10000";
    let (v, why) = all(text);
    assert_eq!(v.len(), 2);
    assert_eq!(why, EndReason::RangeEnd);
    let set = parse(text);
    for n in [2, 3, 9_999, 10_000, 10_001, u64::MAX] {
        assert_eq!(
            set.nth_or_end(n).unwrap(),
            Nth::End(EndReason::RangeEnd),
            "{n}"
        );
    }
}

mod nth_property {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(common::proptest_config(256))]

        /// B3: `nth_or_end(n)` agrees with iteration for every n near COUNT
        /// and near the range end, for closed-form and walked rules alike.
        #[test]
        fn nth_or_end_agrees_with_iteration(
            days_before_end in 0i64..40,
            count in 1u32..60,
            freq in 0usize..4,
            zoned in any::<bool>(),
            delta in -3i64..4,
        ) {
            let start = occur::civil::Date::from_days(
                occur::spec::range::MAX_CIVIL.date().days() - days_before_end,
            );
            let (f, parts) = [("DAILY", ""), ("WEEKLY", ";BYDAY=MO,TH"),
                              ("HOURLY", ";BYHOUR=9,21"), ("DAILY", ";BYMONTHDAY=1,10,20,28")][freq];
            let zone = if zoned { ";TZID=America/New_York" } else { "" };
            let text = format!(
                "DTSTART{zone}:{:04}{:02}{:02}T090000\nRRULE:FREQ={f};COUNT={count}{parts}",
                start.year(), start.month(), start.day()
            );
            // A zoned start past jiff's last instant is a typed error.
            let parsed = RecurrenceSet::parse(&text);
            prop_assume!(parsed.is_ok());
            let set = parsed.unwrap();
            let mut it = set.iter().unwrap();
            let v: Vec<_> = it.by_ref().collect();
            let why = it.end_reason().unwrap();
            // ADR-0063: the reason, computed within the budget, is the
            // iterator's.
            prop_assert_eq!(set.end_reason().unwrap(), why, "{}", text);
            let closed = set.nth_is_closed_form();
            for base in [i64::from(count), v.len() as i64] {
                let n = base + delta;
                if n < 0 { continue; }
                let n = n as u64;
                let want = match v.get(n as usize) {
                    Some(o) => Nth::Instance(o.clone()),
                    // ADR-0063: a walked rule answers an index at or past
                    // COUNT from COUNT alone.
                    None if !closed && n >= u64::from(count) => {
                        Nth::Beyond { bound: u64::from(count) }
                    }
                    None => Nth::End(why),
                };
                prop_assert_eq!(set.nth_or_end(n).unwrap(), want, "n={} {}", n, text);
            }
        }
    }
}

/// The last period the range allows is visited whole even when it holds
/// more candidates than the cursor materializes at once (end state, build
/// step 3c: before the fix the rule ended after the first part; found by
/// the limits differential, `crates/occur-icu/tests/limits_differential.rs`).
#[test]
fn the_last_period_is_visited_whole() {
    use occur::civil::{Weekday, days_from_civil, weekday_of_days};
    let set = RecurrenceSet::parse(
        "DTSTART;VALUE=DATE:68340430\nRRULE:FREQ=YEARLY;INTERVAL=2147483647;BYDAY=SA,TH",
    )
    .unwrap();
    let mut it = set.iter().unwrap();
    let got = it.by_ref().count();
    let (from, to) = (days_from_civil(6834, 4, 30), days_from_civil(6834, 12, 31));
    let want = (from..=to)
        .filter(|&z| matches!(weekday_of_days(z), Weekday::Sa | Weekday::Th))
        .count()
        + usize::from(!matches!(weekday_of_days(from), Weekday::Sa | Weekday::Th));
    assert!(want > 64, "more candidates than the ring holds");
    assert_eq!(got, want);
    assert_eq!(it.end_reason(), Some(EndReason::RangeEnd));
}
