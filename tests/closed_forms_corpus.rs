// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Every closed form and access tier of `nth` and `between`, checked
//! against brute-force expansion on the conformance corpus (end state,
//! build step 3c).
//!
//! Corpus: the vendored shipmonk corpus
//! (`crates/occur-icu/tests/corpus/shipmonk/outcomes.tsv`, the inputs of the
//! frozen test `corpus_shipmonk.rs`; rows with several RRULEs are left out,
//! since no closed form takes them) and the RFC 5545 and RFC 7529 examples
//! (`tests/fixtures/`, the inputs of `tests/independent_oracle`). Each set
//! is parsed with the default options; a set Occur rejects (an RSCALE
//! without ICU, a corpus error case) is skipped. [`SEEDED`] adds sets for
//! the shapes the corpus lacks, and zoned, COUNT and UNTIL variants.
//!
//! For every set whose `nth` a closed form or tier answers
//! (`RecurrenceSet::access_form`), brute force is the independent oracle
//! (`tests/independent_oracle/oracle.rs`, no code shared with Occur)
//! expanding the first [`N`] members, which must equal forward iteration;
//! where the oracle cannot take the set (it panics on a shape it does not
//! model) brute force is forward iteration alone, and the coverage line
//! counts it. Then `nth(k)` must equal brute force for a spread of `k` (and
//! past the end of a finite set, with the end reason), and `between_keys`
//! must equal the brute-force window for a spread of windows.
//!
//! Brute force is bounded by count ([`N`], and [`CYCLE_CAP`] members for
//! the Tier 2 cycle checks) so the default run stays short; the ignored
//! test `closed_forms_corpus_long` repeats everything with larger bounds.
//!
//! The per-form coverage is printed (run with `--nocapture`); every form
//! must cover at least one set, from the corpus or seeded.

#[path = "independent_oracle/oracle.rs"]
#[allow(dead_code)]
mod oracle;

use occur::Occurrence;
use occur::civil::DateTime;
use occur::options::Options;
use occur::query::{EndReason, Nth};
use occur::sets::{Override, Range, RecurrenceSet, parse_dtstart};
use std::collections::BTreeMap;

/// Members expanded by brute force per set (default run).
const N: usize = 300;

/// Members brute force may walk for the Tier 2 cycle checks (default run).
const CYCLE_CAP: usize = 4_000;

/// The step budget under which a Tier 1 form must answer (it takes none).
const NO_WALK: u64 = 32;

/// The step budget a `between` check is retried under when the default
/// budget stops it (only windows of thousands of years need it).
const BIG_BUDGET: u64 = 100_000_000;

/// Days in the Gregorian 400-year cycle.
const CYCLE_DAYS: i64 = 146_097;

/// The forms `access_form` reports; `T3` is the walk (no form).
const FORMS: &[&str] = &[
    "U1",
    "U2",
    "U3",
    "U4",
    "T1-MONTHLY",
    "T1-MONTHLY-SETPOS",
    "T1-YEARLY",
    "T1-YEARDAY",
    "RANK",
    "CYCLE",
];

