// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The CLI's exit statuses, run as the real binary.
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

/// Build step 3b: `--between` collects at most one more instance than
/// `--limit`, so a window larger than the step budget prints its first
/// instances instead of exiting 3. Before, the whole window was collected
/// first and the call ran out of budget.
#[test]
fn between_stops_collecting_at_the_limit() {
    let args = [
        "--between",
        "20250301T000000Z",
        "20250410T000000Z",
        "--step-budget",
        "1000",
        "DTSTART:20250301T000000Z",
        "RRULE:FREQ=MINUTELY",
    ];
    let o = occur(&args);
    assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(out.lines().count(), 20);
    assert!(String::from_utf8_lossy(&o.stderr).contains("stopped at --limit 20"));
    // --limit 0 asks for the whole window: the budget runs out.
    let mut all = args.to_vec();
    all.extend(["--limit", "0"]);
    assert_eq!(code(&occur(&all)), 3);
}

/// End state, build step 4: `--compat` picks a preset, `--gap` still
/// applies on top, an unknown name exits 2, and the RFC 8984 codec modes.
#[test]
fn compat_presets_and_jscal() {
    let set = [
        "DTSTART:20260101T090000",
        "RRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2",
    ];
    let strict = occur(&set);
    assert_eq!(code(&strict), 0);
    assert_eq!(
        String::from_utf8_lossy(&strict.stdout),
        "2026-01-01T09:00:00\n2026-01-05T09:00:00\n"
    );
    let mut args = vec!["--compat", "dateutil"];
    args.extend(set);
    let du = occur(&args);
    assert_eq!(code(&du), 0);
    assert_eq!(
        String::from_utf8_lossy(&du.stdout),
        "2026-01-05T09:00:00\n2026-01-12T09:00:00\n"
    );
    let bad = occur(&[
        "--compat",
        "ical",
        "DTSTART:20260101T090000",
        "RRULE:FREQ=DAILY",
    ]);
    assert_eq!(code(&bad), 2);
    assert!(String::from_utf8_lossy(&bad.stderr).contains("rfc8984"));
    let gap = occur(&[
        "--compat",
        "rfc8984",
        "--gap",
        "skip",
        "DTSTART;TZID=America/New_York:20260307T023000",
        "RRULE:FREQ=DAILY;COUNT=2",
    ]);
    assert_eq!(code(&gap), 0);
    assert!(String::from_utf8_lossy(&gap.stdout).contains("2026-03-09T02:30:00"));
    let j = occur(&["--to-jscal", "FREQ=DAILY;COUNT=2"]);
    assert_eq!(code(&j), 0);
    let json = String::from_utf8_lossy(&j.stdout).trim().to_string();
    assert_eq!(
        json,
        r#"{"@type":"RecurrenceRule","frequency":"daily","count":2}"#
    );
    let back = occur(&["--from-jscal", &json]);
    assert_eq!(
        String::from_utf8_lossy(&back.stdout),
        "FREQ=DAILY;COUNT=2\n"
    );
}
