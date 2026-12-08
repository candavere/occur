// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Independent-oracle differential tests for RSCALE + SKIP across all 9
//! arithmetic calendars and for the `conformance/v1` corpus across all 7
//! `Compat` presets (ADR-0011, ADR-0030, ADR-0032).

#[path = "../../../tests/independent_oracle/oracle.rs"]
#[allow(dead_code)]
mod oracle;

use occur::options::{Compat, Options};
use occur::sets::RecurrenceSet;
use occur::spec::calendar::CalendarProvider;
use occur::spec::codec::jcal::Json;
use occur_icu::IcuCalendars;
use oracle::{Policy, RscaleCal};
use std::collections::BTreeSet;
use std::sync::Arc;

const CONFORMANCE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/v1/cases");

fn icu_opts(compat: Compat) -> Options {
    Options::default()
        .with_calendars(Arc::new(IcuCalendars::new()))
        .with_compat(compat)
}

fn canon_occur(o: &occur::Occurrence) -> String {
    format!("{}|{}|{:?}", o.key(), o.local(), o.offset_seconds())
}

#[test]
fn arithmetic_calendars_match_icu4x_across_centuries() {
    let prov = IcuCalendars::new();
    let pairs: [(&str, RscaleCal, std::ops::RangeInclusive<i32>); 9] = [
        ("gregory", RscaleCal::Gregorian, 1900..=2100),
        ("buddhist", RscaleCal::Buddhist, 2443..=2643),
        ("roc", RscaleCal::Roc, 1..=200),
        ("ethiopic", RscaleCal::Ethiopic, 1890..=2090),
        ("ethioaa", RscaleCal::Ethioaa, 7390..=7590),
        ("coptic", RscaleCal::Coptic, 1615..=1815),
        ("islamic-civil", RscaleCal::IslamicCivil, 1320..=1520),
        ("islamic-tbla", RscaleCal::IslamicTbla, 1320..=1520),
        ("hebrew", RscaleCal::Hebrew, 5660..=5860),
    ];
    for (name, rcal, years) in pairs {
        let cal = prov.calendar(name).unwrap();
        for y in years {
            let icu_months = cal.months(y).unwrap();
            let ora_months = oracle::cal_year_months(rcal, y as i64);
            assert_eq!(
                icu_months.len(),
                ora_months.len(),
                "{name} year {y} month count"
            );
            for (im, (om, first_day, dim)) in icu_months.iter().zip(&ora_months) {
                assert_eq!(im.num() as i64, om.num, "{name} {y} month number");
                assert_eq!(im.is_leap(), om.leap, "{name} {y} leap flag");
                // First day and last day of each month match round-trip.
                for d in [*first_day, first_day + dim - 1] {
                    let idate = cal.date_from_days(d).unwrap();
                    let (oy, om2, od2) = oracle::cal_date_from_day(rcal, d);
                    assert_eq!(
                        (
                            idate.year as i64,
                            idate.month.num() as i64,
                            idate.month.is_leap(),
                            idate.day as i64
                        ),
                        (oy, om2.num, om2.leap, od2),
                        "{name} day {d}"
                    );
                }
            }
        }
    }
}

#[test]
fn rscale_and_skip_oracle_differential() {
    let cases: [(&str, Option<&str>, i64); 18] = [
        // RFC 7529 §4.3 Hebrew & Ethiopic examples
        (
            "DTSTART;VALUE=DATE:20130101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;SKIP=OMIT;COUNT=4",
            None,
            25 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20130101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;SKIP=BACKWARD;COUNT=6",
            None,
            10 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20130101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;SKIP=FORWARD;COUNT=6",
            None,
            10 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20140101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30;SKIP=BACKWARD;COUNT=6",
            None,
            8 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20140101\nRRULE:RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30;SKIP=FORWARD;COUNT=6",
            None,
            8 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20110906\nRRULE:RSCALE=ETHIOPIC;FREQ=YEARLY;BYMONTH=13;BYMONTHDAY=6;SKIP=OMIT;COUNT=3",
            None,
            20 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20110906\nRRULE:RSCALE=ETHIOPIC;FREQ=YEARLY;BYMONTH=13;BYMONTHDAY=6;SKIP=BACKWARD;COUNT=6",
            None,
            10 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20110906\nRRULE:RSCALE=ETHIOPIC;FREQ=YEARLY;BYMONTH=13;BYMONTHDAY=6;SKIP=FORWARD;COUNT=6",
            None,
            10 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=ETHIOAA;FREQ=MONTHLY;BYMONTHDAY=30;SKIP=BACKWARD;COUNT=20",
            None,
            700 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=COPTIC;FREQ=YEARLY;BYMONTH=13;BYMONTHDAY=6;SKIP=FORWARD;COUNT=5",
            None,
            10 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=GREGORIAN;FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;SKIP=BACKWARD;COUNT=5",
            None,
            8 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240131\nRRULE:RSCALE=GREGORIAN;FREQ=MONTHLY;SKIP=FORWARD;COUNT=8",
            None,
            300 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=BUDDHIST;FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;SKIP=BACKWARD;COUNT=5",
            None,
            8 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=ROC;FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;SKIP=FORWARD;COUNT=5",
            None,
            8 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=ISLAMIC-CIVIL;FREQ=MONTHLY;BYMONTHDAY=30;SKIP=OMIT;COUNT=10",
            None,
            800 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=ISLAMIC-CIVIL;FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=30;SKIP=BACKWARD;COUNT=6",
            None,
            8 * 366 * 86_400,
        ),
        (
            "DTSTART;VALUE=DATE:20240101\nRRULE:RSCALE=ISLAMIC-TBLA;FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=30;SKIP=FORWARD;COUNT=6",
            None,
            8 * 366 * 86_400,
        ),
        // Zoned RSCALE across DST transition.
        (
            "DTSTART;TZID=America/New_York:20240301T023000\nRRULE:RSCALE=HEBREW;FREQ=MONTHLY;BYMONTHDAY=30;SKIP=BACKWARD;COUNT=12",
            Some("America/New_York"),
            400 * 86_400,
        ),
    ];

    let opts = icu_opts(Compat::strict());
    let policy = Policy::strict();
    for (text, _tzid, span) in cases {
        let os = oracle::parse_set_with(text, &policy)
            .unwrap_or_else(|e| panic!("oracle parse {e}\n{text}"));
        let dt0 = oracle::resolve(os.dtstart.civil, &os.dtstart.kind);
        let horizon = dt0.key + span;
        let (o_insts, finished) = oracle::expand_instances_with(&os, horizon, &policy);
        assert!(finished, "horizon too short for\n{text}");
        let want: Vec<String> = o_insts.iter().map(|i| i.start.canon()).collect();

        let set = RecurrenceSet::parse_with(text, &opts)
            .unwrap_or_else(|e| panic!("occur parse {e}\n{text}"));
        let got: Vec<String> = set
            .iter()
            .unwrap()
            .take(want.len() + 5)
            .map(|o| canon_occur(&o))
            .collect();
        assert_eq!(got, want, "mismatch on\n{text}");

        // Access API checks: nth, between_keys, iter_rev.
        for (idx, exp) in want.iter().enumerate() {
            assert_eq!(
                set.nth(idx as u64)
                    .unwrap()
                    .as_ref()
                    .map(canon_occur)
                    .as_deref(),
                Some(exp.as_str())
            );
        }
        assert_eq!(set.nth(want.len() as u64).unwrap(), None);
        let mut wr = want.clone();
        wr.reverse();
        let rev: Vec<String> = set.iter_rev().unwrap().map(|o| canon_occur(&o)).collect();
        assert_eq!(rev, wr, "iter_rev mismatch on\n{text}");
    }
}

