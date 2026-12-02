// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The shared rule set and query helpers for the Occur-vs-rrule benchmark
//! (round 7, Stage 2). Both libraries get the same content lines and are
//! compared on Unix seconds, so a disagreement is about the instant, not the
//! formatting.

use occur::RecurrenceSet;

/// One benchmark case: a name, the content lines, and how many instances
/// the listing query takes.
pub struct Case {
    pub name: &'static str,
    pub text: &'static str,
    pub take: usize,
}

pub const CASES: &[Case] = &[
    Case {
        name: "daily",
        text: "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=DAILY",
        take: 1000,
    },
    Case {
        name: "weekly BYDAY",
        text: "DTSTART;TZID=America/New_York:20260105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR",
        take: 1000,
    },
    Case {
        name: "monthly BYSETPOS",
        text: "DTSTART;TZID=America/New_York:20260130T170000\n\
               RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
        take: 500,
    },
    Case {
        name: "yearly BYWEEKNO",
        text: "DTSTART;TZID=America/New_York:20260511T090000\nRRULE:FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO",
        take: 200,
    },
    Case {
        name: "zoned DST-crossing hourly",
        text: "DTSTART;TZID=America/New_York:20260307T000000\nRRULE:FREQ=HOURLY",
        take: 1000,
    },
];

/// `nth` queries: the case index and the 0-based index asked for.
pub const NTH: &[(usize, usize)] = &[(0, 10_000), (1, 5_000)];

/// `between` queries: the case index and a window [lo, hi) in Unix seconds.
pub const BETWEEN: &[(usize, i64, i64)] = &[
    // daily, March 2030 (New York): 2030-03-01T05:00Z to 2030-04-01T04:00Z
    (0, 1_898_571_600, 1_901_246_400),
    // hourly, one UTC day in 2027: 2027-11-07T00:00Z to 2027-11-08T00:00Z
    (4, 1_825_545_600, 1_825_632_000),
];

pub fn occur_set(text: &str) -> RecurrenceSet {
    RecurrenceSet::parse(text).expect("occur parses every case")
}

pub fn rrule_set(text: &str) -> rrule::RRuleSet {
    text.parse().expect("rrule parses every case")
}

pub fn occur_list(set: &RecurrenceSet, n: usize) -> Vec<i64> {
    set.iter().expect("iter").take(n).map(|o| o.key()).collect()
}

pub fn rrule_list(set: &rrule::RRuleSet, n: usize) -> Vec<i64> {
    set.into_iter().take(n).map(|d| d.timestamp()).collect()
}

pub fn occur_nth(set: &RecurrenceSet, n: usize) -> Option<i64> {
    let n = u64::try_from(n).expect("index fits u64");
    set.nth(n).expect("nth").map(|o| o.key())
}

pub fn rrule_nth(set: &rrule::RRuleSet, n: usize) -> Option<i64> {
    set.into_iter().nth(n).map(|d| d.timestamp())
}

pub fn occur_between(set: &RecurrenceSet, lo: i64, hi: i64) -> Vec<i64> {
    set.between_keys(lo, hi)
        .expect("between")
        .iter()
        .map(|o| o.key())
        .collect()
}

/// rrule's iterator from DTSTART, cut to the window (its documented way to
/// query an unbounded rule).
pub fn rrule_between(set: &rrule::RRuleSet, lo: i64, hi: i64) -> Vec<i64> {
    set.into_iter()
        .map(|d| d.timestamp())
        .skip_while(|&t| t < lo)
        .take_while(|&t| t < hi)
        .collect()
}
