// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Interleaved A/B timing harness for the Occur-vs-rrule benchmark (build
//! step 5). Written for the maintainer's Mac strict run
//! (docs/BENCHMARKS.md); it has not been run for timings anywhere.
//!
//! For every row (one query of `occur_bench`), the arms are Occur, a second
//! identical Occur arm (the A/A control), rrule's iterator and, on `between`
//! rows, rrule's range API. Each round runs every arm once, in an order
//! drawn from the seed, so drift in the machine's speed reaches every arm
//! alike. Each sample times a batch of calls and records nanoseconds per
//! call. The batch size is set once per row from the first Occur arm and
//! used for every arm of that row.
//!
//! Output (in `--out DIR`, created if missing): `samples.csv` (every
//! sample), `summary.csv` (per row and arm: samples, median, min and max in
//! nanoseconds; absolute times only, no ratios), `aa.csv` (per row: the A/A
//! noise in percent and whether the row is noisy under the < 2% gate) and
//! `meta.txt` (the machine metadata the program can read itself: OS, CPU
//! architecture, CPU count, tz database versions, seed, rounds; no host
//! name). The correctness check runs first; on any undeclared difference
//! the program exits 1 before timing anything.
//!
//! Usage: ab --out DIR [--seed N] [--rounds N] [--warmup N]
//!           [--sample-ms N] [--filter TEXT]

use occur_bench::stats::{self, AA_GATE_PERCENT};
use occur_bench::*;
use std::fmt::Write as _;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

/// One timed arm: a closure that runs the query once and returns a value
/// the optimizer cannot drop.
type Arm<'a> = Box<dyn FnMut() -> usize + 'a>;

struct Row<'a> {
    id: String,
    arms: Vec<(&'static str, Arm<'a>)>,
}

struct Opts {
    out: PathBuf,
    seed: u64,
    rounds: usize,
    warmup: usize,
    sample_ms: u64,
    filter: Option<String>,
}

fn opts() -> Result<Opts, String> {
    let mut o = Opts {
        out: PathBuf::new(),
        seed: 0,
        rounds: 30,
        warmup: 3,
        sample_ms: 20,
        filter: None,
    };
    let mut have_out = false;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--out" => {
                o.out = PathBuf::from(val()?);
                have_out = true;
            }
            "--seed" => o.seed = val()?.parse().map_err(|_| "--seed needs a number")?,
            "--rounds" => o.rounds = val()?.parse().map_err(|_| "--rounds needs a number")?,
            "--warmup" => o.warmup = val()?.parse().map_err(|_| "--warmup needs a number")?,
            "--sample-ms" => {
                o.sample_ms = val()?.parse().map_err(|_| "--sample-ms needs a number")?
            }
            "--filter" => o.filter = Some(val()?),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    if !have_out {
        return Err("--out DIR is required".into());
    }
    if o.rounds < 2 {
        return Err("--rounds must be at least 2".into());
    }
    Ok(o)
}

/// Every row with its arms. The sets are parsed here, outside the timed
/// part, except on the cold-start rows, where parsing is the point.
fn rows<'a>(occ: &'a [occur::sets::RecurrenceSet], rr: &'a [rrule::RRuleSet]) -> Vec<Row<'a>> {
    let mut out = Vec::new();
    for (i, c) in CASES.iter().enumerate() {
        let (o, r, n, f) = (&occ[i], &rr[i], c.take, c.floating);
        out.push(Row {
            id: format!("list/{}/n{n}", c.name),
            arms: vec![
                ("occur", Box::new(move || occur_list(black_box(o), n).len())),
                (
                    "occur-aa",
                    Box::new(move || occur_list(black_box(o), n).len()),
                ),
                (
                    "rrule",
                    Box::new(move || rrule_list(black_box(r), n, f).len()),
                ),
            ],
        });
    }
    for &(i, n) in NTH {
        let (o, r, f) = (&occ[i], &rr[i], CASES[i].floating);
        out.push(Row {
            id: format!("nth/{}/{n}", CASES[i].name),
            arms: vec![
                (
                    "occur",
                    Box::new(move || occur_nth(black_box(o), n).is_some() as usize),
                ),
                (
                    "occur-aa",
                    Box::new(move || occur_nth(black_box(o), n).is_some() as usize),
                ),
                (
                    "rrule",
                    Box::new(move || rrule_nth(black_box(r), n, f).is_some() as usize),
                ),
            ],
        });
    }
    for &(i, lo, hi) in BETWEEN {
        let (o, r) = (&occ[i], &rr[i]);
        out.push(Row {
            id: format!("between/{}/{lo}-{hi}", CASES[i].name),
            arms: vec![
                (
                    "occur",
                    Box::new(move || occur_between(black_box(o), lo, hi).len()),
                ),
                (
                    "occur-aa",
                    Box::new(move || occur_between(black_box(o), lo, hi).len()),
                ),
                (
                    "rrule",
                    Box::new(move || rrule_between(black_box(r), lo, hi).len()),
                ),
                // The clone is inside the timed call here; criterion's
                // vs_rrule bench keeps it outside (iter_batched). Both are
                // recorded as they are; neither is adjusted.
                (
                    "rrule-range",
                    Box::new(move || rrule_between_range(black_box(r).clone(), lo, hi).len()),
                ),
            ],
        });
    }
    for c in CASES {
        let (t, f) = (c.text, c.floating);
        out.push(Row {
            id: format!("cold/{}/take{COLD_TAKE}", c.name),
            arms: vec![
                ("occur", Box::new(move || occur_cold(black_box(t)).len())),
                ("occur-aa", Box::new(move || occur_cold(black_box(t)).len())),
                ("rrule", Box::new(move || rrule_cold(black_box(t), f).len())),
            ],
        });
    }
    out
}

