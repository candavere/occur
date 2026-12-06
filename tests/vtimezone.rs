// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! VTIMEZONE compilation (ADR-0035) and TZID resolution (ADR-0028).

mod common;
use common::{agree, strs};
use jiff::Timestamp;
use occur::sets::RecurrenceSet;
use occur::spec::vtimezone::VTimeZone;

/// RFC 5545 §3.6.5, first example ("all the time zone rules for New York
/// City since April 30, 1967 at 03:00:00 EDT"), transcribed verbatim
/// except that TZID is renamed so the compiled table is used instead of
/// the bundled IANA zone.
const NY_FULL: &str = "BEGIN:VTIMEZONE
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

fn compile(block: &str) -> jiff::tz::TimeZone {
    let lines: Vec<String> = block.lines().map(str::to_string).collect();
    VTimeZone::parse_lines(&lines[1..lines.len() - 1])
        .unwrap()
        .compile()
        .unwrap()
}

/// The compiled RFC example and the bundled tzdb agree on the UTC offset
/// at every hour from the example's first onset through 2040.
#[test]
fn rfc_example_matches_tzdb() {
    let custom = compile(NY_FULL);
    let iana = occur::tz::lookup("America/New_York").unwrap();
    // First onset: 1967-04-30 02:00 EST = 07:00 UTC.
    let start = "1967-04-30T07:00:00Z"
        .parse::<Timestamp>()
        .unwrap()
        .as_second();
    let end = "2040-01-01T00:00:00Z"
        .parse::<Timestamp>()
        .unwrap()
        .as_second();
    let mut t = start;
    let mut checked = 0;
    while t < end {
        let ts = Timestamp::from_second(t).unwrap();
        assert_eq!(custom.to_offset(ts), iana.to_offset(ts), "at {ts}");
        t += 3600;
        checked += 1;
    }
    assert!(checked > 600_000);
}

/// Gap and fold resolution through a compiled zone are the same API as
/// through tzdb (ADR-0005, ADR-0006): the dateutil #1425 rule.
#[test]
fn gap_and_fold_through_vtimezone() {
    let iana = agree(
        "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5",
        10,
    );
    let text = format!(
        "{NY_FULL}\nDTSTART;TZID=Custom/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5"
    );
    let custom = agree(&text, 10);
    assert_eq!(custom, iana);
    let text = format!(
        "{NY_FULL}\nDTSTART;TZID=Custom/New_York:20251102T000000\nRRULE:FREQ=HOURLY;COUNT=4"
    );
    assert_eq!(
        agree(&text, 10),
        strs(&[
            "2025-11-02T00:00:00-04:00",
            "2025-11-02T01:00:00-04:00",
            "2025-11-02T02:00:00-05:00",
            "2025-11-02T03:00:00-05:00",
        ])
    );
}

/// RFC 5545 §3.6.5 fictitious zone whose Daylight rule ends in 1998:
/// afterwards the zone stays on -05:00.
#[test]
fn fictitious_zone_daylight_ends() {
    let z = compile(
        "BEGIN:VTIMEZONE
TZID:Fictitious
LAST-MODIFIED:19870101T000000Z
BEGIN:STANDARD
DTSTART:19671029T020000
RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=10
TZOFFSETFROM:-0400
TZOFFSETTO:-0500
TZNAME:EST
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:19870405T020000
RRULE:FREQ=YEARLY;BYDAY=1SU;BYMONTH=4;UNTIL=19980404T070000Z
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
TZNAME:EDT
END:DAYLIGHT
END:VTIMEZONE",
    );
    let at = |s: &str| z.to_offset(s.parse::<Timestamp>().unwrap()).seconds();
    // 1997-07-01 is in the last Daylight period; 1998-07-01 is not.
    assert_eq!(at("1997-07-01T12:00:00Z"), -4 * 3600);
    assert_eq!(at("1998-07-01T12:00:00Z"), -5 * 3600);
    assert_eq!(at("2030-07-01T12:00:00Z"), -5 * 3600);
}

/// An IANA TZID always resolves through the bundled tzdb, even if the input
/// carries a (here deliberately wrong) VTIMEZONE of the same name.
#[test]
fn iana_name_wins() {
    let text = "BEGIN:VTIMEZONE
TZID:America/New_York
BEGIN:STANDARD
DTSTART:19700101T000000
TZOFFSETFROM:+0100
TZOFFSETTO:+0100
END:STANDARD
END:VTIMEZONE
DTSTART;TZID=America/New_York:20250107T090000
RRULE:FREQ=DAILY;COUNT=1";
    assert_eq!(agree(text, 2), strs(&["2025-01-07T09:00:00-05:00"]));
}

/// A "/"-prefixed TZID (§3.2.19 globally unique identifier) finds its
/// VTIMEZONE; an undefined non-IANA TZID is an error.
#[test]
fn tzid_resolution() {
    let text = format!(
        "{}\nDTSTART;TZID=/Custom/New_York:20250107T090000\nRRULE:FREQ=DAILY;COUNT=1",
        NY_FULL.replace("TZID:Custom/New_York", "TZID:/Custom/New_York")
    );
    assert_eq!(agree(&text, 2), strs(&["2025-01-07T09:00:00-05:00"]));
    assert!(RecurrenceSet::parse("DTSTART;TZID=Nowhere/Else:20250107T090000").is_err());
}

#[test]
fn malformed_vtimezones() {
    for bad in [
        "BEGIN:VTIMEZONE\nTZID:X\nEND:VTIMEZONE",
        "BEGIN:VTIMEZONE\nTZID:X\nBEGIN:STANDARD\nDTSTART:19700101T000000\nTZOFFSETFROM:+0100\nEND:STANDARD\nEND:VTIMEZONE",
        "BEGIN:VTIMEZONE\nTZID:X\nBEGIN:STANDARD\nDTSTART:19700101T000000\nTZOFFSETFROM:+0100\nTZOFFSETTO:-0000\nEND:STANDARD\nEND:VTIMEZONE",
        "BEGIN:VTIMEZONE\nTZID:X\nBEGIN:STANDARD\nDTSTART:19700101T000000\nRRULE:FREQ=YEARLY;UNTIL=19800101T000000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0000\nEND:STANDARD\nEND:VTIMEZONE",
        "BEGIN:VTIMEZONE\nBEGIN:STANDARD\nDTSTART:19700101T000000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0000\nEND:STANDARD\nEND:VTIMEZONE",
    ] {
        let lines: Vec<String> = bad.lines().map(str::to_string).collect();
        let r = VTimeZone::parse_lines(&lines[1..lines.len() - 1]).and_then(|v| v.compile());
        assert!(r.is_err(), "{bad}");
    }
}

/// EXDATE in an observance removes that onset (RFC 5545 §3.8.5.1
/// conformance text).
#[test]
fn observance_exdate() {
    let z = compile(
        "BEGIN:VTIMEZONE
TZID:Ex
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
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
END:DAYLIGHT
END:VTIMEZONE",
    );
    let at = |s: &str| z.to_offset(s.parse::<Timestamp>().unwrap()).seconds();
    assert_eq!(at("2021-07-01T12:00:00Z"), -4 * 3600);
    assert_eq!(at("2022-07-01T12:00:00Z"), -5 * 3600);
    assert_eq!(at("2023-07-01T12:00:00Z"), -4 * 3600);
}
