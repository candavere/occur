// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Expanding any rule that parses never panics, output is strictly
//! increasing, and the two strategies agree on a short window (ADR-0042).
//! An oracle error is a failure unless the cursor, over the same horizon,
//! fails with the same error kind (end-state amendment of ADR-0042; before
//! it, an oracle error skipped the comparison silently).
#![no_main]
use libfuzzer_sys::fuzz_target;
use occur::__internal::Strategy;
use occur::sets::RecurrenceSet;
use occur::civil::DateTime;

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    // Prefix a fixed DTSTART when the input has none, so the fuzzer can
    // focus on RRULE values.
    let text = if s.contains("DTSTART") {
        s.to_string()
    } else {
        format!("DTSTART;TZID=America/New_York:20250309T013000\nRRULE:{s}")
    };
    let Ok(set) = RecurrenceSet::parse(&text) else {
        return;
    };
    let Ok(it) = set.iter() else { return };
    let v: Vec<_> = it.take(64).collect();
    assert!(v.windows(2).all(|w| w[0].key() < w[1].key()));
    // Oracle comparison on a bounded window (sub-daily rules can be slow in
    // the oracle, so keep the window small).
    if let Some(last) = v.get(15) {
        let h = DateTime::from_civil_seconds(last.local().civil_seconds() + 3 * 3600);
        if h.civil_seconds() - set.dtstart().civil().civil_seconds() < 3 * 366 * 86_400 {
            let cut = set.complete_below(h);
            let a: Vec<String> = v
                .iter()
                .filter(|o| o.key() <= cut)
                .map(|o| o.to_string())
                .collect();
            match set.expand(Strategy::Oracle, h, a.len()) {
                Ok(b) => {
                    let b: Vec<String> = b.iter().map(|o| o.to_string()).collect();
                    assert_eq!(a, b);
                }
                Err(e) => match set.expand(Strategy::Cursor, h, a.len()) {
                    Err(c) if c.kind() == e.kind() => {}
                    other => panic!("oracle failed with {e:?}, cursor gave {other:?}: {text:?}"),
                },
            }
        }
    }
});
