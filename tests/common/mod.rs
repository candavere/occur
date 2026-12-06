// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Shared test helpers (also used by crates/occur-icu/tests). Every
//! expansion a test looks at goes through `agree_set`, which runs both
//! strategies and fails if they differ (ADR-0011, "assert_agree").
#![allow(dead_code)]

use occur::__internal::Strategy;
use occur::Occurrence;
use occur::civil::DateTime;
use occur::options::Options;
use occur::sets::RecurrenceSet;
use occur::tz::GapPolicy;

pub fn set(text: &str) -> RecurrenceSet {
    RecurrenceSet::parse(text).unwrap_or_else(|e| panic!("parse failed: {e}\n{text}"))
}

pub fn set_opts(text: &str, opts: &Options) -> RecurrenceSet {
    RecurrenceSet::parse_with(text, opts).unwrap_or_else(|e| panic!("parse failed: {e}\n{text}"))
}

/// Same as `agree`, with options (e.g. an RSCALE calendar provider).
pub fn agree_opts(text: &str, opts: &Options, n: usize) -> Vec<String> {
    agree_set(&set_opts(text, opts), n)
        .iter()
        .map(short)
        .collect()
}

/// One fixture example: title, property lines, completeness, expected rows.
pub struct Example {
    pub title: String,
    pub lines: Vec<String>,
    pub complete: bool,
    pub expected: Vec<String>,
}

/// Parse the `=== title / lines / --- complete|prefix / rows` format.
pub fn load_examples(text: &str) -> Vec<Example> {
    let mut out: Vec<Example> = Vec::new();
    let mut in_expect = false;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some(t) = line.strip_prefix("=== ") {
            out.push(Example {
                title: t.to_string(),
                lines: vec![],
                complete: false,
                expected: vec![],
            });
            in_expect = false;
        } else if let Some(m) = line.strip_prefix("--- ") {
            let e = out.last_mut().unwrap();
            e.complete = m == "complete";
            in_expect = true;
        } else if in_expect {
            out.last_mut().unwrap().expected.push(line.to_string());
        } else {
            out.last_mut().unwrap().lines.push(line.to_string());
        }
    }
    out
}

/// Instant-with-offset form used by the fixtures: `1997-09-02T09:00:00-04:00`
/// (the `[Zone]` suffix is dropped), or the plain form for dates, floating
/// and UTC values.
pub fn short(o: &Occurrence) -> String {
    let s = o.to_string();
    match s.find('[') {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

/// Expand with the cursor (up to `n` instances), then with the oracle over
/// a horizon that covers them, and require identical results.
pub fn agree_set(set: &RecurrenceSet, n: usize) -> Vec<Occurrence> {
    // The oracle scans every period up to the horizon; this comparison is
    // about agreement, not cost, so it runs without a step budget (ADR-0063).
    let unbudgeted = set
        .clone()
        .with_options(set.options().clone().with_step_budget(u64::MAX))
        .expect("same options");
    let set = &unbudgeted;
    let cursor: Vec<Occurrence> = set.iter().expect("iter").take(n).collect();
    let last_local = cursor
        .last()
        .map(|o| o.local())
        .unwrap_or_else(|| set.dtstart().civil());
    // Smallest horizon (in 3-hour steps) whose complete prefix covers the
    // cursor's last instance; keeps sub-daily oracle scans short.
    let last_key = cursor.last().map(|o| o.key()).unwrap_or(i64::MIN);
    let mut horizon = DateTime::from_civil_seconds(last_local.civil_seconds() + 3 * 3600);
    while set.complete_below(horizon) < last_key {
        horizon = DateTime::from_civil_seconds(horizon.civil_seconds() + 3 * 3600);
    }
    let oracle = set
        .expand(Strategy::Oracle, horizon, n)
        .expect("oracle expand");
    let cursor_bounded = set
        .expand(Strategy::Cursor, horizon, n)
        .expect("cursor expand");
    let a: Vec<String> = cursor.iter().map(|o| o.to_string()).collect();
    let b: Vec<String> = oracle.iter().map(|o| o.to_string()).collect();
    let c: Vec<String> = cursor_bounded.iter().map(|o| o.to_string()).collect();
    assert_eq!(a, b, "cursor and oracle disagree");
    assert_eq!(a, c, "bounded cursor differs");
    cursor
}

pub fn agree(text: &str, n: usize) -> Vec<String> {
    agree_set(&set(text), n).iter().map(short).collect()
}

pub fn agree_with(text: &str, gap: GapPolicy, n: usize) -> Vec<String> {
    agree_set(&set(text).with_gap_policy(gap), n)
        .iter()
        .map(short)
        .collect()
}

pub fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Proptest configuration for every property test: the case count, with
/// failure persistence pinned to a `proptest-regressions` file next to the
/// test source so a failing seed is replayed on the next run. Set
/// `PROPTEST_RNG_SEED` to reproduce a run's random cases.
pub fn proptest_config(cases: u32) -> proptest::test_runner::Config {
    proptest::test_runner::Config {
        cases,
        failure_persistence: Some(Box::new(
            proptest::test_runner::FileFailurePersistence::WithSource("proptest-regressions"),
        )),
        ..proptest::test_runner::Config::default()
    }
}
