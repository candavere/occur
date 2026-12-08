// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! IndependentOracle == Cursor == access API (end state, ADR-0011 amended).
//!
//! `oracle.rs` expands recurrence sets from the RFC 5545 text with no code
//! shared with the library (it uses jiff only for zone lookups and the
//! local-to-instant step). This test runs it against the library's cursor
//! (`iter`, `instances`) and its access calls (`nth`, `between`,
//! `between_keys`, `contains`, `iter_rev`, `between_instances`,
//! `nth_instance`, `instances_rev`) on:
//!
//! * every RFC 5545 §3.8.5.3 example (tests/fixtures/rfc5545_examples.txt),
//!   where the oracle is also checked against the RFC's own listed
//!   instances;
//! * the Gregorian RFC 7529 §4.3 examples without RSCALE;
//! * a fixed-seed random generator (gen.rs): zoned DTSTARTs around DST
//!   transitions in twelve zones, UTC, floating and DATE values, every FREQ,
//!   BYxxx parts, BYSETPOS, COUNT / UNTIL, RDATE, EXDATE and RECURRENCE-ID
//!   overrides (THISINSTANCE, THISANDFUTURE, cancelled).
//!
//! Excluded, with the reason: `RSCALE` and `SKIP` live in
//! `crates/occur-icu/tests/oracle_differential.rs` (the root test cannot
//! depend on `occur-icu`, which depends on `occur`), covering all 9
//! arithmetic RSCALE calendars (`GREGORIAN`, `BUDDHIST`, `ROC`, `ETHIOPIC`,
//! `ETHIOAA`, `COPTIC`, `ISLAMIC-CIVIL`, `ISLAMIC-TBLA`, `HEBREW`), all 3
//! `SKIP` modes, and the full `conformance/v1` differential run. This file
//! also covers `VTIMEZONE`, `GapPolicy::Skip`, multiple `RRULE`s with
//! `EXRULE` / `RDATE` / `EXDATE` interplay, and all 7 `Compat` presets. A
//! call that answers `StepBudgetExceeded` (ADR-0063) is counted and not
//! compared; the test reports the count and fails if it is more than 1% of
//! the calls.
//!
//! Every disagreement is reported with the input; the test fails on any.

mod gen_cases;
#[allow(dead_code)]
mod oracle;

use occur::options::{Compat, ExrulePolicy, MultipleRrules, Options};
use occur::sets::parse_dtstart;
use occur::sets::{Override, Range, RecurrenceSet};
use occur::tz::GapPolicy;
use occur::{Error, Occurrence};
use oracle::{Civil, Inst, Kind, Member, Policy};

/// Random cases. The default run is the CI run; set
/// `OCCUR_ORACLE_CASES` for a longer one.
const CASES: u64 = 3000;
const SEED: u64 = 0x0CC0_5545_2026_1203;

fn canon(o: &Occurrence) -> String {
    format!("{}|{}|{:?}", o.key(), o.local(), o.offset_seconds())
}

fn canon_all(v: &[Occurrence]) -> Vec<String> {
    v.iter().map(canon).collect()
}

fn mcanon(v: &[Member]) -> Vec<String> {
    v.iter().map(Member::canon).collect()
}

fn icanon(v: &[Inst]) -> Vec<String> {
    v.iter()
        .map(|i| format!("{} rid {}", i.start.canon(), i.rid.canon()))
        .collect()
}

/// A DTSTART-style line for a member, in the set's value type (for the
/// `Stamp` arguments of `between`, `contains` and overrides).
fn stamp_text(kind: &Kind, tzid: Option<&str>, c: Civil) -> String {
    match kind {
        Kind::Date => format!("DTSTART;VALUE=DATE:{}", gen_cases::fmt_date(c)),
        Kind::Floating => format!("DTSTART:{}", gen_cases::fmt_dt(c)),
        Kind::Utc => format!("DTSTART:{}Z", gen_cases::fmt_dt(c)),
        Kind::Zoned(_) | Kind::Vtz(_) => {
            format!("DTSTART;TZID={}:{}", tzid.unwrap(), gen_cases::fmt_dt(c))
        }
    }
}

#[derive(Default, Debug)]
struct Stats {
    cases: u64,
    with_overrides: u64,
    complete: u64,
    calls: u64,
    budget: u64,
    members: u64,
    rejected_by_occur: u64,
}

fn stamp_in_set(set_text: &str, kind: &Kind, line: &str) -> occur::sets::Stamp {
    if matches!(kind, Kind::Vtz(_))
        && let (Some(a), Some(b)) = (
            set_text.find("BEGIN:VTIMEZONE"),
            set_text.find("END:VTIMEZONE"),
        )
    {
        let vtz = &set_text[a..b + "END:VTIMEZONE".len()];
        let tmp = format!("{vtz}\n{line}");
        return RecurrenceSet::parse(&tmp)
            .expect("vtz stamp")
            .dtstart()
            .clone();
    }
    parse_dtstart(line).expect("stamp")
}

/// Parse a `Stamp` in `text`'s timezone context (handles custom VTIMEZONEs).
fn parse_stamp(set_text: &str, kind: &Kind, tzid: Option<&str>, c: Civil) -> occur::sets::Stamp {
    stamp_in_set(set_text, kind, &stamp_text(kind, tzid, c))
}

