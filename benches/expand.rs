// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Expansion benchmarks with a plain timing harness (ADR-0019): one warm-up,
//! then RUNS timed runs per scenario; prints median, min, max and the number
//! of instances so runs can be checked against each other. No criterion.
//! Run with `cargo bench --offline --bench expand`.

use occur::__internal::Strategy;
use occur::sets::RecurrenceSet;
use occur::sets::parse_dtstart;
use occur::spec::value::parse_date_time_raw;
use std::hint::black_box;
use std::time::{Duration, Instant};

const RUNS: usize = 15;

fn measure(mut f: impl FnMut() -> usize) -> (Duration, Duration, Duration, usize) {
    let count = f();
    let mut t: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let s = Instant::now();
            black_box(f());
            s.elapsed()
        })
        .collect();
    t.sort();
    (t[RUNS / 2], t[0], t[RUNS - 1], count)
}

fn report(name: &str, strategy: &str, r: (Duration, Duration, Duration, usize)) {
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    println!(
        "{name:<46} {strategy:<8} median {:>10.3} ms  min {:>10.3} ms  max {:>10.3} ms  count {}",
        ms(r.0),
        ms(r.1),
        ms(r.2),
        r.3
    );
}

fn main() {
    println!("occur benches: {RUNS} timed runs per scenario after one warm-up");
    let horizon = |s: &str| parse_date_time_raw(s).unwrap().0;
    let scenarios: &[(&str, &str, &str)] = &[
        (
            "10y DAILY floating",
            "DTSTART:20200101T090000\nRRULE:FREQ=DAILY;UNTIL=20291231T235959",
            "20300101T000000",
        ),
        (
            "10y DAILY America/New_York",
            "DTSTART;TZID=America/New_York:20200101T090000\nRRULE:FREQ=DAILY;UNTIL=20300101T045959Z",
            "20300101T000000",
        ),
        (
            "10y MONTHLY;BYDAY=2TU,-1FR floating",
            "DTSTART:20200101T090000\nRRULE:FREQ=MONTHLY;BYDAY=2TU,-1FR;UNTIL=20291231T235959",
            "20300101T000000",
        ),
        (
            "10y MONTHLY;BYDAY=2TU,-1FR America/New_York",
            "DTSTART;TZID=America/New_York:20200101T090000\nRRULE:FREQ=MONTHLY;BYDAY=2TU,-1FR;UNTIL=20300101T045959Z",
            "20300101T000000",
        ),
        (
            "10y YEARLY;BYWEEKNO=1,20;BYDAY=MO",
            "DTSTART:20200101T090000\nRRULE:FREQ=YEARLY;BYWEEKNO=1,20;BYDAY=MO;UNTIL=20291231T235959",
            "20300101T000000",
        ),
        (
            "1y HOURLY America/New_York",
            "DTSTART;TZID=America/New_York:20250101T000000\nRRULE:FREQ=HOURLY;UNTIL=20260101T045959Z",
            "20260101T000000",
        ),
        (
            "10y RSCALE=GREGORIAN MONTHLY;SKIP=FORWARD",
            "DTSTART:20200131T090000\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;SKIP=FORWARD;UNTIL=20291231T235959",
            "20300101T000000",
        ),
    ];
    for (name, text, h) in scenarios {
        let set = RecurrenceSet::parse(text).unwrap();
        report(name, "cursor", measure(|| set.iter().unwrap().count()));
        let h = horizon(h);
        report(
            name,
            "oracle",
            measure(|| set.expand(Strategy::Oracle, h, usize::MAX).unwrap().len()),
        );
    }

    // Access API (ADR-0036).
    let daily =
        RecurrenceSet::parse("DTSTART;TZID=Europe/Berlin:20200101T090000\nRRULE:FREQ=DAILY")
            .unwrap();
    report(
        &format!(
            "nth(100000) DAILY zoned, closed form={}",
            daily.nth_is_closed_form()
        ),
        "cursor",
        measure(|| daily.nth(100_000).unwrap().map_or(0, |_| 1)),
    );
    report(
        "iter().nth(100000) DAILY zoned",
        "cursor",
        measure(|| daily.iter().unwrap().nth(100_000).map_or(0, |_| 1)),
    );
    let (a, b) = (
        parse_dtstart("TZID=Europe/Berlin:20900101T000000").unwrap(),
        parse_dtstart("TZID=Europe/Berlin:20900201T000000").unwrap(),
    );
    report(
        "between(2090-01-01, 2090-02-01) DAILY zoned",
        "cursor",
        measure(|| daily.between(&a, &b).unwrap().len()),
    );
    let monthly =
        RecurrenceSet::parse("DTSTART:20200101T090000\nRRULE:FREQ=MONTHLY;BYDAY=2TU,-1FR").unwrap();
    // 2090-10-27 is the last Friday of October 2090.
    let t = parse_dtstart("20901027T090000").unwrap();
    report(
        "contains(2090-10-27T09:00) MONTHLY;BYDAY",
        "cursor",
        measure(|| usize::from(monthly.contains(&t).unwrap())),
    );
}
