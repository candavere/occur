// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The end-state API cleanup (CHANGELOG "Unreleased (end state)"): auto
//! traits of the iterators, `Error::kind`, `FromStr` and canonical equality
//! for `Rule`, an exhaustive `Weekday`, and cancelled overrides
//! (ADR-0036, ADR-0037).

use core::iter::FusedIterator;
use occur::builder::Rule;
use occur::civil::Weekday;
use occur::query::{Instances, Iter, RevIter, SetIter};
use occur::sets::{Override, Range, RecurrenceSet};
use occur::sets::{Stamp, parse_dtstart};
use occur::{Error, ErrorKind};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn assert_traits<T: Send + Sync + core::fmt::Debug + FusedIterator>() {}

/// Compile-time: every public iterator is `Send + Sync + Debug` and fused.
#[test]
fn iterators_are_send_sync_debug_fused() {
    assert_traits::<Iter>();
    assert_traits::<Instances>();
    assert_traits::<SetIter>();
    assert_traits::<RevIter>();
    assert_traits::<occur::query::InstancesRev>();
    fn send_sync<T: Send + Sync>() {}
    send_sync::<RecurrenceSet>();
    send_sync::<Rule>();
    send_sync::<Error>();
}

/// Fused at run time too: `None` stays `None`.
#[test]
fn iterators_stay_exhausted() {
    let s = RecurrenceSet::parse(
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=2\nRDATE:20250110T090000",
    )
    .unwrap();
    let mut it = s.iter().unwrap();
    assert_eq!(it.by_ref().count(), 3);
    assert!(it.next().is_none() && it.next().is_none());
    let mut r = s.iter_rev().unwrap();
    assert_eq!(r.by_ref().count(), 3);
    assert!(r.next().is_none() && r.next().is_none());
    // The lazily merged reverse form (no COUNT).
    let u = RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE:FREQ=DAILY;UNTIL=20250103T090000")
        .unwrap();
    let mut r = u.iter_rev().unwrap();
    assert_eq!(r.by_ref().count(), 3);
    assert!(r.next().is_none());
    assert!(format!("{r:?}").starts_with("RevIter"));
}

#[test]
fn error_kind() {
    let k = |r: Result<RecurrenceSet, Error>| r.unwrap_err().kind();
    assert_eq!(
        Rule::parse("FREQ=NOPE").unwrap_err().kind(),
        ErrorKind::Rule
    );
    assert_eq!(k(RecurrenceSet::parse("DTSTART:2025")), ErrorKind::Value);
    assert_eq!(
        k(RecurrenceSet::parse(
            "DTSTART:20250101T000000\nRRULE:RSCALE=HEBREW;FREQ=YEARLY"
        )),
        ErrorKind::Unsupported
    );
    let s = RecurrenceSet::parse("DTSTART:20250101T000000\nRRULE:FREQ=DAILY").unwrap();
    assert_eq!(s.iter_rev().unwrap_err().kind(), ErrorKind::Unbounded);
    let e = Error::StepBudgetExceeded { steps: 1 };
    assert_eq!(e.kind(), ErrorKind::StepBudgetExceeded);
    assert_eq!(ErrorKind::OutOfRange.as_str(), "out-of-range");
    assert_eq!(ErrorKind::Rule.to_string(), "rule");
}

#[test]
fn rule_from_str_and_display() {
    let r: Rule = "FREQ=WEEKLY;BYDAY=TU,MO;COUNT=4".parse().unwrap();
    assert_eq!(r.to_string(), "FREQ=WEEKLY;COUNT=4;BYDAY=MO,TU");
    assert_eq!(r.to_string().parse::<Rule>().unwrap(), r);
    assert!("FREQ=WEEKLY;;COUNT=4".parse::<Rule>().is_err());
}

fn hash_of<T: Hash>(v: &T) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// Equality and hashing are canonical: part order, list order, repeated
/// list values and the letter case of RSCALE and of keywords do not matter.
#[test]
fn rule_equality_is_canonical() {
    let a = Rule::parse("RSCALE=hebrew;FREQ=YEARLY;BYMONTH=5L,1;BYMONTHDAY=8").unwrap();
    let b = Rule::parse("bymonthday=8;bymonth=1,5L,1;freq=yearly;rscale=HEBREW").unwrap();
    assert_eq!(a, b);
    assert_eq!(hash_of(&a), hash_of(&b));
    // The name is kept as written.
    assert_eq!(a.rscale(), Some("hebrew"));
    assert_eq!(b.rscale(), Some("HEBREW"));
    let c = Rule::parse("FREQ=DAILY;INTERVAL=1").unwrap();
    let d = Rule::parse("FREQ=DAILY").unwrap();
    assert_eq!(c, d);
    assert_ne!(c, Rule::parse("FREQ=DAILY;INTERVAL=2").unwrap());
    assert_ne!(
        Rule::parse("RSCALE=GREGORIAN;FREQ=DAILY").unwrap(),
        Rule::parse("FREQ=DAILY").unwrap()
    );
}