/// Seeded sets, so that every form is tested even where the corpus has no
/// rule of its shape; also zoned, COUNT and UNTIL variants.
const SEEDED: &[&str] = &[
    "DTSTART:20240101T090000\nRRULE:FREQ=HOURLY;INTERVAL=5",
    "DTSTART;TZID=America/New_York:20240305T023000\nRRULE:FREQ=DAILY;COUNT=40",
    "DTSTART:20240103T090000Z\nRRULE:FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,SU;WKST=SU",
    "DTSTART;TZID=Europe/London:20240104T013000\nRRULE:FREQ=DAILY;INTERVAL=4;BYDAY=TU,TH,SA",
    "DTSTART:20240131T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=3,17,28;COUNT=50",
    "DTSTART;TZID=America/New_York:20240115T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=15;UNTIL=20300101T000000Z",
    "DTSTART:20240101T090000\nRRULE:FREQ=MONTHLY;BYDAY=1MO,-1FR",
    "DTSTART;TZID=America/New_York:20240115T090000\nRRULE:FREQ=MONTHLY;BYDAY=2SU,-2SA;COUNT=90",
    "DTSTART;VALUE=DATE:20240110\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-1,-2;UNTIL=20400101",
    "DTSTART:20240131T090000Z\nRRULE:FREQ=MONTHLY;INTERVAL=7;BYDAY=4TH,-4TH",
    "DTSTART;TZID=Pacific/Apia:20111201T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-2;COUNT=12",
    "DTSTART:20240101T170000Z\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
    "DTSTART:20240101T170000\nRRULE:FREQ=MONTHLY;INTERVAL=5;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=1,2,-1",
    "DTSTART;TZID=America/New_York:20240301T020000\nRRULE:FREQ=MONTHLY;BYDAY=SA,SU;BYSETPOS=2,-2;COUNT=40",
    "DTSTART;VALUE=DATE:20240131\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,2,3,-1;BYSETPOS=3",
    "DTSTART:20231123T120000\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=4TH",
    "DTSTART;TZID=America/New_York:20240101T090000\nRRULE:FREQ=YEARLY;BYYEARDAY=1,100,-1",
    "DTSTART:20240229T090000\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1;COUNT=30",
    "DTSTART:20240105T090000\nRRULE:FREQ=YEARLY;INTERVAL=3;BYMONTH=1,6,12;BYMONTHDAY=5,-1",
    "DTSTART:20240101T090000\nRRULE:FREQ=YEARLY;BYDAY=20MO,-1SU",
    "DTSTART;VALUE=DATE:20240310\nRRULE:FREQ=YEARLY;UNTIL=21000101",
    "DTSTART;TZID=Europe/London:20240331T013000\nRRULE:FREQ=YEARLY;BYYEARDAY=-300;COUNT=50",
    "DTSTART:20240101T090000\nRRULE:FREQ=DAILY\nEXDATE:20240103T090000,20240110T090000\nRDATE:20231225T080000,20240104T120000",
    "DTSTART:20240101T090000Z\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=30\nEXDATE:20240101T090000Z\nRDATE:20250101T000000Z",
    "DTSTART;TZID=America/New_York:20240101T090000\nRRULE:FREQ=MONTHLY;BYDAY=-1FR\nRDATE;TZID=America/New_York:20240126T090000,20240301T090000\nEXDATE;TZID=America/New_York:20240329T090000",
    "DTSTART:20240113T090000\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13",
    "DTSTART;TZID=America/New_York:20240101T090000\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13;COUNT=60",
    "DTSTART:20240101T090000\nRRULE:FREQ=YEARLY;BYWEEKNO=20,53;BYDAY=MO",
    "DTSTART:20240101T090000Z\nRRULE:FREQ=WEEKLY;INTERVAL=3;BYMONTH=1,7;BYDAY=MO,FR",
    "DTSTART:20240229T090000\nRRULE:FREQ=YEARLY",
    "DTSTART:20240101T090000\nRRULE:FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29;BYHOUR=9,21",
    "DTSTART;VALUE=DATE:20240229\nRRULE:FREQ=YEARLY;INTERVAL=3;BYMONTH=2;BYMONTHDAY=29",
];

#[derive(Default)]
struct Cover {
    corpus: usize,
    rfc: usize,
    seeded: usize,
    nth_checks: usize,
    between_checks: usize,
    cycle_checks: usize,
    no_walk_checks: usize,
    oracle_brute: usize,
    iter_brute: usize,
    budget_retries: usize,
}

struct Run {
    n: usize,
    cycle_cap: usize,
    cover: BTreeMap<&'static str, Cover>,
    bad: Vec<String>,
}

fn shipmonk() -> Vec<(String, String)> {
    let tsv = include_str!("../crates/occur-icu/tests/corpus/shipmonk/outcomes.tsv");
    tsv.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() == 10 && f[4] == "0").then(|| (f[0].to_string(), f[3].replace("\\n", "\n")))
        })
        .collect()
}

