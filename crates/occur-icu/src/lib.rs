// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! ICU4X-backed calendar systems for Occur's RFC 7529 RSCALE (ADR-0030).
//!
//! ```
//! use occur::options::Options;
//! use occur::sets::RecurrenceSet;
//! use std::sync::Arc;
//!
//! let opts = Options::default().with_calendars(Arc::new(occur_icu::IcuCalendars::new()));
//! let set = RecurrenceSet::parse_with(
//!     "DTSTART;VALUE=DATE:20130210\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;COUNT=2",
//!     &opts,
//! ).unwrap();
//! let v: Vec<String> = set.iter().unwrap().map(|o| o.to_string()).collect();
//! assert_eq!(v, ["2013-02-10", "2014-01-31"]); // RFC 7529 §4.3.1
//! ```
//!
//! Month identifiers: ICU4X names months by codes `M01`..`M13` and leap
//! months `M05L` etc., which is the RFC 7529 §4.2 scheme ("5L" is the leap
//! month after regular month 5). RFC 7529 §4.2 warns that ICU4C's Hebrew
//! calendar numbers months 1..13 with 6 as the leap month; ICU4X's month
//! codes do not use that numbering (Adar I is `M05L`), so no remapping is
//! needed. `tests/rfc7529.rs` checks this against the RFC's Hebrew table
//! (ADR-0032).
//!
//! The crate is `no_std` and needs only `alloc` (ADR-0040, amended), so it
//! builds for embedded targets with `default-features = false` on `occur`.
//! The opt-in `std` feature only turns on `occur/std`.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::sync::Arc;
use alloc::vec::Vec;

// End state, build step 9: the crate README's example is a doc-test.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
use icu_calendar::error::DateNewError;
use icu_calendar::types::{DateFields, Month, RataDie};
use icu_calendar::{AnyCalendar, AnyCalendarKind, Date, Ref};
use occur::builder::MonthId;
use occur::spec::calendar::{CalDate, CalResult, Calendar, CalendarProvider, OutOfRange};

mod chinese_sxtwl;

/// RataDie of 1970-01-01 (Occur's day 0).
const UNIX_RD: i64 = 719_163;

/// ICU4X builds dates only for extended years -9999..=9999 of the
/// calendar's own numbering (`CONSTRUCTOR_YEAR_RANGE` in icu_calendar 2.4).
/// Outside it every operation reports [`OutOfRange`] (ADR-0052).
pub const YEARS: core::ops::RangeInclusive<i32> = -9999..=9999;

fn check_year(year: i32) -> CalResult<()> {
    if YEARS.contains(&year) {
        Ok(())
    } else {
        Err(OutOfRange)
    }
}

/// CLDR name -> ICU4X calendar kind. "islamic" (observational) and
/// "islamic-rgsa" have no deterministic ICU4X calendar and are reported as
/// unsupported (ADR-0030).
fn kind_for(cldr: &str) -> Option<AnyCalendarKind> {
    Some(match cldr {
        "buddhist" => AnyCalendarKind::Buddhist,
        "chinese" => AnyCalendarKind::Chinese,
        "coptic" => AnyCalendarKind::Coptic,
        "dangi" => AnyCalendarKind::Dangi,
        "ethioaa" => AnyCalendarKind::EthiopianAmeteAlem,
        "ethiopic" => AnyCalendarKind::Ethiopian,
        "gregory" => AnyCalendarKind::Gregorian,
        "hebrew" => AnyCalendarKind::Hebrew,
        "indian" => AnyCalendarKind::Indian,
        "islamic-civil" => AnyCalendarKind::HijriTabularTypeIIFriday,
        "islamic-tbla" => AnyCalendarKind::HijriTabularTypeIIThursday,
        "islamic-umalqura" => AnyCalendarKind::HijriUmmAlQura,
        "iso8601" => AnyCalendarKind::Iso,
        "japanese" => AnyCalendarKind::Japanese,
        "persian" => AnyCalendarKind::Persian,
        "roc" => AnyCalendarKind::Roc,
        _ => return None,
    })
}

/// A CLDR calendar implemented by ICU4X.
#[derive(Debug)]
pub struct IcuCalendar {
    name: &'static str,
    cal: AnyCalendar,
    max_month: u8,
    leap_possible: [bool; 14],
    max_dim: u8,
    max_diy: u16,
}

