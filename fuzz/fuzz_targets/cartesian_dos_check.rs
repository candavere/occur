// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Cartesian-product cost (end state, SECURITY.md): a rule whose BYxxx
//! lists multiply into a huge candidate set per period (up to
//! 12 x 31 x 24 x 60 x 60 = 32,140,800 for YEARLY with every BYMONTH,
//! BYMONTHDAY, BYHOUR, BYMINUTE and BYSECOND value) must not cost more
//! than its step budget allows. Every access call here runs with a small
//! library step budget and must return (a value or
//! `Error::StepBudgetExceeded`) within `WALL` wall-clock time, uninstrumented
//! (scripts/fuzz_run.sh runs this target with `--sanitizer none`, like
//! `slow`).
//!
//! Status: at build step 2 the step budget counted periods, not candidates
//! inside a period, and the full YEARLY product with BYSETPOS took about
//! 1.07 s for `iter().take(4)` in an optimised test build. Build step 3
//! meters each candidate a period materializes, visits large periods lazily
//! and applies BYSETPOS by rank, and the seed
//! `fuzz/seeds/cartesian_dos/yearly-full-product-setpos` now passes; its
//! stable replay is `cartesian_dos_inputs` in tests/fuzz_regressions.rs.
//!
//! Shared by the `cartesian_dos` fuzz target and its replay.

use occur::Error;
use occur::options::Options;
use occur::sets::RecurrenceSet;
use std::time::{Duration, Instant};

/// Library step budget for every call (periods visited, or candidates a
/// period materializes when more).
pub const STEP_BUDGET: u64 = 1_000;
/// Wall-clock bound per call.
pub const WALL: Duration = Duration::from_millis(500);

fn list(lo: i32, hi: i32, keep: u8) -> String {
    // keep = 0: every value; otherwise every value whose index is not a
    // multiple of `keep` is dropped (a sparser list).
    (lo..=hi)
        .enumerate()
        .filter(|(i, _)| keep == 0 || i % keep as usize == 0)
        .map(|(_, v)| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Build the rule text from the input bytes.
pub fn rule_text(data: &[u8]) -> String {
    let b = |i: usize| data.get(i).copied().unwrap_or(0);
    let freq = ["YEARLY", "MONTHLY", "WEEKLY", "DAILY"][b(0) as usize % 4];
    let mut parts = vec![format!("FREQ={freq}")];
    let flags = b(1);
    let keep = |i: usize| b(i) % 4;
    if flags & 1 != 0 && freq != "DAILY" {
        parts.push(format!("BYMONTH={}", list(1, 12, keep(2))));
    }
    if flags & 2 != 0 && freq != "WEEKLY" {
        parts.push(format!("BYMONTHDAY={}", list(1, 31, keep(3))));
    }
    if flags & 4 != 0 {
        parts.push("BYDAY=MO,TU,WE,TH,FR,SA,SU".to_string());
    }
    if flags & 8 != 0 {
        parts.push(format!("BYHOUR={}", list(0, 23, keep(4))));
    }
    if flags & 16 != 0 {
        parts.push(format!("BYMINUTE={}", list(0, 59, keep(5))));
    }
    if flags & 32 != 0 {
        parts.push(format!("BYSECOND={}", list(0, 59, keep(6))));
    }
    if flags & 64 != 0 {
        let p = i16::from_le_bytes([b(7), b(8)]);
        let p = if p == 0 { -1 } else { p.clamp(-366, 366) };
        parts.push(format!("BYSETPOS={p}"));
    }
    if flags & 128 != 0 {
        parts.push(format!("COUNT={}", 1 + b(9) % 16));
    }
    format!(
        "DTSTART;TZID=America/New_York:20250309T000000\nRRULE:{}",
        parts.join(";")
    )
}

fn timed<T>(what: &str, text: &str, f: impl FnOnce() -> Result<T, Error>) {
    let t = Instant::now();
    let r = f();
    let el = t.elapsed();
    match r {
        Ok(_) | Err(Error::StepBudgetExceeded { .. }) | Err(Error::Unbounded) => {}
        Err(e) => panic!("{what} failed with {e:?}: {text:?}"),
    }
    assert!(el < WALL, "{what} took {el:?}, over {WALL:?}: {text:?}");
}

/// Returns true when the input parsed and was checked.
pub fn check(data: &[u8]) -> bool {
    let text = rule_text(data);
    let opts = Options::default().with_step_budget(STEP_BUDGET);
    let Ok(set) = RecurrenceSet::parse_with(&text, &opts) else {
        return false;
    };
    let k = data.get(10).copied().unwrap_or(3) as u64 % 8;
    timed("iter().take(4)", &text, || {
        set.iter().map(|it| it.take(4).count())
    });
    timed("nth", &text, || set.nth(k));
    let lo = set.dtstart().to_occurrence().map(|o| o.key()).unwrap_or(0);
    timed("between_keys", &text, || {
        set.between_keys(lo, lo + 40 * 86_400)
    });
    timed("iter_rev().take(2)", &text, || {
        set.iter_rev().map(|it| it.take(2).count())
    });
    true
}
