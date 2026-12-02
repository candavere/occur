// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Correctness half of the benchmark: runs every query on both libraries
//! and prints where they agree and where they differ, separately from the
//! timings (criterion, `cargo bench -p occur-bench`).

use occur_bench::*;

fn report(what: &str, a: &[i64], b: &[i64]) -> bool {
    if a == b {
        println!("agree   {what}: {} values", a.len());
        return true;
    }
    let first = a.iter().zip(b).position(|(x, y)| x != y);
    let n = a.iter().zip(b).filter(|(x, y)| x != y).count();
    println!(
        "DIFFER  {what}: occur {} values, rrule {} values, {n} positions differ, first at {:?}",
        a.len(),
        b.len(),
        first
    );
    if let Some(i) = first {
        println!(
            "        occur {} ({}), rrule {} ({})",
            a[i],
            utc(a[i]),
            b[i],
            utc(b[i])
        );
    }
    false
}

/// Unix seconds as an RFC 3339 UTC string, for the report.
fn utc(t: i64) -> String {
    occur::jiff::Timestamp::from_second(t).map_or_else(|_| t.to_string(), |x| x.to_string())
}

fn main() {
    let mut differ = 0;
    for c in CASES {
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        let ok = report(
            &format!("list {} ({})", c.name, c.take),
            &occur_list(&o, c.take),
            &rrule_list(&r, c.take),
        );
        differ += usize::from(!ok);
    }
    for &(i, n) in NTH {
        let c = &CASES[i];
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        let a: Vec<i64> = occur_nth(&o, n).into_iter().collect();
        let b: Vec<i64> = rrule_nth(&r, n).into_iter().collect();
        differ += usize::from(!report(&format!("nth {} [{n}]", c.name), &a, &b));
    }
    for &(i, lo, hi) in BETWEEN {
        let c = &CASES[i];
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        differ += usize::from(!report(
            &format!("between {} [{lo}, {hi})", c.name),
            &occur_between(&o, lo, hi),
            &rrule_between(&r, lo, hi),
        ));
    }
    println!("{differ} queries differ");
}
