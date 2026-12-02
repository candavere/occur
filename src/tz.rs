// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Time-zone lookup and resolution of local times (RFC 5545 §3.3.5).
//!
//! ADR-0002: Occur uses jiff's *bundled* copy of the IANA tz database
//! (`tzdb-bundle-always`, `TimeZoneDatabase::bundled()`), never the host's
//! zoneinfo, so results are reproducible and tests run offline. The tzdb
//! version is pinned by the `jiff-tzdb` entry in `Cargo.lock`.
//!
//! ADR-0028 / ADR-0035: a TZID that is not an IANA name may be defined by a
//! VTIMEZONE in the input; it is compiled into a jiff `TimeZone` and then
//! resolved through exactly the same API.

use crate::civil::DateTime;
use crate::error::Error;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use jiff::Timestamp;
use jiff::tz::{AmbiguousOffset, TimeZone, TimeZoneDatabase};

/// Look up an IANA time zone name in the bundled database.
pub fn lookup(name: &str) -> Result<TimeZone, Error> {
    TimeZoneDatabase::bundled()
        .get(name)
        .map_err(|e| Error::value(format!("unknown TZID '{name}': {e}")))
}

/// The zones a parse can refer to: the bundled IANA database plus any
/// VTIMEZONE definitions supplied with the input (ADR-0028).
#[derive(Clone, Debug, Default)]
pub struct Zones {
    custom: BTreeMap<String, TimeZone>,
    /// The IANA database to read; `None` is jiff's bundled copy (ADR-0002).
    db: Option<TimeZoneDatabase>,
}

impl Zones {
    pub fn new() -> Zones {
        Zones::default()
    }

    /// Zones read from `db` instead of the bundled database
    /// ([`Options::tzdb`](crate::Options::tzdb)).
    pub fn with_db(db: Option<TimeZoneDatabase>) -> Zones {
        Zones {
            custom: BTreeMap::new(),
            db,
        }
    }

    /// Look up an IANA name in this set's database.
    pub fn lookup_iana(&self, name: &str) -> Result<TimeZone, Error> {
        match &self.db {
            None => lookup(name),
            Some(db) => db
                .get(name)
                .map_err(|e| Error::value(format!("unknown TZID '{name}': {e}"))),
        }
    }

    /// Register a compiled VTIMEZONE under its TZID.
    pub fn insert(&mut self, tzid: &str, tz: TimeZone) {
        self.custom.insert(tzid.to_string(), tz);
    }

    pub fn custom_names(&self) -> impl Iterator<Item = &str> {
        self.custom.keys().map(String::as_str)
    }

    /// Resolve a TZID parameter value. RFC 5545 §3.2.19 allows a "/"
    /// prefix marking a globally unique identifier; it is stripped. An
    /// IANA name always wins over a VTIMEZONE of the same name.
    pub fn lookup(&self, tzid: &str) -> Result<TimeZone, Error> {
        let name = tzid.strip_prefix('/').unwrap_or(tzid);
        match self.lookup_iana(name) {
            Ok(tz) => Ok(tz),
            Err(e) => self
                .custom
                .get(tzid)
                .or_else(|| self.custom.get(name))
                .cloned()
                .ok_or(e),
        }
    }
}

/// What happened when a local time was placed in a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Transition {
    /// The local time exists exactly once.
    None,
    /// The local time does not exist (spring-forward gap).
    Gap,
    /// The local time exists twice (fall-back fold).
    Fold,
}

/// A local time resolved in a zone, with how it met a transition.
pub struct Resolved {
    pub zoned: jiff::ZonedDateTime,
    pub transition: Transition,
}

pub(crate) fn to_jiff(dt: DateTime) -> Result<jiff::civil::DateTime, Error> {
    jiff::civil::DateTime::new(
        i16::try_from(dt.date.year).map_err(|_| Error::value("year out of range"))?,
        dt.date.month as i8,
        dt.date.day as i8,
        dt.hour as i8,
        dt.minute as i8,
        dt.second as i8,
        0,
    )
    .map_err(|e| Error::value(format!("{e}")))
}

