// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The optional `serde`, `chrono` and `time` features (ADR-0039 and
//! ADR-0002, amended). Run with `--all-features` (or the feature named on
//! each module); without the features this file compiles to nothing.

#[cfg(feature = "serde")]
mod serde_round_trip {
    use occur::builder::{ByDay, Freq, MonthId, Rule};
    use occur::civil::{Date, DateTime, Weekday};
    use occur::sets::RecurrenceSet;
    use occur::sets::Stamp;
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    fn round_trip<T>(v: &T, json: &str)
    where
        T: Serialize + DeserializeOwned + PartialEq + core::fmt::Debug,
    {
        let s = serde_json::to_string(v).unwrap();
        assert_eq!(s, json);
        let back: T = serde_json::from_str(&s).unwrap();
        assert_eq!(&back, v);
    }

    fn bad<T: DeserializeOwned + core::fmt::Debug>(json: &str) {
        assert!(serde_json::from_str::<T>(json).is_err(), "{json} accepted");
    }

    #[test]
    fn rule_is_its_canonical_rrule_value() {
        let r = Rule::parse("RRULE:FREQ=WEEKLY;BYDAY=FR,MO;COUNT=3").unwrap();
        round_trip(&r, r#""FREQ=WEEKLY;COUNT=3;BYDAY=MO,FR""#);
        let r = Rule::parse("RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;SKIP=FORWARD").unwrap();
        let back: Rule = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        // Deserializing runs the parser's checks (ADR-0029).
        bad::<Rule>(r#""FREQ=DAILY;;COUNT=2""#);
        bad::<Rule>(r#""COUNT=2""#);
        bad::<Rule>("3");
    }

    #[test]
    fn small_types() {
        round_trip(&Freq::Monthly, r#""MONTHLY""#);
        round_trip(&Weekday::Su, r#""SU""#);
        round_trip(&ByDay::every(Weekday::Mo), r#""MO""#);
        round_trip(&ByDay::nth(-1, Weekday::Fr).unwrap(), r#""-1FR""#);
        round_trip(&ByDay::nth(53, Weekday::Tu).unwrap(), r#""53TU""#);
        round_trip(&MonthId::leap(5), r#""5L""#);
        round_trip(&MonthId::new(12), r#""12""#);
        bad::<Freq>(r#""daily""#);
        bad::<Weekday>(r#""XX""#);
        bad::<ByDay>(r#""0MO""#);
        bad::<ByDay>(r#""54MO""#);
        bad::<ByDay>(r#""M""#);
        bad::<MonthId>(r#""0""#);
    }

    #[test]
    fn civil_values() {
        let d = Date::new(1997, 9, 2).unwrap();
        round_trip(&d, r#""1997-09-02""#);
        round_trip(&Date::new(-5, 1, 31).unwrap(), r#""-005-01-31""#);
        round_trip(
            &DateTime::new(d, 9, 0, 59).unwrap(),
            r#""1997-09-02T09:00:59""#,
        );
        bad::<Date>(r#""1997-02-30""#);
        bad::<Date>(r#""1997-+2-01""#);
        bad::<Date>(r#""19970902""#);
        bad::<DateTime>(r#""1997-09-02T24:00:00""#);
        bad::<DateTime>(r#""1997-09-02 09:00:00""#);
    }

    #[test]
    fn stamps_are_dtstart_values() {
        for (line, json) in [
            ("DTSTART;VALUE=DATE:19970902", r#""VALUE=DATE:19970902""#),
            ("DTSTART:19970902T090000", r#""19970902T090000""#),
            ("DTSTART:19970902T090000Z", r#""19970902T090000Z""#),
            (
                "DTSTART;TZID=America/New_York:19970902T090000",
                r#""TZID=America/New_York:19970902T090000""#,
            ),
        ] {
            let set = RecurrenceSet::parse(line).unwrap();
            round_trip(set.dtstart(), json);
        }
        bad::<Stamp>(r#""TZID=Not/AZone:19970902T090000""#);
        bad::<Stamp>(r#""VALUE=DATE:19970902T090000""#);
        bad::<Stamp>(r#""19970902T090000Z,19970903T090000Z""#);
    }

    #[test]
    fn a_vtimezone_zone_has_no_name_to_serialize() {
        let set = RecurrenceSet::parse(
            "BEGIN:VTIMEZONE\nTZID:Custom\nBEGIN:STANDARD\nDTSTART:19700101T000000\n\
             TZOFFSETFROM:+0100\nTZOFFSETTO:+0100\nEND:STANDARD\nEND:VTIMEZONE\n\
             DTSTART;TZID=Custom:20250101T090000",
        )
        .unwrap();
        assert!(serde_json::to_string(set.dtstart()).is_err());
    }

    #[test]
    fn a_year_outside_icalendar_is_refused() {
        let s = Stamp::from(occur::jiff::civil::date(-5, 1, 1));
        assert!(serde_json::to_string(&s).is_err());
    }
}

#[cfg(feature = "chrono")]
mod chrono_conversions {
    use chrono::{FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};
    use occur::Occurrence;
    use occur::civil::{Date, DateTime};
    use occur::sets::RecurrenceSet;
    use occur::sets::Stamp;

    #[test]
    fn civil_values_round_trip() {
        let d = Date::new(2024, 2, 29).unwrap();
        let n = NaiveDate::try_from(d).unwrap();
        assert_eq!(n, NaiveDate::from_ymd_opt(2024, 2, 29).unwrap());
        assert_eq!(Date::from(n), d);
        let dt = DateTime::new(d, 23, 59, 58).unwrap();
        let ndt = NaiveDateTime::try_from(dt).unwrap();
        assert_eq!(DateTime::from(ndt), dt);
        // Sub-seconds are dropped, as for jiff.
        let frac = n.and_hms_milli_opt(1, 2, 3, 999).unwrap();
        assert_eq!(DateTime::from(frac), DateTime::new(d, 1, 2, 3).unwrap());
        // A year chrono cannot hold.
        assert!(NaiveDate::try_from(Date::new(300_000, 1, 1).unwrap()).is_err());
    }

    #[test]
    fn stamps_and_occurrences() {
        let utc = Utc.with_ymd_and_hms(1997, 9, 2, 13, 0, 0).unwrap();
        let s = Stamp::from(utc);
        assert_eq!(
            s,
            RecurrenceSet::parse("DTSTART:19970902T130000Z")
                .unwrap()
                .dtstart()
                .clone()
        );
        assert_eq!(chrono::DateTime::<Utc>::try_from(&s).unwrap(), utc);
        // A zoned DTSTART converts to its instant.
        let set = RecurrenceSet::parse(
            "DTSTART;TZID=America/New_York:19970902T090000\nRRULE:FREQ=DAILY;COUNT=2",
        )
        .unwrap();
        assert_eq!(
            chrono::DateTime::<Utc>::try_from(set.dtstart()).unwrap(),
            utc
        );
        let o: Vec<Occurrence> = set.iter().unwrap().collect();
        let fixed = chrono::DateTime::<FixedOffset>::try_from(&o[1]).unwrap();
        assert_eq!(fixed.offset().local_minus_utc(), -4 * 3600);
        assert_eq!(fixed.naive_local().to_string(), "1997-09-03 09:00:00");
        assert_eq!(
            NaiveDateTime::try_from(&o[1]).unwrap(),
            NaiveDate::from_ymd_opt(1997, 9, 3)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap()
        );
        // DATE and floating values are not instants.
        let date = Stamp::from(NaiveDate::from_ymd_opt(1997, 9, 2).unwrap());
        assert!(chrono::DateTime::<Utc>::try_from(&date).is_err());
        let floating = RecurrenceSet::parse("DTSTART:19970902T090000").unwrap();
        let fo = floating.iter().unwrap().next().unwrap();
        assert!(chrono::DateTime::<FixedOffset>::try_from(&fo).is_err());
        assert!(matches!(
            Stamp::from(
                NaiveDate::from_ymd_opt(1997, 9, 2)
                    .unwrap()
                    .and_hms_opt(9, 0, 0)
                    .unwrap()
            ),
            Stamp::Floating(_)
        ));
    }
}

#[cfg(feature = "time")]
mod time_conversions {
    use occur::Occurrence;
    use occur::civil::{Date, DateTime};
    use occur::sets::RecurrenceSet;
    use occur::sets::Stamp;
    use time::{Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

    fn tdate(y: i32, m: Month, d: u8) -> time::Date {
        time::Date::from_calendar_date(y, m, d).unwrap()
    }

    #[test]
    fn civil_values_round_trip() {
        let d = Date::new(2024, 2, 29).unwrap();
        let t = time::Date::try_from(d).unwrap();
        assert_eq!(t, tdate(2024, Month::February, 29));
        assert_eq!(Date::from(t), d);
        let dt = DateTime::new(d, 23, 59, 58).unwrap();
        let p = PrimitiveDateTime::try_from(dt).unwrap();
        assert_eq!(DateTime::from(p), dt);
        let frac = PrimitiveDateTime::new(t, Time::from_hms_milli(1, 2, 3, 999).unwrap());
        assert_eq!(DateTime::from(frac), DateTime::new(d, 1, 2, 3).unwrap());
        // `time` holds -9999..=9999 without its large-dates feature.
        assert!(time::Date::try_from(Date::new(10_000, 1, 1).unwrap()).is_err());
    }

    #[test]
    fn stamps_and_occurrences() {
        let utc = PrimitiveDateTime::new(
            tdate(1997, Month::September, 2),
            Time::from_hms(13, 0, 0).unwrap(),
        )
        .assume_utc();
        // Any offset: the Stamp is the same instant in UTC.
        let s = Stamp::from(utc.to_offset(UtcOffset::from_hms(5, 30, 0).unwrap()));
        assert_eq!(
            s,
            RecurrenceSet::parse("DTSTART:19970902T130000Z")
                .unwrap()
                .dtstart()
                .clone()
        );
        assert_eq!(OffsetDateTime::try_from(&s).unwrap(), utc);
        let set = RecurrenceSet::parse(
            "DTSTART;TZID=America/New_York:19970902T090000\nRRULE:FREQ=DAILY;COUNT=2",
        )
        .unwrap();
        assert_eq!(OffsetDateTime::try_from(set.dtstart()).unwrap(), utc);
        let o: Vec<Occurrence> = set.iter().unwrap().collect();
        let odt = OffsetDateTime::try_from(&o[1]).unwrap();
        assert_eq!(odt.offset().whole_seconds(), -4 * 3600);
        assert_eq!((odt.hour(), odt.day()), (9, 3));
        assert_eq!(
            PrimitiveDateTime::try_from(&o[1]).unwrap(),
            PrimitiveDateTime::new(
                tdate(1997, Month::September, 3),
                Time::from_hms(9, 0, 0).unwrap()
            )
        );
        let date = Stamp::from(tdate(1997, Month::September, 2));
        assert!(matches!(date, Stamp::Date(_)));
        assert!(OffsetDateTime::try_from(&date).is_err());
        let floating = RecurrenceSet::parse("DTSTART:19970902T090000").unwrap();
        let fo = floating.iter().unwrap().next().unwrap();
        assert!(OffsetDateTime::try_from(&fo).is_err());
    }
}
