// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Inputs found by cargo-fuzz, replayed on stable (ADR-0042, ADR-0029).
//! Every committed file under fuzz/seeds/<target>/ is run through the same
//! checks as the fuzz target of that name, so a fixed reproducer stays
//! covered. fuzz/corpus/ and fuzz/artifacts/ are generated and gitignored:
//! fuzz_run.sh repopulates the corpus from the seeds on every run, and the
//! replay tests must give the same result whether it ran first or not.
//! A few inputs that crashed earlier versions are also listed inline.

use occur::__internal::Strategy;
use occur::builder::Rule;
use occur::civil::DateTime;
use occur::sets::RecurrenceSet;
use occur::spec::codec::{jcal, xcal};
use std::fs;
use std::path::PathBuf;

// The 0.2.0 fuzz targets keep their checks in a module the target and
// this replay share, so the stable test runs exactly what the fuzzer runs.
#[path = "../fuzz/fuzz_targets/cartesian_dos_check.rs"]
mod cartesian_dos_check;
#[path = "../fuzz/fuzz_targets/compat_check.rs"]
mod compat_check;
#[path = "../fuzz/fuzz_targets/cursor_parity_check.rs"]
mod cursor_parity_check;

fn check_parse(s: &str) {
    let _ = RecurrenceSet::parse(s);
    let _ = Rule::parse(s);
}

fn check_expand(s: &str) {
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
    assert!(
        v.windows(2).all(|w| w[0].key() < w[1].key()),
        "not increasing: {text}"
    );
    if let Some(last) = v.get(15) {
        let h = DateTime::from_civil_seconds(last.local().civil_seconds() + 3 * 3600);
        if h.civil_seconds() - set.dtstart().civil().civil_seconds() < 3 * 366 * 86_400 {
            let cut = set.complete_below(h);
            let a: Vec<String> = v
                .iter()
                .filter(|o| o.key() <= cut)
                .map(|o| o.to_string())
                .collect();
            // An oracle error fails unless the cursor fails the same way
            // (0.2.0 fix of the silent skip in fuzz_targets/expand.rs).
            match set.expand(Strategy::Oracle, h, a.len()) {
                Ok(b) => {
                    let b: Vec<String> = b.iter().map(|o| o.to_string()).collect();
                    assert_eq!(a, b, "cursor and oracle differ: {text}");
                }
                Err(e) => match set.expand(Strategy::Cursor, h, a.len()) {
                    Err(c) if c.kind() == e.kind() => {}
                    other => panic!("oracle failed with {e:?}, cursor gave {other:?}: {text}"),
                },
            }
        }
    }
}

fn check_codec(s: &str) {
    if let Ok(ical) = jcal::from_jcal(s) {
        let again = jcal::from_jcal(&jcal::to_jcal(&ical).unwrap()).unwrap();
        assert_eq!(Rule::parse(&again).unwrap(), Rule::parse(&ical).unwrap());
    }
    if let Ok(ical) = xcal::from_xcal(s) {
        let again = xcal::from_xcal(&xcal::to_xcal(&ical).unwrap()).unwrap();
        assert_eq!(Rule::parse(&again).unwrap(), Rule::parse(&ical).unwrap());
    }
}

fn replay(target: &str, check: fn(&str)) -> usize {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fuzz");
    let mut n = 0;
    let Ok(dir) = fs::read_dir(root.join("seeds").join(target)) else {
        return 0;
    };
    for e in dir {
        let p = e.unwrap().path();
        let bytes = fs::read(&p).unwrap();
        if let Ok(s) = std::str::from_utf8(&bytes) {
            check(s);
        }
        n += 1;
    }
    n
}

