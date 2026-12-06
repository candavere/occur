// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Calendar systems for RFC 7529 RSCALE (ADR-0030, ADR-0032).
//!
//! The expanders work on day numbers (days since 1970-01-01) and ask a
//! [`Calendar`] for year / month / day-of-month fields. The Gregorian
//! calendar is built in; every other CLDR calendar comes from a
//! [`CalendarProvider`], normally the `occur-icu` crate (ICU4X). Occur
//! never implements a non-Gregorian calendar itself.

use crate::civil::{self, Date};
use crate::error::Error;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

/// An iCalendar month identifier: a regular month number, or a leap month
/// written with an `L` suffix (RFC 7529 §4.2: "5L" is a leap month that
/// follows the 5th regular month).
///
/// Built with [`MonthId::new`], [`MonthId::leap`] or [`MonthId::parse`];
/// the fields are private. Whether the month exists is the calendar's to
/// say (RFC 7529 §4 item 1), so the constructors take any number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonthId {
    pub(crate) num: u8,
    pub(crate) leap: bool,
}

impl MonthId {
    /// The month number (`5` for both `5` and `5L`).
    pub const fn num(self) -> u8 {
        self.num
    }
    /// True for a leap month (`5L`).
    pub const fn is_leap(self) -> bool {
        self.leap
    }
    pub const fn new(num: u8) -> MonthId {
        MonthId { num, leap: false }
    }
    pub const fn leap(num: u8) -> MonthId {
        MonthId { num, leap: true }
    }
    /// Parse `5` or `5L` (case-insensitive `L`).
    pub fn parse(s: &str) -> Option<MonthId> {
        let s = s.trim();
        let (digits, leap) = match s.strip_suffix(['L', 'l']) {
            Some(d) => (d, true),
            None => (s, false),
        };
        let digits = digits.strip_prefix('+').unwrap_or(digits);
        if digits.is_empty() || digits.len() > 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let num: u8 = digits.parse().ok()?;
        (num >= 1).then_some(MonthId { num, leap })
    }
}

impl fmt::Display for MonthId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.leap {
            write!(f, "{}L", self.num)
        } else {
            write!(f, "{}", self.num)
        }
    }
}

/// A date in some calendar system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalDate {
    pub year: i32,
    pub month: MonthId,
    pub day: u8,
}

/// A calendar operation asked about a year, month or day outside the range
/// the calendar implementation supports (ADR-0052). The expanders treat it
/// as the end of the supported range, never as a panic and never as a
/// skipped period. A third-party [`Calendar`] reports it instead of
/// panicking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OutOfRange;

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("outside the calendar's supported range")
    }
}

/// Result of a calendar operation that can leave the supported range.
pub type CalResult<T> = Result<T, OutOfRange>;

/// A calendar system as the expanders see it. Years are the calendar's
/// own (extended) year numbers; day numbers are days since 1970-01-01.
///
/// Every operation that takes or produces a year returns
/// [`Err(OutOfRange)`](OutOfRange) outside the range the implementation
/// supports (ADR-0052). `Ok(None)` keeps its old meaning: the month does
/// not occur in that (supported) year.
pub trait Calendar: Send + Sync + fmt::Debug {
    /// Canonical CLDR identifier (`gregory`, `hebrew`, ...).
    fn cldr_name(&self) -> &'static str;
    fn date_from_days(&self, days: i64) -> CalResult<CalDate>;
    /// The months of `year`, in order. Never empty for a supported year.
    fn months(&self, year: i32) -> CalResult<Vec<MonthId>>;
    /// Day number of day 1 of `month` in `year`, or `Ok(None)` if that
    /// month does not occur in that year.
    fn month_start(&self, year: i32, month: MonthId) -> CalResult<Option<i64>>;
    fn days_in_month(&self, year: i32, month: MonthId) -> CalResult<Option<u8>>;
    /// Largest regular month number (12 for Gregorian, 13 for Ethiopic).
    fn max_month(&self) -> u8;
    /// Whether `numL` can ever exist (Hebrew: only 5L; Chinese: 1L..12L).
    fn leap_month_possible(&self, num: u8) -> bool;
    /// Upper bound of BYMONTHDAY magnitudes (31 Gregorian, 30 Hebrew).
    fn max_days_in_month(&self) -> u8;
    /// Upper bound of BYYEARDAY magnitudes (366 Gregorian, 385 Hebrew).
    fn max_days_in_year(&self) -> u16;
    /// True only for Occur's built-in Gregorian calendar, the only one on
    /// which BYWEEKNO is defined (ADR-0033).
    fn is_native_gregorian(&self) -> bool {
        false
    }