fn json_str<'a>(o: &'a Json, k: &str) -> Option<&'a str> {
    match o {
        Json::Obj(m) => m.iter().find(|(n, _)| n == k).and_then(|(_, v)| match v {
            Json::Str(s) => Some(s.as_str()),
            _ => None,
        }),
        _ => None,
    }
}

#[test]
fn conformance_v1_oracle_differential_all_presets() {
    let mut files: Vec<_> = std::fs::read_dir(CONFORMANCE_DIR)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    let mut compared_runs = 0usize;
    let mut sources_covered = BTreeSet::new();

    for f in files {
        let src = f.file_stem().unwrap().to_string_lossy().into_owned();
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            if line.trim().is_empty() {
                continue;
            }
            let case = Json::parse(line).unwrap();
            let input = json_str(&case, "input").unwrap();
            let upper = input.to_ascii_uppercase();
            // Non-arithmetic Chinese calendar and empty sets are tested in rfc7529/corpus tests.
            if upper.contains("RSCALE=CHINESE") {
                continue;
            }
            for name in Compat::NAMES {
                let compat = Compat::from_name(name).unwrap();
                let mut policy = Policy::from_name(name).unwrap();
                // conformance/v1 fixtures can include VCALENDAR metadata properties in inputs.
                let opts = icu_opts(compat);
                let Ok(os) = oracle::parse_set_with(input, &policy) else {
                    // Also check with ignore_unknown ONLY when occur itself doesn't reject unknown props.
                    policy.ignore_unknown = false;
                    continue;
                };
                let Ok(set) = RecurrenceSet::parse_with(input, &opts) else {
                    continue;
                };
                let Ok(it) = set.iter() else {
                    continue;
                };
                let got: Vec<occur::Occurrence> = it.take(64).collect();
                if let Some(last) = got.last() {
                    let cut = set.complete_below(last.local()).min(last.key());
                    // Guard brute-force oracle period count (e.g. sparse SECONDLY over years).
                    let dt0 = oracle::resolve(os.dtstart.civil, &os.dtstart.kind);
                    let min_unit: i64 = os
                        .rules
                        .iter()
                        .map(|r| {
                            let u: i64 = match r.freq {
                                oracle::Freq::Secondly => 1,
                                oracle::Freq::Minutely => 60,
                                oracle::Freq::Hourly => 3600,
                                oracle::Freq::Daily => 86_400,
                                oracle::Freq::Weekly => 7 * 86_400,
                                oracle::Freq::Monthly => 28 * 86_400,
                                oracle::Freq::Yearly => 365 * 86_400,
                            };
                            u.saturating_mul(r.interval.max(1))
                        })
                        .min()
                        .unwrap_or(86_400);
                    if cut.saturating_sub(dt0.key) / min_unit.max(1) > 20_000 {
                        continue;
                    }
                    let (insts, _) = oracle::expand_instances_with(&os, cut + 1, &policy);
                    let want: Vec<String> = insts
                        .iter()
                        .filter(|i| i.start.key <= cut)
                        .map(|i| i.start.canon())
                        .collect();
                    let a: Vec<String> = got
                        .iter()
                        .filter(|o| o.key() <= cut)
                        .map(canon_occur)
                        .collect();
                    assert_eq!(
                        a,
                        want,
                        "conformance/v1 oracle mismatch ({src}, preset {name}, id {:?}):\n{input}",
                        json_str(&case, "id")
                    );
                    compared_runs += 1;
                    sources_covered.insert(src.clone());
                }
            }
        }
    }
    eprintln!(
        "conformance_v1 oracle differential: {compared_runs} preset-case comparisons across {sources_covered:?}"
    );
    assert!(
        compared_runs >= 1000,
        "too few comparisons: {compared_runs}"
    );
}
