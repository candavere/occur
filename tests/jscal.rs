// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RFC 8984 §4.3.3 RecurrenceRule codec (end state, build step 4): round
//! trips, the member mapping, strict rejection, and expansion of a decoded
//! rule under `Compat::rfc8984`.

use occur::builder::Rule;
use occur::options::{Compat, Options};
use occur::sets::{RecurrenceSet, parse_dtstart};
use occur::spec::codec::jcal::Json;
use occur::spec::codec::jscal::{
    from_jscal, from_jscal_json, to_jscal, to_jscal_json, to_jscal_json_for,
};

#[test]
fn round_trips() {
    for r in [
        "FREQ=DAILY",
        "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE,FR;WKST=SU",
        "FREQ=MONTHLY;COUNT=10;BYDAY=1FR,-1FR",
        "FREQ=MONTHLY;BYMONTHDAY=-1,1,15;BYSETPOS=-1",
        "FREQ=YEARLY;UNTIL=20301231T235959;BYMONTH=2;BYMONTHDAY=29",
        "FREQ=YEARLY;UNTIL=20301231;BYYEARDAY=1,100,-1",
        "FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO",
        "FREQ=HOURLY;BYSECOND=0,30;BYMINUTE=15,45;BYHOUR=9,10",
        "RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=8;SKIP=FORWARD",
        "RSCALE=GREGORIAN;FREQ=MONTHLY;BYMONTHDAY=31;SKIP=BACKWARD",
        "RSCALE=CHINESE;FREQ=MONTHLY;BYMONTHDAY=30;SKIP=OMIT",
    ] {
        let rule = Rule::parse(r).unwrap();
        let j = to_jscal(r).unwrap();
        let back = Rule::parse(&from_jscal(&j).unwrap()).unwrap();
        // A DATE UNTIL becomes midnight of that day (a LocalDateTime).
        if r.contains("UNTIL=20301231;") {
            let want = r.replace("UNTIL=20301231;", "UNTIL=20301231T000000;");
            assert_eq!(back, Rule::parse(&want).unwrap());
            continue;
        }
        assert_eq!(back, rule, "{r} -> {j}");
        assert_eq!(
            from_jscal_json(&to_jscal_json(&rule).unwrap()).unwrap(),
            rule
        );
    }
}