impl IcuCalendar {
    pub fn new(cldr_name: &'static str) -> Option<IcuCalendar> {
        let cal = AnyCalendar::new(kind_for(cldr_name)?);
        let mut c = IcuCalendar {
            name: cldr_name,
            cal,
            max_month: 0,
            leap_possible: [false; 14],
            max_dim: 0,
            max_diy: 0,
        };
        // Structural facts asked of ICU4X itself: a month code the calendar
        // never has is `MonthNotInCalendar`; one it has only in some years
        // is `MonthNotInYear`.
        // INVARIANT: 1970-01-01 is inside year range of every ICU4X calendar.
        let year = c.date_from_days(0).ok()?.year;
        for n in 1..=13u8 {
            match Date::try_new(year.into(), Month::new(n), 1, Ref(&c.cal)) {
                Err(DateNewError::MonthNotInCalendar) => {}
                _ => c.max_month = n,
            }
            c.leap_possible[n as usize] = !matches!(
                Date::try_new(year.into(), Month::leap(n), 1, Ref(&c.cal)),
                Err(DateNewError::MonthNotInCalendar)
            );
        }
        // Range bounds for rule validation (ADR-0033): the largest month and
        // year lengths ICU4X reports over 400 calendar years.
        for y in year - 200..year + 200 {
            for m in c.months(y).ok()? {
                c.max_dim = c.max_dim.max(c.days_in_month(y, m).ok()?.unwrap_or(0));
            }
            c.max_diy = c.max_diy.max(c.year_len(y).ok()? as u16);
        }
        Some(c)
    }

    fn date(&self, days: i64) -> Date<Ref<'_, AnyCalendar>> {
        Date::from_rata_die(RataDie::new(days + UNIX_RD), Ref(&self.cal))
    }

    fn month(m: MonthId) -> Month {
        if m.is_leap() {
            Month::leap(m.num())
        } else {
            Month::new(m.num())
        }
    }
}

impl Calendar for IcuCalendar {
    fn cldr_name(&self) -> &'static str {
        self.name
    }
    fn date_from_days(&self, days: i64) -> CalResult<CalDate> {
        if self.name == "chinese" && days >= chinese_sxtwl::START_DAY {
            return chinese_sxtwl::date_from_days(days);
        }
        // ICU4X clamps a RataDie outside its valid range; any day whose year
        // is outside YEARS is reported instead of being converted.
        days.checked_add(UNIX_RD).ok_or(OutOfRange)?;
        let d = self.date(days);
        if d.to_rata_die().to_i64_date() - UNIX_RD != days {
            return Err(OutOfRange);
        }
        let year = d.year().extended_year();
        check_year(year)?;
        let mi = d.month();
        Ok(CalDate {
            year,
            month: month_id(mi.number(), mi.to_input().is_leap()),
            day: d.day_of_month().0,
        })
    }
    fn months(&self, year: i32) -> CalResult<Vec<MonthId>> {
        check_year(year)?;
        if self.name == "chinese"
            && (chinese_sxtwl::START_YEAR..=chinese_sxtwl::END_YEAR).contains(&year)
        {
            return Ok(chinese_sxtwl::months(year));
        }
        let mut fields = DateFields::default();
        fields.extended_year = Some(year);
        fields.ordinal_month = Some(1);
        fields.day = Some(1);
        let first = Date::try_from_fields(fields, Default::default(), Ref(&self.cal))
            .map_err(|_| OutOfRange)?;
        let mut out = Vec::new();
        for ord in 1..=first.months_in_year() {
            let mut f = DateFields::default();
            f.extended_year = Some(year);
            f.ordinal_month = Some(ord);
            f.day = Some(1);
            if let Ok(d) = Date::try_from_fields(f, Default::default(), Ref(&self.cal)) {
                let mi = d.month();
                out.push(month_id(mi.number(), mi.to_input().is_leap()));
            }
        }
        Ok(out)
    }
    fn month_start(&self, year: i32, month: MonthId) -> CalResult<Option<i64>> {
        check_year(year)?;
        if self.name == "chinese"
            && (chinese_sxtwl::START_YEAR..=chinese_sxtwl::END_YEAR).contains(&year)
        {
            return Ok(chinese_sxtwl::month_start(year, month));
        }
        Ok(
            Date::try_new(year.into(), Self::month(month), 1, Ref(&self.cal))
                .ok()
                .map(|d| d.to_rata_die().to_i64_date() - UNIX_RD),
        )
    }
    fn days_in_month(&self, year: i32, month: MonthId) -> CalResult<Option<u8>> {
        check_year(year)?;
        if self.name == "chinese"
            && (chinese_sxtwl::START_YEAR..=chinese_sxtwl::END_YEAR).contains(&year)
        {
            return Ok(chinese_sxtwl::days_in_month(year, month));
        }
        Ok(
            Date::try_new(year.into(), Self::month(month), 1, Ref(&self.cal))
                .ok()
                .map(|d| d.days_in_month()),
        )
    }
    fn max_month(&self) -> u8 {
        self.max_month
    }
    fn leap_month_possible(&self, num: u8) -> bool {
        self.leap_possible
            .get(num as usize)
            .copied()
            .unwrap_or(false)
    }
    fn max_days_in_month(&self) -> u8 {
        self.max_dim
    }
    fn max_days_in_year(&self) -> u16 {
        self.max_diy
    }
}