    fn to_days(&self, year: i32, month: MonthId, day: u8) -> CalResult<Option<i64>> {
        let (Some(start), Some(dim)) = (
            self.month_start(year, month)?,
            self.days_in_month(year, month)?,
        ) else {
            return Ok(None);
        };
        Ok((day >= 1 && day <= dim).then_some(start + day as i64 - 1))
    }
    /// Day number of the first day of `year`.
    fn year_start(&self, year: i32) -> CalResult<i64> {
        let months = self.months(year)?;
        let first = *months.first().ok_or(OutOfRange)?;
        self.month_start(year, first)?.ok_or(OutOfRange)
    }
    /// Days in `year`, computed from the year's own months so that the
    /// last supported year has a length too.
    fn year_len(&self, year: i32) -> CalResult<i64> {
        let months = self.months(year)?;
        let last = *months.last().ok_or(OutOfRange)?;
        let end = self.month_start(year, last)?.ok_or(OutOfRange)?
            + self.days_in_month(year, last)?.ok_or(OutOfRange)? as i64;
        Ok(end - self.year_start(year)?)
    }
    /// Every month identifier the calendar can produce, in calendar order.
    fn all_month_ids(&self) -> Vec<MonthId> {
        let mut v = Vec::new();
        for n in 1..=self.max_month() {
            v.push(MonthId::new(n));
            if self.leap_month_possible(n) {
                v.push(MonthId::leap(n));
            }
        }
        v
    }
}

/// The proleptic Gregorian calendar of RFC 5545 (built in).
#[derive(Clone, Copy, Debug, Default)]
pub struct Gregorian;

impl Calendar for Gregorian {
    fn cldr_name(&self) -> &'static str {
        "gregory"
    }
    fn date_from_days(&self, days: i64) -> CalResult<CalDate> {
        if !(GREGORIAN_MIN_DAY..=GREGORIAN_MAX_DAY).contains(&days) {
            return Err(OutOfRange);
        }
        let d = Date::from_days(days);
        Ok(CalDate {
            year: d.year,
            month: MonthId::new(d.month),
            day: d.day,
        })
    }
    fn months(&self, year: i32) -> CalResult<Vec<MonthId>> {
        gregorian_year(year)?;
        Ok((1..=12).map(MonthId::new).collect())
    }
    fn month_start(&self, year: i32, month: MonthId) -> CalResult<Option<i64>> {
        gregorian_year(year)?;
        Ok((!month.leap && (1..=12).contains(&month.num))
            .then(|| civil::days_from_civil(year, month.num, 1)))
    }
    fn days_in_month(&self, year: i32, month: MonthId) -> CalResult<Option<u8>> {
        gregorian_year(year)?;
        Ok((!month.leap && (1..=12).contains(&month.num))
            .then(|| civil::days_in_month(year, month.num)))
    }
    fn max_month(&self) -> u8 {
        12
    }
    fn leap_month_possible(&self, _num: u8) -> bool {
        false
    }
    fn max_days_in_month(&self) -> u8 {
        31
    }
    fn max_days_in_year(&self) -> u16 {
        366
    }
    fn is_native_gregorian(&self) -> bool {
        true
    }
    fn year_start(&self, year: i32) -> CalResult<i64> {
        gregorian_year(year)?;
        Ok(civil::days_from_civil(year, 1, 1))
    }
    fn year_len(&self, year: i32) -> CalResult<i64> {
        gregorian_year(year)?;
        Ok(if civil::is_leap(year) { 366 } else { 365 })
    }
}

/// Years the built-in Gregorian calendar computes with (ADR-0052). This is
/// wider than the instances Occur produces (years 1..=9999 of DTSTART's
/// frame, see [`crate::spec::range`]); the margin lets a period that starts
/// before year 10000 be bounded without overflow.
pub const GREGORIAN_YEARS: core::ops::RangeInclusive<i32> = -20_000..=20_000;
const GREGORIAN_MIN_DAY: i64 = -8_024_378; // -20000-01-01
const GREGORIAN_MAX_DAY: i64 = 6_585_687; // 20000-12-31

fn gregorian_year(year: i32) -> CalResult<()> {
    if GREGORIAN_YEARS.contains(&year) {
        Ok(())
    } else {
        Err(OutOfRange)
    }
}

/// Supplies calendar systems by canonical CLDR name.
pub trait CalendarProvider: Send + Sync {
    fn calendar(&self, cldr_name: &str) -> Option<Arc<dyn Calendar>>;
}

/// The provider Occur uses unless told otherwise: Gregorian only. Built
/// with [`BuiltinCalendars::new`] or `Default`; the private field keeps
/// room for settings without a breaking change.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuiltinCalendars {
    _private: (),
}

impl BuiltinCalendars {
    pub const fn new() -> BuiltinCalendars {
        BuiltinCalendars { _private: () }
    }
}

impl CalendarProvider for BuiltinCalendars {
    fn calendar(&self, cldr_name: &str) -> Option<Arc<dyn Calendar>> {
        (cldr_name == "gregory").then(|| Arc::new(Gregorian) as Arc<dyn Calendar>)
    }
}

/// One `<type>` of the CLDR `ca` key (spec/cldr-calendar.xml): name,
/// alias, and the preferred replacement when deprecated.
pub struct CldrCalendar {
    pub name: &'static str,
    pub alias: Option<&'static str>,
    pub preferred: Option<&'static str>,
}