/// `Weekday` is not `#[non_exhaustive]`: a match on it needs no wildcard.
#[test]
fn weekday_match_is_exhaustive() {
    let weekend = |d: Weekday| match d {
        Weekday::Mo | Weekday::Tu | Weekday::We | Weekday::Th | Weekday::Fr => false,
        Weekday::Sa | Weekday::Su => true,
    };
    assert_eq!(Weekday::ALL.iter().filter(|d| weekend(**d)).count(), 2);
}

fn daily() -> RecurrenceSet {
    RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=5").unwrap()
}

fn st(s: &str) -> Stamp {
    parse_dtstart(s).unwrap()
}

/// `Override::cancelled` removes one instance (RFC 5545 §3.8.1.11
/// STATUS:CANCELLED on an overriding component), in every access path.
#[test]
fn cancelled_override_removes_the_instance() {
    let o = Override::cancelled(st("20250103T090000"));
    assert!(o.is_cancelled());
    assert_eq!(o.start(), None);
    assert_eq!(o.range(), Range::ThisInstance);
    let s = daily().with_override(o).unwrap();
    let got: Vec<String> = s.iter().unwrap().map(|o| o.to_string()).collect();
    assert_eq!(
        got,
        [
            "2025-01-01T09:00:00",
            "2025-01-02T09:00:00",
            "2025-01-04T09:00:00",
            "2025-01-05T09:00:00"
        ]
    );
    assert_eq!(s.instances().unwrap().count(), 4);
    let between = s
        .between(&st("20250101T000000"), &st("20250110T000000"))
        .unwrap();
    assert_eq!(between.len(), 4);
    assert!(!s.contains(&st("20250103T090000")).unwrap());
    assert_eq!(
        s.nth(2).unwrap().unwrap().to_string(),
        "2025-01-04T09:00:00"
    );
    assert_eq!(s.iter_rev().unwrap().count(), 4);
    // The RECURRENCE-ID must still identify an instance of the set.
    assert!(
        daily()
            .with_override(Override::cancelled(st("20250103T100000")))
            .is_err()
    );
    // A cancelled and a moved override together.
    let s = daily()
        .with_override(Override::cancelled(st("20250102T090000")))
        .unwrap()
        .with_override(Override::new(
            st("20250104T090000"),
            st("20250104T120000"),
            Range::ThisInstance,
        ))
        .unwrap();
    let got: Vec<(String, String)> = s
        .instances()
        .unwrap()
        .map(|i| (i.start().to_string(), i.recurrence_id().to_string()))
        .collect();
    assert_eq!(got.len(), 4);
    assert_eq!(
        got[2],
        (
            "2025-01-04T12:00:00".to_string(),
            "2025-01-04T09:00:00".to_string()
        )
    );
}

