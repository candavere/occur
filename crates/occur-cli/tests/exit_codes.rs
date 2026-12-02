// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Round 7 (B1): the CLI's exit statuses, run as the real binary.
//! 1 no such instance, 2 an input error, 3 the step budget ran out.
//! Timing is not asserted here (S4); scripts/round7_repros.sh records it.

use std::process::{Command, Output};

fn occur(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_occur"))
        .args(args)
        .output()
        .expect("run occur")
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exited normally")
}

const DTSTART: &str = "DTSTART;TZID=America/New_York:20260101T090000";
const RRULE: &str = "RRULE:RSCALE=GREGORIAN;FREQ=SECONDLY;COUNT=4294967295";

/// The B1 commands, word for word: content lines as positional arguments,
/// an index at or past COUNT, exit 1 with the bound on stderr.
#[test]
fn nth_past_count_exits_1_without_walking() {
    for n in ["18446744073709551615", "9223372036854775808", "4294967295"] {
        let o = occur(&["--nth", n, DTSTART, RRULE]);
        assert_eq!(code(&o), 1, "{n}");
        assert!(o.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&o.stderr),
            format!("occur: the set has no instance {n}: its COUNT allows at most 4294967295\n")
        );
    }
}

/// A walk past the step budget exits 3 with a message naming the budget.
#[test]
fn walk_past_the_budget_exits_3() {
    let rule = "RRULE:FREQ=SECONDLY";
    let o = occur(&["--nth", "100000000", DTSTART, rule]);
    assert_eq!(code(&o), 3);
    assert!(o.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&o.stderr)
            .starts_with("occur: step budget of 2000000 periods spent before the answer"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    // The same query with a small budget and a reachable index succeeds,
    // and an index past it fails, so the flag is honoured.
    let ok = occur(&["--step-budget", "5000", "--nth", "4000", DTSTART, rule]);
    assert_eq!(code(&ok), 0);
    let no = occur(&["--step-budget", "5000", "--nth", "6000", DTSTART, rule]);
    assert_eq!(code(&no), 3);
    // 1,000,000 stays within the default budget.
    let m = occur(&["--nth", "1000000", DTSTART, rule]);
    assert_eq!(code(&m), 0);
}

/// An input error is still 2.
#[test]
fn input_error_exits_2() {
    let o = occur(&["--nth", "1", DTSTART, "RRULE:FREQ=DAILY;INTERVAL=0"]);
    assert_eq!(code(&o), 2);
}
