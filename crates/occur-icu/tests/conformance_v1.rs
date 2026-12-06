// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The public conformance suite (`conformance/v1/`, build step 5) through
//! the library, under every `Compat` preset.
//!
//! `conformance/v1/runner.py` runs the same cases against the occur CLI
//! (the reference adapter); this test evaluates them in process with the
//! suite's comparison rules (conformance/v1/README.md) and freezes the pass
//! counts per tier, source and preset, which are the numbers the suite's
//! README reports for the CLI. Every Tier A and Tier C case must pass under
//! `Compat::strict()`.

use occur::options::{Compat, Options};
use occur::sets::RecurrenceSet;
use occur::spec::codec::jcal::Json;
use std::collections::BTreeMap;
use std::sync::Arc;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/v1/cases");

fn get<'a>(o: &'a Json, k: &str) -> Option<&'a Json> {
    match o {
        Json::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
        _ => None,
    }
}

fn s(o: &Json, k: &str) -> Option<String> {
    match get(o, k) {
        Some(Json::Str(x)) => Some(x.clone()),
        _ => None,
    }
}

fn strs(o: &Json, k: &str) -> Vec<String> {
    match get(o, k) {
        Some(Json::Arr(a)) => a
            .iter()
            .map(|x| match x {
                Json::Str(v) => v.clone(),
                _ => panic!("{k}: not a string"),
            })
            .collect(),
        _ => vec![],
    }
}

fn cases() -> Vec<Json> {
    let mut files: Vec<_> = std::fs::read_dir(DIR)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            if !line.trim().is_empty() {
                out.push(Json::parse(line).unwrap_or_else(|e| panic!("{}: {e}", f.display())));
            }
        }
    }
    out
}

/// An instance in the suite's form (README.md, "Case schema").
fn form(o: &occur::Occurrence) -> String {
    let l = o.local().to_string().replace(['-', ':'], "");
    match o {
        occur::Occurrence::Date(_) => l[..8].to_string(),
        occur::Occurrence::Utc(_) => l + "Z",
        occur::Occurrence::Zoned(_) => {
            let off = o.offset_seconds().unwrap_or(0);
            let (sign, a) = if off < 0 { ('-', -off) } else { ('+', off) };
            let mut z = format!("{l}{sign}{:02}{:02}", a / 3600, (a % 3600) / 60);
            if a % 60 != 0 {
                z.push_str(&format!("{:02}", a % 60));
            }
            z
        }
        _ => l,
    }
}

fn wall_key(v: &str) -> String {
    let d: String = v.chars().take(15).filter(char::is_ascii_digit).collect();
    format!("{d:0<14}")
}

fn same(got: &str, exp: &str) -> bool {
    let b = exp.as_bytes();
    if exp.len() >= 20 && (b[15] == b'+' || b[15] == b'-') {
        return got == exp;
    }
    let g = got.as_bytes();
    let wall = if got.len() >= 20 && (g[15] == b'+' || g[15] == b'-') {
        &got[..15]
    } else {
        got
    };
    wall == exp
}

/// "pass" when the outcome meets the case's expectation.
fn status(case: &Json, options: &Options) -> &'static str {
    let input = s(case, "input").unwrap();
    let e = get(case, "expect").unwrap();
    let kind = s(e, "kind").unwrap();
    let parsed = RecurrenceSet::parse_with(&input, options).and_then(|set| set.iter());
    if kind == "error" {
        let want = s(e, "error").unwrap();
        return match parsed {
            Ok(_) => "accepts",
            Err(occur::Error::StepBudgetExceeded { .. }) if want != "reject" => "pass",
            Err(occur::Error::StepBudgetExceeded { .. }) => "wrong-error",
            Err(_) if want != "limit" => "pass",
            Err(_) => "wrong-error",
        };
    }
    let it = match parsed {
        Ok(it) => it,
        Err(occur::Error::StepBudgetExceeded { .. })
            if s(e, "or_error").as_deref() == Some("limit") =>
        {
            return "pass";
        }
        Err(_) => return "rejected",
    };
    let mut exp = strs(e, "instances");
    let complete = matches!(get(e, "complete"), Some(Json::Bool(true)));
    let from = s(e, "from").map(|x| wall_key(&x));
    let before = s(e, "before").map(|x| wall_key(&x));
    let through = s(e, "through").map(|x| wall_key(&x));
    // The runner asks for this many instances (runner.py, limit_for).
    let limit = if from.is_some() {
        100_000
    } else if before.is_some() || through.is_some() {
        5_000
    } else {
        exp.len() + 5
    };
    let mut got: Vec<String> = it.take(limit).map(|o| form(&o)).collect();
    if let Some(k) = &from {
        got.retain(|g| wall_key(g) >= *k);
        exp.retain(|x| wall_key(x) >= *k);
    }
    if let Some(k) = &before {
        got.retain(|g| wall_key(g) < *k);
    }
    if let Some(k) = &through {
        got.retain(|g| wall_key(g) <= *k);
    }
    let n_ok = if complete {
        got.len() == exp.len()
    } else {
        got.len() >= exp.len()
    };
    if n_ok && got.iter().zip(&exp).all(|(g, x)| same(g, x)) {
        "pass"
    } else {
        "fail"
    }
}