/// `RecurrenceSet::from_parts` runs the parser's checks and gives the same
/// set as parsing.
#[test]
fn from_parts_matches_parse() {
    use occur::options::{MultipleRrules, Options};
    let parsed = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:20250307T090000\nRRULE:FREQ=DAILY;COUNT=4\n\
         RDATE:20250320T130000Z\nEXDATE;TZID=America/New_York:20250308T090000",
    )
    .unwrap();
    let built = RecurrenceSet::from_parts(
        parsed.dtstart().clone(),
        parsed.rrules().to_vec(),
        parsed.rdates().to_vec(),
        parsed.exdates().to_vec(),
        vec![],
        Options::default(),
    )
    .unwrap();
    let a: Vec<String> = parsed.iter().unwrap().map(|o| o.to_string()).collect();
    let b: Vec<String> = built.iter().unwrap().map(|o| o.to_string()).collect();
    assert_eq!(a, b);
    assert_eq!(a.len(), 4);
    let two = vec![
        Rule::parse("FREQ=DAILY;COUNT=2").unwrap(),
        Rule::parse("FREQ=WEEKLY;COUNT=2").unwrap(),
    ];
    // Two RRULEs need the opt-in, as in parsing.
    assert!(
        RecurrenceSet::from_parts(
            st("20250101T090000"),
            two.clone(),
            vec![],
            vec![],
            vec![],
            Options::default()
        )
        .is_err()
    );
    assert!(
        RecurrenceSet::from_parts(
            st("20250101T090000"),
            two,
            vec![],
            vec![],
            vec![],
            Options::default().with_multiple_rrules(MultipleRrules::Union)
        )
        .is_ok()
    );
    // Value types are checked, and overrides are checked in order.
    assert!(
        RecurrenceSet::from_parts(
            st("20250101T090000"),
            vec![],
            vec![st("VALUE=DATE:20250102")],
            vec![],
            vec![],
            Options::default()
        )
        .is_err()
    );
    let s = RecurrenceSet::from_parts(
        st("20250101T090000"),
        vec![Rule::parse("FREQ=DAILY;COUNT=5").unwrap()],
        vec![],
        vec![],
        vec![Override::cancelled(st("20250102T090000"))],
        Options::default(),
    )
    .unwrap();
    assert_eq!(s.iter().unwrap().count(), 4);
    assert_eq!(s.overrides().len(), 1);
}

/// `to_ics_lines` reads back to an equal set.
#[test]
fn to_ics_lines_round_trips() {
    for text in [
        "DTSTART;TZID=America/New_York:20250307T090000\nRRULE:FREQ=WEEKLY;BYDAY=FR,MO;COUNT=6\n\
         RDATE:20250320T130000Z,20250321T130000Z\nEXDATE;TZID=America/New_York:20250310T090000",
        "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-1;UNTIL=20251231\n\
         EXDATE;VALUE=DATE:20250131",
        "DTSTART:20250101T090000\nRDATE:20250105T090000",
        "DTSTART:20250101T090000Z\nRRULE:FREQ=HOURLY;INTERVAL=5;COUNT=3",
    ] {
        let a = RecurrenceSet::parse(text).unwrap();
        let lines = a.to_ics_lines().unwrap();
        let b = RecurrenceSet::parse(&lines.join("\n")).unwrap();
        assert_eq!(a.dtstart(), b.dtstart(), "{lines:?}");
        assert_eq!(a.rrules(), b.rrules(), "{lines:?}");
        assert_eq!(a.rdates(), b.rdates(), "{lines:?}");
        assert_eq!(a.exdates(), b.exdates(), "{lines:?}");
        let x: Vec<String> = a.iter().unwrap().map(|o| o.to_string()).collect();
        let y: Vec<String> = b.iter().unwrap().map(|o| o.to_string()).collect();
        assert_eq!(x, y);
    }
    let a = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:20250307T090000\nRRULE:FREQ=WEEKLY;BYDAY=FR,MO;COUNT=6",
    )
    .unwrap();
    assert_eq!(
        a.to_ics_lines().unwrap(),
        [
            "DTSTART;TZID=America/New_York:20250307T090000",
            "RRULE:FREQ=WEEKLY;COUNT=6;BYDAY=MO,FR"
        ]
    );
}

/// `Options::with_unknown_properties(UnknownProperties::Ignore)` skips
/// other properties; the default rejects them; EXRULE is never skipped.
#[test]
fn unknown_properties_policy() {
    use occur::options::{Options, UnknownProperties};
    let text = "BEGIN:VEVENT\nUID:standup-1\nSUMMARY:Standup\n\
                DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=3\nX-FOO:bar\nEND:VEVENT";
    assert_eq!(
        Options::default().unknown_properties(),
        UnknownProperties::Reject
    );
    assert_eq!(
        RecurrenceSet::parse(text).unwrap_err().kind(),
        ErrorKind::Value
    );
    let opts = Options::default().with_unknown_properties(UnknownProperties::Ignore);
    let s = RecurrenceSet::parse_with(text, &opts).unwrap();
    assert_eq!(s.iter().unwrap().count(), 3);
    assert!(
        RecurrenceSet::parse_with(
            "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=3\nEXRULE:FREQ=DAILY;COUNT=1",
            &opts
        )
        .is_err()
    );
    // A malformed known property is still an error.
    assert!(RecurrenceSet::parse_with("DTSTART:2025\nSUMMARY:x", &opts).is_err());
}