/// Run every comparison for one set with default strict options.
fn compare(
    text: &str,
    tzid: Option<&str>,
    overrides: &[(String, Option<String>, bool)],
    horizon_span: i64,
    st: &mut Stats,
) -> Vec<String> {
    compare_with(
        text,
        tzid,
        overrides,
        horizon_span,
        &Options::default(),
        &Policy::strict(),
        st,
    )
}

/// Run every comparison for one set under an explicit [`Options`] and oracle [`Policy`].
fn compare_with(
    text: &str,
    tzid: Option<&str>,
    overrides: &[(String, Option<String>, bool)],
    horizon_span: i64,
    options: &Options,
    policy: &Policy,
    st: &mut Stats,
) -> Vec<String> {
    let mut bad = Vec::new();
    let mut os = match oracle::parse_set_with(text, policy) {
        Ok(s) => s,
        Err(e) => return vec![format!("oracle rejected the set: {e}\n{text}")],
    };
    let mut overrides_parsed = overrides.to_vec();
    for (rid, start, taf) in &mut overrides_parsed {
        os.overrides.push(oracle::Override {
            rid: oracle::parse_set_with(
                &if matches!(os.dtstart.kind, Kind::Vtz(_)) {
                    let a = text.find("BEGIN:VTIMEZONE").unwrap();
                    let b = text.find("END:VTIMEZONE").unwrap() + "END:VTIMEZONE".len();
                    format!("{}\n{rid}", &text[a..b])
                } else {
                    rid.clone()
                },
                policy,
            )
            .unwrap()
            .dtstart,
            start: start.as_deref().map(|st| {
                oracle::parse_set_with(
                    &if matches!(os.dtstart.kind, Kind::Vtz(_)) {
                        let a = text.find("BEGIN:VTIMEZONE").unwrap();
                        let b = text.find("END:VTIMEZONE").unwrap() + "END:VTIMEZONE".len();
                        format!("{}\n{st}", &text[a..b])
                    } else {
                        st.to_string()
                    },
                    policy,
                )
                .unwrap()
                .dtstart
            }),
            this_and_future: *taf,
        });
    }
    let kind = os.dtstart.kind.clone();
    let dt0 = oracle::resolve(os.dtstart.civil, &kind);
    let horizon = dt0.key + horizon_span;
    let mut set = match RecurrenceSet::parse_with(text, options) {
        Ok(s) => s,
        Err(e) => {
            st.rejected_by_occur += 1;
            return vec![format!("occur rejected the set: {e}\n{text}")];
        }
    };
    for (rid, start, taf) in overrides {
        let rid_s = parse_stamp_str(text, &kind, rid);
        let o = match start {
            None => Override::cancelled(rid_s),
            Some(s) => Override::new(
                rid_s,
                parse_stamp_str(text, &kind, s),
                if *taf {
                    Range::ThisAndFuture
                } else {
                    Range::ThisInstance
                },
            ),
        };
        set = match set.with_override(o) {
            Ok(s) => s,
            Err(e) => return vec![format!("occur rejected override {rid}: {e}\n{text}")],
        };
    }
    st.cases += 1;
    let (insts, finished) = oracle::expand_instances_with(&os, horizon, policy);
    let starts: Vec<Member> = insts.iter().map(|i| i.start.clone()).collect();
    let want = mcanon(&starts);
    st.members += want.len() as u64;
    let n = want.len();
    // The whole set is known when the RRULE ended (COUNT, UNTIL) inside the
    // horizon; RDATE values and override moves stay well inside it.
    let complete = finished;
    if complete {
        st.complete += 1;
    }
    let ctx = |what: &str, a: &dyn std::fmt::Debug, b: &dyn std::fmt::Debug| {
        let ov = if overrides.is_empty() {
            String::new()
        } else {
            format!("\noverrides: {overrides:?}")
        };
        format!("{what}\n  occur:  {a:?}\n  oracle: {b:?}\n{text}{ov}")
    };
    let mut call = |r: Result<(), Error>, what: &str, bad: &mut Vec<String>| {
        st.calls += 1;
        match r {
            Ok(()) => {}
            Err(Error::StepBudgetExceeded { .. }) => st.budget += 1,
            Err(e) => bad.push(format!("{what} failed: {e}\n{text}")),
        }
    };

    // 1. Forward iteration (the cursor).
    call(
        set.iter().map(|it| {
            let got: Vec<Occurrence> = if complete {
                it.take(n + 1).collect()
            } else {
                it.take(n).collect()
            };
            let got = canon_all(&got);
            if got != want {
                bad.push(ctx("iter", &got, &want));
            }
        }),
        "iter",
        &mut bad,
    );
    // 2. Instances with their RECURRENCE-IDs.
    call(
        set.instances().map(|it| {
            let got: Vec<String> = it
                .take(if complete { n + 1 } else { n })
                .map(|i| format!("{} rid {}", canon(i.start()), canon(i.recurrence_id())))
                .collect();
            let w = icanon(&insts);
            if got != w {
                bad.push(ctx("instances", &got, &w));
            }
        }),
        "instances",
        &mut bad,
    );
    // 3. between_keys over everything below the horizon, and sub-windows.
    let lo_all = starts.first().map_or(dt0.key, |m| m.key.min(dt0.key)) - 1;
    call(
        set.between_keys(lo_all, horizon).map(|v| {
            let got = canon_all(&v);
            if got != want {
                bad.push(ctx(
                    &format!("between_keys({lo_all}, {horizon})"),
                    &got,
                    &want,
                ));
            }
        }),
        "between_keys",
        &mut bad,
    );
    let mut windows = vec![];
    if n >= 2 {
        windows.push((starts[0].key, starts[n - 1].key));
        windows.push((starts[n / 3].key + 1, starts[(2 * n) / 3].key + 1));
        windows.push((starts[n / 2].key - 1800, starts[n / 2].key + 1800));
    }
    for (lo, hi) in windows {
        let w: Vec<String> = starts
            .iter()
            .filter(|m| (lo..hi).contains(&m.key))
            .map(Member::canon)
            .collect();
        call(
            set.between_keys(lo, hi).map(|v| {
                let got = canon_all(&v);
                if got != w {
                    bad.push(ctx(&format!("between_keys({lo}, {hi})"), &got, &w));
                }
            }),
            "between_keys",
            &mut bad,
        );
    }
    // 4. between with Stamps, cut at members.
    if n >= 3 {
        let (a, b) = (&starts[1], &starts[n - 1]);
        let sa = parse_stamp(text, &kind, tzid, a.local);
        let sb = parse_stamp(text, &kind, tzid, b.local);
        // Half-open by key: every instance starting in [a, b), however many
        // share a start (two overrides can move instances onto one time).
        let inside = |i: &&Inst| (a.key..b.key).contains(&i.start.key);
        let w: Vec<String> = insts
            .iter()
            .filter(inside)
            .map(|i| i.start.canon())
            .collect();
        call(
            set.between(&sa, &sb).map(|v| {
                let got = canon_all(&v);
                if got != w {
                    bad.push(ctx("between(stamp, stamp)", &got, &w));
                }
            }),
            "between",
            &mut bad,
        );
        let wi: Vec<String> = icanon(&insts.iter().filter(inside).cloned().collect::<Vec<_>>());
        call(
            set.between_instances(&sa, &sb).map(|v| {
                let got: Vec<String> = v
                    .iter()
                    .map(|i| format!("{} rid {}", canon(i.start()), canon(i.recurrence_id())))
                    .collect();
                if got != wi {
                    bad.push(ctx("between_instances", &got, &wi));
                }
            }),
            "between_instances",
            &mut bad,
        );
    }
    // 5. nth and nth_instance.
    let mut idx: Vec<usize> = vec![0, n / 2, n.saturating_sub(1), (n * 7) / 10];
    if complete {
        idx.push(n);
        idx.push(n + 3);
    }
    idx.sort();
    idx.dedup();
    for i in idx {
        if i >= n && !complete {
            continue;
        }
        let w = starts.get(i).map(Member::canon);
        call(
            set.nth(i as u64).map(|o| {
                let got = o.as_ref().map(canon);
                if got != w {
                    bad.push(ctx(&format!("nth({i})"), &got, &w));
                }
            }),
            "nth",
            &mut bad,
        );
        let wi = insts
            .get(i)
            .map(|x| format!("{} rid {}", x.start.canon(), x.rid.canon()));
        call(
            set.nth_instance(i as u64).map(|o| {
                let got =
                    o.map(|x| format!("{} rid {}", canon(x.start()), canon(x.recurrence_id())));
                if got != wi {
                    bad.push(ctx(&format!("nth_instance({i})"), &got, &wi));
                }
            }),
            "nth_instance",
            &mut bad,
        );
    }
    // 6. contains: members, and one second after a member.
    if overrides.is_empty() && !matches!(kind, Kind::Date) {
        for m in starts.iter().take(2).chain(starts.last()) {
            for (c, want_in) in [
                (m.local, true),
                (
                    Civil(m.local.0 + 1),
                    starts.iter().any(|x| x.key == m.key + 1),
                ),
            ] {
                // A local time one second later can fall in a gap or a fold;
                // the oracle's answer is its resolved key's membership.
                let key = oracle::resolve(c, &kind).key;
                let want_in = want_in || starts.iter().any(|x| x.key == key);
                if key >= horizon {
                    continue;
                }
                let s = parse_stamp(text, &kind, tzid, c);
                call(
                    set.contains(&s).map(|got| {
                        if got != want_in {
                            bad.push(ctx(&format!("contains({})", c.fmt()), &got, &want_in));
                        }
                    }),
                    "contains",
                    &mut bad,
                );
            }
        }
    }
    // 7. Reverse iteration of a finite set.
    if complete
        && os
            .rules
            .iter()
            .all(|r| r.count.is_some() || r.until.is_some())
    {
        let mut wr = want.clone();
        wr.reverse();
        call(
            set.iter_rev().map(|it| {
                let got = canon_all(&it.collect::<Vec<_>>());
                if got != wr {
                    bad.push(ctx("iter_rev", &got, &wr));
                }
            }),
            "iter_rev",
            &mut bad,
        );
        let mut wi = icanon(&insts);
        wi.reverse();
        call(
            set.instances_rev().map(|it| {
                let got: Vec<String> = it
                    .map(|i| format!("{} rid {}", canon(i.start()), canon(i.recurrence_id())))
                    .collect();
                if got != wi {
                    bad.push(ctx("instances_rev", &got, &wi));
                }
            }),
            "instances_rev",
            &mut bad,
        );
    }
    bad
}