fn fixtures(text: &str, tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut title = String::new();
    let mut body: Vec<&str> = Vec::new();
    let mut inside = false;
    for l in text.lines() {
        if let Some(t) = l.strip_prefix("=== ") {
            title = t.to_string();
            body.clear();
            inside = true;
        } else if l.starts_with("---") {
            if inside {
                out.push((format!("{tag}: {title}"), body.join("\n")));
            }
            inside = false;
        } else if inside && !l.trim().is_empty() {
            body.push(l);
        }
    }
    out
}

/// Brute force: the independent oracle's members with key below `horizon`,
/// the first `n` of them, or `None` when it cannot take the set.
fn oracle_keys(text: &str, horizon: i64, n: usize) -> Option<Vec<i64>> {
    let text = text.to_string();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::panic::catch_unwind(move || {
        let os = oracle::parse_set(&text);
        let (v, _) = oracle::expand_instances(&os, horizon);
        v.into_iter()
            .take(n)
            .map(|i| i.start.key)
            .collect::<Vec<i64>>()
    })
    .ok();
    std::panic::set_hook(hook);
    r
}

impl Run {
    fn new(n: usize, cycle_cap: usize) -> Run {
        Run {
            n,
            cycle_cap,
            cover: BTreeMap::new(),
            bad: Vec::new(),
        }
    }

    fn check(&mut self, id: &str, text: &str, origin: usize) {
        let Ok(set) = RecurrenceSet::parse(text) else {
            return;
        };
        let form = set.access_form().unwrap_or("T3");
        let c = self.cover.entry(form).or_default();
        match origin {
            0 => c.corpus += 1,
            1 => c.rfc += 1,
            _ => c.seeded += 1,
        }
        if form == "T3" {
            // The walk is forward iteration itself.
            return;
        }
        let (n, cap) = (self.n, self.cycle_cap);
        let c = self.cover.get_mut(form).expect("entry");
        check_set(id, form, text, &set, n, c, &mut self.bad);
        if form == "CYCLE" {
            check_cycle(id, text, &set, cap, c, &mut self.bad);
        }
    }