fn moved_set() -> RecurrenceSet {
    daily()
        .with_override(Override::new(
            st("20250102T090000"),
            st("20250106T090000"),
            Range::ThisInstance,
        ))
        .unwrap()
}

/// `between_instances`, `nth_instance` and `instances_rev` keep each
/// instance's RECURRENCE-ID and agree with `instances`.
#[test]
fn instance_access_keeps_recurrence_id() {
    for s in [daily(), moved_set()] {
        let all: Vec<_> = s.instances().unwrap().collect();
        let n = u64::try_from(all.len()).unwrap();
        for (i, x) in all.iter().enumerate() {
            let got = s.nth_instance(u64::try_from(i).unwrap()).unwrap().unwrap();
            assert_eq!(&got, x);
            assert_eq!(
                s.nth(u64::try_from(i).unwrap()).unwrap().as_ref(),
                Some(x.start())
            );
        }
        assert_eq!(s.nth_instance(n).unwrap(), None);
        let window = s
            .between_instances(&st("20250102T000000"), &st("20250107T000000"))
            .unwrap();
        let want: Vec<_> = all
            .iter()
            .filter(|i| {
                let k = i.start().key();
                k >= st("20250102T000000").to_occurrence().unwrap().key()
                    && k < st("20250107T000000").to_occurrence().unwrap().key()
            })
            .cloned()
            .collect();
        assert_eq!(window, want);
        let mut rev: Vec<_> = s.instances_rev().unwrap().collect();
        rev.reverse();
        assert_eq!(rev, all);
        let cut = st("20250104T090000");
        let ck = cut.to_occurrence().unwrap().key();
        let mut from: Vec<_> = s.instances_rev_from(&cut).unwrap().collect();
        from.reverse();
        let want: Vec<_> = all
            .iter()
            .filter(|i| i.start().key() < ck)
            .cloned()
            .collect();
        assert_eq!(from, want);
    }
    let s = moved_set();
    let last = s.nth_instance(4).unwrap().unwrap();
    assert!(last.is_moved());
    assert_eq!(last.start().to_string(), "2025-01-06T09:00:00");
    assert_eq!(last.recurrence_id().to_string(), "2025-01-02T09:00:00");
    let unbounded = RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE:FREQ=DAILY").unwrap();
    assert_eq!(
        unbounded.instances_rev().unwrap_err().kind(),
        ErrorKind::Unbounded
    );
}

/// The value types implement `Eq + Hash`, and equal values hash equally,
/// including zoned values whose zones are equal under jiff's alias
/// resolution.
#[test]
fn value_types_are_eq_and_hash() {
    fn eq_hash<T: Eq + Hash>() {}
    eq_hash::<Stamp>();
    eq_hash::<occur::sets::Kind>();
    eq_hash::<occur::Occurrence>();
    eq_hash::<occur::query::Nth>();
    eq_hash::<occur::sets::Instance>();
    eq_hash::<Override>();
    eq_hash::<Range>();

    let a = parse_dtstart("DTSTART;TZID=America/New_York:20250301T090000").unwrap();
    let b = parse_dtstart("DTSTART;TZID=US/Eastern:20250301T090000").unwrap();
    if a == b {
        assert_eq!(hash_of(&a), hash_of(&b));
        assert_eq!(hash_of(&a.kind()), hash_of(&b.kind()));
    }
    let c = parse_dtstart("DTSTART;TZID=Europe/Paris:20250301T090000").unwrap();
    assert_ne!(a, c);

    // Occurrences dedup in a HashSet; instances and Nth hash consistently.
    let set = RecurrenceSet::parse(
        "DTSTART;TZID=America/New_York:20250301T090000\nRRULE:FREQ=DAILY;COUNT=3\n\
         RDATE;TZID=America/New_York:20250302T090000",
    )
    .unwrap();
    let all: Vec<occur::Occurrence> = set.iter().unwrap().collect();
    let uniq: std::collections::HashSet<_> = all.iter().cloned().collect();
    assert_eq!(uniq.len(), all.len());
    let n1 = set.nth_or_end(1).unwrap();
    assert_eq!(n1, set.nth_or_end(1).unwrap());
    assert_eq!(hash_of(&n1), hash_of(&set.nth_or_end(1).unwrap()));
    let i = set.nth_instance(1).unwrap().unwrap();
    assert_eq!(hash_of(&i), hash_of(&set.nth_instance(1).unwrap().unwrap()));
}
