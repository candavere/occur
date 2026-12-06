// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Layer 2: time zones. Lookup and resolution of local times (RFC 5545
//! §3.3.5), the DST-gap policy ([`GapPolicy`]) and the bundled tzdb's
//! version ([`tzdb_version`]).
//!
//! ADR-0002: Occur uses jiff's *bundled* copy of the IANA tz database
//! (`tzdb-bundle-always`, `TimeZoneDatabase::bundled()`), never the host's
//! zoneinfo, so results are reproducible and tests run offline. The tzdb
//! version is pinned by the `jiff-tzdb` entry in `Cargo.lock`.
//!
//! ADR-0002 (amended): the bundle is the `bundled-tzdb` feature, which
//! `std` and the default features enable. A no_std build without it has an
//! empty bundled database: an IANA TZID is then found only in a database
//! passed with `Options::with_tzdb`, and is otherwise an unknown TZID.
//!
//! ADR-0028 / ADR-0035: a TZID that is not an IANA name may be defined by a
//! VTIMEZONE in the input; it is compiled into a jiff `TimeZone` and then
//! resolved through exactly the same API.

use crate::civil::DateTime;
use crate::error::Error;
// A-PD: the DST-gap policy and the tzdb version are part of the Layer 2
// time-zone module (they were at the crate root before 0.2).
pub use crate::plan::GapPolicy;
#[cfg(feature = "bundled-tzdb")]
pub use crate::range::tzdb_version;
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
    /// ([`Options::tzdb`](crate::options::Options::tzdb)).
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
#[non_exhaustive]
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
#[doc(hidden)]
pub fn key_floor(tz: &TimeZone, c: i64) -> i64 {
    let (_, max) = offset_range(tz, c - 2 * H26, c + 3 * H26);
    (c - max).min(c + H26)
}

/// Upper bound on the instant of any local time at or before civil time
/// `c` (mirror of [`key_floor`], used by reverse iteration, ADR-0036).
#[doc(hidden)]
pub fn key_ceiling(tz: &TimeZone, c: i64) -> i64 {
    let (min, _) = offset_range(tz, c - 3 * H26, c + 2 * H26);
    (c - min).max(c - H26)
}

/// Lower bound on the civil time of any local time whose instant is at or
/// after `k` (ADR-0036).
#[doc(hidden)]
pub fn civil_floor(tz: &TimeZone, k: i64) -> i64 {
    let (min, _) = offset_range(tz, k - 2 * H26, k + 2 * H26);
    (k + min).min(k + H26)
}

/// Upper bound on the civil time of any local time whose instant is at or
/// before `k` (ADR-0036).
#[doc(hidden)]
pub fn civil_ceiling(tz: &TimeZone, k: i64) -> i64 {
    let (_, max) = offset_range(tz, k - 2 * H26, k + 2 * H26);
    (k + max).max(k - H26)
}

/// The offset bracket around the instants a forward cursor is visiting
/// (end state, build step 3c): every instant in `[lo, hi)` has offset
/// `off`, read from the zone's transitions with `to_offset`, `preceding`
/// and `following`. Inside the bracket, away from its edges, the key bounds
/// and the resolution of a local time need no zone lookup:
///
/// * [`key_floor`] reads the offsets in `[c - 52h, c + 78h]`; when that
///   window lies inside the bracket the only offset is `off`, so the bound
///   is `c - off`, exactly what `key_floor` computes.
/// * A local time `c` with `c - off` in `[lo + 52h, hi - 52h)` has the
///   instant `c - off` in the bracket. Any other instant `c - o` with offset
///   `o` would lie outside the bracket, at least 52 hours from `c - off`,
///   which needs `|o - off| >= 52h`; offsets are below 26 hours in
///   magnitude, so `c` exists exactly once (no gap, no fold).
///
/// Anywhere else it falls back to the zone lookups.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TzCache {
    lo: i64,
    hi: i64,
    off: i64,
}

impl TzCache {
    /// An empty bracket: the first use reads the zone.
    pub(crate) const fn new() -> TzCache {
        TzCache {
            lo: 0,
            hi: 0,
            off: 0,
        }
    }

