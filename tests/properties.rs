// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Property tests over random valid rules (ADR-0011).
//!
//! For every generated recurrence set:
//! * the cursor and the oracle agree (via `common::agree_set`);
//! * output keys are strictly increasing;
//! * COUNT is a prefix of the same rule without COUNT (so skipped invalid
//!   dates or Skip-policy gaps never consume COUNT, and shifted gap
//!   instances do);
//! * every instance other than DTSTART is <= UNTIL, and the UNTIL-bounded
//!   set is exactly the unbounded set cut at UNTIL;
//! * no zoned instance falls in a DST gap: the resolved instant converted
//!   back to local time is a local time that exists.

mod common;
use occur::Occurrence;
use occur::civil::DateTime;
use occur::sets::RecurrenceSet;
use occur::tz::GapPolicy;
use proptest::prelude::*;

const ZONES: &[&str] = &[
    "America/New_York",
    "America/Denver",
    "Europe/London",
    "Australia/Lord_Howe",
    "Asia/Kolkata",
];

#[derive(Debug, Clone)]
struct Case {
    dtstart: String,
    parts: Vec<String>,
    gap: GapPolicy,
    zoned: bool,
}

fn list<T: std::fmt::Display>(v: &[T]) -> String {
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn day_code(i: u8) -> &'static str {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"][i as usize]
}

fn signed(max: i32) -> impl Strategy<Value = i32> {
    prop_oneof![1..=max, -max..=-1]
}

/// Coarse rules (DAILY and up), the bulk of the cases.
fn coarse_case() -> impl Strategy<Value = Case> {
    (
        0usize..4, // freq
        1u32..4,   // interval
        (
            1995i32..2035,
            1u8..13,
            1u8..29,
            0u8..24,
            prop_oneof![Just(0u8), Just(30u8)],
        ),
        0usize..(ZONES.len() + 2), // zone index; last two: floating, UTC
        any::<bool>(),             // gap policy
        (
            proptest::option::of(proptest::collection::vec(1u8..13, 1..3)),
            proptest::option::of(proptest::collection::vec(signed(31), 1..3)),
            proptest::option::of(proptest::collection::vec(
                (proptest::option::of(signed(5)), 0u8..7),
                1..4,
            )),
            proptest::option::of(proptest::collection::vec(0u8..24, 1..3)),
            proptest::option::of(proptest::collection::vec(signed(3), 1..3)),
            proptest::option::of(0u8..7),
            proptest::option::of(proptest::collection::vec(signed(366), 1..3)),
            proptest::option::of(proptest::collection::vec(signed(53), 1..3)),
        ),
    )
        .prop_map(|(f, interval, (y, mo, d, h, mi), z, skip, by)| {
            let freq = ["DAILY", "WEEKLY", "MONTHLY", "YEARLY"][f];
            let (bymonth, bymonthday, byday, byhour, bysetpos, wkst, byyearday, byweekno) = by;
            let mut parts = vec![format!("FREQ={freq}"), format!("INTERVAL={interval}")];
            if let Some(v) = bymonth {
                parts.push(format!("BYMONTH={}", list(&v)));
            }
            if let Some(v) = bymonthday.filter(|_| freq != "WEEKLY") {
                parts.push(format!("BYMONTHDAY={}", list(&v)));
            }
            if let Some(v) = byday {
                let ordinals_ok = matches!(freq, "MONTHLY" | "YEARLY");
                let items: Vec<String> = v
                    .iter()
                    .map(|(o, d)| match o {
                        Some(n) if ordinals_ok => format!("{n}{}", day_code(*d)),
                        _ => day_code(*d).to_string(),
                    })
                    .collect();
                parts.push(format!("BYDAY={}", items.join(",")));
            }
            if let Some(v) = byhour {
                parts.push(format!("BYHOUR={}", list(&v)));
            }
            if let Some(w) = wkst {
                parts.push(format!("WKST={}", day_code(w)));
            }
            if let Some(v) = byyearday.filter(|_| freq == "YEARLY") {
                parts.push(format!("BYYEARDAY={}", list(&v)));
            }
            if let Some(v) = byweekno.filter(|_| freq == "YEARLY") {
                // ordinal BYDAY MUST NOT be combined with BYWEEKNO
                parts
                    .retain(|p| !p.starts_with("BYDAY=") || !p.chars().any(|c| c.is_ascii_digit()));
                parts.push(format!("BYWEEKNO={}", list(&v)));
            }
            if let Some(v) = bysetpos
                && parts.iter().any(|p| p.starts_with("BY"))
            {
                parts.push(format!("BYSETPOS={}", list(&v)));
            }
            let civil = format!("{y:04}{mo:02}{d:02}T{h:02}{mi:02}00");
            let (dtstart, zoned) = if z < ZONES.len() {
                (format!("DTSTART;TZID={}:{civil}", ZONES[z]), true)
            } else if z == ZONES.len() {
                (format!("DTSTART:{civil}"), false)
            } else {
                (format!("DTSTART:{civil}Z"), false)
            };
            Case {
                dtstart,
                parts,
                gap: if skip {
                    GapPolicy::Skip
                } else {
                    GapPolicy::Shift
                },
                zoned,
            }
        })
}

