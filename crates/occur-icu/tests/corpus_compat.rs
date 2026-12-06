// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The vendored shipmonk/rrule corpus against each source's expected
//! instances, under every `Compat` preset (end state, build step 4).
//!
//! `corpus_shipmonk.rs` freezes Occur's own output under the defaults. This
//! test instead compares with what each source expects, with no rewrite of
//! the case (no COUNT+1, no lenient UNTIL, no added RSCALE, no union), and
//! freezes the number of passing cases per source and preset. A policy that
//! changes is caught here, and the counts are the ones docs/compat.md
//! reports. The MPL-2.0 sets are not vendored, so libical, mozilla and
//! ical.js are scored by `tools/shipmonk-corpus/score.py` only.
//!
//! The default is checked separately: with no compatibility setting each
//! source passes as many cases as before build step 4. And every
//! JSCalendar reference case passes under `Compat::rfc8984()`.

use occur::options::{Compat, Options};
use occur::sets::RecurrenceSet;
use occur::spec::codec::jcal::Json;
use std::collections::BTreeMap;
use std::sync::Arc;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/shipmonk");
const SOURCES: [&str; 7] = [
    "dateutil",
    "ical.net",
    "pycalendar",
    "rfc5545-examples",
    "rfc7529-examples",
    "rust-rrule",
    "sabre",
];

fn get<'a>(o: &'a Json, k: &str) -> Option<&'a Json> {
    match o {
        Json::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
        _ => None,
    }
}

fn s(j: Option<&Json>) -> Option<String> {
    match j {
        Some(Json::Str(x)) => Some(x.clone()),
        _ => None,
    }
}

fn strs(j: Option<&Json>) -> Vec<String> {
    match j {
        Some(Json::Arr(a)) => a.iter().filter_map(|x| s(Some(x))).collect(),
        _ => vec![],
    }
}

fn load(path: &str) -> Json {
    Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The options with Occur's calendars and no compatibility setting at all.
fn base() -> Options {
    Options::default().with_calendars(Arc::new(occur_icu::IcuCalendars::new()))
}

fn opts(c: Compat) -> Options {
    base().with_compat(c)
}

/// An instance in the corpus form: `YYYYMMDD`, `YYYYMMDDTHHMMSS[Z]`, and the
/// offset `+HHMM` for zoned values.
fn corpus_form(o: &occur::Occurrence) -> (String, Option<String>) {
    let l = o.local().to_string().replace(['-', ':'], "");
    match o {
        occur::Occurrence::Date(_) => (l[..8].to_string(), None),
        occur::Occurrence::Utc(_) => (l + "Z", None),
        occur::Occurrence::Zoned(_) => {
            let off = o.offset_seconds().unwrap_or(0);
            let (sign, a) = if off < 0 { ('-', -off) } else { ('+', off) };
            (
                l,
                Some(format!("{sign}{:02}{:02}", a / 3600, (a % 3600) / 60)),
            )
        }
        _ => (l, None),
    }
}

fn digits(v: &str) -> String {
    let d: String = v.chars().take(15).filter(char::is_ascii_digit).collect();
    format!("{d:0<14}")
}

fn same(got: &(String, Option<String>), exp: &str) -> bool {
    let (ew, eo) = match exp.len() {
        20 if exp.as_bytes()[15] == b'+' || exp.as_bytes()[15] == b'-' => {
            (&exp[..15], Some(&exp[15..]))
        }
        _ => (exp, None),
    };
    got.0 == ew && eo.is_none_or(|e| got.1.as_deref() == Some(e))
}

/// "pass" when the expansion equals the expected instances (or the input is
/// rejected as the source rejects it).
fn status(case: &Json, c: Compat) -> &'static str {
    status_with(case, &opts(c))
}

fn status_with(case: &Json, options: &Options) -> &'static str {
    let text = s(get(case, "recurrence")).unwrap();
    let exp = strs(get(case, "expected"));
    let start_at = s(get(case, "startAt"));
    let truncated = matches!(get(case, "truncated"), Some(Json::Bool(true)));
    let set = RecurrenceSet::parse_with(&text, options);
    if matches!(get(case, "expectedError"), Some(Json::Str(_))) {
        return if set.is_err() { "pass" } else { "accepts" };
    }
    let Ok(set) = set else { return "rejected" };
    let Ok(it) = set.iter() else {
        return "rejected";
    };
    let exp: Vec<String> = match &start_at {
        Some(a) => exp.into_iter().filter(|e| digits(e) >= digits(a)).collect(),
        None => exp,
    };
    let got: Vec<(String, Option<String>)> = it
        .map(|o| corpus_form(&o))
        .filter(|g| start_at.as_ref().is_none_or(|a| digits(&g.0) >= digits(a)))
        .take(exp.len() + 5)
        .collect();
    let n_ok = if truncated {
        got.len() >= exp.len()
    } else {
        got.len() == exp.len()
    };
    if n_ok && got.iter().zip(&exp).all(|(g, e)| same(g, e)) {
        "pass"
    } else {
        "fail"
    }
}

