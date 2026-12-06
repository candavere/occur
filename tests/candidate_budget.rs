// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Candidates inside one period are metered (end state, build step 3;
//! SECURITY.md "One period with millions of candidates").
//!
//! Before build step 3 the step budget counted periods only, so a period
//! of tens of thousands (or, for YEARLY, about 32 million) candidates cost
//! one step however much work it was. These tests fail on the build step 2
//! tree: the metered calls returned a value after two or three steps.

use occur::Error;
use occur::options::Options;
use occur::sets::RecurrenceSet;

fn all(lo: u32, hi: u32) -> String {
    (lo..=hi)
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// MONTHLY with every weekday, hour and minute: 1440 candidates a day,
/// about 44,000 a period.
fn monthly_product() -> String {
    format!(
        "DTSTART:20250301T000000Z\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR,SA,SU;BYHOUR={};BYMINUTE={}",
        all(0, 23),
        all(0, 59)
    )
}

const DAY: i64 = 86_400;

fn stamp(s: &str) -> occur::sets::Stamp {
    occur::sets::parse_dtstart(&format!("DTSTART:{s}")).unwrap()
}

#[test]
fn a_window_inside_large_periods_costs_its_candidates() {
    let text = monthly_product();
    let set =
        RecurrenceSet::parse_with(&text, &Options::default().with_step_budget(1_000)).unwrap();
    let lo = set.dtstart().to_occurrence().unwrap().key();
    // 40 days of minutes: 57,600 members in two periods.
    match set.between_keys(lo, lo + 40 * DAY) {
        Err(Error::StepBudgetExceeded { steps: 1_000 }) => {}
        other => panic!(
            "expected StepBudgetExceeded, got {:?}",
            other.map(|v| v.len())
        ),
    }
    // nth past the budget: also metered inside the first period.
    assert!(matches!(
        set.nth(5_000),
        Err(Error::StepBudgetExceeded { .. })
    ));
    // contains on a member deep inside the first period.
    let deep = stamp("20250325T120000Z");
    assert!(matches!(
        set.contains(&deep),
        Ok(true) | Err(Error::StepBudgetExceeded { .. })
    ));
}

#[test]
fn small_answers_from_large_periods_stay_cheap() {
    // A lazy period: the first members cost a chunk of candidates, not the
    // whole period.
    let text = monthly_product();
    let set =
        RecurrenceSet::parse_with(&text, &Options::default().with_step_budget(1_000)).unwrap();
    assert_eq!(
        set.nth(7).unwrap().unwrap().to_string(),
        "2025-03-01T00:07:00Z"
    );
    // A window that starts deep in a period seeks to it.
    let lo = stamp("20250320T101000Z");
    let hi = stamp("20250320T101500Z");
    let got: Vec<String> = set
        .between(&lo, &hi)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        got,
        [
            "2025-03-20T10:10:00Z",
            "2025-03-20T10:11:00Z",
            "2025-03-20T10:12:00Z",
            "2025-03-20T10:13:00Z",
            "2025-03-20T10:14:00Z"
        ]
    );
}

#[test]
fn metered_answers_equal_forward_iteration() {
    // Under the default budget the same calls answer, and agree with the
    // lazy iterator.
    let text = monthly_product();
    let set = RecurrenceSet::parse(&text).unwrap();
    let lo = set.dtstart().to_occurrence().unwrap().key() + 17 * DAY + 333;
    let hi = lo + 40 * DAY;
    let got = set.between_keys(lo, hi).unwrap();
    let want: Vec<_> = set
        .iter()
        .unwrap()
        .skip_while(|o| o.key() < lo)
        .take_while(|o| o.key() < hi)
        .collect();
    assert_eq!(got.len(), want.len());
    assert!(got == want);
    assert_eq!(
        set.nth(50_000).unwrap(),
        want.get(50_000 - 17 * 1440 - 6).cloned()
    );
}

/// The full YEARLY product with BYSETPOS (fuzz/seeds/cartesian_dos):
/// BYSETPOS picks by rank, so each period costs its days, not its 32
/// million candidates. Before build step 3 every period built and sorted
/// them all (about 0.64 s a period on the build machine); the step-count
/// form of that check is the period count here.
#[test]
fn full_yearly_product_with_bysetpos_answers() {
    let text = format!(
        "DTSTART;TZID=America/New_York:20250309T000000\nRRULE:FREQ=YEARLY;BYMONTH={};BYMONTHDAY={};BYHOUR={};BYMINUTE={};BYSECOND={};BYSETPOS=-1,1",
        all(1, 12),
        all(1, 31),
        all(0, 23),
        all(0, 59),
        all(0, 59)
    );
    let set =
        RecurrenceSet::parse_with(&text, &Options::default().with_step_budget(1_000)).unwrap();
    let got: Vec<String> = set.iter().unwrap().take(4).map(|o| o.to_string()).collect();
    assert_eq!(
        got,
        [
            "2025-03-09T00:00:00-05:00[America/New_York]",
            "2025-12-31T23:59:59-05:00[America/New_York]",
            "2026-01-01T00:00:00-05:00[America/New_York]",
            "2026-12-31T23:59:59-05:00[America/New_York]"
        ]
    );
    assert_eq!(
        set.nth(3).unwrap().map(|o| o.to_string()).as_deref(),
        Some("2026-12-31T23:59:59-05:00[America/New_York]")
    );
}
