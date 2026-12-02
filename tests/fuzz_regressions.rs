// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Inputs found by cargo-fuzz, replayed on stable (ADR-0042, ADR-0029).
//! Every file under fuzz/seeds/<target>/ and fuzz/corpus/<target>/ is run
//! through the same checks as the fuzz target of that name, so a fixed
//! reproducer stays covered. Fresh crashes land in fuzz/artifacts/ (ignored)
//! until they are fixed and copied into the seeds. A few inputs that crashed
//! earlier versions are also listed inline.

use occur::civil::DateTime;
use occur::codec::{jcal, xcal};
use occur::{RecurrenceSet, Rule, Strategy};
use std::fs;
use std::path::PathBuf;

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
            if let Ok(b) = set.expand(Strategy::Oracle, h, a.len()) {
                let b: Vec<String> = b.iter().map(|o| o.to_string()).collect();
                assert_eq!(a, b, "cursor and oracle differ: {text}");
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
    for sub in ["seeds", "corpus"] {
        let Ok(dir) = fs::read_dir(root.join(sub).join(target)) else {
            continue;
        };
        for e in dir {
            let p = e.unwrap().path();
            let bytes = fs::read(&p).unwrap();
            if let Ok(s) = std::str::from_utf8(&bytes) {
                check(s);
            }
            n += 1;
        }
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