    fn report_and_assert(mut self, forms: &[&'static str]) {
        eprintln!(
            "COVER form | shipmonk | RFC | seeded | nth | between | cycle | no-walk | oracle | iteration only | budget retries"
        );
        for f in forms.iter().chain(&["T3"]) {
            let c = self.cover.entry(f).or_default();
            eprintln!(
                "COVER {f} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}",
                c.corpus,
                c.rfc,
                c.seeded,
                c.nth_checks,
                c.between_checks,
                c.cycle_checks,
                c.no_walk_checks,
                c.oracle_brute,
                c.iter_brute,
                c.budget_retries
            );
        }
        assert!(
            self.bad.is_empty(),
            "{} disagreements:\n{}",
            self.bad.len(),
            self.bad[..self.bad.len().min(12)].join("\n\n")
        );
        for f in forms {
            let c = &self.cover[f];
            assert!(c.corpus + c.rfc + c.seeded > 0, "{f} covers no set");
            assert!(
                c.nth_checks > 0 && c.between_checks > 0,
                "{f} has no checks"
            );
        }
    }
}

fn check_set(
    id: &str,
    form: &str,
    text: &str,
    set: &RecurrenceSet,
    n: usize,
    c: &mut Cover,
    bad: &mut Vec<String>,
) {
    let mut it = set.iter().unwrap();
    let walked: Vec<Occurrence> = it.by_ref().take(n).collect();
    let ended = walked.len() < n;
    if ended {
        // Let the iterator report its end reason.
        assert!(it.next().is_none());
    }
    let keys: Vec<i64> = walked.iter().map(|o| o.key()).collect();
    // A finished set: one 400-year cycle past its last member, so that a
    // member brute force finds after Occur's end is still seen (an open
    // horizon would never end on a rule whose later periods are empty), but
    // not past 9999-12-29 (the oracle does not stop at Occur's supported
    // range, which ends with year 9999; the last two days are left out so
    // that no zone offset carries a member across the end).
    let range_cap = (occur::spec::range::MAX_CIVIL.date().days() - 2) * 86_400;
    let horizon = match keys.last() {
        Some(k) if ended => k.saturating_add(CYCLE_DAYS * 86_400).min(range_cap),
        Some(k) => k + 1,
        None => i64::MIN,
    };
    // The oracle does not model BYSECOND=60 (Occur reads it as 59,
    // ADR-0025; tests/independent_oracle/oracle.rs lists it as not
    // covered): those sets use forward iteration alone.
    let leap = text.lines().any(|l| {
        l.starts_with("RRULE")
            && l.split(';').any(|p| {
                p.strip_prefix("BYSECOND=")
                    .is_some_and(|v| v.split(',').any(|x| x == "60"))
            })
    });
    // Members Occur yields in the two days the horizon leaves out are not
    // compared with the oracle (found by `closed_forms_corpus_long`, where
    // sets reach 9999-12-29 to 9999-12-31); iteration alone checks them.
    let in_cap: Vec<i64> = if horizon == range_cap {
        keys.iter().copied().filter(|&k| k < range_cap).collect()
    } else {
        keys.clone()
    };
    match (!leap).then(|| oracle_keys(text, horizon, n)).flatten() {
        Some(o) => {
            c.oracle_brute += 1;
            if o != in_cap {
                bad.push(format!("{id}: oracle and iteration differ\n{text}"));
                return;
            }
        }
        None => c.iter_brute += 1,
    }
    let len = keys.len();
    let mut ks: Vec<u64> = [0usize, 1, 2, 3, 4, 5, 7, 10, 16, 25, 50, 99, 100, 150, 199]
        .into_iter()
        .chain([n / 2, n - 1])
        .filter(|&k| k < len)
        .map(|k| k as u64)
        .collect();
    ks.push(len.saturating_sub(1) as u64);
    if ended {
        ks.extend([len as u64, len as u64 + 1, len as u64 + 10, u64::MAX]);
    }
    for k in ks {
        let want = usize::try_from(k).ok().and_then(|k| walked.get(k));
        match set.nth(k) {
            Ok(g) if g.as_ref() == want => {}
            other => bad.push(format!(
                "{id}: nth({k}) = {other:?}, brute force {want:?}\n{text}"
            )),
        }
        if want.is_none() {
            // Past the end: the iterator's reason, or the COUNT bound.
            match set.nth_or_end(k) {
                Ok(Nth::End(why)) if Some(why) == it.end_reason() => {}
                Ok(Nth::Beyond { .. }) => {}
                other => bad.push(format!(
                    "{id}: nth_or_end({k}) = {other:?}, iteration ended {:?}\n{text}",
                    it.end_reason()
                )),
            }
        }
        c.nth_checks += 1;
    }
    // Tier 1 answers without walking: on a set without a zone (where the
    // closed forms take no step at all) the last brute-force member is found
    // under a budget of [`NO_WALK`] steps, which a walk to it exceeds. A
    // closed form that fell back to iteration fails here.
    if len >= 2 * NO_WALK as usize && !text.contains("TZID") && !form.starts_with("CYCLE") {
        let small = Options::default().with_step_budget(NO_WALK);
        let tight = RecurrenceSet::parse_with(text, &small).unwrap();
        let k = len - 1;
        match tight.nth(k as u64) {
            Ok(Some(o)) if o == walked[k] => {}
            other => bad.push(format!(
                "{id}: nth({k}) under {NO_WALK} steps = {other:?}, brute force {:?}\n{text}",
                walked[k]
            )),
        }
        c.no_walk_checks += 1;
    }
    // Windows over the brute-force list.
    if len >= 2 {
        let idx = [
            (0, 1),
            (0, len / 2),
            (1, len - 1),
            (len / 3, 2 * len / 3),
            (len - 2, len - 1),
            (len / 2, len / 2),
        ];
        for (i, j) in idx {
            for (dlo, dhi) in [(0i64, 0i64), (-1, 1), (1, -1)] {
                let lo = keys[i] + dlo;
                let hi = keys[j] + dhi;
                // A window reaching past the list may hold more.
                if hi > keys[len - 1] && !ended {
                    continue;
                }
                let want: Vec<i64> = keys
                    .iter()
                    .copied()
                    .filter(|&k| k >= lo && k < hi)
                    .collect();
                // A window wider than the default step budget walks (the
                // typed error of ADR-0063, not a wrong answer): it is
                // checked again under a larger budget, and counted.
                let got = match set.between_keys(lo, hi) {
                    Err(occur::Error::StepBudgetExceeded { .. }) => {
                        c.budget_retries += 1;
                        let big = Options::default().with_step_budget(BIG_BUDGET);
                        RecurrenceSet::parse_with(text, &big)
                            .unwrap()
                            .between_keys(lo, hi)
                    }
                    other => other,
                };
                match got {
                    Ok(v) if v.iter().map(|o| o.key()).collect::<Vec<_>>() == want => {}
                    other => bad.push(format!(
                        "{id}: between_keys({lo}, {hi}) = {:?} items, brute force {}\n{text}",
                        other.map(|v| v.len()),
                        want.len()
                    )),
                }
                c.between_checks += 1;
            }
        }
    }
}

/// Tier 2: `nth` at the members just before and after each 400-year cycle
/// boundary (the first member whose key is at least DTSTART's plus a whole
/// number of cycles, minus a day of slack either way), against forward
/// iteration, when brute force reaches the second boundary within `cap`
/// members. A set whose cycle holds more members is counted as skipped.
fn check_cycle(
    id: &str,
    text: &str,
    set: &RecurrenceSet,
    cap: usize,
    c: &mut Cover,
    bad: &mut Vec<String>,
) {
    let walked: Vec<Occurrence> = set.iter().unwrap().take(cap).collect();
    let Some(first) = walked.first() else {
        return;
    };
    let k0 = first.key();
    let mut ks = Vec::new();
    for q in 1..=2i64 {
        let edge = k0 + q * CYCLE_DAYS * 86_400;
        let Some(i) = walked.iter().position(|o| o.key() >= edge) else {
            return;
        };
        if i + 2 >= walked.len() {
            return;
        }
        ks.extend([i.saturating_sub(2), i - 1, i, i + 1, i + 2]);
    }
    ks.push(walked.len() - 1);
    for k in ks {
        let want = walked.get(k);
        match set.nth(k as u64) {
            Ok(g) if g.as_ref() == want => {}
            other => bad.push(format!(
                "{id}: cycle nth({k}) = {other:?}, iteration {want:?}\n{text}"
            )),
        }
        c.cycle_checks += 1;
    }
}

fn corpus_sets() -> Vec<(String, String, usize)> {
    let mut v: Vec<(String, String, usize)> =
        shipmonk().into_iter().map(|(i, t)| (i, t, 0)).collect();
    let mut rfc = fixtures(include_str!("fixtures/rfc5545_examples.txt"), "RFC 5545");
    rfc.extend(fixtures(
        include_str!("fixtures/rfc7529_examples.txt"),
        "RFC 7529",
    ));
    v.extend(rfc.into_iter().map(|(i, t)| (i, t, 1)));
    v.extend(
        SEEDED
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("seeded {i}"), t.to_string(), 2)),
    );
    v
}

