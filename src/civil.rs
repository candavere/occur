// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Layer 2: dates and times without a zone, and proleptic Gregorian civil
//! (wall-clock) arithmetic.
//!
//! ADR-0003: all recurrence maths in Occur happens on civil dates and
//! times; time zones are applied only at the very end (see `tz.rs`). Day
//! numbers are days since 1970-01-01 (which is day 0, a Thursday).

use core::fmt;

/// Day of the week. `MO` is index 0, `SU` is index 6.
///
/// Not `#[non_exhaustive]`: the week has seven days, so a `match` on
/// `Weekday` may be exhaustive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Mo,
    Tu,
    We,
    Th,
    Fr,
    Sa,
    Su,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Mo,
        Weekday::Tu,
        Weekday::We,
        Weekday::Th,
        Weekday::Fr,
        Weekday::Sa,
        Weekday::Su,
    ];

    /// 0 = Monday ... 6 = Sunday.
    pub fn index(self) -> i64 {
        self as i64
    }

    pub fn from_index(i: i64) -> Weekday {
        Weekday::ALL[i.rem_euclid(7) as usize]
    }

    pub fn parse(s: &str) -> Option<Weekday> {
        Some(match s {
            "MO" => Weekday::Mo,
            "TU" => Weekday::Tu,
            "WE" => Weekday::We,
            "TH" => Weekday::Th,
            "FR" => Weekday::Fr,
            "SA" => Weekday::Sa,
            "SU" => Weekday::Su,
            _ => return None,
        })
    }

    pub fn code(self) -> &'static str {
        ["MO", "TU", "WE", "TH", "FR", "SA", "SU"][self as usize]
    }
}

pub fn is_leap(y: i32) -> bool {
    crate::kernels::gregorian_is_leap(y)
}

pub fn days_in_month(y: i32, m: u8) -> u8 {
    crate::kernels::gregorian_days_in_month(y, m)
}

pub fn days_in_year(y: i32) -> u16 {
    if is_leap(y) { 366 } else { 365 }
}

/// Days since 1970-01-01 (H. Hinnant's `days_from_civil`).
pub fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Inverse of [`days_from_civil`].
pub fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    ((y + if m <= 2 { 1 } else { 0 }) as i32, m, d)
}

/// Weekday of a day number (1970-01-01 was a Thursday).
pub fn weekday_of_days(z: i64) -> Weekday {
    Weekday::from_index(z + 3)
}

/// A valid civil date. Built with [`Date::new`] (checked) or
/// [`Date::from_days`]; the fields are private, so every `Date` is valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub(crate) year: i32,
    pub(crate) month: u8,
    pub(crate) day: u8,
}

impl Date {
    /// The proleptic Gregorian year.
    pub fn year(self) -> i32 {
        self.year
    }
    /// The month, 1 to 12.
    pub fn month(self) -> u8 {
        self.month
    }
    /// The day of the month, 1 to 31.
    pub fn day(self) -> u8 {
        self.day
    }

    /// Returns `None` for invalid dates such as 30 February.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        crate::kernels::gregorian_date_valid(year, month, day).then_some(Date { year, month, day })
    }

    pub fn from_days(z: i64) -> Date {
        let (year, month, day) = civil_from_days(z);
        Date { year, month, day }
    }

    pub fn days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.days() + n)
    }

    pub fn weekday(self) -> Weekday {
        weekday_of_days(self.days())
    }

    /// 1-based day of the year.
    pub fn ordinal(self) -> u16 {
        (self.days() - days_from_civil(self.year, 1, 1) + 1) as u16
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A valid civil date-time with whole seconds (0..=59). Built with
/// [`DateTime::new`] (checked), [`DateTime::midnight`] or
/// [`DateTime::from_civil_seconds`]; the fields are private.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    pub(crate) date: Date,
    pub(crate) hour: u8,
    pub(crate) minute: u8,
    pub(crate) second: u8,
}

impl DateTime {
    pub fn date(self) -> Date {
        self.date
    }
    /// 0 to 23.
    pub fn hour(self) -> u8 {
        self.hour
    }
    /// 0 to 59.
    pub fn minute(self) -> u8 {
        self.minute
    }
    /// 0 to 59 (a leap second 60 is read as 59, ADR-0025).
    pub fn second(self) -> u8 {
        self.second
    }

    pub fn new(date: Date, hour: u8, minute: u8, second: u8) -> Option<DateTime> {
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        Some(DateTime {
            date,
            hour,
            minute,
            second,
        })
    }

    pub fn midnight(date: Date) -> DateTime {
        DateTime {
            date,
            hour: 0,
            minute: 0,
            second: 0,
        }
    }

    /// Seconds since 1970-01-01T00:00:00 on the civil time line.
    pub fn civil_seconds(self) -> i64 {
        self.date.days() * 86_400
            + self.hour as i64 * 3600
            + self.minute as i64 * 60
            + self.second as i64
    }

    pub fn from_civil_seconds(s: i64) -> DateTime {
        // Unsigned division for non-negative values; for negative values in
        // the supported civil range, shift into non-negative range and factor
        // out 128 = 2^7 so the single division is unsigned by 675.
        const SHIFT_DAYS: i64 = 4_382_910;
        const SHIFT_SECS: i64 = SHIFT_DAYS * 86_400;
        let (days, rem) = if s >= 0 {
            let u = s as u64;
            ((u / 86_400) as i64, (u % 86_400) as u32)
        } else if s >= -SHIFT_SECS {
            let u = (s + SHIFT_SECS) as u64;
            let low = (u & 127) as u32;
            let q = u >> 7;
            let days = (q / 675) as i64 - SHIFT_DAYS;
            let q_rem = (q % 675) as u32;
            (days, (q_rem << 7) | low)
        } else {
            (s.div_euclid(86_400), s.rem_euclid(86_400) as u32)
        };
        DateTime {
            date: Date::from_days(days),
            hour: (rem / 3600) as u8,
            minute: ((rem % 3600) / 60) as u8,
            second: (rem % 60) as u8,
        }
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}T{:02}:{:02}:{:02}",
            self.date, self.hour, self.minute, self.second
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_days() {
        for z in -800_000..800_000i64 {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
    }

    #[test]
    fn known_weekdays() {
        assert_eq!(Date::new(1970, 1, 1).unwrap().weekday(), Weekday::Th);
        assert_eq!(Date::new(1997, 9, 2).unwrap().weekday(), Weekday::Tu);
        assert_eq!(Date::new(2024, 1, 1).unwrap().weekday(), Weekday::Mo);
        assert_eq!(Date::new(2000, 2, 29).unwrap().weekday(), Weekday::Tu);
    }

    #[test]
    fn invalid_dates() {
        assert!(Date::new(2023, 2, 29).is_none());
        assert!(Date::new(2024, 2, 29).is_some());
        assert!(Date::new(2024, 2, 30).is_none());
        assert!(Date::new(1900, 2, 29).is_none());
        assert!(Date::new(2000, 2, 29).is_some());
        assert!(Date::new(2024, 4, 31).is_none());
    }
}
