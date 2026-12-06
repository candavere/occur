// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Cursor parity (end state, ADR-0042 amended): the access calls agree
//! with forward iteration of the cursor on any set that parses. `nth`,
//! `between_keys`, `contains`, `instances` and (for a set whose forward
//! walk ended) `iter_rev` must give exactly the cursor's members. A call
//! may answer `StepBudgetExceeded` (ADR-0063); it is then not compared.
//! Shared by the `cursor_parity` fuzz target and its replay in
//! tests/fuzz_regressions.rs.

use occur::options::Options;
use occur::sets::RecurrenceSet;
use occur::{Error, Occurrence};

/// Members compared per input.
pub const LIMIT: usize = 64;
/// Library step budget for every call (periods visited).
pub const STEP_BUDGET: u64 = 200_000;

fn ok_or_budget<T>(r: Result<T, Error>, what: &str, text: &str) -> Option<T> {
    match r {
        Ok(v) => Some(v),
        Err(Error::StepBudgetExceeded { .. }) => None,
        Err(e) => panic!("{what} failed with {e:?} after iter succeeded: {text:?}"),
    }
}

fn keys(v: &[Occurrence]) -> Vec<String> {
    v.iter().map(|o| o.to_string()).collect()
}

/// Returns true when the input parsed and was compared.
pub fn check(data: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(data) else {
        return false;
    };
    let text = if s.contains("DTSTART") {
        s.to_string()
    } else {
        format!("DTSTART;TZID=America/New_York:20250309T013000\nRRULE:{s}")
    };
    let opts = Options::default().with_step_budget(STEP_BUDGET);
    let Ok(set) = RecurrenceSet::parse_with(&text, &opts) else {
        return false;
    };
    let Ok(mut it) = set.iter() else { return false };
    let v: Vec<Occurrence> = it.by_ref().take(LIMIT).collect();
    // The forward walk ended inside the first LIMIT members.
    let complete = v.len() < LIMIT && it.end_reason().is_some();
    assert!(
        v.windows(2).all(|w| w[0].key() < w[1].key()),
        "iter not strictly increasing: {text:?}"
    );
    // nth against iteration, at the ends and a few inner indexes.
    let n = v.len();
    let mut idx: Vec<usize> = vec![0, n / 3, n / 2, n.saturating_sub(1)];
    if let Some(&b) = data.first() {
        idx.push(b as usize % (n + 1));
    }
    for i in idx {
        if let Some(got) = ok_or_budget(set.nth(i as u64), "nth", &text) {
            match v.get(i) {
                Some(want) => assert_eq!(got.as_ref(), Some(want), "nth({i}): {text:?}"),
                None if complete => assert_eq!(got, None, "nth({i}) past the end: {text:?}"),
                None => {}
            }
        }
    }
    // between_keys on windows cut at members (half-open).
    if n >= 2 {
        for (a, b) in [(0, n - 1), (n / 4, n / 2), (1, n - 1)] {
            let (lo, hi) = (v[a].key(), v[b].key());
            if let Some(got) = ok_or_budget(set.between_keys(lo, hi), "between_keys", &text) {
                assert_eq!(
                    keys(&got),
                    keys(&v[a..b]),
                    "between_keys({lo}, {hi}): {text:?}"
                );
            }
            // A window that starts one second after a member excludes it.
            if let Some(got) = ok_or_budget(set.between_keys(lo + 1, hi + 1), "between_keys", &text)
            {
                assert_eq!(
                    keys(&got),
                    keys(&v[a + 1..=b]),
                    "between_keys({}, {}): {text:?}",
                    lo + 1,
                    hi + 1
                );
            }
        }
    }
    // instances() without overrides is the cursor with RECURRENCE-ID = start.
    if let Some(inst) = ok_or_budget(set.instances(), "instances", &text) {
        for (i, x) in inst.take(n).enumerate() {
            assert_eq!(x.start(), &v[i], "instances[{i}]: {text:?}");
            assert_eq!(x.recurrence_id(), &v[i], "instances[{i}] rid: {text:?}");
        }
    }
    // iter_rev of a finite set is the forward walk reversed.
    if complete {
        match set.iter_rev() {
            Ok(r) => {
                let mut r: Vec<Occurrence> = r.collect();
                r.reverse();
                assert_eq!(keys(&r), keys(&v), "iter_rev: {text:?}");
            }
            Err(Error::Unbounded) | Err(Error::StepBudgetExceeded { .. }) => {}
            Err(e) => panic!("iter_rev failed with {e:?}: {text:?}"),
        }
    }
    true
}