fn parse_stamp_str(set_text: &str, kind: &Kind, line: &str) -> occur::sets::Stamp {
    stamp_in_set(set_text, kind, line)
}

// ---- RFC examples -------------------------------------------------------------

struct Example {
    title: String,
    lines: Vec<String>,
    complete: bool,
    expected: Vec<String>,
}

fn load(text: &str) -> Vec<Example> {
    let mut out: Vec<Example> = Vec::new();
    let mut in_expect = false;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some(t) = line.strip_prefix("=== ") {
            out.push(Example {
                title: t.to_string(),
                lines: vec![],
                complete: false,
                expected: vec![],
            });
            in_expect = false;
        } else if let Some(m) = line.strip_prefix("--- ") {
            let e = out.last_mut().unwrap();
            e.complete = m == "complete";
            in_expect = true;
        } else if in_expect {
            let v = line.strip_prefix("- ").unwrap_or(line);
            out.last_mut().unwrap().expected.push(v.to_string());
        } else {
            out.last_mut().unwrap().lines.push(line.to_string());
        }
    }
    out
}

/// Run the examples of one fixture file through the oracle (against the
/// RFC's listed instances) and through `compare`. Returns (run, skipped).
fn run_examples(text: &str, st: &mut Stats, bad: &mut Vec<String>) -> (usize, Vec<String>) {
    let mut run = 0;
    let mut skipped = vec![];
    for ex in load(text) {
        let body = ex.lines.join("\n");
        if body.contains("RSCALE") || body.contains("SKIP=") {
            skipped.push(ex.title.clone());
            continue;
        }
        let os = oracle::parse_set(&body);
        let kind = os.dtstart.kind.clone();
        let dt0 = oracle::resolve(os.dtstart.civil, &kind).key;
        // Horizon: past the last listed instance (the lists are
        // DTSTART-anchored prefixes or complete sets).
        let last = ex.expected.len().saturating_sub(1);
        let mut span = 86_400;
        loop {
            let e = oracle::expand_instances(&os, dt0 + span);
            let shorts: Vec<String> = e.0.iter().map(|i| i.start.short(&kind)).collect();
            if shorts.len() > last || e.1 || span > 400 * 366 * 86_400 {
                let n = ex.expected.len();
                if ex.complete {
                    if !e.1 || shorts != ex.expected {
                        bad.push(format!(
                            "oracle vs RFC text, {}:\n  oracle: {shorts:?}\n  rfc: {:?}",
                            ex.title, ex.expected
                        ));
                    }
                } else if shorts.len() < n || shorts[..n] != ex.expected[..] {
                    bad.push(format!(
                        "oracle vs RFC text, {}:\n  oracle: {:?}\n  rfc: {:?}",
                        ex.title,
                        &shorts[..shorts.len().min(n)],
                        ex.expected
                    ));
                }
                bad.extend(compare(&body, tzid_of(&body), &[], span, st));
                run += 1;
                break;
            }
            span *= 2;
        }
    }
    (run, skipped)
}

