// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! jCal / xCal RECUR codecs (ADR-0039). Examples are transcribed from
//! RFC 7265 §3.6.10, RFC 6321 §3.6.10 and RFC 7529 §8/§9.

mod common;
use occur::builder::Rule;
use occur::spec::codec::{jcal, xcal};

fn compact(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// RFC 7265 §3.6.10 Example 1 and Example 2 (the recur objects).
#[test]
fn rfc7265_examples() {
    let ex1 = r#"{ "freq": "YEARLY", "count": 5, "byday": [ "-1SU", "2MO" ], "bymonth": 10 }"#;
    assert_eq!(
        jcal::from_jcal(ex1).unwrap(),
        "FREQ=YEARLY;COUNT=5;BYDAY=-1SU,2MO;BYMONTH=10"
    );
    assert_eq!(
        jcal::to_jcal("FREQ=YEARLY;COUNT=5;BYDAY=-1SU,2MO;BYMONTH=10").unwrap(),
        compact(ex1)
    );
    let ex2 = r#"{ "freq": "MONTHLY", "interval": 2, "bymonthday": [ 1, 15, -1 ], "until": "2013-10-01" }"#;
    assert_eq!(
        jcal::from_jcal(ex2).unwrap(),
        "FREQ=MONTHLY;INTERVAL=2;BYMONTHDAY=1,15,-1;UNTIL=20131001"
    );
    assert_eq!(
        jcal::to_jcal("FREQ=MONTHLY;INTERVAL=2;BYMONTHDAY=1,15,-1;UNTIL=20131001").unwrap(),
        compact(ex2)
    );
    // The property form.
    let prop = r#"["rrule", {}, "recur", { "freq": "YEARLY", "count": 5, "byday": [ "-1SU", "2MO" ], "bymonth": 10 }]"#;
    assert_eq!(
        jcal::from_jcal(prop).unwrap(),
        "FREQ=YEARLY;COUNT=5;BYDAY=-1SU,2MO;BYMONTH=10"
    );
    assert_eq!(
        jcal::to_jcal_property("FREQ=YEARLY;COUNT=5;BYDAY=-1SU,2MO;BYMONTH=10").unwrap(),
        compact(prop)
    );
}

/// "A jCal parser MUST be able to understand both data types."
#[test]
fn single_values_both_forms() {
    assert_eq!(
        jcal::from_jcal(r#"{"freq":"YEARLY","bymonth":[10]}"#).unwrap(),
        "FREQ=YEARLY;BYMONTH=10"
    );
    assert_eq!(
        jcal::from_jcal(r#"{"freq":"YEARLY","bymonth":10}"#).unwrap(),
        "FREQ=YEARLY;BYMONTH=10"
    );
    assert_eq!(
        jcal::from_jcal(r#"{"freq":"WEEKLY","byday":["MO"]}"#).unwrap(),
        "FREQ=WEEKLY;BYDAY=MO"
    );
    assert_eq!(
        jcal::from_jcal(r#"{"freq":"WEEKLY","byday":"MO"}"#).unwrap(),
        "FREQ=WEEKLY;BYDAY=MO"
    );
}

/// RFC 6321 §3.6.10 example.
#[test]
fn rfc6321_example() {
    let x = "<recur>\n  <freq>YEARLY</freq>\n  <count>5</count>\n  <byday>-1SU</byday>\n  <bymonth>10</bymonth>\n</recur>";
    assert_eq!(
        xcal::from_xcal(x).unwrap(),
        "FREQ=YEARLY;COUNT=5;BYDAY=-1SU;BYMONTH=10"
    );
    assert_eq!(
        xcal::to_xcal("FREQ=YEARLY;COUNT=5;BYDAY=-1SU;BYMONTH=10").unwrap(),
        compact(x)
    );
}

/// RFC 7529 §8 and §9 examples: RRULE:RSCALE=GREGORIAN;FREQ=YEARLY;SKIP=FORWARD.
#[test]
fn rfc7529_examples() {
    let rule = "RSCALE=GREGORIAN;FREQ=YEARLY;SKIP=FORWARD";
    let x = "<recur><rscale>GREGORIAN</rscale><freq>YEARLY</freq><skip>FORWARD</skip></recur>";
    assert_eq!(xcal::to_xcal(rule).unwrap(), x);
    assert_eq!(xcal::from_xcal(x).unwrap(), rule);
    let j = r#"{ "rscale": "GREGORIAN", "freq": "YEARLY", "skip": "FORWARD" }"#;
    assert_eq!(jcal::to_jcal(rule).unwrap(), compact(j));
    assert_eq!(jcal::from_jcal(j).unwrap(), rule);
    // Leap months: string for "L" values, number otherwise (§9 item 3).
    let r = "RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L,6;BYMONTHDAY=8;SKIP=FORWARD";
    assert_eq!(
        jcal::to_jcal(r).unwrap(),
        r#"{"rscale":"HEBREW","freq":"YEARLY","bymonth":["5L",6],"bymonthday":8,"skip":"FORWARD"}"#
    );
    assert_eq!(jcal::from_jcal(&jcal::to_jcal(r).unwrap()).unwrap(), r);
    assert!(jcal::from_jcal(r#"{"freq":"YEARLY","bymonth":"6"}"#).is_err());
    assert_eq!(
        xcal::from_xcal(&xcal::to_xcal(r).unwrap()).unwrap(),
        "RSCALE=HEBREW;FREQ=YEARLY;BYMONTHDAY=8;BYMONTH=5L,6;SKIP=FORWARD"
    );
}

/// Case is preserved for freq / wkst values (RFC 7265 §3.6.10); keys are
/// lowercase in jCal and must be lowercase on input.
#[test]
fn case_rules() {
    assert_eq!(
        jcal::to_jcal("freq=weekly;wkst=su").unwrap(),
        r#"{"freq":"weekly","wkst":"su"}"#
    );
    assert!(jcal::from_jcal(r#"{"FREQ":"YEARLY"}"#).is_err());
    assert_eq!(
        jcal::from_jcal(r#"{"freq":"weekly","wkst":"su"}"#).unwrap(),
        "FREQ=weekly;WKST=su"
    );
}

/// Every RFC 5545 and RFC 7529 fixture rule round-trips iCalendar -> jCal
/// -> iCalendar and iCalendar -> xCal -> iCalendar to the same Rule.
#[test]
fn fixture_rules_round_trip() {
    let mut rules = Vec::new();
    for fx in [
        include_str!("fixtures/rfc5545_examples.txt"),
        include_str!("fixtures/rfc7529_examples.txt"),
    ] {
        for e in common::load_examples(fx) {
            for l in e.lines.iter().filter(|l| l.starts_with("RRULE:")) {
                rules.push(l["RRULE:".len()..].to_string());
            }
        }
    }
    assert!(rules.len() >= 45, "{}", rules.len());
    for r in rules {
        let rule = Rule::parse(&r).unwrap();
        let via_j = jcal::from_jcal(&jcal::to_jcal(&r).unwrap()).unwrap();
        assert_eq!(via_j, r, "jCal string round trip");
        let via_x = xcal::from_xcal(&xcal::to_xcal(&r).unwrap()).unwrap();
        assert_eq!(Rule::parse(&via_x).unwrap(), rule, "xCal round trip of {r}");
    }
}

#[test]
fn rejects_bad_input() {
    for bad in [
        r#"{"freq":"YEARLY","count":"5"}"#,
        r#"{"freq":"YEARLY","count":5.0}"#,
        r#"{"freq":"YEARLY","until":"20131001"}"#,
        r#"{"freq":"YEARLY","until":"2013-10"}"#,
        r#"{"freq":"YEARLY","byday":[1]}"#,
        r#"{"freq":"YEARLY","bogus":1}"#,
        r#"{"freq":"YEARLY","skip":"FORWARD"}"#,
        r#"[1,2"#,
    ] {
        assert!(jcal::from_jcal(bad).is_err(), "{bad}");
    }
    for bad in [
        "<recur><freq>YEARLY</freq><bogus>1</bogus></recur>",
        "<rrule><freq>YEARLY</freq></rrule>",
        "<recur><freq>YEARLY</freq><freq>DAILY</freq></recur>",
        "<recur><freq>YEARLY</freq></recur>trailing",
    ] {
        assert!(xcal::from_xcal(bad).is_err(), "{bad}");
    }
    assert_eq!(
        xcal::from_xcal(&format!(
            "<x:recur xmlns:x=\"{}\"><x:freq>DAILY</x:freq></x:recur>",
            xcal::NS
        ))
        .unwrap(),
        "FREQ=DAILY"
    );
}
