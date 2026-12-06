// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Compatibility policies (end state, build step 4): the default is strict,
//! each policy is opt-in, the option setters compose in any order, and each
//! policy changes exactly the point it documents.

use occur::builder::Rule;
use occur::options::{Compat, EmptyPartsPolicy, MultipleRrules, Options};
use occur::sets::RecurrenceSet;
use occur::tz::GapPolicy;

fn list(text: &str, opts: &Options, n: usize) -> Result<Vec<String>, occur::Error> {
    Ok(RecurrenceSet::parse_with(text, opts)?
        .iter()?
        .take(n)
        .map(|o| o.to_string())
        .collect())
}

fn with(c: Compat) -> Options {
    Options::default().with_compat(c)
}

#[test]
fn the_default_is_strict() {
    assert_eq!(Compat::default(), Compat::strict());
    assert!(Compat::strict().is_strict());
    assert_eq!(Options::default().compat(), Compat::strict());
    assert_eq!(Options::default().gap(), GapPolicy::Shift);
    assert_eq!(Options::default().multiple_rrules(), MultipleRrules::Reject);
    for name in Compat::NAMES {
        let c = Compat::from_name(name).unwrap();
        assert_eq!(c.is_strict(), name == "strict", "{name}");
        assert_eq!(Compat::from_name(&name.to_ascii_uppercase()), Some(c));
        assert_eq!(Compat::from_name(&name.replace('-', "_")), Some(c));
    }
    assert_eq!(Compat::from_name("ical"), None);
    assert_eq!(Compat::from_name(""), None);
}

#[test]
fn setters_compose_in_any_order() {
    let a = Options::default()
        .with_compat(Compat::rfc8984())
        .with_gap(GapPolicy::Skip);
    assert_eq!(a.gap(), GapPolicy::Skip);
    assert_eq!(a.multiple_rrules(), MultipleRrules::Union);
    assert_eq!(a.compat(), Compat::rfc8984().with_gap(GapPolicy::Skip));
    // with_compat replaces what the field setters set before it.
    let b = Options::default()
        .with_gap(GapPolicy::Skip)
        .with_multiple_rrules(MultipleRrules::Union)
        .with_compat(Compat::strict());
    assert_eq!(b.gap(), GapPolicy::Shift);
    assert_eq!(b.multiple_rrules(), MultipleRrules::Reject);
    // The field setters change only their own field.
    let c = Options::default()
        .with_multiple_rrules(MultipleRrules::Union)
        .with_gap(GapPolicy::Skip)
        .with_multiple_rrules(MultipleRrules::Reject);
    assert_eq!(c.compat(), Compat::strict().with_gap(GapPolicy::Skip));
    // A set's gap setter goes through the same field.
    let set = RecurrenceSet::parse_with(
        "DTSTART:20260101T000000\nRRULE:FREQ=DAILY",
        &with(Compat::rfc8984()),
    )
    .unwrap()
    .with_gap_policy(GapPolicy::Skip);
    assert_eq!(
        set.options().compat(),
        Compat::rfc8984().with_gap(GapPolicy::Skip)
    );
}

#[test]
fn empty_parts_are_opt_in() {
    let ignore = with(Compat::strict().with_empty_parts(EmptyPartsPolicy::Ignore));
    for r in [
        "FREQ=DAILY;;COUNT=2",
        ";FREQ=DAILY;COUNT=2",
        "FREQ=DAILY;COUNT=2;",
        "RRULE:;;FREQ=DAILY;;;COUNT=2;;",
    ] {
        assert!(Rule::parse(r).is_err(), "{r}");
        assert!(Rule::parse_with(r, &Options::default()).is_err(), "{r}");
        let rule = Rule::parse_with(r, &ignore).unwrap();
        assert_eq!(rule, Rule::parse("FREQ=DAILY;COUNT=2").unwrap(), "{r}");
        let text = format!("DTSTART:20260101T000000\nRRULE:{r}");
        assert_eq!(list(&text, &ignore, 5).unwrap().len(), 2, "{r}");
    }
    for r in ["", ";", ";;", "RRULE:;"] {
        assert!(Rule::parse_with(r, &ignore).is_err(), "{r:?}");
    }
    // An empty part is still an error inside a value that is otherwise bad.
    assert!(Rule::parse_with("FREQ=DAILY;;COUNT=0", &ignore).is_err());
}

