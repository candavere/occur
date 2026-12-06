// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The check behind the `range_end` fuzz target (ADR-0052), shared with its
//! stable replay in crates/occur-icu/tests/fuzz_range_end.rs.
//!
//! Text input containing DTSTART is parsed as content lines. Any other
//! input is decoded into a rule whose DTSTART lies in the last 50 years of
//! the supported range: the Gregorian range, or the end of an RSCALE
//! calendar's own year 9999, with INTERVAL biased toward large values. The
//! only allowed outcomes are values, a typed error, or an expansion that
//! ends and reports why (a clean range end among them); a panic fails.
//! Rules of DAILY or coarser frequency are also expanded by the oracle,
//! which must agree with the cursor up to the range end (F1).

use occur::__internal::Strategy;
use occur::builder::Freq;
use occur::options::Options;
use occur::query::{EndReason, Nth};
use occur::sets::RecurrenceSet;
use occur_icu::IcuCalendars;
use std::sync::Arc;

/// (RSCALE value, Gregorian year in which the calendar's own year 9999
/// ends, approximately).
pub const CALENDARS: &[(&str, i32)] = &[
    ("GREGORIAN", 9999),
    ("HEBREW", 6239),
    ("ETHIOAA", 4507),
    ("BUDDHIST", 9456),
    ("CHINESE", 9999),
    ("DANGI", 9999),
    ("JAPANESE", 9999),
    ("ETHIOPIC", 9999),
    ("COPTIC", 9999),
    ("PERSIAN", 9999),
    ("INDIAN", 9999),
    ("ROC", 9999),
    ("ISLAMIC-CIVIL", 9999),
];
const FREQS: &[&str] = &["YEARLY", "MONTHLY", "WEEKLY", "DAILY", "HOURLY"];
const PARTS: &[&str] = &[
    "",
    ";BYMONTHDAY=1",
    ";BYMONTHDAY=-1",
    ";BYMONTH=1;BYMONTHDAY=1",
    ";BYMONTH=5L;BYMONTHDAY=1",
    ";BYMONTH=11L",
    ";BYDAY=MO",
    ";BYDAY=-1FR",
    ";BYMONTH=2;BYMONTHDAY=29",
    ";BYMONTHDAY=30;SKIP=BACKWARD",
    ";BYMONTHDAY=30;SKIP=FORWARD",
    ";BYYEARDAY=-1",
];

/// Content lines for a non-text input.
pub fn decode(data: &[u8]) -> String {
    let b = |i: usize| data.get(i).copied().unwrap_or(0) as usize;
    let (cal, end) = CALENDARS[b(0) % CALENDARS.len()];
    let freq = FREQS[b(1) % FREQS.len()];
    let interval = match b(2) % 4 {
        0 => 1 + b(3) % 7,
        1 => 1 + b(3) * 37,
        2 => 1 + (b(3) * 256 + b(4)) * 3,
        _ => 1 + (b(3) * 256 + b(4)) * 1_000,
    };
    let year = end - (b(5) % 50) as i32;
    let (month, day) = (1 + b(6) % 12, 1 + b(7) % 28);
    let parts = PARTS[b(8) % PARTS.len()];
    let count = if b(9) % 3 == 0 {
        format!(";COUNT={}", 1 + b(10) * 64)
    } else {
        String::new()
    };
    let rscale = if cal == "GREGORIAN" && b(11) % 2 == 0 {
        String::new()
    } else {
        format!("RSCALE={cal};")
    };
    let (dt, zone) = match (freq, b(12) % 3) {
        ("HOURLY", 0) => (
            format!("{year:04}{month:02}{day:02}T090000"),
            ";TZID=Pacific/Honolulu".to_string(),
        ),
        ("HOURLY", _) => (format!("{year:04}{month:02}{day:02}T090000"), String::new()),
        (_, 0) => (
            format!("{year:04}{month:02}{day:02}T090000"),
            ";TZID=Pacific/Kiritimati".to_string(),
        ),
        _ => (
            format!("{year:04}{month:02}{day:02}"),
            ";VALUE=DATE".to_string(),
        ),
    };
    format!("DTSTART{zone}:{dt}\nRRULE:{rscale}FREQ={freq};INTERVAL={interval}{parts}{count}")
}