/// An ICU4X month as Occur's month identifier.
fn month_id(num: u8, leap: bool) -> MonthId {
    if leap {
        MonthId::leap(num)
    } else {
        MonthId::new(num)
    }
}

/// Provider for every CLDR calendar ICU4X implements deterministically.
/// Built with [`IcuCalendars::new`] or `Default`; the private field keeps
/// room for settings without a breaking change.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcuCalendars {
    _private: (),
}

impl IcuCalendars {
    pub const fn new() -> IcuCalendars {
        IcuCalendars { _private: () }
    }
}

impl CalendarProvider for IcuCalendars {
    fn calendar(&self, cldr_name: &str) -> Option<Arc<dyn Calendar>> {
        // Gregorian stays Occur's native implementation (BYWEEKNO, and no ICU4X round trip).
        if cldr_name == "gregory" {
            return occur::spec::calendar::BuiltinCalendars::new().calendar(cldr_name);
        }
        let name: &'static str = occur::spec::calendar::CLDR_CALENDARS
            .iter()
            .find(|c| c.name == cldr_name)?
            .name;
        IcuCalendar::new(name).map(|c| Arc::new(c) as Arc<dyn Calendar>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_sxtwl_seam_and_round_trip_2100_to_9999() {
        let cal = IcuCalendar::new("chinese").unwrap();
        // Day before Chinese 2100-01-01 stays on ICU4X (2099-12-29).
        let before = cal.date_from_days(chinese_sxtwl::START_DAY - 1).unwrap();
        assert_eq!(before.year, 2099);
        assert_eq!(before.month, MonthId::new(12));
        // Chinese 2100-01-01 = 2100-02-09 (day 47521).
        let at_2100 = cal.date_from_days(chinese_sxtwl::START_DAY).unwrap();
        assert_eq!(
            at_2100,
            CalDate {
                year: 2100,
                month: MonthId::new(1),
                day: 1
            }
        );
        // 2104 NY divergence fixed to 2104-01-28 (days = 48969), 2109 leap 9L-01 = 2109-10-24.
        assert_eq!(
            cal.month_start(2104, MonthId::new(1)).unwrap(),
            Some(occur::civil::Date::new(2104, 1, 28).unwrap().days())
        );
        assert_eq!(
            cal.month_start(2109, MonthId::leap(9)).unwrap(),
            Some(occur::civil::Date::new(2109, 10, 24).unwrap().days())
        );
        // Every month start and last day across 2100..=9999 round-trips through date_from_days.
        for year in chinese_sxtwl::START_YEAR..=chinese_sxtwl::END_YEAR {
            let ms = cal.months(year).unwrap();
            assert!(ms.len() == 12 || ms.len() == 13);
            for m in ms {
                let start = cal.month_start(year, m).unwrap().unwrap();
                let dim = cal.days_in_month(year, m).unwrap().unwrap();
                assert!(dim == 29 || dim == 30);
                assert_eq!(
                    cal.date_from_days(start).unwrap(),
                    CalDate {
                        year,
                        month: m,
                        day: 1
                    }
                );
                assert_eq!(
                    cal.date_from_days(start + i64::from(dim) - 1).unwrap(),
                    CalDate {
                        year,
                        month: m,
                        day: dim
                    }
                );
            }
        }
        // Day past 9999-12-29 is OutOfRange.
        let end_9999 = cal.month_start(9999, MonthId::new(12)).unwrap().unwrap()
            + i64::from(cal.days_in_month(9999, MonthId::new(12)).unwrap().unwrap());
        assert_eq!(cal.date_from_days(end_9999), Err(OutOfRange));
    }
}
