// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! `time` (0.3) conversions (the optional `time` feature), mirroring the
//! jiff and chrono ones: into Occur's types is infallible and drops
//! sub-second precision; out of them is `TryFrom`, failing for a year the
//! `time` crate cannot hold (-9999..=9999 without its `large-dates`
//! feature) or for a value that is not an instant. `time` has no IANA
//! zones, so a zoned [`Stamp`] or [`Occurrence`] converts to an
//! `OffsetDateTime`: the instant in UTC for a `Stamp`, and the instant with
//! its own offset for an `Occurrence`.

use crate::civil::{Date, DateTime};
use crate::error::Error;
use crate::value::{Occurrence, Stamp};
use alloc::format;

impl TryFrom<Date> for time::Date {
    type Error = Error;
    /// Fails only for a year `time` cannot represent.
    fn try_from(d: Date) -> Result<Self, Error> {
        let m = time::Month::try_from(d.month()).map_err(|e| Error::value(format!("{e}")))?;
        time::Date::from_calendar_date(d.year(), m, d.day())
            .map_err(|_| Error::out_of_range("year"))
    }
}

impl From<time::Date> for Date {
    fn from(d: time::Date) -> Date {
        // INVARIANT: a `time` date is a valid proleptic Gregorian date.
        Date::new(d.year(), u8::from(d.month()), d.day())
            .expect("a time date is a valid Gregorian date")
    }
}

impl TryFrom<DateTime> for time::PrimitiveDateTime {
    type Error = Error;
    /// Fails only for a year `time` cannot represent.
    fn try_from(dt: DateTime) -> Result<Self, Error> {
        let d = time::Date::try_from(dt.date())?;
        let t = time::Time::from_hms(dt.hour(), dt.minute(), dt.second())
            .map_err(|e| Error::value(format!("{e}")))?;
        Ok(time::PrimitiveDateTime::new(d, t))
    }
}

impl From<time::PrimitiveDateTime> for DateTime {
    /// Sub-second precision is dropped.
    fn from(d: time::PrimitiveDateTime) -> DateTime {
        // INVARIANT: a `time` time of day has second 0..=59.
        DateTime::new(Date::from(d.date()), d.hour(), d.minute(), d.second())
            .expect("a time time of day is valid")
    }
}

impl From<time::OffsetDateTime> for Stamp {
    /// A UTC value (the same instant). Sub-second precision is dropped.
    fn from(t: time::OffsetDateTime) -> Stamp {
        // A UTC civil time's civil seconds are its Unix seconds.
        Stamp::Utc(DateTime::from_civil_seconds(t.unix_timestamp()))
    }
}

impl From<time::PrimitiveDateTime> for Stamp {
    /// A floating value.
    fn from(d: time::PrimitiveDateTime) -> Stamp {
        Stamp::Floating(DateTime::from(d))
    }
}

impl From<time::Date> for Stamp {
    /// A DATE value.
    fn from(d: time::Date) -> Stamp {
        Stamp::Date(Date::from(d))
    }
}

fn instant(secs: i64) -> Result<time::OffsetDateTime, Error> {
    time::OffsetDateTime::from_unix_timestamp(secs).map_err(|_| Error::out_of_range("instant"))
}

impl TryFrom<&Stamp> for time::OffsetDateTime {
    type Error = Error;
    /// The instant in UTC: a UTC value as is, a zoned value resolved per
    /// §3.3.5 (ADR-0005, ADR-0006). DATE and floating values are not
    /// instants and fail.
    fn try_from(s: &Stamp) -> Result<Self, Error> {
        match s {
            Stamp::Utc(dt) => instant(dt.civil_seconds()),
            Stamp::Zoned(..) => instant(
                s.to_occurrence()?
                    .timestamp()
                    .ok_or_else(|| Error::out_of_range("instant"))?
                    .as_second(),
            ),
            _ => Err(Error::value("a DATE or floating value is not an instant")),
        }
    }
}

impl TryFrom<&Occurrence> for time::OffsetDateTime {
    type Error = Error;
    /// The instant with its UTC offset (`+00:00` for a UTC value); DATE and
    /// floating values are not instants and fail.
    fn try_from(o: &Occurrence) -> Result<Self, Error> {
        let secs = o
            .timestamp()
            .ok_or_else(|| Error::value("a DATE or floating occurrence is not an instant"))?
            .as_second();
        let off = o
            .offset_seconds()
            .and_then(|s| time::UtcOffset::from_whole_seconds(s).ok())
            .ok_or_else(|| Error::out_of_range("UTC offset"))?;
        instant(secs)?
            .checked_to_offset(off)
            .ok_or_else(|| Error::out_of_range("instant"))
    }
}

impl TryFrom<&Occurrence> for time::PrimitiveDateTime {
    type Error = Error;
    /// The local civil date-time (midnight for a DATE value).
    fn try_from(o: &Occurrence) -> Result<Self, Error> {
        time::PrimitiveDateTime::try_from(o.local())
    }
}
