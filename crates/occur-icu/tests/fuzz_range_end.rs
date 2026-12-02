// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Stable replay of the `range_end` fuzz target (ADR-0042, ADR-0052): every
//! seed in fuzz/seeds/range_end/, every corpus and crash input of that
//! target that exists locally, and a fixed sweep of decoded inputs go
//! through the same check as the fuzz target.

#[path = "../../../fuzz/fuzz_targets/range_end_check.rs"]
mod range_end_check;

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn seeds_corpus_and_artifacts() {
    let mut n = 0;
    for dir in [
        "fuzz/seeds/range_end",
        "fuzz/corpus/range_end",
        "fuzz/artifacts/range_end",
    ] {
        let Ok(entries) = fs::read_dir(root().join(dir)) else {
            continue;
        };
        for e in entries {
            let p = e.unwrap().path();
            let _ = range_end_check::check(&fs::read(&p).unwrap());
            n += 1;
        }
    }
    assert!(n >= 10, "only {n} seeds");
}

#[test]
fn decoded_sweep() {
    // A fixed pseudo-random sweep over the decoder, so the structured mode
    // runs on stable without the fuzzer.
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..200 {
        let mut d = [0u8; 13];
        for b in &mut d {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        let _ = range_end_check::check(&d);
    }
}

/// F1: cursor and oracle agree up to each calendar's range end, for every
/// RSCALE the fuzz target knows, from starts in the calendar's last two
/// years. This failed before the oracle fix (333 of about 2,600 random
/// RSCALE rules dropped the last period).
#[test]
fn cursor_and_oracle_agree_near_every_range_end() {
    let mut checked = 0;
    for &(cal, end) in range_end_check::CALENDARS {
        for year in [end - 1, end] {
            for (month, day) in [(1, 1), (6, 15), (11, 1), (12, 29)] {
                for (freq, parts) in [
                    ("YEARLY", ""),
                    ("YEARLY", ";BYMONTHDAY=1"),
                    ("MONTHLY", ""),
                    ("MONTHLY", ";BYMONTHDAY=1"),
                    ("MONTHLY", ";BYMONTHDAY=-1"),
                    ("WEEKLY", ""),
                    ("DAILY", ";BYMONTHDAY=1"),
                ] {
                    for interval in [1, 2, 7, 252] {
                        let text = format!(
                            "DTSTART;VALUE=DATE:{year:04}{month:02}{day:02}\n\
                             RRULE:RSCALE={cal};FREQ={freq};INTERVAL={interval}{parts}"
                        );
                        if range_end_check::check(text.as_bytes()) {
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    // Every case parses and expands; a start past a calendar's end is a
    // one-instance set, which still expands.
    assert_eq!(checked, range_end_check::CALENDARS.len() * 2 * 4 * 7 * 4);
}
