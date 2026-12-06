// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Time budget (ADR-0010, ADR-0042): every access path on any rule that
//! parses finishes within one second. Run without a sanitizer
//! (`scripts/fuzz_run.sh` passes `--sanitizer none` for this target) so
//! the budget measures the library, not the instrumentation.
#![no_main]
use libfuzzer_sys::fuzz_target;
use occur::sets::RecurrenceSet;
use std::time::{Duration, Instant};

const BUDGET: Duration = Duration::from_secs(1);

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    let text = if s.contains("DTSTART") {
        s.to_string()
    } else {
        format!("DTSTART;TZID=America/New_York:20250309T013000\nRRULE:{s}")
    };
    let Ok(set) = RecurrenceSet::parse(&text) else {
        return;
    };
    let t = Instant::now();
    if let Ok(it) = set.iter() {
        let _ = it.take(16).count();
    }
    let _ = set.nth(16);
    let start = set.dtstart();
    let _ = set.contains(&start);
    let el = t.elapsed();
    assert!(el < BUDGET, "{el:?} over the 1 s budget: {text:?}");
});
