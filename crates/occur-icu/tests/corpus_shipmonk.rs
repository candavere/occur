// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Frozen outcome on the shipmonk/rrule test corpus (round 6, corpus commit
//! 7d02138af277eefe95f8751228997f43efb90184). `tests/corpus/shipmonk/`
//! holds the MIT, BSD-3-Clause and Apache-2.0 case sets, each with its NOTICE
//! and licence files; the MPL-2.0 sets (libical, mozilla, ical.js) are not
//! vendored. `outcomes.tsv` is written by `tools/shipmonk-corpus/freeze.py`
//! from the `occur` CLI: the input, how many instances to skip and take, and
//! Occur's output or `err`, with the round 6 class (pass, a source
//! disagreement, out of scope) and its reason. This test replays every row
//! through the library with the CLI's options and fails on any difference,
//! so a behaviour change on a corpus case is triaged and re-frozen on
//! purpose (docs/incompatibilities.md, ADR-0024, ADR-0029).
use occur::options::{MultipleRrules, Options};
use occur::sets::RecurrenceSet;
use std::sync::Arc;

const OUTCOMES: &str = include_str!("corpus/shipmonk/outcomes.tsv");

fn run(text: &str, union: bool, skip: usize, take: usize) -> String {
    let opts = Options::default()
        .with_calendars(Arc::new(occur_icu::IcuCalendars::new()))
        .with_multiple_rrules(if union {
            MultipleRrules::Union
        } else {
            MultipleRrules::Reject
        });
    let set = match RecurrenceSet::parse_with(text, &opts) {
        Ok(s) => s,
        Err(_) => return "err".to_string(),
    };
    match set.iter() {
        Ok(it) => {
            let v: Vec<String> = it.skip(skip).take(take).map(|o| o.to_string()).collect();
            format!("ok:{}", v.join(","))
        }
        Err(_) => "err".to_string(),
    }
}

#[test]
fn shipmonk_corpus_outcomes_are_frozen() {
    let mut rows = 0;
    let mut differ = Vec::new();
    for line in OUTCOMES.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 10, "bad row: {line}");
        let (id, source, licence) = (f[0], f[1], f[2]);
        assert!(
            !["libical", "mozilla", "ical.js"].contains(&source),
            "{id}: MPL-2.0 sets are not vendored"
        );
        assert!(
            [
                "MIT",
                "BSD-3-Clause",
                "Apache-2.0",
                "Apache-2.0 AND BSD-3-Clause"
            ]
            .contains(&licence),
            "{id}: unreviewed licence {licence}"
        );
        let text = f[3].replace("\\n", "\n");
        let (skip, take): (usize, usize) = (f[5].parse().unwrap(), f[6].parse().unwrap());
        let got = run(&text, f[4] == "1", skip, take);
        if got != f[7] {
            differ.push(format!(
                "{id} ({source}, class {}): expected {} got {got}",
                f[8], f[7]
            ));
        }
        rows += 1;
    }
    assert_eq!(rows, 1647, "outcomes.tsv row count");
    assert!(
        differ.is_empty(),
        "{} of {rows} corpus outcomes changed (triage, then re-run tools/shipmonk-corpus/freeze.py):\n{}",
        differ.len(),
        differ.join("\n")
    );
}
