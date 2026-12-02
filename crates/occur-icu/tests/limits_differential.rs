// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The uncapped differential (ADR-0061) on a fixed seed, so it runs in
//! `cargo test` on stable. The same check is the `limits` fuzz target.
//! It failed on round 5 for each of B1 to B4 (see the report).

use occur::civil::{Date, DateTime};
use occur::range::MAX_CIVIL;

#[path = "../../../fuzz/fuzz_targets/limits_check.rs"]
mod limits_check;

/// Inputs per run. `OCCUR_LIMITS_CASES` raises it for a longer local run.
fn cases() -> usize {
    std::env::var("OCCUR_LIMITS_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000)
}

#[test]
fn uncapped_differential_fixed_seed() {
    let mut x: u64 = 0x0CC0_2026_1201_0006;
    let (mut parsed, mut compared, mut nth, mut budget, mut walked) = (0, 0, 0, 0, 0);
    let n = cases();
    for _ in 0..n {
        let mut data = [0u8; 48];
        for b in &mut data {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x.to_le_bytes()[0];
        }
        let o = limits_check::check(&data);
        parsed += usize::from(o.parsed);
        compared += usize::from(o.compared);
        nth += o.nth_checked as usize;
        budget += o.nth_budget as usize;
        walked += o.nth_walked as usize;
    }
    eprintln!(
        "limits differential: {n} inputs, {parsed} parsed, {compared} compared, \
         {nth} nth checks ({walked} past the first members, walked), \
         {budget} answered StepBudgetExceeded"
    );
    // The decoder must mostly produce valid rules, or the test is vacuous.
    assert!(compared * 2 > n, "only {compared} of {n} inputs compared");
}

fn blocker(text: &str, indexes: Vec<u64>, horizon: DateTime, count: Option<u32>) {
    let case = limits_check::Case {
        text: text.to_string(),
        indexes,
        horizon,
        count,
    };
    let o = limits_check::run(&case);
    assert!(o.parsed && o.compared && o.nth_checked > 0, "{text}");
}

/// The oracle visits every period up to its horizon: the range end for
/// the coarse rules.
const END: DateTime = MAX_CIVIL;

#[test]
fn b1_huge_yearly_interval() {
    for i in [2_147_483_647u32, 2_147_483_648, 4_294_967_295] {
        blocker(
            &format!("DTSTART;VALUE=DATE:20260101\nRRULE:FREQ=YEARLY;INTERVAL={i};BYMONTH=6"),
            vec![0, 1, 2, u64::MAX],
            END,
            None,
        );
    }
}

#[test]
fn b2_skip_forward_with_plain_byday_near_the_ethioaa_end() {
    blocker(
        "DTSTART;VALUE=DATE:45070826\n\
         RRULE:RSCALE=ETHIOAA;FREQ=MONTHLY;BYMONTHDAY=1,30;BYDAY=SU;SKIP=FORWARD",
        vec![0, 1, 2],
        END,
        None,
    );
}

#[test]
fn b3_count_past_the_range_end() {
    blocker(
        "DTSTART:99991230T090000\nRRULE:FREQ=DAILY;COUNT=10000",
        vec![2, 9_999, 10_000, u64::MAX],
        END,
        Some(10_000),
    );
}

#[test]
fn b4_huge_index_on_a_rule_with_no_closed_form() {
    // Ten minutes of SECONDLY for the oracle; the indexes are the point.
    let h = DateTime::new(Date::new(2026, 1, 1).unwrap(), 9, 10, 0).unwrap();
    blocker(
        "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=SECONDLY",
        vec![u64::MAX, 1 << 63, i64::MAX as u64],
        h,
        None,
    );
}

/// Run the random inputs to the end and count the failures instead of
/// stopping at the first (for the report's round-5 comparison).
#[test]
#[ignore]
fn count_failures() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut x: u64 = 0x0CC0_2026_1201_0006;
    let mut fails = std::collections::BTreeMap::new();
    let n = cases();
    for _ in 0..n {
        let mut data = [0u8; 48];
        for b in &mut data {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x.to_le_bytes()[0];
        }
        if let Err(e) = std::panic::catch_unwind(|| limits_check::check(&data)) {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            let kind = if msg.contains("cursor and oracle differ") {
                "cursor and oracle differ".to_string()
            } else if msg.contains("nth_or_end(") {
                "nth_or_end differs from iteration".to_string()
            } else if msg.contains("step budget") {
                "step budget exceeded".to_string()
            } else {
                msg.chars().take(60).collect()
            };
            *fails.entry(kind).or_insert(0u32) += 1;
        }
    }
    let _ = std::panic::take_hook();
    eprintln!("{n} inputs; failures by kind: {fails:?}");
}