/// Sub-daily rules, kept small: windows are capped by COUNT/`n` below and
/// no day-level BYxxx parts are generated, so the oracle's per-second scan
/// stays short (user requirement: cap SECONDLY/MINUTELY windows).
fn fine_case() -> impl Strategy<Value = Case> {
    (
        0usize..3,
        1u32..5,
        // Around DST transitions in 2025 for the US and EU.
        prop_oneof![
            Just((2025, 3, 9)),
            Just((2025, 11, 2)),
            Just((2025, 3, 30)),
            Just((2025, 10, 26)),
            Just((2025, 6, 1))
        ],
        0u8..4,
        0u8..60,
        0usize..ZONES.len(),
        any::<bool>(),
        proptest::option::of(proptest::collection::vec(0u8..60, 1..3)),
    )
        .prop_map(|(f, interval, (y, mo, d), h, mi, z, skip, bylist)| {
            let freq = ["HOURLY", "MINUTELY", "SECONDLY"][f];
            let mut parts = vec![format!("FREQ={freq}"), format!("INTERVAL={interval}")];
            if let Some(v) = bylist {
                match freq {
                    "HOURLY" => parts.push(format!("BYMINUTE={}", list(&v))),
                    _ => parts.push(format!("BYSECOND={}", list(&v))),
                }
            }
            Case {
                dtstart: format!(
                    "DTSTART;TZID={}:{y:04}{mo:02}{d:02}T{h:02}{mi:02}00",
                    ZONES[z]
                ),
                parts,
                gap: if skip {
                    GapPolicy::Skip
                } else {
                    GapPolicy::Shift
                },
                zoned: true,
            }
        })
}

fn build(c: &Case, extra: Option<String>) -> RecurrenceSet {
    let mut p = c.parts.clone();
    p.extend(extra);
    let text = format!("{}\nRRULE:{}", c.dtstart, p.join(";"));
    RecurrenceSet::parse(&text)
        .unwrap_or_else(|e| panic!("{e}: {text}"))
        .with_gap_policy(c.gap)
}

fn keys(v: &[Occurrence]) -> Vec<i64> {
    v.iter().map(Occurrence::key).collect()
}

fn check(c: &Case, n: usize, count: u32) -> Result<(), TestCaseError> {
    let base = build(c, None);
    let unbounded = common::agree_set(&base, n);
    let k = keys(&unbounded);
    prop_assert!(
        k.windows(2).all(|w| w[0] < w[1]),
        "not strictly increasing: {:?}",
        c
    );

    // COUNT is a prefix of the unbounded set.
    let counted = common::agree_set(&build(c, Some(format!("COUNT={count}"))), n);
    let m = (count as usize).min(unbounded.len());
    prop_assert!(counted.len() <= count as usize);
    prop_assert_eq!(
        keys(&counted),
        k[..m].to_vec(),
        "COUNT not a prefix: {:?}",
        c
    );

    // UNTIL bounds the set and is exactly a cut of it.
    if unbounded.len() >= 3 {
        let mid = &unbounded[unbounded.len() / 2];
        let until = match mid {
            Occurrence::Floating(dt) => dt.to_string().replace(['-', ':'], ""),
            Occurrence::Utc(dt) => format!("{}Z", dt.to_string().replace(['-', ':'], "")),
            Occurrence::Zoned(z) => {
                let utc = DateTime::from_civil_seconds(z.timestamp().as_second());
                format!("{}Z", utc.to_string().replace(['-', ':'], ""))
            }
            Occurrence::Date(d) => d.to_string().replace('-', ""),
            other => unreachable!("new Occurrence kind {other:?}"),
        };
        let bounded = common::agree_set(&build(c, Some(format!("UNTIL={until}"))), n);
        let cut: Vec<i64> = k.iter().copied().take_while(|x| *x <= mid.key()).collect();
        prop_assert_eq!(keys(&bounded), cut, "UNTIL cut differs: {:?}", c);
    }

    // No zoned instance lies in a gap.
    if c.zoned {
        for o in &unbounded {
            if let Occurrence::Zoned(z) = o {
                let tz = z.time_zone().clone();
                prop_assert!(
                    !occur::tz::is_gap(o.local(), &tz).unwrap(),
                    "instance in a gap: {o} {:?}",
                    c
                );
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(common::proptest_config(256))]

    #[test]
    fn coarse_rules(c in coarse_case(), count in 1u32..15) {
        check(&c, 25, count)?;
    }
}

proptest! {
    #![proptest_config(common::proptest_config(48))]

    #[test]
    fn sub_daily_rules(c in fine_case(), count in 1u32..10) {
        check(&c, 12, count)?;
    }
}
