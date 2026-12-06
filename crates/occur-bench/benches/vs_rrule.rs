// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Timing half of the benchmark: the same queries on Occur and rrule, with
//! criterion. Parsing is outside the timed loop for both libraries except on
//! the cold-start rows. The correctness check runs first and the bench
//! panics when it fails, so nothing is timed on answers that differ in an
//! undeclared way.

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use occur_bench::*;
use std::hint::black_box;
use std::time::Duration;

fn bench(c: &mut Criterion) {
    let ck = check();
    assert!(
        ck.passed(false),
        "correctness check failed (run `compare`): {:?}",
        ck.undeclared
    );
    for case in CASES {
        let (o, r) = (occur_set(case.text), rrule_set(case.text));
        let f = case.floating;
        let mut g = c.benchmark_group(format!("list {} ({})", case.name, case.take));
        g.bench_function("occur", |b| b.iter(|| occur_list(black_box(&o), case.take)));
        g.bench_function("rrule", |b| {
            b.iter(|| rrule_list(black_box(&r), case.take, f))
        });
        g.finish();
    }
    for &(i, n) in NTH {
        let case = &CASES[i];
        let (o, r) = (occur_set(case.text), rrule_set(case.text));
        let f = case.floating;
        let mut g = c.benchmark_group(format!("nth {} [{n}]", case.name));
        g.bench_function("occur", |b| b.iter(|| occur_nth(black_box(&o), n)));
        g.bench_function("rrule", |b| b.iter(|| rrule_nth(black_box(&r), n, f)));
        g.finish();
    }
    for &(i, lo, hi) in BETWEEN {
        let case = &CASES[i];
        let (o, r) = (occur_set(case.text), rrule_set(case.text));
        let mut g = c.benchmark_group(format!("between {} [{lo}, {hi})", case.name));
        g.bench_function("occur", |b| b.iter(|| occur_between(black_box(&o), lo, hi)));
        g.bench_function("rrule", |b| b.iter(|| rrule_between(black_box(&r), lo, hi)));
        g.bench_function("rrule-range", |b| {
            b.iter_batched(
                || r.clone(),
                |s| rrule_between_range(black_box(s), black_box(lo), black_box(hi)),
                BatchSize::SmallInput,
            )
        });
        g.finish();
    }
    for case in CASES {
        let mut g = c.benchmark_group(format!("cold {} ({COLD_TAKE})", case.name));
        g.bench_function("occur", |b| b.iter(|| occur_cold(black_box(case.text))));
        g.bench_function("rrule", |b| {
            b.iter(|| rrule_cold(black_box(case.text), case.floating))
        });
        g.finish();
    }
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .sample_size(30)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3));
    targets = bench
}
criterion_main!(benches);