fn reference_status(case: &Json, c: Compat) -> &'static str {
    let line = s(get(case, "case")).unwrap();
    let (ds, rule) = line
        .strip_prefix("DTSTART:")
        .unwrap()
        .split_once(" RRULE:")
        .unwrap();
    let ds = ds.replace(['-', ':'], "");
    let rule = rule
        .split(';')
        .map(|p| match p.strip_prefix("UNTIL=") {
            Some(u) => format!("UNTIL={}", u.replace(['-', ':'], "")),
            None => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(";");
    let exp: Vec<String> = strs(get(case, "expected"))
        .iter()
        .map(|e| e.replace(['-', ':'], ""))
        .collect();
    let cb = s(get(case, "completeBefore")).map(|x| x.replace(['-', ':'], ""));
    let Ok(set) = RecurrenceSet::parse_with(&format!("DTSTART:{ds}\nRRULE:{rule}"), &opts(c))
    else {
        return "rejected";
    };
    let Ok(it) = set.iter() else {
        return "rejected";
    };
    let got: Vec<String> = match &cb {
        Some(cb) => it
            .map(|o| corpus_form(&o).0)
            .take_while(|g| g < cb)
            .take(exp.len() + 1)
            .collect(),
        None => it.map(|o| corpus_form(&o).0).take(exp.len() + 5).collect(),
    };
    if got == exp { "pass" } else { "fail" }
}

fn presets() -> Vec<(&'static str, Compat)> {
    Compat::NAMES
        .iter()
        .map(|n| (*n, Compat::from_name(n).unwrap()))
        .collect()
}

/// Pass counts per source and preset, in `Compat::NAMES` order.
fn counts() -> BTreeMap<String, Vec<usize>> {
    let mut out = BTreeMap::new();
    for src in SOURCES {
        let cases = load(&format!("{ROOT}/{src}/cases.json"));
        let Some(Json::Arr(cases)) = get(&cases, "cases") else {
            panic!("{src}: no cases")
        };
        let row = presets()
            .iter()
            .map(|(_, c)| cases.iter().filter(|k| status(k, *c) == "pass").count())
            .collect();
        out.insert(src.to_string(), row);
    }
    out
}

/// Frozen: pass counts per vendored source under strict, libical, dateutil,
/// rust-rrule, rrule-js, shipmonk and rfc8984. These are the numbers
/// `tools/shipmonk-corpus/score.py` printed for the CLI on the build step 4
/// tree; the test recomputes them through the library.
#[test]
fn corpus_pass_counts_per_preset_are_frozen() {
    let want: BTreeMap<String, Vec<usize>> = [
        ("dateutil", [54, 185, 189, 189, 189, 54, 56]),
        ("ical.net", [60, 77, 70, 70, 70, 64, 64]),
        ("pycalendar", [11, 14, 14, 14, 14, 11, 11]),
        ("rfc5545-examples", [42, 42, 42, 42, 42, 42, 42]),
        ("rfc7529-examples", [2, 2, 2, 2, 2, 2, 2]),
        ("rust-rrule", [43, 44, 44, 44, 44, 43, 43]),
        ("sabre", [87, 76, 75, 75, 75, 88, 89]),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_vec()))
    .collect();
    assert_eq!(counts(), want);
}

/// The default is unchanged by build step 4: with no `with_compat` at all,
/// each vendored source passes exactly as many cases as before the
/// policies existed (score.py with no `--compat` flag on the build step 3
/// CLI: 299 of the vendored cases), and the same as `Compat::strict()`.
#[test]
fn default_counts_are_unchanged() {
    let before: BTreeMap<&str, usize> = [
        ("dateutil", 54),
        ("ical.net", 60),
        ("pycalendar", 11),
        ("rfc5545-examples", 42),
        ("rfc7529-examples", 2),
        ("rust-rrule", 43),
        ("sabre", 87),
    ]
    .into_iter()
    .collect();
    let mut total = 0;
    for src in SOURCES {
        let cases = load(&format!("{ROOT}/{src}/cases.json"));
        let Some(Json::Arr(cases)) = get(&cases, "cases") else {
            panic!("{src}: no cases")
        };
        let default = cases
            .iter()
            .filter(|k| status_with(k, &base()) == "pass")
            .count();
        let strict = cases
            .iter()
            .filter(|k| status(k, Compat::strict()) == "pass")
            .count();
        assert_eq!(default, before[src], "{src}: default");
        assert_eq!(strict, default, "{src}: Compat::strict()");
        total += default;
    }
    assert_eq!(total, 299);
}

/// Every JSCalendar reference case (shipmonk's RFC 8984 expander) passes
/// under `Compat::rfc8984()` with no rewrite; under the strict default none
/// does, since every case writes SKIP without RSCALE.
#[test]
fn jscalendar_reference_passes_under_rfc8984() {
    let Json::Arr(cases) = load(&format!("{ROOT}/jscalendar-reference/naive-snapshot.json")) else {
        panic!("not a list")
    };
    assert_eq!(cases.len(), 1000);
    let pass = |c: Compat| {
        cases
            .iter()
            .filter(|k| reference_status(k, c) == "pass")
            .count()
    };
    assert_eq!(pass(Compat::rfc8984()), 1000);
    assert_eq!(pass(Compat::shipmonk()), 1000);
    assert_eq!(pass(Compat::strict()), 0);
}