fn tzid_of(text: &str) -> Option<&str> {
    let i = text.find("TZID=")? + 5;
    let rest = &text[i..];
    Some(&rest[..rest.find(':')?])
}

#[test]
fn rfc5545_examples_oracle_cursor_access() {
    let mut st = Stats::default();
    let mut bad = vec![];
    let (run, skipped) = run_examples(
        include_str!("../fixtures/rfc5545_examples.txt"),
        &mut st,
        &mut bad,
    );
    eprintln!(
        "RFC 5545 examples: {run} run, {} skipped {skipped:?}; {st:?}",
        skipped.len()
    );
    assert_eq!(run, 42, "every RFC 5545 example runs");
    assert!(
        bad.is_empty(),
        "{} disagreements:\n{}",
        bad.len(),
        bad.join("\n\n")
    );
}

#[test]
fn rfc7529_gregorian_examples_oracle_cursor_access() {
    let mut st = Stats::default();
    let mut bad = vec![];
    let (run, skipped) = run_examples(
        include_str!("../fixtures/rfc7529_examples.txt"),
        &mut st,
        &mut bad,
    );
    eprintln!("RFC 7529 examples: {run} run, skipped (RSCALE/SKIP): {skipped:?}");
    assert!(run >= 1, "the Gregorian example without RSCALE runs");
    assert!(
        bad.is_empty(),
        "{} disagreements:\n{}",
        bad.len(),
        bad.join("\n\n")
    );
}