fn run(n: usize, cycle_cap: usize) {
    let mut r = Run::new(n, cycle_cap);
    for (id, text, origin) in corpus_sets() {
        r.check(&id, &text, origin);
    }
    r.report_and_assert(FORMS);
}

#[test]
fn closed_forms_match_brute_force_on_the_corpus() {
    run(N, CYCLE_CAP);
}

/// The same checks with ten times the brute-force bounds. Run once per
/// release with `--ignored` (it takes minutes).
#[test]
#[ignore = "long brute force; run with --ignored"]
fn closed_forms_corpus_long() {
    run(10 * N, 100 * CYCLE_CAP);
}

/// The rank adjustment with THISINSTANCE overrides (one moved, one
/// cancelled) and an EXDATE: `nth` against forward iteration and the
/// independent oracle with the same overrides.
#[test]
fn rank_adjustment_with_overrides_matches_brute_force() {
    let base = "DTSTART;TZID=America/New_York:20240101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,TH\nEXDATE;TZID=America/New_York:20240108T090000";
    let at = |v: &str| parse_dtstart(&format!("DTSTART;TZID=America/New_York:{v}")).unwrap();
    let set = RecurrenceSet::parse(base)
        .unwrap()
        .with_override(Override::cancelled(at("20240111T090000")))
        .unwrap()
        .with_override(Override::new(
            at("20240115T090000"),
            at("20240301T120000"),
            Range::ThisInstance,
        ))
        .unwrap();
    assert_eq!(set.access_form(), Some("RANK"));
    let walked: Vec<Occurrence> = set.iter().unwrap().take(200).collect();
    let mut os = oracle::parse_set(base);
    let ny = Some("America/New_York");
    os.overrides.push(oracle::Override {
        rid: oracle::parse_value("20240111T090000", ny, false),
        start: None,
        this_and_future: false,
    });
    os.overrides.push(oracle::Override {
        rid: oracle::parse_value("20240115T090000", ny, false),
        start: Some(oracle::parse_value("20240301T120000", ny, false)),
        this_and_future: false,
    });
    let horizon = walked.last().unwrap().key() + 1;
    let (o, _) = oracle::expand_instances(&os, horizon);
    let okeys: Vec<i64> = o.iter().map(|i| i.start.key).collect();
    let keys: Vec<i64> = walked.iter().map(|o| o.key()).collect();
    assert_eq!(okeys, keys);
    for (k, w) in walked.iter().enumerate() {
        assert_eq!(set.nth(k as u64).unwrap().as_ref(), Some(w), "nth({k})");
    }
}

