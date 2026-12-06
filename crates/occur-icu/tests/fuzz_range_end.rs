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

/// Regression for the `range_end` timeout input
/// `timeout-3c45a54fa5aa2e475baad464d1a5ced7e3499524`, which decodes to a
/// YEARLY Chinese-calendar rule with BYYEARDAY=-1 starting in 9970. The
/// oracle walk rescanned the whole calendar year for every candidate day
/// of the year (each rescan converting every day through ICU4X), so this
/// 30-instance rule took seconds under ASan in the fuzz harness. The
/// scan bounds are now kept for the walk (src/oracle.rs, ScanCache); the
/// instances and the RangeEnd end reason are unchanged.
#[test]
fn chinese_yearly_byyearend_timeout_regression() {
    use occur::options::Options;
    use occur::query::{EndReason, Nth};
    use occur::sets::RecurrenceSet;
    use occur_icu::IcuCalendars;
    use std::sync::Arc;
    use std::time::Instant;

    let data = fs::read(
        root().join("fuzz/seeds/range_end/timeout-3c45a54fa5aa2e475baad464d1a5ced7e3499524"),
    )
    .unwrap();
    let text = range_end_check::decode(&data);
    assert_eq!(
        text,
        "DTSTART;VALUE=DATE:99701212\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;INTERVAL=1;BYYEARDAY=-1"
    );
    let opts = Options::default()
        .with_calendars(Arc::new(IcuCalendars::new()))
        .with_step_budget(u64::MAX);
    let set = RecurrenceSet::parse_with(&text, &opts).unwrap();
    let started = Instant::now();
    let mut it = set.iter().unwrap();
    let got: Vec<String> = it.by_ref().map(|o| o.to_string()).collect();
    assert_eq!(it.end_reason(), Some(EndReason::RangeEnd));
    assert!(range_end_check::check(&data));
    let elapsed = started.elapsed();
    let want: Vec<String> = [
        "9970-12-12",
        "9971-02-18",
        "9972-02-07",
        "9973-01-27",
        "9974-02-14",
        "9975-02-04",
        "9976-01-24",
        "9977-02-11",
        "9978-01-31",
        "9979-02-19",
        "9980-02-09",
        "9981-01-28",
        "9982-02-16",
        "9983-02-05",
        "9984-01-26",
        "9985-02-13",
        "9986-02-02",
        "9987-01-22",
        "9988-02-10",
        "9989-01-30",
        "9990-02-18",
        "9991-02-07",
        "9992-01-27",
        "9993-02-14",
        "9994-02-04",
        "9995-01-24",
        "9996-02-12",
        "9997-01-31",
        "9998-02-19",
        "9999-02-08",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(got, want);
    assert!(matches!(
        set.nth_or_end(30),
        Ok(Nth::End(EndReason::RangeEnd))
    ));
    // Generous bound for debug builds: the fixed check takes well under a
    // second even unoptimised, while the rescanning walk took multiple
    // seconds for this input in a release build under ASan (3.1 s measured
    // on the machine that produced this seed; far longer unoptimised).
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "timeout regression check took {elapsed:?}"
    );
}
