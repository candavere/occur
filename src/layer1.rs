// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Layer 1 (A-PD 1): `occur::parse` and `occur::next`, a rule and its
//! start in, instances out. Both are thin wrappers over
//! [`RecurrenceSet::from_parts`](crate::sets::RecurrenceSet::from_parts)
//! with default options, so they run the same checks and give the same
//! instances as parsing the two content lines.

use crate::civil::{Date, DateTime};
use crate::error::Error;
use crate::rule::Rule;
use crate::set::{Options, RecurrenceSet};
use crate::value::{Occurrence, Stamp, parse_dtstart};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

mod sealed {
    pub trait Sealed {}
}

/// A DTSTART for [`parse`] and [`next`]: the first instance of the rule and
/// the source of its missing parts (RFC 5545 §3.3.10). There is no default
/// and nothing is inferred; every call names its start.
///
/// Implemented for:
///
/// - `&str` and `String`: a DTSTART content line or just its value, read
///   like [`sets::parse_dtstart`](crate::sets::parse_dtstart):
///   `"20260105T090000"` (floating local time), `"20260105T090000Z"`
///   (UTC), `"TZID=Europe/Berlin:20260105T090000"` (zoned),
///   `"VALUE=DATE:20260105"` (all-day), or the same with a leading
///   `DTSTART;` or `DTSTART:`.
/// - [`sets::Stamp`](crate::sets::Stamp), a parsed value.
/// - [`civil::Date`](crate::civil::Date): an all-day start
///   (`VALUE=DATE`).
/// - [`civil::DateTime`](crate::civil::DateTime): a floating local time.
///
/// The trait is sealed: these are the only implementations, so more can be
/// added without a breaking change.
pub trait IntoDtstart: sealed::Sealed {
    /// The DTSTART value, or the error a malformed string gives.
    fn into_dtstart(self) -> Result<Stamp, Error>;
}

impl sealed::Sealed for &str {}
impl IntoDtstart for &str {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        parse_dtstart(self)
    }
}

impl sealed::Sealed for &String {}
impl IntoDtstart for &String {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        parse_dtstart(self)
    }
}

impl sealed::Sealed for String {}
impl IntoDtstart for String {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        parse_dtstart(&self)
    }
}

impl sealed::Sealed for Stamp {}
impl IntoDtstart for Stamp {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        Ok(self)
    }
}

impl sealed::Sealed for &Stamp {}
impl IntoDtstart for &Stamp {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        Ok(self.clone())
    }
}

impl sealed::Sealed for Date {}
impl IntoDtstart for Date {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        Ok(Stamp::Date(self))
    }
}

impl sealed::Sealed for DateTime {}
impl IntoDtstart for DateTime {
    fn into_dtstart(self) -> Result<Stamp, Error> {
        Ok(Stamp::Floating(self))
    }
}

/// The instances of one RRULE from `dtstart`, in order, lazily.
///
/// `rule` is an RRULE value, with or without a leading `RRULE:`
/// (`"FREQ=DAILY;COUNT=5"`). `dtstart` is required; see [`IntoDtstart`]
/// for the forms it takes. The first instance is always DTSTART itself
/// (ADR-0009). A rule without COUNT or UNTIL runs to the end of the
/// supported range (year 9999), so take what you need:
///
/// ```
/// let mondays: Vec<String> = occur::parse("FREQ=WEEKLY;BYDAY=MO", "20260105T090000")?
///     .take(2)
///     .map(|t| t.to_string())
///     .collect();
/// assert_eq!(mondays, ["2026-01-05T09:00:00", "2026-01-12T09:00:00"]);
/// # Ok::<(), occur::Error>(())
/// ```
///
/// Default options apply: the Gregorian calendar only (RSCALE needs
/// [`options::Options::with_calendars`](crate::options::Options::with_calendars)),
/// nonexistent local times shifted forward (ADR-0005), and the default
/// step budget (ADR-0063). For RDATE, EXDATE, overrides, `nth` or
/// `between`, use [`sets::RecurrenceSet`](crate::sets::RecurrenceSet).
///
/// # Errors
///
/// [`Error::Rule`] for a malformed RRULE or for more than one line in
/// `rule`, [`Error::Value`] for a malformed DTSTART or one of the wrong
/// type for the rule (for example a UTC UNTIL with a floating DTSTART),
/// [`Error::Unsupported`] and [`Error::OutOfRange`] as for
/// [`RecurrenceSet::parse`](crate::sets::RecurrenceSet::parse).
pub fn parse(
    rule: &str,
    dtstart: impl IntoDtstart,
) -> Result<impl Iterator<Item = Occurrence>, Error> {
    let start = dtstart.into_dtstart()?;
    if rule.contains(['\r', '\n']) {
        return Err(Error::rule(
            "the rule has more than one line; occur::parse takes one RRULE value \
             (use sets::RecurrenceSet::parse for content lines)",
        ));
    }
    let rule = Rule::parse(rule)?;
    let set = RecurrenceSet::from_parts(
        start,
        vec![rule],
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Options::default(),
    )?;
    set.iter()
}

/// The first `n` instances of one RRULE from `dtstart`: [`parse`] followed
/// by `take(n)`. Fewer than `n` when the rule ends first.
///
/// ```
/// let v = occur::next("FREQ=MONTHLY;BYMONTHDAY=-1", "VALUE=DATE:20260131", 3)?;
/// let v: Vec<String> = v.iter().map(|t| t.to_string()).collect();
/// assert_eq!(v, ["2026-01-31", "2026-02-28", "2026-03-31"]);
/// # Ok::<(), occur::Error>(())
/// ```
///
/// # Errors
///
/// As for [`parse`].
pub fn next(rule: &str, dtstart: impl IntoDtstart, n: usize) -> Result<Vec<Occurrence>, Error> {
    Ok(parse(rule, dtstart)?.take(n).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn same_instances_as_the_content_lines() {
        let lines = "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=4";
        let set = RecurrenceSet::parse(lines).unwrap();
        let want: Vec<String> = set.iter().unwrap().map(|o| o.to_string()).collect();
        for start in [
            "TZID=America/New_York:20260307T023000",
            "DTSTART;TZID=America/New_York:20260307T023000",
        ] {
            let got: Vec<String> = parse("RRULE:FREQ=DAILY;COUNT=4", start)
                .unwrap()
                .map(|o| o.to_string())
                .collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn typed_starts() {
        let d = Date::new(2026, 1, 31).unwrap();
        let a = next("FREQ=DAILY", d, 2).unwrap();
        assert_eq!(a[1].to_string(), "2026-02-01");
        let dt = DateTime::new(d, 9, 0, 0).unwrap();
        let b = next("FREQ=DAILY", dt, 1).unwrap();
        assert_eq!(b[0].to_string(), "2026-01-31T09:00:00");
        let s = parse_dtstart("20260131T090000Z").unwrap();
        assert_eq!(
            next("FREQ=DAILY", &s, 1).unwrap(),
            next("FREQ=DAILY", s, 1).unwrap()
        );
    }

    #[test]
    fn one_line_only_and_errors_are_typed() {
        let e = next("FREQ=DAILY\nRDATE:20260101", "20260101T000000", 1).unwrap_err();
        assert_eq!(e.kind(), crate::ErrorKind::Rule);
        let e = next("FREQ=DAILY", "", 1).unwrap_err();
        assert_eq!(e.kind(), crate::ErrorKind::Value);
        let e = next("FREQ=DAILY;UNTIL=20260105T000000Z", "20260101T000000", 1).unwrap_err();
        assert_eq!(e.kind(), crate::ErrorKind::Value);
    }
}