/// Run the checks on one input. Panics (fails) on a violated property.
/// Returns whether the input parsed and was expanded.
pub fn check(data: &[u8]) -> bool {
    let text = match std::str::from_utf8(data) {
        Ok(s) if s.contains("DTSTART") => s.to_string(),
        _ => decode(data),
    };
    // ADR-0063: no step budget here; the walk's cost is bounded by the
    // per-input caps below.
    let opts = Options::default()
        .with_calendars(Arc::new(IcuCalendars::new()))
        .with_step_budget(u64::MAX);
    // A typed error is an allowed outcome.
    let Ok(set) = RecurrenceSet::parse_with(&text, &opts) else {
        return false;
    };
    let Ok(mut it) = set.iter() else {
        return false;
    };
    let mut prev = None;
    let mut n = 0u64;
    // Bounded work per input: sub-daily rules can have many instances.
    for o in it.by_ref().take(5_000) {
        let k = o.key();
        assert!(prev.is_none_or(|p| p < k), "not increasing: {text}");
        prev = Some(k);
        n += 1;
    }
    if n < 5_000 {
        let why = it.end_reason();
        assert!(why.is_some(), "ended without a reason: {text}");
        // nth agrees with iteration about the end.
        match set.nth_or_end(n) {
            Ok(Nth::End(w)) => assert_eq!(Some(w), why, "nth reason: {text}"),
            // ADR-0063: answered from COUNT without walking; the bound must
            // hold, and the reason is checked through end_reason below.
            Ok(Nth::Beyond { bound }) => assert!(bound >= n, "COUNT bound {bound} < {n}: {text}"),
            Ok(Nth::Instance(o)) => panic!("nth({n}) = {o} after the end: {text}"),
            Ok(other) => panic!("nth({n}) = {other:?}: {text}"),
            Err(e) => panic!("nth({n}) failed after iteration succeeded: {e}: {text}"),
        }
        match set.end_reason() {
            Ok(w) => assert_eq!(Some(w), why, "end_reason: {text}"),
            Err(e) => panic!("end_reason failed after iteration succeeded: {e}: {text}"),
        }
        differential(&set, &text);
        let bounded = set.rrules().iter().all(|r| r.count().is_some());
        if (why == Some(EndReason::RangeEnd) || bounded)
            && let Ok(rev) = set.iter_rev()
        {
            assert_eq!(rev.count() as u64, n, "reverse count: {text}");
        }
    }
    true
}

/// Cursor and oracle agree up to the range end, for rules whose DTSTART
/// lies in the last 60 years of their calendar's range (the decoder's
/// inputs and the near-end seeds). Sub-daily rules and earlier starts are
/// left out: the oracle scans every period, which costs too much per input.
pub fn differential(set: &RecurrenceSet, text: &str) {
    let rscale = text
        .split("RSCALE=")
        .nth(1)
        .and_then(|r| r.split(';').next())
        .unwrap_or("GREGORIAN");
    let end = CALENDARS
        .iter()
        .find(|(c, _)| *c == rscale)
        .map_or(9999, |&(_, e)| e);
    if set.dtstart().civil().date().year() < end - 60 {
        return;
    }
    if set
        .rrules()
        .iter()
        .any(|r| matches!(r.freq(), Freq::Hourly | Freq::Minutely | Freq::Secondly))
    {
        return;
    }
    let Ok(it) = set.iter() else { return };
    let cursor: Vec<_> = it.collect();
    match set.expand(Strategy::Oracle, occur::spec::range::MAX_CIVIL, usize::MAX) {
        Ok(oracle) => assert_eq!(cursor, oracle, "cursor and oracle differ: {text}"),
        Err(e) => panic!("oracle failed where the cursor succeeded: {e}: {text}"),
    }
}
