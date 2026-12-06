// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Correctness half of the benchmark: runs every query on both libraries
//! and prints where they agree and where they differ, separately from the
//! timings (`cargo bench -p occur-bench`, `cargo run -p occur-bench --bin ab`).
//!
//! Exit status: 0 when every difference is a declared one that reproduces
//! exactly (`occur_bench::DECLARED`); 1 on any other difference; 2 on a
//! usage error. `--strict` also fails (exit 1) when a declared difference
//! no longer reproduces or when either tz database is not the pinned
//! version, so the run measures exactly what the docs describe.

fn main() {
    let mut strict = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--strict" => strict = true,
            "-h" | "--help" => {
                println!("usage: compare [--strict]");
                return;
            }
            _ => {
                eprintln!("compare: unknown argument {a}");
                std::process::exit(2);
            }
        }
    }
    let ck = occur_bench::check();
    for l in &ck.lines {
        println!("{l}");
    }
    for q in &ck.undeclared {
        println!("FAIL    undeclared difference: {q}");
    }
    for q in &ck.vanished {
        println!(
            "{}    declared difference no longer reproduces: {q}",
            if strict { "FAIL" } else { "NOTE" }
        );
    }
    if strict && !ck.tzdb_pinned {
        println!("FAIL    tz database versions are not the pinned ones");
    }
    if !ck.passed(strict) {
        std::process::exit(1);
    }
}