/// Transcribed from `spec/cldr-calendar.xml` (`<key name="ca">`); a unit
/// test re-reads the vendored file and checks this table against it.
pub const CLDR_CALENDARS: &[CldrCalendar] = &[
    CldrCalendar {
        name: "buddhist",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "chinese",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "coptic",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "dangi",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "ethioaa",
        alias: Some("ethiopic-amete-alem"),
        preferred: None,
    },
    CldrCalendar {
        name: "ethiopic",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "gregory",
        alias: Some("gregorian"),
        preferred: None,
    },
    CldrCalendar {
        name: "hebrew",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "indian",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "islamic",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "islamic-umalqura",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "islamic-tbla",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "islamic-civil",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "islamic-rgsa",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "iso8601",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "japanese",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "persian",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "roc",
        alias: None,
        preferred: None,
    },
    CldrCalendar {
        name: "islamicc",
        alias: Some("islamic-civil"),
        preferred: Some("islamic-civil"),
    },
];

/// Map an RSCALE value to its canonical CLDR calendar name (ADR-0030).
/// Names are case-insensitive; aliases map to their calendar; deprecated
/// names map to the preferred calendar (RFC 7529 §5: "islamicc" ->
/// "islamic-civil"). Anything else is an error: RFC 7529 §6 lets an agent
/// reject a rule with an unrecognised RSCALE, and Occur does.
pub fn canonical_rscale(rscale: &str) -> Result<&'static str, Error> {
    let lower = rscale.trim().to_ascii_lowercase();
    for c in CLDR_CALENDARS {
        if c.name == lower {
            return Ok(c.preferred.unwrap_or(c.name));
        }
    }
    for c in CLDR_CALENDARS {
        if c.alias == Some(lower.as_str()) && c.preferred.is_none() {
            return Ok(c.name);
        }
    }
    Err(Error::rule(alloc::format!(
        "unknown RSCALE '{rscale}' (not a CLDR calendar name or alias)"
    )))
}

/// Resolve an RSCALE value through a provider.
pub fn resolve(rscale: &str, provider: &dyn CalendarProvider) -> Result<Arc<dyn Calendar>, Error> {
    let name = canonical_rscale(rscale)?;
    provider.calendar(name).ok_or_else(|| {
        Error::unsupported(alloc::format!(
            "RSCALE '{rscale}' (CLDR '{name}') is a known calendar, but the calendar provider in \
             use does not implement it (occur-icu implements every CLDR calendar except the \
             observational 'islamic' and 'islamic-rgsa')"
        ))
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    #[test]
    fn table_matches_vendored_cldr_file() {
        let xml = include_str!("../spec/cldr-calendar.xml");
        let start = xml.find("<key name=\"ca\"").expect("ca key");
        let end = start + xml[start..].find("</key>").expect("end");
        let mut seen = Vec::new();
        for line in xml[start..end].lines().filter(|l| l.contains("<type ")) {
            let attr = |a: &str| {
                let pat = alloc::format!("{a}=\"");
                line.find(&pat).map(|i| {
                    let rest = &line[i + pat.len()..];
                    rest[..rest.find('"').unwrap()].to_string()
                })
            };
            let name = attr("name").unwrap();
            let c = CLDR_CALENDARS.iter().find(|c| c.name == name).expect(&name);
            assert_eq!(c.alias.map(str::to_string), attr("alias"), "{name}");
            assert_eq!(c.preferred.map(str::to_string), attr("preferred"), "{name}");
            seen.push(name);
        }
        assert_eq!(seen.len(), CLDR_CALENDARS.len());
    }

    #[test]
    fn canonical_names() {
        assert_eq!(canonical_rscale("GREGORIAN").unwrap(), "gregory");
        assert_eq!(canonical_rscale("Gregory").unwrap(), "gregory");
        assert_eq!(canonical_rscale("ISLAMICC").unwrap(), "islamic-civil");
        assert_eq!(canonical_rscale("ethiopic-amete-alem").unwrap(), "ethioaa");
        assert!(canonical_rscale("JULIAN").is_err());
        assert!(canonical_rscale("x-mine").is_err());
    }

    #[test]
    fn gregorian_day_bounds_match_the_year_range() {
        // ADR-0052: the day bounds are the first and last day of GREGORIAN_YEARS.
        assert_eq!(GREGORIAN_MIN_DAY, civil::days_from_civil(-20_000, 1, 1));
        assert_eq!(GREGORIAN_MAX_DAY, civil::days_from_civil(20_000, 12, 31));
        assert_eq!(
            Gregorian.date_from_days(GREGORIAN_MAX_DAY + 1),
            Err(OutOfRange)
        );
        assert_eq!(Gregorian.year_start(20_001), Err(OutOfRange));
        assert_eq!(Gregorian.year_len(9999), Ok(365));
    }

    #[test]
    fn month_ids() {
        assert_eq!(MonthId::parse("5L"), Some(MonthId::leap(5)));
        assert_eq!(MonthId::parse("12"), Some(MonthId::new(12)));
        assert_eq!(MonthId::parse("0"), None);
        assert_eq!(MonthId::parse("L"), None);
        assert_eq!(alloc::format!("{}", MonthId::leap(5)), "5L");
    }
}