/// Nanoseconds per call over one batch.
fn sample(arm: &mut Arm<'_>, batch: u64) -> f64 {
    let t = Instant::now();
    let mut sink = 0usize;
    for _ in 0..batch {
        sink = sink.wrapping_add(arm());
    }
    black_box(sink);
    t.elapsed().as_nanos() as f64 / batch as f64
}

/// The batch size for a row: doubled from 1 until one batch of the first
/// Occur arm takes at least `ms` milliseconds (at most 2^20 calls).
fn batch_for(arm: &mut Arm<'_>, ms: u64) -> u64 {
    let mut b = 1u64;
    while b < (1 << 20) {
        let t = Instant::now();
        for _ in 0..b {
            black_box(arm());
        }
        if t.elapsed().as_millis() >= u128::from(ms) {
            break;
        }
        b *= 2;
    }
    b
}

fn main() {
    let o = match opts() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("ab: {e}");
            std::process::exit(2);
        }
    };
    // Correctness first: nothing is timed if the answers do not match.
    let ck = check();
    if !ck.passed(false) {
        for l in &ck.lines {
            eprintln!("{l}");
        }
        eprintln!("ab: correctness check failed; nothing was timed");
        std::process::exit(1);
    }
    std::fs::create_dir_all(&o.out).expect("create --out");
    let (ours, theirs) = tzdb_versions();
    let meta = format!(
        "harness: occur-bench ab (interleaved A/B, A/A gate < {AA_GATE_PERCENT}%)\n\
         os: {}\narch: {}\ncpus: {}\n\
         tzdb: occur (jiff-tzdb) {ours}, rrule (chrono-tz) {theirs}\n\
         seed: {}\nrounds: {}\nwarmup rounds: {}\nsample target: {} ms\n\
         correctness: {} lines, passed\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |n| n.get()),
        o.seed,
        o.rounds,
        o.warmup,
        o.sample_ms,
        ck.lines.len()
    );
    std::fs::write(o.out.join("meta.txt"), meta).expect("write meta.txt");

    let occ: Vec<_> = CASES.iter().map(|c| occur_set(c.text)).collect();
    let rr: Vec<_> = CASES.iter().map(|c| rrule_set(c.text)).collect();
    let mut samples = String::from("row,arm,round,ns_per_call,batch\n");
    let mut summary = String::from("row,arm,samples,median_ns,min_ns,max_ns\n");
    let mut aa = String::from("row,aa_noise_percent,noisy\n");
    let mut row_seed = o.seed;
    for mut row in rows(&occ, &rr) {
        if o.filter
            .as_ref()
            .is_some_and(|f| !row.id.contains(f.as_str()))
        {
            continue;
        }
        let batch = batch_for(&mut row.arms[0].1, o.sample_ms);
        row_seed = row_seed.wrapping_add(1);
        let order = stats::schedule(row.arms.len(), o.warmup + o.rounds, row_seed);
        let mut got: Vec<Vec<f64>> = vec![Vec::new(); row.arms.len()];
        for (round, arms) in order.iter().enumerate() {
            for &a in arms {
                let ns = sample(&mut row.arms[a].1, batch);
                if round >= o.warmup {
                    got[a].push(ns);
                    let _ = writeln!(
                        samples,
                        "{},{},{},{ns:.1},{batch}",
                        row.id,
                        row.arms[a].0,
                        round - o.warmup
                    );
                }
            }
        }
        for (a, (name, _)) in row.arms.iter().enumerate() {
            let v = &got[a];
            let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = v.iter().copied().fold(0.0, f64::max);
            let _ = writeln!(
                summary,
                "{},{name},{},{:.1},{lo:.1},{hi:.1}",
                row.id,
                v.len(),
                stats::median(v)
            );
        }
        let noise = stats::aa_noise_percent(&got[0], &got[1]);
        let noisy = stats::is_noisy(&got[0], &got[1]);
        let _ = writeln!(
            aa,
            "{},{noise:.2},{}",
            row.id,
            if noisy { "noisy" } else { "ok" }
        );
        eprintln!("ab: {} done", row.id);
    }
    std::fs::write(o.out.join("samples.csv"), samples).expect("write samples.csv");
    std::fs::write(o.out.join("summary.csv"), summary).expect("write summary.csv");
    std::fs::write(o.out.join("aa.csv"), aa).expect("write aa.csv");
    eprintln!("ab: wrote {}", o.out.display());
}
