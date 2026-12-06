// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! `chrono` conversions (the optional `chrono` feature), mirroring the jiff
//! conversions in `value.rs`: into Occur's types is infallible and drops
//! sub-second precision (iCalendar has none; a chrono leap second reads as
//! second 59, as RFC 5545 §3.3.5 reads second 60); out of them is
//! `TryFrom`, failing for a year chrono cannot hold or for a value that is
//! not an instant. chrono has no IANA zones without chrono-tz, so a zoned
//! [`Stamp`] or [`Occurrence`] converts to its instant (`DateTime<Utc>`) or
//! to the instant with its offset (`DateTime<FixedOffset>`).

use crate::civil::{Date, DateTime};
use crate::error::Error;
use crate::value::{Occurrence, Stamp};
use chrono::{Datelike, Timelike};

impl TryFrom<Date> for chrono::NaiveDate {
    type Error = Error;
    /// Fails only for a year chrono cannot represent.
    fn try_from(d: Date) -> Result<Self, Error> {
        chrono::NaiveDate::from_ymd_opt(d.year(), u32::from(d.month()), u32::from(d.day()))
            .ok_or_else(|| Error::out_of_range("year"))
    }
}

impl From<chrono::NaiveDate> for Date {
    fn from(d: chrono::NaiveDate) -> Date {
        // INVARIANT: a chrono date is a valid proleptic Gregorian date.
        Date::new(d.year(), d.month() as u8, d.day() as u8)
            .expect("a chrono date is a valid Gregorian date")
    }
}

impl TryFrom<DateTime> for chrono::NaiveDateTime {
    type Error = Error;
    /// Fails only for a year chrono cannot represent.
    fn try_from(dt: DateTime) -> Result<Self, Error> {
        let d = chrono::NaiveDate::try_from(dt.date())?;
        d.and_hms_opt(
            u32::from(dt.hour()),
            u32::from(dt.minute()),
            u32::from(dt.second()),
        )
        .ok_or_else(|| Error::value("time of day"))
    }
}

impl From<chrono::NaiveDateTime> for DateTime {
    /// Sub-second precision is dropped.
    fn from(d: chrono::NaiveDateTime) -> DateTime {
        // INVARIANT: chrono's second() is 0..=59 (a leap second is kept in
        // the nanoseconds), so every part is in range.
        DateTime::new(
            Date::from(d.date()),
            d.hour() as u8,
            d.minute() as u8,
            d.second() as u8,
        )
        .expect("a chrono time is a valid time of day")
    }
}

impl From<chrono::DateTime<chrono::Utc>> for Stamp {
    /// A UTC value. Sub-second precision is dropped.
    fn from(t: chrono::DateTime<chrono::Utc>) -> Stamp {
        Stamp::Utc(DateTime::from(t.naive_utc()))
    }
}

impl From<chrono::NaiveDateTime> for Stamp {
    /// A floating value.
    fn from(d: chrono::NaiveDateTime) -> Stamp {
        Stamp::Floating(DateTime::from(d))
    }
}

impl From<chrono::NaiveDate> for Stamp {
    /// A DATE value.
    fn from(d: chrono::NaiveDate) -> Stamp {
        Stamp::Date(Date::from(d))
    }
}

impl TryFrom<&Stamp> for chrono::DateTime<chrono::Utc> {
    type Error = Error;
    /// A UTC value as is; a zoned value resolved per §3.3.5 (ADR-0005,
    /// ADR-0006) to its instant. DATE and floating values are not instants
    /// and fail.
    fn try_from(s: &Stamp) -> Result<Self, Error> {
        match s {
            Stamp::Utc(dt) => Ok(chrono::NaiveDateTime::try_from(*dt)?.and_utc()),
            Stamp::Zoned(..) => utc_of(&s.to_occurrence()?),
            _ => Err(Error::value("a DATE or floating value is not an instant")),
        }
    }
}

fn utc_of(o: &Occurrence) -> Result<chrono::DateTime<chrono::Utc>, Error> {
    let secs = o
        .timestamp()
        .ok_or_else(|| Error::value("a DATE or floating occurrence is not an instant"))?
        .as_second();
    chrono::DateTime::from_timestamp(secs, 0).ok_or_else(|| Error::out_of_range("instant"))
}

impl TryFrom<&Occurrence> for chrono::DateTime<chrono::FixedOffset> {
    type Error = Error;
    /// The instant with its UTC offset (`+00:00` for a UTC value); DATE and
    /// floating values are not instants and fail.
    fn try_from(o: &Occurrence) -> Result<Self, Error> {
        let utc = utc_of(o)?;
        let off = o
            .offset_seconds()
            .and_then(chrono::FixedOffset::east_opt)
            .ok_or_else(|| Error::out_of_range("UTC offset"))?;
        Ok(utc.with_timezone(&off))
    }
}

impl TryFrom<&Occurrence> for chrono::NaiveDateTime {
    type Error = Error;
    /// The local civil date-time (midnight for a DATE value).
    fn try_from(o: &Occurrence) -> Result<Self, Error> {
        chrono::NaiveDateTime::try_from(o.local())
    }
}