#[test]
fn member_mapping() {
    let j = to_jscal(
        "RSCALE=HEBREW;FREQ=YEARLY;INTERVAL=2;BYMONTH=5L;BYMONTHDAY=8;WKST=SU;SKIP=FORWARD",
    )
    .unwrap();
    assert_eq!(
        j,
        r#"{"@type":"RecurrenceRule","frequency":"yearly","interval":2,"rscale":"hebrew","skip":"forward","firstDayOfWeek":"su","byMonthDay":[8],"byMonth":["5L"]}"#
    );
    let j = to_jscal("FREQ=YEARLY;UNTIL=20300101T090000;BYSETPOS=1;BYDAY=MO").unwrap();
    assert!(j.contains(r#""until":"2030-01-01T09:00:00""#), "{j}");
    assert!(j.contains(r#""bySetPosition":[1]"#), "{j}");
    assert!(
        j.contains(r#""byDay":[{"@type":"NDay","day":"mo"}]"#),
        "{j}"
    );
    // RFC 8984: rscale defaults to gregorian, so skip alone gets RSCALE.
    assert_eq!(
        from_jscal(r#"{"@type":"RecurrenceRule","frequency":"monthly","skip":"backward","byMonthDay":[31]}"#)
            .unwrap(),
        "RSCALE=GREGORIAN;FREQ=MONTHLY;BYMONTHDAY=31;SKIP=BACKWARD"
    );
    // Vendor members (with a colon) are ignored.
    assert_eq!(
        from_jscal(r#"{"@type":"RecurrenceRule","frequency":"daily","example.com:x":1}"#).unwrap(),
        "FREQ=DAILY"
    );
}

fn instants(text: &str, opts: &Options) -> Vec<i64> {
    RecurrenceSet::parse_with(text, opts)
        .unwrap()
        .iter()
        .unwrap()
        .map(|o| o.key())
        .collect()
}

/// RFC 8984 §4.3.3: `until` is a LocalDateTime read in the event's
/// timeZone, so a UTC UNTIL is written as the local time of that instant in
/// DTSTART's zone (owner decision of 2026-12-03). Only a DTSTART with no
/// time zone (floating or DATE), or no DTSTART at all, leaves it with no
/// JSCalendar form.
#[test]
fn a_utc_until_is_written_in_dtstart_zone() {
    // No time zone to write it in.
    for text in [
        "FREQ=DAILY;UNTIL=20300101T000000Z",
        "RRULE:FREQ=DAILY;UNTIL=20300101T000000Z",
        "DTSTART:20300101T000000\nRRULE:FREQ=DAILY;UNTIL=20300101T000000Z",
        "DTSTART;VALUE=DATE:20300101\nRRULE:FREQ=DAILY;UNTIL=20300101T000000Z",
    ] {
        assert!(to_jscal(text).is_err(), "{text}");
    }
    let rule = Rule::parse("FREQ=DAILY;UNTIL=20300101T000000Z").unwrap();
    assert!(to_jscal_json(&rule).is_err());
    // A UTC DTSTART is the zone Etc/UTC: the digits stay.
    let j = to_jscal("DTSTART:20260301T090000Z\nRRULE:FREQ=DAILY;UNTIL=20260310T130000Z").unwrap();
    assert!(j.contains(r#""until":"2026-03-10T13:00:00""#), "{j}");
    // New York before and after its 8 March 2026 DST change (UTC-5, then
    // UTC-4), and Berlin after its 29 March change (UTC+2).
    let opts_8984 = Options::default().with_compat(Compat::rfc8984());
    for (dtstart, rrule, local, n) in [
        (
            "TZID=America/New_York:20260301T090000",
            "FREQ=DAILY;UNTIL=20260305T140000Z",
            "2026-03-05T09:00:00",
            5,
        ),
        (
            "TZID=America/New_York:20260301T090000",
            "FREQ=DAILY;UNTIL=20260310T130000Z",
            "2026-03-10T09:00:00",
            10,
        ),
        // Hourly across the gap: 02:00 does not exist on 8 March.
        (
            "TZID=America/New_York:20260308T000000",
            "FREQ=HOURLY;UNTIL=20260308T080000Z",
            "2026-03-08T04:00:00",
            4,
        ),
        (
            "TZID=Europe/Berlin:20260325T183000",
            "FREQ=DAILY;UNTIL=20260331T163000Z",
            "2026-03-31T18:30:00",
            7,
        ),
    ] {
        let text = format!("DTSTART;{dtstart}\nRRULE:{rrule}");
        let j = to_jscal(&text).unwrap();
        assert!(j.contains(&format!(r#""until":"{local}""#)), "{text}: {j}");
        let start = parse_dtstart(&format!("DTSTART;{dtstart}")).unwrap();
        let mut j2 = String::new();
        to_jscal_json_for(&Rule::parse(rrule).unwrap(), &start)
            .unwrap()
            .write(&mut j2);
        assert_eq!(j2, j);
        // Round trip: from_jscal gives a floating UNTIL, which
        // Compat::rfc8984 reads in DTSTART's zone; the instances are those
        // of the original UTC UNTIL under the strict default.
        let back = from_jscal(&j).unwrap();
        assert!(!back.contains('Z'), "{back}");
        let want = instants(&text, &Options::default());
        assert_eq!(want.len(), n, "{text}");
        let again = format!("DTSTART;{dtstart}\nRRULE:{back}");
        assert_eq!(instants(&again, &opts_8984), want, "{again}");
    }
}

/// The documented limit: an UNTIL in the second pass of a repeated hour
/// has the local time both passes share, and RFC 5545 §3.3.5 reads that as
/// the first pass, so the round trip can end the set up to an hour earlier.
#[test]
fn a_utc_until_in_a_fold_reads_back_as_the_first_pass() {
    // New York falls back on 1 November 2026: 01:00 to 01:59 happen twice.
    // UNTIL 06:30Z is 01:30 EST, the second pass. The daily 01:45 instance
    // on 1 November is 01:45 EDT (05:45Z, first pass), inside the UTC
    // UNTIL but after 01:30 EDT, the first-pass reading of the local UNTIL.
    let start = "DTSTART;TZID=America/New_York:20261031T014500";
    let text = format!("{start}\nRRULE:FREQ=DAILY;UNTIL=20261101T063000Z");
    let j = to_jscal(&text).unwrap();
    assert!(j.contains(r#""until":"2026-11-01T01:30:00""#), "{j}");
    let strict = instants(&text, &Options::default());
    let again = format!("{start}\nRRULE:{}", from_jscal(&j).unwrap());
    let back = instants(&again, &Options::default().with_compat(Compat::rfc8984()));
    // 31 October and 1 November, against 31 October only.
    assert_eq!(strict.len(), 2);
    assert_eq!(back, strict[..1].to_vec());
}

#[test]
fn strict_rejection() {
    for bad in [
        r#"[]"#,
        r#"{"frequency":"daily"}"#,
        r#"{"@type":"Rule","frequency":"daily"}"#,
        r#"{"@type":"RecurrenceRule"}"#,
        r#"{"@type":"RecurrenceRule","frequency":"DAILY"}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","byHour":[]}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","byHour":9}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","interval":"2"}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","interval":0}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","count":2,"until":"2030-01-01T00:00:00"}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","until":"2030-01-01T00:00:00Z"}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","until":"2030-01-01"}"#,
        r#"{"@type":"RecurrenceRule","frequency":"monthly","byDay":[{"@type":"NDay","day":"mo","nthOfPeriod":0}]}"#,
        r#"{"@type":"RecurrenceRule","frequency":"monthly","byDay":[{"day":"mo"}]}"#,
        r#"{"@type":"RecurrenceRule","frequency":"monthly","byDay":[{"@type":"NDay","day":"MO"}]}"#,
        r#"{"@type":"RecurrenceRule","frequency":"yearly","rscale":"hebrew","byMonth":["5l"]}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","byWeekNo":[1]}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","unknown":1}"#,
        r#"{"@type":"RecurrenceRule","frequency":"daily","frequency":"daily"}"#,
    ] {
        assert!(from_jscal(bad).is_err(), "{bad}");
    }
    assert!(matches!(Json::parse("{}"), Ok(Json::Obj(_))));
}

/// A decoded rule with a zoned start: the LocalDateTime UNTIL is read in the
/// start's zone under `Compat::rfc8984` (`UntilPolicy::LocalInStartZone`).
#[test]
fn decoded_rules_expand_under_rfc8984() {
    let rule = from_jscal(
        r#"{"@type":"RecurrenceRule","frequency":"weekly","until":"2026-03-16T09:00:00"}"#,
    )
    .unwrap();
    assert_eq!(rule, "FREQ=WEEKLY;UNTIL=20260316T090000");
    let text = format!("DTSTART;TZID=America/New_York:20260302T090000\nRRULE:{rule}");
    assert!(RecurrenceSet::parse(&text).is_err());
    let set = RecurrenceSet::parse_with(&text, &Options::default().with_compat(Compat::rfc8984()))
        .unwrap();
    // 2, 9 and 16 March 09:00 New York; the DST change on 8 March does not
    // move the local UNTIL.
    assert_eq!(set.iter().unwrap().count(), 3);
}