/// Non-ASCII bytes inside fixed-width fields used to be sliced on byte
/// offsets that were not char boundaries (fixed in value.rs, rule.rs and
/// codec/mod.rs by checking ASCII first).
#[test]
fn non_ascii_fields_are_rejected_not_panics() {
    for s in [
        "DTSTART:2025\u{e9}101T000000\nRRULE:FREQ=DAILY",
        "DTSTART:20250101T00\u{e9}00\nRRULE:FREQ=DAILY",
        "DTSTART:20250101T000000\nRRULE:FREQ=WEEKLY;BYDAY=1\u{e9}",
        "DTSTART:20250101T000000\nRRULE:FREQ=WEEKLY;BYDAY=\u{e9}",
    ] {
        assert!(RecurrenceSet::parse(s).is_err(), "{s}");
    }
    assert!(jcal::from_jcal(r#"{"freq":"DAILY","until":"2025010\u00e9T00000"}"#).is_err());
}

#[test]
fn parse_inputs() {
    replay("parse", check_parse);
}

#[test]
fn expand_inputs() {
    replay("expand", check_expand);
}

#[test]
fn codec_inputs() {
    replay("codec", check_codec);
}

/// Every committed seed of a byte-input target, with its file name. The
/// gitignored fuzz/corpus/ is deliberately not read: its presence after
/// fuzz_run.sh must not change this test's result.
fn seed_bytes(target: &str) -> Vec<(String, Vec<u8>)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fuzz");
    let mut out = Vec::new();
    let Ok(dir) = fs::read_dir(root.join("seeds").join(target)) else {
        return out;
    };
    for e in dir {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        out.push((name, fs::read(&p).unwrap()));
    }
    out.sort();
    out
}

#[test]
fn cursor_parity_inputs() {
    let mut compared = 0;
    for (_, data) in seed_bytes("cursor_parity") {
        compared += usize::from(cursor_parity_check::check(&data));
    }
    for s in [
        "FREQ=DAILY;COUNT=10",
        "FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20250601T000000Z",
        "FREQ=YEARLY;BYWEEKNO=1,-1;BYDAY=MO;COUNT=9",
        "FREQ=MINUTELY;INTERVAL=17;BYHOUR=1,2,3;COUNT=40",
    ] {
        compared += usize::from(cursor_parity_check::check(s.as_bytes()));
    }
    assert!(compared >= 7, "{compared} inputs compared");
}

#[test]
fn compat_inputs() {
    let mut parsed = 0;
    for (_, data) in seed_bytes("compat") {
        parsed += compat_check::check(&data);
    }
    for s in [
        "FREQ=HOURLY;COUNT=6",
        "FREQ=MINUTELY;INTERVAL=45;UNTIL=20250310T000000Z",
        "DTSTART;TZID=America/New_York:20250309T023000\nRRULE:FREQ=DAILY;COUNT=3",
    ] {
        parsed += compat_check::check(s.as_bytes());
    }
    // The five default-accepted inputs parse under all 20 configurations
    // (compat_check::configs). The other seeds parse only where a policy
    // widens parsing: two RRULEs with a SUMMARY line only under
    // rfc8984-ignore-unknown (Union with UnknownProperties::Ignore); the
    // trailing ';' under libical and empty-ignore; EXRULE under the five
    // presets with ExrulePolicy::Exclude, exrule and rfc8984-ignore-unknown;
    // SKIP without RSCALE under shipmonk, rfc8984, skip-gregorian and
    // rfc8984-ignore-unknown.
    assert_eq!(compat_check::configs().len(), 20);
    assert_eq!(parsed, 5 * 20 + 1 + 2 + 7 + 4, "configurations parsed");
}

/// Cartesian-product inputs, including the full YEARLY product (about 32
/// million candidates in one period, SECURITY.md). The
/// `yearly-full-product-setpos` seed failed this check before candidate
/// metering was added (1.07 s for `iter().take(4)` against the 500 ms bound);
/// intra-period
/// candidate metering and arithmetic BYSETPOS made it pass.
#[test]
fn cartesian_dos_inputs() {
    let mut checked = 0;
    for (_, data) in seed_bytes("cartesian_dos") {
        checked += usize::from(cartesian_dos_check::check(&data));
    }
    assert!(checked >= 6, "{checked} inputs checked");
}

#[test]
fn oracle_and_cursor_agree_on_conformance_cases_and_oracle_is_lazy() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("conformance/v1/cases");
    let mut checked = 0usize;
    let mut files: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    for path in files {
        let content = fs::read_to_string(&path).unwrap();
        for line in content.lines().filter(|l| !l.trim().is_empty()) {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            if v["expect"]["kind"].as_str() != Some("instances") {
                continue;
            }
            let input = v["input"].as_str().unwrap();
            // Skip RSCALE cases in core crate tests (handled in occur-icu) and
            // exotic compat flags if rejected under strict.
            let Ok(set) = RecurrenceSet::parse(input) else {
                continue;
            };
            let set = set
                .clone()
                .with_options(set.options().clone().with_step_budget(u64::MAX))
                .unwrap();
            let Ok(it) = set.iter() else { continue };
            let cursor_items: Vec<_> = it.take(32).collect();
            let last_local = cursor_items
                .last()
                .map(|o| o.local())
                .unwrap_or_else(|| set.dtstart().civil());
            let horizon = DateTime::from_civil_seconds(last_local.civil_seconds() + 3 * 3600);
            if horizon.civil_seconds() - set.dtstart().civil().civil_seconds() > 366 * 86_400 {
                continue;
            }
            let cut = set.complete_below(horizon);
            let a: Vec<_> = set.expand(Strategy::Cursor, horizon, 32).unwrap();
            let b: Vec<_> = set.expand(Strategy::Oracle, horizon, 32).unwrap();
            assert_eq!(
                a, b,
                "conformance parity failed for {}:\n{}",
                v["id"], input
            );
            assert!(a.iter().all(|o| o.key() <= cut));
            checked += 1;
        }
    }
    assert!(
        checked >= 50,
        "expected >= 50 conformance cases, got {checked}"
    );

    // Strategy::Oracle walks lazily: a 10-year horizon on SECONDLY with limit=3
    // must answer cleanly within a tiny step budget instead of expanding 10 years upfront.
    let secondly = RecurrenceSet::parse_with(
        "DTSTART:20250101T000000Z\nRRULE:FREQ=SECONDLY",
        &occur::options::Options::default().with_step_budget(20),
    )
    .unwrap();
    let far = DateTime::from_civil_seconds(
        secondly.dtstart().civil().civil_seconds() + 10 * 365 * 86_400,
    );
    let got = secondly.expand(Strategy::Oracle, far, 3).unwrap();
    assert_eq!(got.len(), 3);
}
