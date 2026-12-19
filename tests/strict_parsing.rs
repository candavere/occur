// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! ADR-0029: the parser and codec leaks closed
//! in one pass. Each test names the leak it pins.

use occur::builder::{ByDay, Freq, Rule};
use occur::civil::Weekday;
use occur::sets::RecurrenceSet;
use occur::spec::codec::RecurParts;

/// Issue #7: a date-only DTSTART must declare VALUE=DATE, with an
/// actionable diagnostic for the omitted parameter.
#[test]
fn date_only_dtstart_requires_value_date() {
    let expected = "invalid value: DTSTART date-only value '20261207' requires VALUE=DATE; \
                    use 'DTSTART;VALUE=DATE:20261207'";
    let e = RecurrenceSet::parse("DTSTART:20261207\nRRULE:FREQ=WEEKLY;BYDAY=MO").unwrap_err();
    assert_eq!(e.to_string(), expected);
    assert_eq!(e.kind(), occur::ErrorKind::Value);
    assert_eq!(e.details().property, Some("DTSTART"));
    assert_eq!(e.details().rfc.as_deref(), Some("RFC 5545 §3.2.20"));

    for start in ["20261207", "DTSTART:20261207", "dtstart:20261207"] {
        let e = occur::sets::parse_dtstart(start).unwrap_err();
        assert_eq!(e.to_string(), expected);
    }
    let e = occur::next("FREQ=WEEKLY;BYDAY=MO", "20261207", 3).unwrap_err();
    assert_eq!(e.to_string(), expected);
}

/// The missing-VALUE hint applies only to valid dates without a TZID or
/// explicit value type; other malformed starts keep their own errors.
#[test]
fn date_only_dtstart_hint_is_targeted() {
    for start in [
        "DTSTART:20260230",
        "DTSTART:2026120",
        "DTSTART:2026120x",
        "DTSTART:20261207Z",
        "DTSTART:20261207T",
        "DTSTART;VALUE=DATE-TIME:20261207",
        "DTSTART;VALUE=UNKNOWN:20261207",
        "DTSTART;TZID=America/Chicago:20261207",
        "DTSTART;VALUE=DATE;TZID=America/Chicago:20261207",
    ] {
        let e = occur::sets::parse_dtstart(start).unwrap_err();
        assert!(
            !e.to_string().contains("requires VALUE=DATE"),
            "{start}: {e}"
        );
    }
}

/// `RRULE:` is a property name, and property names are case-insensitive
/// (RFC 5545 §3.1). 0.1.1 stripped only the upper-case form, so
/// `rrule:FREQ=DAILY` failed with "rule part 'rrule:FREQ' ...".
#[test]
fn rrule_prefix_is_case_insensitive() {
    let want = Rule::parse("FREQ=DAILY;COUNT=2").unwrap();
    for s in [
        "RRULE:FREQ=DAILY;COUNT=2",
        "rrule:FREQ=DAILY;COUNT=2",
        "RRule:FREQ=DAILY;COUNT=2",
        "  rRuLe:FREQ=DAILY;COUNT=2  ",
    ] {
        assert_eq!(Rule::parse(s).unwrap(), want, "{s}");
        assert_eq!(
            RecurParts::from_ical(s).unwrap().to_rule().unwrap(),
            want,
            "{s}"
        );
    }
    // Only one prefix is stripped, and only at the start.
    assert!(Rule::parse("RRULE:RRULE:FREQ=DAILY").is_err());
}

/// RDATE and EXDATE values are `value *("," value)` (RFC 5545 §3.8.5.1,
/// §3.8.5.2). 0.1.1 dropped empty tokens, so `RDATE:a,,b` and a trailing
/// comma parsed.
#[test]
fn empty_rdate_and_exdate_tokens_are_rejected() {
    let ok = "DTSTART:20250101T090000\nRDATE:20250102T090000,20250103T090000";
    assert_eq!(RecurrenceSet::parse(ok).unwrap().iter().unwrap().count(), 3);
    for bad in [
        "DTSTART:20250101T090000\nRDATE:20250102T090000,,20250103T090000",
        "DTSTART:20250101T090000\nRDATE:20250102T090000,",
        "DTSTART:20250101T090000\nRDATE:,20250102T090000",
        "DTSTART:20250101T090000\nRDATE:",
        "DTSTART:20250101T090000\nEXDATE:20250101T090000,",
        "DTSTART:20250101T090000\nEXDATE:",
        "DTSTART;VALUE=DATE:20250101\nRDATE;VALUE=DATE:20250102,,20250103",
        "DTSTART:20250101T090000\nRDATE;VALUE=PERIOD:20250102T090000/PT1H,",
    ] {
        assert!(RecurrenceSet::parse(bad).is_err(), "{bad}");
    }
}

/// RRULE lines are split with the content-line parser, so a ':' inside a
/// quoted parameter value is not taken as the value separator (RFC 5545
/// §3.1). 0.1.1 split at the first ':' and read `b":FREQ=...` as the rule.
#[test]
fn rrule_line_uses_the_content_line_parser() {
    let s =
        RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE;X-NOTE=\"a:b\":FREQ=DAILY;COUNT=2")
            .unwrap();
    assert_eq!(s.iter().unwrap().count(), 2);
    assert_eq!(s.rrules()[0], Rule::parse("FREQ=DAILY;COUNT=2").unwrap());
    // A line with no ':' at all is still an error.
    assert!(RecurrenceSet::parse("DTSTART:20250101T090000\nRRULE;FREQ=DAILY").is_err());
}

