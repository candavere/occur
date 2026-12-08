// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The two analyses that ran outside the step budget are metered (end
//! state, build step 3b; SECURITY.md "Work outside the step budget").
//!
//! Before build step 3b, `Plan::sub_daily_unreachable` (up to one day's
//! units plus 146,097 days per cursor) and `VTimeZone::onsets` (every
//! period of every observance rule up to year 9999) were bounded only by
//! their own caps. These tests fail on the build step 3 tree: the calls
//! answered after far more work than their step budget allowed.

use occur::Error;
use occur::options::Options;
use occur::sets::RecurrenceSet;
use occur::spec::vtimezone::VTimeZone;

/// MINUTELY every 10,080 minutes (one week) from a Monday: every period
/// starts on a Monday, so BYDAY=TU is never reached. Proving that takes
/// the joint analysis 1,440 times of day and all 146,097 days of the
/// Gregorian cycle.
const JOINT_EMPTY: &str = "DTSTART:20250106T000000\nRRULE:FREQ=MINUTELY;INTERVAL=10080;BYDAY=TU";

#[test]
fn the_joint_sub_daily_analysis_is_metered() {
    let small = RecurrenceSet::parse_with(JOINT_EMPTY, &Options::default().with_step_budget(1_000))
        .unwrap();
    let lo = small.dtstart().to_occurrence().unwrap().key();
    match small.between_keys(lo, lo + 86_400) {
        Err(Error::StepBudgetExceeded { steps: 1_000 }) => {}
        other => panic!("expected StepBudgetExceeded, got {other:?}"),
    }
    assert!(matches!(
        small.nth(1),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    // Lazy iteration also meters its analysis and returns StepBudgetExceeded
    // when the rule's analysis needs more than the budget.
    assert!(matches!(
        small.iter(),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    assert!(matches!(
        small.instances(),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    assert!(matches!(
        small.iter_parts(),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    assert!(matches!(
        small.iter_keys(),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    assert!(matches!(
        small.rule_occurrences(),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    let from = occur::sets::parse_dtstart("DTSTART:20260101T000000").unwrap();
    assert!(matches!(
        small.iter_rev_from(&from),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    // Under the default budget the answer is unchanged: DTSTART only.
    let set = RecurrenceSet::parse(JOINT_EMPTY).unwrap();
    assert_eq!(set.between_keys(lo, lo + 86_400).unwrap().len(), 1);
    assert_eq!(set.nth(1).unwrap(), None);
    assert_eq!(set.iter().unwrap().count(), 1);
}

#[test]
fn a_reachable_sub_daily_rule_stays_cheap() {
    // With INTERVAL=1 every time of day falls on every day, so the
    // analysis stops at the first passing time and the first passing day:
    // about 830 steps here, inside a small budget.
    let set = RecurrenceSet::parse_with(
        "DTSTART:20250106T000000\nRRULE:FREQ=MINUTELY;BYHOUR=6;BYMINUTE=55,57;BYDAY=TU",
        &Options::default().with_step_budget(2_000),
    )
    .unwrap();
    assert!(set.nth(0).unwrap().is_some());
}

fn vtimezone(observance_rule: &str) -> String {
    format!(
        "BEGIN:VTIMEZONE\nTZID:Custom/Metered\nBEGIN:STANDARD\nDTSTART:20000101T000000\n\
         {observance_rule}TZOFFSETFROM:+0100\nTZOFFSETTO:+0000\nTZNAME:XST\nEND:STANDARD\n\
         BEGIN:DAYLIGHT\nDTSTART:20000301T000000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\n\
         TZOFFSETFROM:+0000\nTZOFFSETTO:+0100\nTZNAME:XDT\nEND:DAYLIGHT\nEND:VTIMEZONE\n"
    )
}

fn with_event(vtz: &str) -> String {
    format!("{vtz}DTSTART;TZID=Custom/Metered:20250101T090000\nRRULE:FREQ=DAILY;COUNT=3")
}

#[test]
fn vtimezone_onsets_follow_the_parse_step_budget() {
    // Two yearly observances to year 9999: about 16,000 periods.
    let text = with_event(&vtimezone("RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\n"));
    match RecurrenceSet::parse_with(&text, &Options::default().with_step_budget(1_000)) {
        Err(Error::StepBudgetExceeded { steps: 1_000 }) => {}
        other => panic!("expected StepBudgetExceeded, got {:?}", other.map(|_| ())),
    }
    // The default budget compiles it, with the same answers as before.
    let set = RecurrenceSet::parse(&text).unwrap();
    assert_eq!(set.iter().unwrap().count(), 3);
}

#[test]
fn a_vtimezone_whose_rule_walks_millions_of_periods_is_refused() {
    // DAILY limited to 29 February: about 2.9 million periods to year
    // 9999 for about 2,000 onsets, over the default budget of 2,000,000.
    let text = vtimezone("RRULE:FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29\n");
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let vtz = VTimeZone::parse_lines(&lines[1..lines.len() - 1]).unwrap();
    assert!(matches!(
        vtz.compile(),
        Err(Error::StepBudgetExceeded { steps: 2_000_000 })
    ));
    assert!(matches!(
        RecurrenceSet::parse(&with_event(&text)),
        Err(Error::StepBudgetExceeded { steps: 2_000_000 })
    ));
    // A caller who accepts the cost raises the budget.
    let set = RecurrenceSet::parse_with(
        &with_event(&text),
        &Options::default().with_step_budget(4_000_000),
    )
    .unwrap();
    assert_eq!(set.iter().unwrap().count(), 3);
}

#[test]
fn lazy_iterators_meter_initial_stream_setup_and_keep_yielding() {
    // A multi-branch lazy iterator whose first stream pull walks many empty
    // periods hits the small setup budget and returns StepBudgetExceeded.
    let empty_rule_with_rdate = "DTSTART:20250101T090000\n\
        RRULE:FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29\n\
        RDATE:20250102T090000";
    let opts = Options::default()
        .with_step_budget(100)
        .with_compat(occur::options::Compat::dateutil());
    let small = RecurrenceSet::parse_with(empty_rule_with_rdate, &opts).unwrap();
    assert!(matches!(
        small.iter(),
        Err(Error::StepBudgetExceeded { steps: 100 })
    ));
    let bounded_rev = "DTSTART:20250101T090000\n\
        RRULE:FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29;UNTIL=20300101T090000\n\
        RDATE:20250102T090000";
    let small_rev = RecurrenceSet::parse_with(bounded_rev, &opts).unwrap();
    assert!(matches!(
        small_rev.iter_rev(),
        Err(Error::StepBudgetExceeded { steps: 100 })
    ));
    // Bounded reverse analysis on a sparse sub-daily rule also meters setup.
    let sub_rev = RecurrenceSet::parse_with(
        "DTSTART:20250106T000000\nRRULE:FREQ=MINUTELY;INTERVAL=10080;BYDAY=TU;UNTIL=20260101T000000",
        &Options::default().with_step_budget(1_000),
    )
    .unwrap();
    assert!(matches!(
        sub_rev.iter_rev(),
        Err(Error::StepBudgetExceeded { steps: 1_000 })
    ));
    // Once analysis fits in the budget, lazy iteration yields beyond `step_budget`.
    let daily = RecurrenceSet::parse_with(
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY",
        &Options::default().with_step_budget(10),
    )
    .unwrap();
    assert_eq!(daily.iter().unwrap().take(50).count(), 50);
}
