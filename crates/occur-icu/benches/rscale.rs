// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RSCALE expansion benchmarks with the plain timing harness of
//! benches/expand.rs (ADR-0019): one warm-up, then RUNS timed runs per
//! scenario; median, min, max and the instance count. The unbounded
//! MONTHLY leap-month rule took more than 120 s before ADR-0055.
//! Run with `cargo bench -p occur-icu --bench rscale`.

use occur::options::Options;
use occur::sets::RecurrenceSet;
use occur_icu::IcuCalendars;
use std::hint::black_box;
use std::sync::Arc;
use std::time::{Duration, Instant};

const RUNS: usize = 15;

fn main() {
    println!("occur-icu benches: {RUNS} timed runs per scenario after one warm-up");
    let opts = Options::default().with_calendars(Arc::new(IcuCalendars::new()));
    let scenarios: &[(&str, &str)] = &[
        (
            "to range end RSCALE=CHINESE MONTHLY;BYMONTH=11L",
            "DTSTART;VALUE=DATE:20260217\nRRULE:RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L",
        ),
        (
            "to range end RSCALE=CHINESE YEARLY new year",
            "DTSTART;VALUE=DATE:20260217\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1",
        ),
        (
            "to range end RSCALE=HEBREW YEARLY 5L SKIP=FORWARD",
            "DTSTART;VALUE=DATE:20260101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;SKIP=FORWARD",
        ),
    ];
    for (name, text) in scenarios {
        let set = RecurrenceSet::parse_with(text, &opts).unwrap();
        let run = || set.iter().unwrap().count();
        let count = run();
        let mut t: Vec<Duration> = (0..RUNS)
            .map(|_| {
                let s = Instant::now();
                black_box(run());
                s.elapsed()
            })
            .collect();
        t.sort();
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        println!(
            "{name:<46} {:<8} median {:>10.3} ms  min {:>10.3} ms  max {:>10.3} ms  count {count}",
            "cursor",
            ms(t[RUNS / 2]),
            ms(t[0]),
            ms(t[RUNS - 1]),
        );
    }
}