const OBS: &str = "BEGIN:STANDARD
DTSTART:19701025T030000
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU
TZOFFSETFROM:+0200
TZOFFSETTO:+0100
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:19700329T020000
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU
TZOFFSETFROM:+0100
TZOFFSETTO:+0200
END:DAYLIGHT";

fn with_vtz(tzid_lines: &str, extra_obs_line: &str) -> String {
    let obs = OBS.replacen(
        "TZOFFSETTO:+0100\n",
        &format!("TZOFFSETTO:+0100\n{extra_obs_line}"),
        1,
    );
    format!(
        "BEGIN:VTIMEZONE\n{tzid_lines}\n{obs}\nEND:VTIMEZONE\n\
         DTSTART;TZID=Custom/Europe:20250101T090000\nRRULE:FREQ=DAILY;COUNT=2"
    )
}

/// The VTIMEZONE itself parses (the control for the two tests below).
#[test]
fn vtimezone_control_parses() {
    let s = RecurrenceSet::parse(&with_vtz("TZID:Custom/Europe", "")).unwrap();
    assert_eq!(s.iter().unwrap().count(), 2);
    // An X- parameter and VALUE=DATE-TIME on an observance RDATE are fine.
    let s = RecurrenceSet::parse(&with_vtz(
        "TZID:Custom/Europe",
        "RDATE;VALUE=DATE-TIME;X-A=1:19691026T030000\n",
    ))
    .unwrap();
    assert_eq!(s.iter().unwrap().count(), 2);
}

/// An empty `TZID:` names no zone; 0.1.1 accepted it and registered the
/// zone under "". A second TZID is ambiguous and is rejected too.
#[test]
fn empty_or_repeated_vtimezone_tzid_is_rejected() {
    assert!(RecurrenceSet::parse(&with_vtz("TZID:", "")).is_err());
    // Directly, so the error is the TZID check and not a failed lookup.
    let lines = |tzid: &str| -> Vec<String> {
        core::iter::once(tzid.to_string())
            .chain(OBS.lines().map(str::to_string))
            .collect()
    };
    assert!(occur::spec::vtimezone::VTimeZone::parse_lines(&lines("TZID:Custom/Europe")).is_ok());
    let e = occur::spec::vtimezone::VTimeZone::parse_lines(&lines("TZID:")).unwrap_err();
    assert!(e.to_string().contains("TZID is empty"), "{e}");
    assert!(RecurrenceSet::parse(&with_vtz("TZID:Custom/Europe\nTZID:Custom/Europe", "")).is_err());
}

/// An observance RDATE or EXDATE is a list of local DATE-TIME values
/// (§3.6.5). 0.1.1 ignored the parameters, so `VALUE=PERIOD`, `VALUE=DATE`
/// and `TZID=` were silently read as local DATE-TIMEs.
#[test]
fn invalid_observance_rdate_exdate_params_are_rejected() {
    for line in [
        "RDATE;TZID=Europe/Paris:19691026T030000\n",
        "RDATE;VALUE=DATE:19691026\n",
        "RDATE;VALUE=PERIOD:19691026T030000/PT1H\n",
        "RDATE;FOO=BAR:19691026T030000\n",
        "EXDATE;TZID=Europe/Paris:19701025T030000\n",
        "EXDATE;VALUE=DATE:19701025\n",
    ] {
        assert!(
            RecurrenceSet::parse(&with_vtz("TZID:Custom/Europe", line)).is_err(),
            "{line}"
        );
    }
}

/// BYDAY is kept in one canonical order (weekday, then plain before
/// ordinals, then ordinals ascending), so equal rules compare equal and
/// print the same.
#[test]
fn by_day_is_sorted_canonically() {
    let a = Rule::parse("FREQ=MONTHLY;BYDAY=FR,-1MO,MO,2MO").unwrap();
    let b = Rule::parse("FREQ=MONTHLY;BYDAY=2MO,MO,FR,-1MO").unwrap();
    assert_eq!(a, b);
    assert_eq!(a.to_string(), "FREQ=MONTHLY;BYDAY=MO,-1MO,2MO,FR");
    let built = Rule::builder(Freq::Monthly)
        .by_day(&[
            ByDay::every(Weekday::Fr),
            ByDay::nth(2, Weekday::Mo).unwrap(),
            ByDay::every(Weekday::Mo),
            ByDay::nth(-1, Weekday::Mo).unwrap(),
        ])
        .build()
        .unwrap();
    assert_eq!(built, a);
}

/// A BYSETPOS value out of range is reported as BYSETPOS. 0.1.1 said
/// "BYYEARDAY or BYSETPOS out of range" from the value check and
/// "BYYEARDAY out of range for <calendar>" from `check_calendar_ranges`.
#[test]
fn by_set_pos_error_names_by_set_pos() {
    for s in [
        "FREQ=YEARLY;BYMONTH=1;BYSETPOS=1000",
        "RSCALE=GREGORIAN;FREQ=YEARLY;BYMONTH=1;BYSETPOS=1000",
    ] {
        let e = Rule::parse(s).unwrap_err().to_string();
        assert!(e.contains("BYSETPOS"), "{s}: {e}");
        assert!(!e.contains("BYYEARDAY"), "{s}: {e}");
    }
    let e = Rule::parse("FREQ=YEARLY;BYYEARDAY=1000")
        .unwrap_err()
        .to_string();
    assert!(e.contains("BYYEARDAY") && !e.contains("BYSETPOS"), "{e}");
}