/// Periods with more candidates than the cursor materializes at once (end
/// state, build step 3: lazy day x time products, intra-period key floors
/// and ceilings, seeks inside a period, arithmetic BYSETPOS), across DST
/// gaps (where a shifted candidate meets an existing one) and folds. The
/// randomized generator rarely builds products this large.
#[test]
fn large_candidate_products_oracle_cursor_access() {
    let all_minutes = (0..60).map(|m| m.to_string()).collect::<Vec<_>>().join(",");
    let all_hours = (0..24).map(|h| h.to_string()).collect::<Vec<_>>().join(",");
    let cases: Vec<(String, Option<&str>, i64)> = vec![
        (
            format!(
                "DTSTART;TZID=America/New_York:20250301T000000\nRRULE:FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2,3;BYMINUTE={all_minutes}"
            ),
            Some("America/New_York"),
            40 * 86_400,
        ),
        (
            format!(
                "DTSTART;TZID=America/New_York:20250301T000000\nRRULE:FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2,3;BYMINUTE={all_minutes};BYSETPOS=-300,-1,1,100,366"
            ),
            Some("America/New_York"),
            800 * 86_400,
        ),
        // DTSTART just after the gap: the 02:11..02:59 gap candidates come
        // before it in civil time but shift to instants after it, so the
        // cursors' skip of candidates before DTSTART must use the civil
        // floor of DTSTART's instant, not DTSTART's civil time.
        (
            format!(
                "DTSTART;TZID=America/New_York:20250309T031000\nRRULE:FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2;BYMINUTE={all_minutes};UNTIL=20250602T000000Z"
            ),
            Some("America/New_York"),
            100 * 86_400,
        ),
        // UNTIL puts the reverse cursor's top candidate at index 950 of the
        // March period, so its first chunk ends at index 439 (02:19 on the
        // gap day): the shifted 02:xx candidates meet their 03:xx twins
        // across the chunk boundary.
        (
            format!(
                "DTSTART;TZID=America/New_York:20250301T000000\nRRULE:FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2,3;BYMINUTE={all_minutes};UNTIL=20250317T055000Z"
            ),
            Some("America/New_York"),
            40 * 86_400,
        ),
        (
            format!(
                "DTSTART;TZID=Europe/London:20251001T000000\nRRULE:FREQ=MONTHLY;BYDAY=SA,SU;BYHOUR=0,1,2;BYMINUTE={all_minutes};BYSECOND=0,30;UNTIL=20251027T000000Z"
            ),
            Some("Europe/London"),
            40 * 86_400,
        ),
        (
            format!(
                "DTSTART;TZID=America/New_York:20250301T000000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=8,9,10;BYHOUR={all_hours};BYMINUTE={all_minutes};COUNT=5000"
            ),
            Some("America/New_York"),
            400 * 86_400,
        ),
        (
            format!(
                "DTSTART;TZID=Australia/Lord_Howe:20251001T000000\nRRULE:FREQ=WEEKLY;BYDAY=SA,SU;BYHOUR=1,2,3;BYMINUTE={all_minutes};BYSECOND=0,15,30,45"
            ),
            Some("Australia/Lord_Howe"),
            12 * 86_400,
        ),
        (
            format!(
                "DTSTART:20250101T000000\nRRULE:FREQ=YEARLY;BYMONTH=1,7;BYMONTHDAY=1,2,-1;BYHOUR={all_hours};BYMINUTE={all_minutes};BYSETPOS=-366,-1,1,300;COUNT=30"
            ),
            None,
            20 * 366 * 86_400,
        ),
        (
            format!(
                "DTSTART:20250101T000000Z\nRRULE:FREQ=DAILY;INTERVAL=3;BYHOUR=0,12;BYMINUTE={all_minutes};BYSECOND=0,10,20,30,40,50"
            ),
            None,
            7 * 86_400,
        ),
    ];
    let mut st = Stats::default();
    let mut bad = vec![];
    for (text, tzid, span) in &cases {
        for x in compare(text, *tzid, &[], *span, &mut st) {
            bad.push(format!("{x}\n{text}"));
        }
    }
    eprintln!("large products: {st:?}");
    assert_eq!(st.budget, 0, "no call hit the step budget");
    assert!(
        bad.is_empty(),
        "{} disagreements:\n{}",
        bad.len(),
        bad[..bad.len().min(6)].join("\n\n")
    );
}