/// THISANDFUTURE seek (end state, build step 3c): `between_keys` and
/// `between_instances` of sets with THISANDFUTURE overrides (shifts of up
/// to 40 days either way, zoned across DST, with COUNT, with a moved and a
/// cancelled THISINSTANCE override) equal brute force, the oracle's
/// members (with the same overrides) cut to each window, for a spread of
/// windows. The corpus has no overrides, so these sets are seeded.
#[test]
fn thisandfuture_between_matches_brute_force() {
    struct Case {
        text: &'static str,
        zone: Option<&'static str>,
        // (RECURRENCE-ID, new start or cancelled, THISANDFUTURE)
        ov: &'static [(&'static str, Option<&'static str>, bool)],
    }
    let cases = [
        Case {
            text: "DTSTART:20240101T090000\nRRULE:FREQ=DAILY;INTERVAL=2",
            zone: None,
            ov: &[("20240301T090000", Some("20240410T100000"), true)],
        },
        Case {
            text: "DTSTART:20240101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,TH",
            zone: None,
            ov: &[
                ("20240205T090000", Some("20231227T090000"), true),
                ("20240314T090000", Some("20240320T180000"), false),
                ("20240411T090000", None, false),
            ],
        },
        Case {
            text: "DTSTART;TZID=America/New_York:20240101T013000\nRRULE:FREQ=DAILY;COUNT=400",
            zone: Some("America/New_York"),
            ov: &[
                ("20240301T013000", Some("20240302T023000"), true),
                ("20241001T013000", Some("20240915T013000"), true),
            ],
        },
        Case {
            text: "DTSTART;TZID=Europe/London:20240105T120000\nRRULE:FREQ=MONTHLY;BYDAY=1FR,-1FR",
            zone: Some("Europe/London"),
            ov: &[("20240503T120000", Some("20240610T080000"), true)],
        },
    ];
    let mut checks = 0;
    for c in &cases {
        let mut set = RecurrenceSet::parse(c.text).unwrap();
        let mut os = oracle::parse_set(c.text);
        let stamp = |v: &str| {
            let line = match c.zone {
                Some(z) => format!("DTSTART;TZID={z}:{v}"),
                None => format!("DTSTART:{v}"),
            };
            parse_dtstart(&line).unwrap()
        };
        for &(rid, start, taf) in c.ov {
            let range = if taf {
                Range::ThisAndFuture
            } else {
                Range::ThisInstance
            };
            let o = match start {
                Some(st) => Override::new(stamp(rid), stamp(st), range),
                None => Override::cancelled(stamp(rid)),
            };
            set = set.with_override(o).unwrap();
            os.overrides.push(oracle::Override {
                rid: oracle::parse_value(rid, c.zone, false),
                start: start.map(|st| oracle::parse_value(st, c.zone, false)),
                this_and_future: taf,
            });
        }
        let walked: Vec<i64> = set
            .instances()
            .unwrap()
            .take(N)
            .map(|i| i.start().key())
            .collect();
        let horizon = *walked.last().unwrap() + 1;
        let (o, _) = oracle::expand_instances(&os, horizon);
        let okeys: Vec<i64> = o.iter().map(|i| i.start.key).collect();
        assert_eq!(okeys, walked, "{}", c.text);
        let len = walked.len();
        for (i, j) in [
            (0, 5),
            (10, 40),
            (len / 3, len / 2),
            (len - 30, len - 1),
            (50, 50),
        ] {
            for (dlo, dhi) in [(0i64, 0i64), (-1, 1), (1, -1), (-86_400 * 45, 0)] {
                let lo = walked[i] + dlo;
                let hi = walked[j] + dhi;
                let want: Vec<i64> = walked
                    .iter()
                    .copied()
                    .filter(|&k| k >= lo && k < hi)
                    .collect();
                let got: Vec<i64> = set
                    .between_keys(lo, hi)
                    .unwrap()
                    .iter()
                    .map(|o| o.key())
                    .collect();
                assert_eq!(got, want, "{} [{lo}, {hi})", c.text);
                checks += 1;
            }
        }
    }
    eprintln!(
        "COVER SEEK | 0 | 0 | {} | 0 | {checks} | 0 | 0 | {} | 0 | 0",
        cases.len(),
        cases.len()
    );
}