    /// Read the bracket holding instant `t` (three zone lookups).
    fn refresh(&mut self, tz: &TimeZone, t: i64) {
        let Ok(ts) = Timestamp::from_second(t) else {
            *self = TzCache::new();
            return;
        };
        self.off = i64::from(tz.to_offset(ts).seconds());
        // `preceding` yields transitions strictly before its argument and
        // `following` strictly after it.
        self.lo = Timestamp::from_second(t.saturating_add(1))
            .ok()
            .and_then(|after| tz.preceding(after).next())
            .map_or(i64::MIN, |tr| tr.timestamp().as_second());
        self.hi = tz
            .following(ts)
            .next()
            .map_or(i64::MAX, |tr| tr.timestamp().as_second());
    }

    fn covers(&self, from: i64, to: i64) -> bool {
        self.lo <= from && to < self.hi
    }

    /// [`key_floor`], with no zone lookup inside the bracket.
    pub(crate) fn key_floor(&mut self, tz: &TimeZone, c: i64) -> i64 {
        let (from, to) = (c.saturating_sub(2 * H26), c.saturating_add(3 * H26));
        if !self.covers(from, to) && (from >= self.hi || to < self.lo) {
            self.refresh(tz, from);
        }
        if self.covers(from, to) {
            c - self.off
        } else {
            key_floor(tz, c)
        }
    }

    /// The instant and offset of local time `dt` (civil seconds `c`) when
    /// it lies inside the bracket, away from its edges; `None` otherwise
    /// (the caller then uses [`resolve`]).
    pub(crate) fn interior(&mut self, tz: &TimeZone, c: i64) -> Option<(i64, i32)> {
        let guess = c.saturating_sub(self.off);
        if guess >= self.hi || guess < self.lo {
            self.refresh(tz, guess);
        }
        let t = c.saturating_sub(self.off);
        // ADR-0052: an instant past jiff's range is not resolved here, so
        // the caller's lookup reports the range end as before.
        let inside = self.covers(t.saturating_sub(2 * H26), t.saturating_add(2 * H26))
            && Timestamp::from_second(t.saturating_sub(2 * H26)).is_ok()
            && Timestamp::from_second(t.saturating_add(2 * H26)).is_ok();
        // An offset is below 26 hours in magnitude, so it fits an i32.
        let off = i32::try_from(self.off).ok()?;
        inside.then_some((t, off))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::Date;

    /// `TzCache` gives exactly `key_floor` and `resolve`, hour by hour
    /// across New York's, London's and Lord Howe's transitions and a fixed
    /// offset zone (end state, build step 3c).
    #[cfg(feature = "bundled-tzdb")]
    #[test]
    fn tz_cache_matches_the_lookups() {
        let mut hits = 0u32;
        for name in [
            "America/New_York",
            "Europe/London",
            "Australia/Lord_Howe",
            "Asia/Kolkata",
            "UTC",
        ] {
            let tz = lookup(name).unwrap();
            let mut cache = TzCache::new();
            let start = dt(2024, 1, 1, 0, 0).civil_seconds();
            for step in 0..(24 * 400) {
                let c = start + step * 3600 + 1800;
                assert_eq!(cache.key_floor(&tz, c), key_floor(&tz, c), "{name} {c}");
                let civil = DateTime::from_civil_seconds(c);
                if let Some((t, off)) = cache.interior(&tz, c) {
                    hits += 1;
                    let r = resolve(civil, &tz).unwrap();
                    assert_eq!(r.transition, Transition::None, "{name} {c}");
                    assert_eq!(r.zoned.timestamp().as_second(), t, "{name} {c}");
                    assert_eq!(r.zoned.offset().seconds(), off, "{name} {c}");
                }
            }
        }
        // Most hours are inside a bracket.
        assert!(hits > 5 * 24 * 300, "{hits}");
    }

    fn dt(y: i32, m: u8, d: u8, h: u8, mi: u8) -> DateTime {
        DateTime::new(Date::new(y, m, d).unwrap(), h, mi, 0).unwrap()
    }

    /// The two worked examples in RFC 5545 §3.3.5.
    #[cfg(feature = "bundled-tzdb")]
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