fn options(c: Compat) -> Options {
    Options::default()
        .with_calendars(Arc::new(occur_icu::IcuCalendars::new()))
        .with_compat(c)
}

/// Pass counts per (tier, source), in `Compat::NAMES` order, plus the case
/// count first.
fn counts(all: &[Json]) -> BTreeMap<String, Vec<usize>> {
    let presets: Vec<Options> = Compat::NAMES
        .iter()
        .map(|n| options(Compat::from_name(n).unwrap()))
        .collect();
    let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for c in all {
        let key = format!("{} {}", s(c, "tier").unwrap(), s(c, "source").unwrap());
        let row = out.entry(key).or_insert_with(|| vec![0; presets.len() + 1]);
        row[0] += 1;
        for (i, o) in presets.iter().enumerate() {
            row[i + 1] += usize::from(status(c, o) == "pass");
        }
    }
    out
}

/// Frozen: the counts `runner.py` printed for the occur CLI on the build
/// step 5 tree (conformance/v1/README.md). Columns: cases, then strict,
/// libical, dateutil, rust-rrule, rrule-js, shipmonk, rfc8984.
#[test]
fn conformance_v1_counts_are_frozen() {
    assert_eq!(
        Compat::NAMES,
        [
            "strict",
            "libical",
            "dateutil",
            "rust-rrule",
            "rrule-js",
            "shipmonk",
            "rfc8984"
        ]
    );
    let want: BTreeMap<String, Vec<usize>> = [
        ("A occur", [15, 15, 12, 13, 13, 13, 14, 14]),
        ("A rfc5545-examples", [42, 42, 42, 42, 42, 42, 42, 42]),
        ("A rfc7529-examples", [5, 5, 5, 5, 5, 5, 5, 5]),
        ("B dateutil", [245, 54, 185, 189, 189, 189, 54, 56]),
        ("B dateutil/invalid", [6, 0, 0, 0, 0, 0, 0, 0]),
        ("B ical.net", [83, 60, 77, 70, 70, 70, 64, 64]),
        ("B jscalendar-reference", [1000, 0, 0, 0, 0, 0, 1000, 1000]),
        ("B libical-known-bugs", [6, 1, 6, 5, 5, 5, 2, 2]),
        ("B pycalendar", [15, 11, 14, 14, 14, 14, 11, 11]),
        ("B rust-rrule", [44, 43, 44, 44, 44, 44, 43, 43]),
        ("B sabre", [93, 87, 76, 75, 75, 75, 88, 89]),
        ("C dateutil/invalid", [9, 9, 8, 8, 8, 8, 9, 8]),
        ("C ical.net/invalid", [1, 1, 1, 1, 1, 1, 1, 1]),
        ("C lib-recur/invalid", [32, 32, 29, 32, 32, 32, 32, 32]),
        ("C occur", [15, 15, 10, 10, 10, 10, 15, 15]),
        ("C php-rrule/invalid", [66, 66, 62, 62, 62, 62, 66, 65]),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_vec()))
    .collect();
    assert_eq!(counts(&cases()), want);
}

/// The rubric's normative claim: under the strict preset every Tier A and
/// Tier C case passes.
#[test]
fn strict_passes_every_tier_a_and_c_case() {
    let strict = options(Compat::strict());
    let bad: Vec<String> = cases()
        .iter()
        .filter(|c| matches!(s(c, "tier").as_deref(), Some("A" | "C")))
        .filter(|c| status(c, &strict) != "pass")
        .map(|c| s(c, "id").unwrap())
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}