/// `nth` far past the end of a Tier 1 period form with UNTIL is the end,
/// not an overflow in the month arithmetic (a panic in debug builds, a
/// wrapped month in release). Found by `closed_forms_corpus_long` (end
/// state, build step 3c).
#[test]
fn period_form_far_past_until_is_the_end() {
    let sets = [
        "DTSTART:20240101T090000\nRRULE:FREQ=MONTHLY;BYDAY=1MO,-1FR;UNTIL=20240601T000000",
        "DTSTART:20240105T090000\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYSETPOS=1,-1;UNTIL=20250101T000000",
        "DTSTART:20240101T090000\nRRULE:FREQ=YEARLY;BYMONTH=1,7;BYMONTHDAY=1;UNTIL=20300101T000000",
    ];
    for text in sets {
        let set = RecurrenceSet::parse(text).unwrap();
        assert!(
            set.access_form().is_some_and(|f| f.starts_with("T1-")),
            "{text}: {:?}",
            set.access_form()
        );
        let len = set.iter().unwrap().count() as u64;
        for k in [
            len,
            len + 1,
            1 << 40,
            1 << 62,
            u64::MAX / 3,
            u64::MAX / 2,
            u64::MAX,
        ] {
            assert_eq!(set.nth(k).unwrap(), None, "{text}: nth({k})");
            assert!(
                matches!(set.nth_or_end(k).unwrap(), Nth::End(EndReason::Until)),
                "{text}: nth_or_end({k}) = {:?}",
                set.nth_or_end(k)
            );
        }
    }
}