/// Resolve a local civil time in `tz` per RFC 5545 §3.3.5:
///
/// > If, based on the definition of the referenced time zone, the local
/// > time described occurs more than once (when changing from daylight to
/// > standard time), the DATE-TIME value refers to the first occurrence of
/// > the referenced time. [...] If the local time described does not occur
/// > (when changing from standard to daylight time), the DATE-TIME value is
/// > interpreted using the UTC offset before the gap in local times.
///
/// Both rules are exactly jiff's `compatible` disambiguation; the result is
/// a resolved instant plus offset.
pub fn resolve(dt: DateTime, tz: &TimeZone) -> Result<Resolved, Error> {
    let amb = tz.to_ambiguous_zoned_datetime(to_jiff(dt)?);
    let transition = match amb.offset() {
        AmbiguousOffset::Unambiguous { .. } => Transition::None,
        AmbiguousOffset::Gap { .. } => Transition::Gap,
        AmbiguousOffset::Fold { .. } => Transition::Fold,
    };
    // ADR-0052: for a valid civil time this only fails when the instant
    // falls outside jiff's timestamp range.
    let zoned = amb.compatible().map_err(|e| {
        Error::out_of_range(format!(
            "{dt} in {} is past the last supported instant: {e}",
            tz.iana_name().unwrap_or("the given time zone")
        ))
    })?;
    Ok(Resolved { zoned, transition })
}

/// True if `dt` does not exist as a local time in `tz`.
pub fn is_gap(dt: DateTime, tz: &TimeZone) -> Result<bool, Error> {
    Ok(matches!(
        tz.to_ambiguous_zoned_datetime(to_jiff(dt)?).offset(),
        AmbiguousOffset::Gap { .. }
    ))
}

const H26: i64 = 26 * 3600;

/// Smallest and largest UTC offset `tz` uses at any instant in `[lo, hi]`
/// (Unix seconds), read from its transitions.
fn offset_range(tz: &TimeZone, lo: i64, hi: i64) -> (i64, i64) {
    let Ok(start) = Timestamp::from_second(lo) else {
        return (-H26, H26);
    };
    let first = i64::from(tz.to_offset(start).seconds());
    let (mut min, mut max) = (first, first);
    for t in tz.following(start) {
        if t.timestamp().as_second() > hi {
            break;
        }
        let o = i64::from(t.offset().seconds());
        min = min.min(o);
        max = max.max(o);
    }
    (min, max)
}

/// Lower bound on the instant (Unix seconds) of any local time at or after
/// civil time `c` in `tz` (ADR-0011). Offsets are bounded by 26 hours, so
/// only local times in `[c, c + 52h]` can map below `c + 26h`; their
/// instants lie in `[c - 26h, c + 78h]`.
pub fn key_floor(tz: &TimeZone, c: i64) -> i64 {
    let (_, max) = offset_range(tz, c - 2 * H26, c + 3 * H26);
    (c - max).min(c + H26)
}

/// Upper bound on the instant of any local time at or before civil time
/// `c` (mirror of [`key_floor`], used by reverse iteration, ADR-0036).
pub fn key_ceiling(tz: &TimeZone, c: i64) -> i64 {
    let (min, _) = offset_range(tz, c - 3 * H26, c + 2 * H26);
    (c - min).max(c - H26)
}

/// Lower bound on the civil time of any local time whose instant is at or
/// after `k` (ADR-0036).
pub fn civil_floor(tz: &TimeZone, k: i64) -> i64 {
    let (min, _) = offset_range(tz, k - 2 * H26, k + 2 * H26);
    (k + min).min(k + H26)
}

/// Upper bound on the civil time of any local time whose instant is at or
/// before `k` (ADR-0036).
pub fn civil_ceiling(tz: &TimeZone, k: i64) -> i64 {
    let (_, max) = offset_range(tz, k - 2 * H26, k + 2 * H26);
    (k + max).max(k - H26)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::Date;

    fn dt(y: i32, m: u8, d: u8, h: u8, mi: u8) -> DateTime {
        DateTime::new(Date::new(y, m, d).unwrap(), h, mi, 0).unwrap()
    }

    /// The two worked examples in RFC 5545 §3.3.5.
    #[test]
    fn rfc_3_3_5_examples() {
        let ny = lookup("America/New_York").unwrap();
        // TZID=America/New_York:20071104T013000 -> 1:30 A.M. EDT (UTC-04:00)
        let r = resolve(dt(2007, 11, 4, 1, 30), &ny).unwrap();
        assert_eq!(r.transition, Transition::Fold);
        assert_eq!(r.zoned.offset().seconds(), -4 * 3600);
        assert_eq!(r.zoned.datetime().hour(), 1);
        // TZID=America/New_York:20070311T023000 -> 3:30 A.M. EDT (UTC-04:00)
        let r = resolve(dt(2007, 3, 11, 2, 30), &ny).unwrap();
        assert_eq!(r.transition, Transition::Gap);
        assert_eq!(r.zoned.offset().seconds(), -4 * 3600);
        assert_eq!(r.zoned.datetime().hour(), 3);
        assert_eq!(r.zoned.datetime().minute(), 30);
    }
}