/// The randomized differential. Fixed seed; every case is reproducible from
/// its index.
#[test]
fn randomized_oracle_cursor_access() {
    let cases: u64 = std::env::var("OCCUR_ORACLE_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CASES);
    // `OCCUR_ORACLE_ONLY=3,17` compares only those case indexes (the
    // generator still draws every case, so the indexes stay the same).
    let only: Option<Vec<u64>> = std::env::var("OCCUR_ORACLE_ONLY")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect());
    // `OCCUR_ORACLE_SEED` draws another fixed sequence (the default seed is
    // the CI run).
    let seed: u64 = std::env::var("OCCUR_ORACLE_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SEED);
    let mut rng = gen_cases::Rng(seed);
    let mut st = Stats::default();
    let mut bad = vec![];
    let mut per_freq = std::collections::BTreeMap::<&str, u64>::new();
    for i in 0..cases {
        let c = gen_cases::case(&mut rng);
        let mut lines = c.lines.clone();
        // EXDATE and overrides from the oracle's members, so they hit.
        let base = oracle::expand_base(&oracle::parse_set(&lines.join("\n")), {
            let os = oracle::parse_set(&lines.join("\n"));
            oracle::resolve(os.dtstart.civil, &os.dtstart.kind).key + c.span
        });
        let ms = base.members;
        let kind = oracle::parse_set(&lines[0]).dtstart.kind;
        if !ms.is_empty() && rng.pct(35) {
            let mut ex: Vec<Civil> = (0..rng.range(1, 3))
                .map(|_| ms[rng.range(0, ms.len() as i64 - 1) as usize].local)
                .collect();
            if rng.pct(30) {
                ex.push(Civil(ex[0].0 + 3600));
            }
            if c.kind == gen_cases::GenKind::Zoned && rng.pct(30) {
                // The same instants written in UTC (compared as instants,
                // ADR-0013).
                let utc: Vec<Civil> = ex
                    .iter()
                    .map(|&l| Civil(oracle::resolve(l, &kind).key))
                    .collect();
                lines.push(gen_cases::value_line(
                    "EXDATE",
                    gen_cases::GenKind::Utc,
                    None,
                    &utc,
                ));
            } else {
                lines.push(gen_cases::value_line("EXDATE", c.kind, c.tzid, &ex));
            }
        }
        let text = lines.join("\n");
        let mut overrides = vec![];
        let after_ex = oracle::expand_base(&oracle::parse_set(&text), {
            let os = oracle::parse_set(&text);
            oracle::resolve(os.dtstart.civil, &os.dtstart.kind).key + c.span
        })
        .members;
        if after_ex.len() >= 2 && rng.pct(18) {
            let mut used = std::collections::HashSet::new();
            for _ in 0..rng.range(1, 2) {
                let m = &after_ex[rng.range(0, after_ex.len() as i64 - 1) as usize];
                if !used.insert(m.key) {
                    continue;
                }
                let rid = stamp_text(&kind, c.tzid, m.local);
                let step = if c.kind == gen_cases::GenKind::Date {
                    86_400
                } else {
                    *rng.pick(&[1800i64, 3600, 86_400])
                };
                let delta = rng.range(-30, 30) * step;
                let start = match rng.range(0, 9) {
                    0 | 1 => None,
                    _ => Some(stamp_text(&kind, c.tzid, Civil(m.local.0 + delta))),
                };
                let taf = start.is_some() && rng.pct(35);
                overrides.push((rid, start, taf));
            }
        }
        if only.as_ref().is_some_and(|o| !o.contains(&i)) {
            continue;
        }
        *per_freq.entry(c.freq).or_default() += 1;
        if !overrides.is_empty() {
            st.with_overrides += 1;
        }
        let d = compare(&text, c.tzid, &overrides, c.span, &mut st);
        for x in d {
            bad.push(format!("case {i} ({} {}): {x}", c.freq, c.interval));
        }
    }
    eprintln!("randomized: {st:?}; per FREQ {per_freq:?}");
    assert!(
        bad.is_empty(),
        "{} disagreements:\n{}",
        bad.len(),
        bad[..bad.len().min(12)].join("\n\n")
    );
    if only.is_none() {
        assert_eq!(st.cases, cases, "every case compared");
    }
    assert!(
        st.budget * 100 <= st.calls,
        "{} of {} calls hit the step budget",
        st.budget,
        st.calls
    );
}

/// The oracle shares no code with the library: its files never name the
/// crate (so they can use nothing from it).
#[test]
fn oracle_shares_no_code_with_occur() {
    for (name, src) in [
        ("oracle.rs", include_str!("oracle.rs")),
        ("gen_cases.rs", include_str!("gen_cases.rs")),
    ] {
        for line in src.lines() {
            let code = line.split("//").next().unwrap_or("");
            assert!(!code.contains("occur"), "{name} names the library: {line}");
        }
    }
}

fn assert_clean(label: &str, bad: &[String], st: &Stats) {
    assert!(
        bad.is_empty(),
        "{label}: {} disagreements:\n{}",
        bad.len(),
        bad[..bad.len().min(10)].join("\n\n")
    );
    assert!(
        st.budget * 100 <= st.calls,
        "{label}: {} of {} calls hit step budget",
        st.budget,
        st.calls
    );
}

#[test]
fn vtimezone_oracle_cursor_access() {
    let ny_full = "BEGIN:VTIMEZONE
TZID:Custom/New_York
LAST-MODIFIED:20050809T050000Z
BEGIN:DAYLIGHT
DTSTART:19670430T020000
RRULE:FREQ=YEARLY;BYMONTH=4;BYDAY=-1SU;UNTIL=19730429T070000Z
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
TZNAME:EDT
END:DAYLIGHT
BEGIN:STANDARD
DTSTART:19671029T020000
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU;UNTIL=20061029T060000Z
TZOFFSETFROM:-0400
TZOFFSETTO:-0500
TZNAME:EST
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:19740106T020000
RDATE:19750223T020000
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
TZNAME:EDT
END:DAYLIGHT
BEGIN:DAYLIGHT
DTSTART:19760425T020000
RRULE:FREQ=YEARLY;BYMONTH=4;BYDAY=-1SU;UNTIL=19860427T070000Z
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
TZNAME:EDT
END:DAYLIGHT
BEGIN:DAYLIGHT
DTSTART:19870405T020000
RRULE:FREQ=YEARLY;BYMONTH=4;BYDAY=1SU;UNTIL=20060402T070000Z
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
TZNAME:EDT
END:DAYLIGHT
BEGIN:DAYLIGHT
DTSTART:20070311T020000
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
TZNAME:EDT
END:DAYLIGHT
BEGIN:STANDARD
DTSTART:20071104T020000
RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU
TZOFFSETFROM:-0400
TZOFFSETTO:-0500
TZNAME:EST
END:STANDARD
END:VTIMEZONE";

    let fictitious = "BEGIN:VTIMEZONE
TZID:Custom/Fictitious
BEGIN:STANDARD
DTSTART:19671029T020000
RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=10
TZOFFSETFROM:-0400
TZOFFSETTO:-0500
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:19870405T020000
RRULE:FREQ=YEARLY;BYDAY=1SU;BYMONTH=4;UNTIL=19980404T070000Z
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
END:DAYLIGHT
END:VTIMEZONE";

    let obs_rdate_exdate = "BEGIN:VTIMEZONE
TZID:Custom/ObsEx
BEGIN:STANDARD
DTSTART:20201101T020000
RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU
TZOFFSETFROM:-0400
TZOFFSETTO:-0500
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:20200308T020000
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU
EXDATE:20220313T020000
RDATE:20220403T020000
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
END:DAYLIGHT
END:VTIMEZONE";

    let ny_slash = ny_full.replace("TZID:Custom/New_York", "TZID:/Custom/New_York");
    let cases = [
        (
            format!(
                "{ny_full}\nDTSTART;TZID=Custom/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=6"
            ),
            "Custom/New_York",
            30 * 86_400,
        ),
        (
            format!(
                "{ny_full}\nDTSTART;TZID=Custom/New_York:20251102T000000\nRRULE:FREQ=HOURLY;COUNT=8"
            ),
            "Custom/New_York",
            2 * 86_400,
        ),
        (
            format!(
                "{ny_full}\nDTSTART;TZID=Custom/New_York:19730401T023000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=29;UNTIL=19760501T000000Z"
            ),
            "Custom/New_York",
            4 * 366 * 86_400,
        ),
        (
            format!(
                "{ny_slash}\nDTSTART;TZID=/Custom/New_York:20250308T013000\nRRULE:FREQ=DAILY;COUNT=4"
            ),
            "/Custom/New_York",
            10 * 86_400,
        ),
        (
            format!(
                "{fictitious}\nDTSTART;TZID=Custom/Fictitious:19970401T023000\nRRULE:FREQ=MONTHLY;COUNT=24"
            ),
            "Custom/Fictitious",
            800 * 86_400,
        ),
        (
            format!(
                "{obs_rdate_exdate}\nDTSTART;TZID=Custom/ObsEx:20220301T023000\nRRULE:FREQ=WEEKLY;COUNT=10"
            ),
            "Custom/ObsEx",
            100 * 86_400,
        ),
    ];
    let mut st = Stats::default();
    let mut bad = vec![];
    for (text, tzid, span) in &cases {
        bad.extend(compare(text, Some(tzid), &[], *span, &mut st));
    }
    assert_clean("vtimezone", &bad, &st);
}

#[test]
fn gap_policy_skip_oracle_cursor_access() {
    let opts = Options::default().with_gap(GapPolicy::Skip);
    let mut policy = Policy::strict();
    policy.gap_skip = true;
    let mut st = Stats::default();
    let mut bad = vec![];

    let targeted = [
        (
            "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=6",
            "America/New_York",
            20 * 86_400,
        ),
        (
            "DTSTART;TZID=America/New_York:20250309T023000\nRRULE:FREQ=DAILY;COUNT=4",
            "America/New_York",
            10 * 86_400,
        ),
        (
            "DTSTART;TZID=America/New_York:20250309T003000\nRRULE:FREQ=HOURLY;COUNT=8",
            "America/New_York",
            2 * 86_400,
        ),
        (
            "DTSTART;TZID=America/New_York:20250301T000000\nRRULE:FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2,3;COUNT=12",
            "America/New_York",
            40 * 86_400,
        ),
        (
            "DTSTART;TZID=Australia/Lord_Howe:20251004T021500\nRRULE:FREQ=DAILY;COUNT=5",
            "Australia/Lord_Howe",
            10 * 86_400,
        ),
        (
            "DTSTART;TZID=Pacific/Apia:20111227T190000\nRRULE:FREQ=DAILY;COUNT=10",
            "Pacific/Apia",
            20 * 86_400,
        ),
        (
            "DTSTART;TZID=Europe/London:20250329T013000\nRRULE:FREQ=DAILY;UNTIL=20250403T120000Z",
            "Europe/London",
            10 * 86_400,
        ),
    ];
    for (text, tzid, span) in targeted {
        bad.extend(compare_with(
            text,
            Some(tzid),
            &[],
            span,
            &opts,
            &policy,
            &mut st,
        ));
    }

    let mut rng = gen_cases::Rng(0x0CC0_6A95_5C19);
    let zones = [
        "America/New_York",
        "Europe/London",
        "Australia/Lord_Howe",
        "Pacific/Apia",
    ];
    let starts = [
        ("America/New_York", "20250308T021500"),
        ("Europe/London", "20250329T011500"),
        ("Australia/Lord_Howe", "20251004T021500"),
        ("Pacific/Apia", "20111228T100000"),
    ];
    for idx in 0..200 {
        let zidx = idx % zones.len();
        let (tz, dt) = starts[zidx];
        let freq = match idx % 4 {
            0 => "DAILY",
            1 => "HOURLY",
            2 => "MINUTELY;INTERVAL=15",
            _ => "WEEKLY;BYDAY=SA,SU,MO",
        };
        let tail = if idx % 3 == 0 {
            ";COUNT=12"
        } else if idx % 3 == 1 {
            ";UNTIL=20251201T000000Z"
        } else {
            ""
        };
        let hh = rng.range(1, 3);
        let text = format!("DTSTART;TZID={tz}:{dt}\nRRULE:FREQ={freq};BYHOUR={hh},12{tail}");
        let span = if idx % 4 == 2 {
            4 * 86_400
        } else {
            45 * 86_400
        };
        if RecurrenceSet::parse_with(&text, &opts).is_ok() {
            bad.extend(compare_with(
                &text,
                Some(tz),
                &[],
                span,
                &opts,
                &policy,
                &mut st,
            ));
        }
    }
    assert_clean("gap_policy_skip", &bad, &st);
}

#[test]
fn multiple_rrules_exrule_oracle_cursor_access() {
    let opts = Options::default().with_compat(
        Compat::strict()
            .with_multiple_rrules(MultipleRrules::Union)
            .with_exrule(ExrulePolicy::Exclude),
    );
    let mut policy = Policy::strict();
    policy.multiple_rrules_union = true;
    policy.exrule_exclude = true;
    let mut st = Stats::default();
    let mut bad = vec![];

    let cases = [
        (
            "DTSTART:20250101T090000Z\n\
             RRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=6\n\
             RRULE:FREQ=WEEKLY;BYDAY=FR;COUNT=6",
            None,
            60 * 86_400,
        ),
        (
            "DTSTART;TZID=America/New_York:20250301T023000\n\
             RRULE:FREQ=DAILY;BYDAY=MO,WE,FR;COUNT=8\n\
             RRULE:FREQ=MONTHLY;BYMONTHDAY=1,15;COUNT=4\n\
             EXRULE:FREQ=WEEKLY;BYDAY=FR\n\
             RDATE;TZID=America/New_York:20250304T120000\n\
             EXDATE;TZID=America/New_York:20250305T023000",
            Some("America/New_York"),
            90 * 86_400,
        ),
        (
            "DTSTART:20250101T000000\n\
             RRULE:FREQ=MONTHLY;BYMONTHDAY=1;UNTIL=20250701T000000\n\
             RRULE:FREQ=MONTHLY;BYMONTHDAY=15;UNTIL=20250701T000000\n\
             EXRULE:FREQ=YEARLY;BYMONTH=4",
            None,
            220 * 86_400,
        ),
    ];
    for (text, tzid, span) in cases {
        bad.extend(compare_with(text, tzid, &[], span, &opts, &policy, &mut st));
    }

    // Also compare with an override on a multi-RRULE + EXRULE set.
    bad.extend(compare_with(
        cases[1].0,
        cases[1].1,
        &[(
            "DTSTART;TZID=America/New_York:20250310T023000".to_string(),
            Some("DTSTART;TZID=America/New_York:20250310T150000".to_string()),
            false,
        )],
        cases[1].2,
        &opts,
        &policy,
        &mut st,
    ));
    assert_clean("multiple_rrules_exrule", &bad, &st);
}

#[test]
fn compat_presets_oracle_cursor_access() {
    let sets: [(&str, Option<&str>, i64); 8] = [
        // 1. Non-matching DTSTART (Strict keeps DTSTART, dateutil/libical drop it).
        (
            "DTSTART:20250101T090000Z\nRRULE:FREQ=WEEKLY;BYDAY=FR;COUNT=4",
            None,
            40 * 86_400,
        ),
        // 2. Empty trailing rule part (libical only).
        (
            "DTSTART:20250101T090000Z\nRRULE:FREQ=DAILY;COUNT=4;",
            None,
            10 * 86_400,
        ),
        // 3. Multiple RRULEs + EXRULE + lenient UNTIL.
        (
            "DTSTART;TZID=America/New_York:20250305T090000\n\
             RRULE:FREQ=DAILY;COUNT=6\n\
             RRULE:FREQ=WEEKLY;BYDAY=SU;UNTIL=20250401T090000\n\
             EXRULE:FREQ=WEEKLY;BYDAY=SA",
            Some("America/New_York"),
            40 * 86_400,
        ),
        // 4. BYSECOND=60 (strict/dateutil/libical read as 59; shipmonk/rfc8984 omit).
        (
            "DTSTART:20250101T090000Z\nRRULE:FREQ=DAILY;BYSECOND=0,60;COUNT=4",
            None,
            10 * 86_400,
        ),
        // 5. WeekNumberingYear vs CalendarYear on boundary Jan 1.
        (
            "DTSTART:20241230T090000Z\nRRULE:FREQ=YEARLY;INTERVAL=1;BYWEEKNO=1;BYDAY=MO;COUNT=4",
            None,
            5 * 366 * 86_400,
        ),
        // 6. SKIP without RSCALE (shipmonk & rfc8984 only).
        (
            "DTSTART;VALUE=DATE:20240131\nRRULE:FREQ=MONTHLY;SKIP=BACKWARD;COUNT=5",
            None,
            180 * 86_400,
        ),
        // 7. RFC 8984 YEARLY inference.
        (
            "DTSTART:20250315T090000Z\nRRULE:FREQ=YEARLY;BYDAY=1SA;COUNT=3",
            None,
            4 * 366 * 86_400,
        ),
        // 8. Standard zoned rule valid under all 7 presets.
        (
            "DTSTART;TZID=America/New_York:20250308T023000\nRRULE:FREQ=DAILY;COUNT=5",
            Some("America/New_York"),
            10 * 86_400,
        ),
    ];

    let mut st = Stats::default();
    let mut bad = vec![];
    for name in Compat::NAMES {
        let compat = Compat::from_name(name).unwrap();
        let policy = Policy::from_name(name).unwrap();
        let opts = Options::default().with_compat(compat);
        for (text, tzid, span) in &sets {
            let p_ok = oracle::parse_set_with(text, &policy).is_ok();
            let o_ok = RecurrenceSet::parse_with(text, &opts).is_ok();
            assert_eq!(
                p_ok, o_ok,
                "preset {name} parse agreement differed on:\n{text}"
            );
            if p_ok {
                bad.extend(compare_with(
                    text,
                    *tzid,
                    &[],
                    *span,
                    &opts,
                    &policy,
                    &mut st,
                ));
            }
        }
    }
    assert_clean("compat_presets", &bad, &st);
}