/// The rank adjustment answers at the EXDATE boundaries itself (owner
/// decision of 2026-12-03): a member right after a removed rule instance is
/// found by the binary search over the closed form, not by the fallback
/// that sends a removed answer to the walk. Each set is queried under a
/// step budget of [`NO_WALK`], far below the index, so a walk fails with
/// `StepBudgetExceeded`; every answer must equal forward iteration. Making
/// the removed-count comparison in `nth_adjusted` exclusive (`r < k`
/// instead of `r <= k`) lands on the removed instance at these indexes, and
/// this test then fails.
#[test]
fn rank_answers_at_exdate_boundaries_without_walking() {
    let day = 86_400;
    let cases: [(&str, &str, &[i64], &[i64]); 4] = [
        // DAILY (U1): instance m is DTSTART + m days.
        ("DTSTART:20260105T090000Z", "FREQ=DAILY", &[5_000], &[]),
        // Adjacent EXDATEs, and one at the first instance after DTSTART.
        (
            "DTSTART:20260105T090000Z",
            "FREQ=DAILY",
            &[2, 3_000, 3_001, 3_002],
            &[],
        ),
        // With an RDATE between the removed ones (half a day later).
        (
            "DTSTART:20260105T090000",
            "FREQ=DAILY;INTERVAL=3",
            &[2_000, 2_002],
            &[2_001],
        ),
        // WEEKLY (U2) with two days a week: rule index m is not m days on.
        (
            "DTSTART:20260105T090000Z",
            "FREQ=WEEKLY;BYDAY=MO,TH",
            &[4_000, 4_001],
            &[],
        ),
    ];
    let mut checked = 0;
    for (dtstart, rule, ex_idx, rdate_idx) in cases {
        let base = format!("{dtstart}\nRRULE:{rule}");
        let plain = RecurrenceSet::parse(&base).unwrap();
        let key = |m: i64| plain.nth(m as u64).unwrap().unwrap();
        let zone = if dtstart.ends_with('Z') { "Z" } else { "" };
        let stamp = |o: &Occurrence| {
            let s = o.local().to_string().replace(['-', ':'], "");
            format!("{}{zone}", &s[..15])
        };
        let mut text = base.clone();
        for &m in ex_idx {
            text += &format!("\nEXDATE:{}", stamp(&key(m)));
        }
        for &m in rdate_idx {
            let o = key(m);
            let half = DateTime::from_civil_seconds(o.local().civil_seconds() + day / 2);
            let s = half.to_string().replace(['-', ':'], "");
            text += &format!("\nRDATE:{}{zone}", &s[..15]);
        }
        let full = RecurrenceSet::parse(&text).unwrap();
        let top = *ex_idx.iter().chain(rdate_idx).max().unwrap() as usize + 8;
        let members: Vec<Occurrence> = full.iter().unwrap().take(top).collect();
        let small = RecurrenceSet::parse_with(&text, &Options::default().with_step_budget(NO_WALK))
            .unwrap();
        assert_eq!(small.access_form(), Some("RANK"), "{text}");
        for &m in ex_idx {
            let removed = key(m);
            // Members before the removed instance.
            let at = members.iter().filter(|o| o.key() < removed.key()).count();
            let lo = at.saturating_sub(2);
            for (n, want) in members.iter().enumerate().take(at + 3).skip(lo) {
                let got = small.nth(n as u64);
                assert!(
                    matches!(&got, Ok(Some(o)) if o == want),
                    "{text}\nnth({n}) = {got:?}, iteration gives {want}"
                );
                checked += 1;
            }
            assert!(!members.iter().any(|o| o.key() == removed.key()));
        }
    }
    assert_eq!(checked, 5 * 9);
}