/// `Compat::libical()` skips empty parts, as libical does: shipmonk corpus
/// case `libical-043`, a trailing `;` seen in Google Calendar output. No
/// other preset does.
#[test]
fn libical_preset_skips_empty_parts() {
    assert_eq!(Compat::libical().empty_parts(), EmptyPartsPolicy::Ignore);
    let text = "DTSTART:20141006T090000\nRRULE:FREQ=WEEKLY;INTERVAL=1;COUNT=2;BYDAY=MO;";
    assert_eq!(
        list(text, &with(Compat::libical()), 5).unwrap(),
        ["2014-10-06T09:00:00", "2014-10-13T09:00:00"]
    );
    for name in Compat::NAMES.iter().filter(|n| **n != "libical") {
        let c = Compat::from_name(name).unwrap();
        assert_eq!(c.empty_parts(), EmptyPartsPolicy::Reject, "{name}");
        assert!(list(text, &with(c), 5).is_err(), "{name}");
    }
}

#[test]
fn skip_without_rscale_is_gregorian_when_opted_in() {
    let r = "FREQ=MONTHLY;BYMONTHDAY=31;SKIP=BACKWARD;COUNT=4";
    let text = format!("DTSTART:20260131T000000\nRRULE:{r}");
    assert!(RecurrenceSet::parse(&text).is_err());
    let explicit = list(
        &format!("DTSTART:20260131T000000\nRRULE:RSCALE=GREGORIAN;{r}"),
        &Options::default(),
        10,
    )
    .unwrap();
    for c in [
        Compat::rfc8984(),
        Compat::shipmonk(),
        Compat::strict().with_rscale_skip_without_rscale(true),
    ] {
        assert_eq!(list(&text, &with(c), 10).unwrap(), explicit);
        let parsed = Rule::parse_with(r, &with(c)).unwrap();
        assert_eq!(parsed.rscale(), Some("GREGORIAN"));
        assert!(parsed.to_string().contains("RSCALE=GREGORIAN"));
    }
    assert_eq!(
        explicit,
        [
            "2026-01-31T00:00:00",
            "2026-02-28T00:00:00",
            "2026-03-31T00:00:00",
            "2026-04-30T00:00:00"
        ]
    );
    // An explicit RSCALE is kept, and a rule without SKIP is unchanged.
    let c = with(Compat::rfc8984());
    let hebrew = Rule::parse_with("RSCALE=HEBREW;FREQ=YEARLY;SKIP=FORWARD", &c).unwrap();
    assert_eq!(hebrew.rscale(), Some("HEBREW"));
    assert_eq!(Rule::parse_with("FREQ=DAILY", &c).unwrap().rscale(), None);
}

#[test]
fn presets_that_allow_several_rrules() {
    let text = "DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=2\nRRULE:FREQ=WEEKLY;COUNT=2";
    assert!(RecurrenceSet::parse(text).is_err());
    for name in Compat::NAMES {
        let c = Compat::from_name(name).unwrap();
        let r = RecurrenceSet::parse_with(text, &with(c));
        assert_eq!(
            r.is_ok(),
            c.multiple_rrules() == MultipleRrules::Union,
            "{name}"
        );
    }
}

fn oim() -> Options {
    with(Compat::strict().with_dtstart(occur::options::DtstartPolicy::OnlyIfMatching))
}

#[test]
fn only_if_matching_drops_an_unmatched_dtstart() {
    // 1 January 2026 is a Thursday.
    let text = "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=3";
    assert_eq!(
        list(text, &Options::default(), 9).unwrap(),
        [
            "2026-01-01T09:00:00",
            "2026-01-05T09:00:00",
            "2026-01-12T09:00:00"
        ]
    );
    assert_eq!(
        list(text, &oim(), 9).unwrap(),
        [
            "2026-01-05T09:00:00",
            "2026-01-12T09:00:00",
            "2026-01-19T09:00:00"
        ]
    );
    // A matching DTSTART is kept and counted.
    let text = "DTSTART:20260105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2";
    assert_eq!(
        list(text, &oim(), 9).unwrap(),
        list(text, &Options::default(), 9).unwrap()
    );
    // With UNTIL, and with UNTIL before DTSTART (no instance at all).
    let text = "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;UNTIL=20260112T090000";
    assert_eq!(
        list(text, &oim(), 9).unwrap(),
        ["2026-01-05T09:00:00", "2026-01-12T09:00:00"]
    );
    let text = "DTSTART:20260101T090000\nRRULE:FREQ=DAILY;UNTIL=20251231T000000";
    assert_eq!(list(text, &Options::default(), 9).unwrap().len(), 1);
    assert!(list(text, &oim(), 9).unwrap().is_empty());
    // No RRULE: the set is DTSTART and the RDATEs (RFC 5545 §3.8.5.3).
    let text = "DTSTART:20260101T090000\nRDATE:20260102T090000";
    assert_eq!(list(text, &oim(), 9).unwrap().len(), 2);
    // RDATE can add DTSTART back.
    let text = "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=1\nRDATE:20260101T090000";
    assert_eq!(
        list(text, &oim(), 9).unwrap(),
        ["2026-01-01T09:00:00", "2026-01-05T09:00:00"]
    );
}

/// The members of a set under OnlyIfMatching, from strict expansion: the
/// strict list when DTSTART is a member, otherwise the strict list with
/// COUNT + 1 and DTSTART removed (what round 6 checked by rewriting).
fn by_rewrite(dtstart: &str, rule: &str, n: usize) -> Vec<String> {
    let text = format!("DTSTART{dtstart}\nRRULE:{rule}");
    let o = list(&text, &oim(), n).unwrap();
    let first = RecurrenceSet::parse(&text)
        .unwrap()
        .dtstart()
        .to_occurrence()
        .unwrap();
    if o.first() == Some(&first.to_string()) {
        return list(&text, &Options::default(), n).unwrap();
    }
    let plus = rule
        .split(';')
        .map(|p| match p.strip_prefix("COUNT=") {
            Some(c) => format!("COUNT={}", c.parse::<u32>().unwrap() + 1),
            None => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(";");
    let mut v = list(
        &format!("DTSTART{dtstart}\nRRULE:{plus}"),
        &Options::default(),
        n + 1,
    )
    .unwrap();
    assert_eq!(v.first(), Some(&first.to_string()));
    v.remove(0);
    v.truncate(n);
    v
}

const OIM_RULES: [&str; 14] = [
    "FREQ=WEEKLY;BYDAY=MO;COUNT=5",
    "FREQ=MONTHLY;BYDAY=-1FR;COUNT=4",
    "FREQ=MONTHLY;BYMONTHDAY=31;COUNT=6",
    "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;COUNT=3",
    "FREQ=DAILY;BYHOUR=7,19;COUNT=7",
    "FREQ=DAILY;BYDAY=SA,SU;COUNT=6",
    "FREQ=HOURLY;INTERVAL=5;BYMINUTE=15;COUNT=9",
    "FREQ=YEARLY;BYWEEKNO=1;BYDAY=TH;COUNT=4",
    "FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=-1;COUNT=5",
    "FREQ=WEEKLY;BYDAY=TU;UNTIL=20260301T000000Z",
    "FREQ=DAILY;INTERVAL=3",
    "FREQ=MINUTELY;INTERVAL=45;BYHOUR=1,2,3",
    "FREQ=YEARLY",
    "FREQ=MONTHLY;BYMONTHDAY=1,15",
];

#[test]
fn only_if_matching_is_the_count_plus_one_rewrite() {
    for dtstart in [
        ":20260101T090000Z",
        ";TZID=America/New_York:20260308T023000",
        ";TZID=Europe/London:20261025T013000",
        ":20260131T000000Z",
    ] {
        for rule in OIM_RULES {
            let n = 12;
            let o = list(&format!("DTSTART{dtstart}\nRRULE:{rule}"), &oim(), n).unwrap();
            assert_eq!(o, by_rewrite(dtstart, rule, n), "{dtstart} {rule}");
        }
    }
}

/// Every access path agrees with iteration under OnlyIfMatching.
#[test]
fn only_if_matching_access_paths_agree() {
    use occur::query::Nth;
    use occur::sets::Stamp;
    let mut checked = 0;
    for dtstart in [
        ":20260101T090000Z",
        ";TZID=America/New_York:20260308T023000",
        ":20260131T000000Z",
    ] {
        for rule in OIM_RULES {
            let text = format!("DTSTART{dtstart}\nRRULE:{rule}\nEXDATE{dtstart}");
            for t in [format!("DTSTART{dtstart}\nRRULE:{rule}"), text] {
                let set = RecurrenceSet::parse_with(&t, &oim()).unwrap();
                let all: Vec<occur::Occurrence> = set.iter().unwrap().take(40).collect();
                for (i, o) in all.iter().enumerate() {
                    assert_eq!(set.nth(i as u64).unwrap().as_ref(), Some(o), "{t} nth {i}");
                    assert!(
                        matches!(set.nth_or_end(i as u64).unwrap(), Nth::Instance(ref x) if x == o)
                    );
                    let stamp = Stamp::Utc(occur::civil::DateTime::from_civil_seconds(o.key()));
                    assert!(set.contains(&stamp).unwrap(), "{t} contains {o}");
                }
                let keys: Vec<i64> = set.iter_keys().unwrap().take(40).collect();
                assert_eq!(keys, all.iter().map(|o| o.key()).collect::<Vec<_>>());
                if all.len() > 2 {
                    let (lo, hi) = (all[1].key(), all[all.len() - 1].key());
                    let b: Vec<i64> = set
                        .between_keys(lo, hi)
                        .unwrap()
                        .iter()
                        .map(|o| o.key())
                        .collect();
                    assert_eq!(b, keys[1..keys.len() - 1].to_vec(), "{t} between");
                    assert_eq!(set.between_keys_fast(lo, hi).unwrap(), b);
                }
                let d = set.dtstart().to_occurrence().unwrap();
                if all.first() != Some(&d) {
                    assert!(!set.contains(set.dtstart()).unwrap(), "{t}");
                }
                if all.len() < 40 {
                    let mut rev: Vec<occur::Occurrence> = set.iter_rev().unwrap().collect();
                    rev.reverse();
                    assert_eq!(rev, all, "{t} rev");
                    assert!(matches!(
                        set.nth_or_end(all.len() as u64).unwrap(),
                        Nth::End(_) | Nth::Beyond { .. }
                    ));
                } else {
                    let hi = Stamp::Utc(occur::civil::DateTime::from_civil_seconds(all[30].key()));
                    let mut rev: Vec<occur::Occurrence> = set.iter_rev_from(&hi).unwrap().collect();
                    rev.reverse();
                    assert_eq!(rev, all[..30].to_vec(), "{t} rev_from");
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 3 * OIM_RULES.len() * 2);
}

#[test]
fn rfc8984_inference_is_opt_in() {
    use occur::spec::InferencePolicy;
    let r8984 = with(Compat::strict().with_inference(InferencePolicy::Rfc8984));
    // 5 March 2026 is a Thursday.
    let d = "DTSTART:20260305T090000\nRRULE:";
    let cases: [(&str, &[&str], &[&str]); 4] = [
        (
            "FREQ=YEARLY;BYMONTHDAY=13;COUNT=3",
            &[
                "2026-03-05T09:00:00",
                "2026-03-13T09:00:00",
                "2026-04-13T09:00:00",
            ],
            &[
                "2026-03-05T09:00:00",
                "2026-03-13T09:00:00",
                "2027-03-13T09:00:00",
            ],
        ),
        (
            "FREQ=YEARLY;BYWEEKNO=20;COUNT=3",
            &[
                "2026-03-05T09:00:00",
                "2026-05-11T09:00:00",
                "2026-05-12T09:00:00",
            ],
            &[
                "2026-03-05T09:00:00",
                "2026-05-14T09:00:00",
                "2027-05-20T09:00:00",
            ],
        ),
        (
            "FREQ=YEARLY;BYMONTHDAY=1;BYWEEKNO=1;COUNT=2",
            &["2026-03-05T09:00:00", "2029-01-01T09:00:00"],
            &["2026-03-05T09:00:00", "2029-01-01T09:00:00"],
        ),
        (
            "FREQ=YEARLY;BYDAY=-1SU;COUNT=2",
            &["2026-03-05T09:00:00", "2026-12-27T09:00:00"],
            &["2026-03-05T09:00:00", "2026-12-27T09:00:00"],
        ),
    ];
    for (rule, strict, rfc) in cases {
        let t = format!("{d}{rule}");
        assert_eq!(list(&t, &Options::default(), 9).unwrap(), strict, "{rule}");
        assert_eq!(list(&t, &r8984, 9).unwrap(), rfc, "{rule}");
    }
    // Where RFC 8984 and ADR-0024 agree, the policy changes nothing.
    for rule in [
        "FREQ=YEARLY;COUNT=4",
        "FREQ=YEARLY;BYMONTH=2,7;COUNT=6",
        "FREQ=YEARLY;BYDAY=MO;COUNT=5",
        "FREQ=YEARLY;BYYEARDAY=100,-1;COUNT=5",
        "FREQ=YEARLY;BYMONTH=4;BYDAY=2TU;COUNT=3",
        "FREQ=MONTHLY;COUNT=5",
        "FREQ=MONTHLY;BYDAY=FR;COUNT=5",
        "FREQ=WEEKLY;COUNT=5",
        "FREQ=WEEKLY;BYDAY=SA;COUNT=5",
        "FREQ=DAILY;BYHOUR=1;COUNT=3",
        "FREQ=HOURLY;COUNT=3",
    ] {
        let t = format!("{d}{rule}");
        assert_eq!(
            list(&t, &r8984, 9).unwrap(),
            list(&t, &Options::default(), 9).unwrap(),
            "{rule}"
        );
    }
}

#[test]
fn second_60_policies() {
    use occur::options::LeapSecondPolicy;
    let no60 = with(Compat::strict().with_leap_second(LeapSecondPolicy::NoSecond60));
    let d = "DTSTART:20260101T000010\nRRULE:";
    let t = format!("{d}FREQ=MINUTELY;BYSECOND=59,60;COUNT=3");
    assert_eq!(
        list(&t, &Options::default(), 9).unwrap(),
        [
            "2026-01-01T00:00:10",
            "2026-01-01T00:00:59",
            "2026-01-01T00:01:59"
        ]
    );
    assert_eq!(
        list(&t, &no60, 9).unwrap(),
        list(&t, &Options::default(), 9).unwrap()
    );
    let t = format!("{d}FREQ=MINUTELY;BYSECOND=60;COUNT=3");
    assert_eq!(list(&t, &Options::default(), 9).unwrap().len(), 3);
    assert_eq!(list(&t, &no60, 9).unwrap(), ["2026-01-01T00:00:10"]);
    let set = RecurrenceSet::parse_with(&format!("{d}FREQ=SECONDLY;BYSECOND=60"), &no60).unwrap();
    assert_eq!(set.iter().unwrap().count(), 1);
    assert_eq!(set.nth(1).unwrap(), None);
    let bounded = format!("{d}FREQ=SECONDLY;BYSECOND=60;UNTIL=20260102T000000");
    let set = RecurrenceSet::parse_with(&bounded, &no60).unwrap();
    assert_eq!(set.iter_rev().unwrap().count(), 1);
    // The rule keeps 60 and prints it; with the default policy it reads 59.
    let r = Rule::parse_with("FREQ=MINUTELY;BYSECOND=60", &no60).unwrap();
    assert_eq!(r.by_second(), [60]);
    assert_eq!(r.to_string(), "FREQ=MINUTELY;BYSECOND=60");
    assert_eq!(
        Rule::parse("FREQ=MINUTELY;BYSECOND=60")
            .unwrap()
            .by_second(),
        [59]
    );
    let start = occur::sets::parse_dtstart("20260101T000010").unwrap();
    let set = RecurrenceSet::from_parts(start, vec![r], vec![], vec![], vec![], Options::default())
        .unwrap();
    let got: Vec<String> = set.iter().unwrap().take(2).map(|o| o.to_string()).collect();
    assert_eq!(got, ["2026-01-01T00:00:10", "2026-01-01T00:00:59"]);
}

#[test]
fn until_policies() {
    use occur::options::UntilPolicy;
    let strict = Options::default();
    let local = with(Compat::strict().with_until(UntilPolicy::LocalInStartZone));
    let lenient = with(Compat::strict().with_until(UntilPolicy::Lenient));
    // A floating UNTIL with a TZID DTSTART: local time in DTSTART's zone
    // (shipmonk corpus sabre-088).
    let t =
        "DTSTART;TZID=America/New_York:20131104T183000\nRRULE:FREQ=WEEKLY;UNTIL=20131118T183000";
    assert!(list(t, &strict, 9).is_err());
    let set = RecurrenceSet::parse_with(t, &local).unwrap();
    let keys: Vec<i64> = set.iter().unwrap().map(|o| o.key()).collect();
    // 18 November 2013 18:30 EST is 23:30 UTC.
    assert_eq!(keys.len(), 3);
    assert_eq!(
        *keys.last().unwrap(),
        occur::civil::DateTime::from_civil_seconds(0).civil_seconds() + 1_384_817_400
    );
    assert_eq!(list(t, &lenient, 9).unwrap(), list(t, &local, 9).unwrap());
    // The same UNTIL one second earlier drops the last instance.
    let t2 = t.replace("UNTIL=20131118T183000", "UNTIL=20131118T182959");
    assert_eq!(list(&t2, &local, 9).unwrap().len(), 2);
    // A UTC UNTIL with a floating DTSTART: only Lenient, compared as local.
    let t = "DTSTART:20260101T090000\nRRULE:FREQ=DAILY;UNTIL=20260103T090000Z";
    assert!(list(t, &strict, 9).is_err());
    assert!(list(t, &local, 9).is_err());
    assert_eq!(list(t, &lenient, 9).unwrap().len(), 3);
    // A DATE UNTIL with a DATE-TIME DTSTART: midnight at the start of that
    // day (shipmonk corpus dateutil-212).
    let t = "DTSTART:19970902T090000\nRRULE:FREQ=DAILY;UNTIL=19970905";
    assert!(list(t, &local, 9).is_err());
    assert_eq!(
        list(t, &lenient, 9).unwrap(),
        [
            "1997-09-02T09:00:00",
            "1997-09-03T09:00:00",
            "1997-09-04T09:00:00"
        ]
    );
    // A DATE-TIME UNTIL with a DATE DTSTART bounds each date's midnight.
    let t = "DTSTART;VALUE=DATE:20260101\nRRULE:FREQ=DAILY;UNTIL=20260103T000000";
    assert_eq!(list(t, &local, 9).unwrap().len(), 3);
    let t = "DTSTART;VALUE=DATE:20260101\nRRULE:FREQ=DAILY;UNTIL=20260102T235959Z";
    assert!(list(t, &local, 9).is_err());
    assert_eq!(list(t, &lenient, 9).unwrap().len(), 2);
    // Matching value types are unchanged under every policy.
    let t = "DTSTART;TZID=Europe/Paris:20260101T090000\nRRULE:FREQ=DAILY;UNTIL=20260103T080000Z";
    for o in [&strict, &local, &lenient] {
        assert_eq!(list(t, o, 9).unwrap().len(), 3);
    }
}

fn exc() -> Options {
    with(Compat::strict().with_exrule(occur::options::ExrulePolicy::Exclude))
}

#[test]
fn exrule_is_opt_in_and_subtracts() {
    // dateutil's EXRULE example: every Tuesday and Thursday, minus Thursdays.
    let t = "DTSTART:19970902T090000\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH;COUNT=6\nEXRULE:FREQ=WEEKLY;BYDAY=TH";
    assert!(RecurrenceSet::parse(t).is_err());
    assert_eq!(
        list(t, &exc(), 9).unwrap(),
        [
            "1997-09-02T09:00:00",
            "1997-09-09T09:00:00",
            "1997-09-16T09:00:00"
        ]
    );
    // DTSTART is removed only when the EXRULE produces it (RFC 8984 §4.3.4),
    // and the EXRULE's COUNT counts only what it produces.
    let t =
        "DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=5\nEXRULE:FREQ=WEEKLY;BYDAY=FR;COUNT=1";
    assert_eq!(
        list(t, &exc(), 9).unwrap(),
        [
            "2026-01-01T09:00:00",
            "2026-01-03T09:00:00",
            "2026-01-04T09:00:00",
            "2026-01-05T09:00:00"
        ]
    );
    let t = "DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3\nEXRULE:FREQ=DAILY;COUNT=1";
    assert_eq!(
        list(t, &exc(), 9).unwrap(),
        ["2026-01-02T09:00:00", "2026-01-03T09:00:00"]
    );
    // The set's other policies apply to the EXRULE: here its UNTIL type.
    let set = RecurrenceSet::parse_with(t, &exc()).unwrap();
    assert_eq!(set.exrules().len(), 1);
    assert_eq!(
        set.to_ics_lines().unwrap().last().unwrap(),
        "EXRULE:FREQ=DAILY;COUNT=1"
    );
    // with_exrule needs the policy.
    let rule = Rule::parse("FREQ=DAILY").unwrap();
    let plain = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY").unwrap();
    assert!(plain.clone().with_exrule(rule.clone()).is_err());
    let s = plain
        .with_options(exc())
        .unwrap()
        .with_exrule(rule)
        .unwrap();
    assert_eq!(s.iter().unwrap().count(), 0);
}

/// Every access path agrees with iteration when EXRULEs are present.
#[test]
fn exrule_access_paths_agree() {
    use occur::query::Nth;
    use occur::sets::Stamp;
    let rules = [
        ("FREQ=DAILY;COUNT=40", "FREQ=WEEKLY;BYDAY=SA,SU"),
        ("FREQ=DAILY", "FREQ=MONTHLY;BYMONTHDAY=1,2,3"),
        ("FREQ=HOURLY;INTERVAL=7", "FREQ=DAILY;BYHOUR=0,1,2,3,4,5"),
        (
            "FREQ=WEEKLY;BYDAY=MO,WE,FR;UNTIL=20260601T000000Z",
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=WE;COUNT=5",
        ),
        (
            "FREQ=MONTHLY;BYMONTHDAY=1,15;COUNT=30",
            "FREQ=YEARLY;BYMONTH=6,7,8",
        ),
        (
            "FREQ=DAILY;UNTIL=20260401T000000Z",
            "FREQ=DAILY;INTERVAL=3;UNTIL=20260301T000000Z",
        ),
    ];
    for dtstart in [
        ":20260101T090000Z",
        ";TZID=America/New_York:20260307T023000",
    ] {
        for (rr, ex) in rules {
            let t = format!("DTSTART{dtstart}\nRRULE:{rr}\nEXRULE:{ex}\nEXDATE{dtstart}");
            let set = RecurrenceSet::parse_with(&t, &exc()).unwrap();
            let all: Vec<occur::Occurrence> = set.iter().unwrap().take(60).collect();
            assert!(all.len() > 5, "{t}");
            for (i, o) in all.iter().enumerate() {
                assert_eq!(set.nth(i as u64).unwrap().as_ref(), Some(o), "{t} nth {i}");
                let s = Stamp::Utc(occur::civil::DateTime::from_civil_seconds(o.key()));
                assert!(set.contains(&s).unwrap(), "{t} {o}");
            }
            let keys: Vec<i64> = all.iter().map(|o| o.key()).collect();
            assert_eq!(set.iter_keys().unwrap().take(60).collect::<Vec<_>>(), keys);
            let (lo, hi) = (keys[2], keys[keys.len() - 2]);
            let b: Vec<i64> = set
                .between_keys(lo, hi)
                .unwrap()
                .iter()
                .map(|o| o.key())
                .collect();
            assert_eq!(b, keys[2..keys.len() - 2].to_vec(), "{t}");
            assert_eq!(set.between_keys_fast(lo, hi).unwrap(), b);
            let top = Stamp::Utc(occur::civil::DateTime::from_civil_seconds(
                keys[keys.len() - 1],
            ));
            let mut rev: Vec<i64> = set.iter_rev_from(&top).unwrap().map(|o| o.key()).collect();
            rev.reverse();
            assert_eq!(rev, keys[..keys.len() - 1].to_vec(), "{t} rev");
            if all.len() < 60 {
                let mut rev: Vec<i64> = set.iter_rev().unwrap().map(|o| o.key()).collect();
                rev.reverse();
                assert_eq!(rev, keys, "{t} iter_rev");
                assert!(matches!(
                    set.nth_or_end(keys.len() as u64).unwrap(),
                    Nth::End(_) | Nth::Beyond { .. }
                ));
            }
            // Excluded instances are not members.
            let plain = RecurrenceSet::parse(&format!("DTSTART{dtstart}\nRRULE:{rr}")).unwrap();
            for o in plain.iter().unwrap().take(60) {
                if !keys.contains(&o.key()) && o.key() < keys[keys.len() - 1] {
                    let s = Stamp::Utc(occur::civil::DateTime::from_civil_seconds(o.key()));
                    assert!(!set.contains(&s).unwrap(), "{t} {o}");
                }
            }
        }
    }
}

/// The Rust example of docs/compat.md.
#[test]
fn docs_compat_example() -> Result<(), occur::Error> {
    let text = "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2";
    let opts = Options::default().with_compat(Compat::dateutil());
    let set = RecurrenceSet::parse_with(text, &opts)?;
    // python-dateutil drops the Thursday DTSTART the rule does not produce.
    assert_eq!(
        set.iter()?.next().unwrap().to_string(),
        "2026-01-05T09:00:00"
    );
    Ok(())
}
