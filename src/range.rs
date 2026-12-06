// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The supported range and the reasons an expansion ends (ADR-0052).
//!
//! An occurrence is inside the supported range when its civil value, in
//! its own frame (the date for DATE, the wall clock for floating and
//! zoned values, UTC for UTC values), is at or before
//! [`MAX_CIVIL`] = 9999-12-31T23:59:59, and, for a zoned value, its
//! instant is at or before [`max_instant`] (jiff's largest timestamp). The
//! limit is whichever of the two comes first. Expansion stops there and
//! reports [`EndReason::RangeEnd`] instead of ending silently.

use crate::civil::{Date, DateTime};

/// Why an expansion ended. Iterators report it once they have returned
/// `None` (ADR-0052).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EndReason {
    /// Every member was produced: the set has no RRULE, or a bounded
    /// strategy (the oracle) reached its horizon.
    Exhausted,
    /// The rule's COUNT was reached.
    Count,
    /// The rule's UNTIL was passed.
    Until,
    /// The next member would lie past the end of the supported range.
    RangeEnd,
    /// No later period can produce an instance. For Gregorian rules this
    /// is proven (ADR-0010); RSCALE rules never end this way (ADR-0054).
    EmptySpan,
}

impl EndReason {
    /// A short lower-case description, used by the CLI and the bindings.
    pub fn as_str(self) -> &'static str {
        match self {
            EndReason::Exhausted => "exhausted",
            EndReason::Count => "count",
            EndReason::Until => "until",
            EndReason::RangeEnd => "range-end",
            EndReason::EmptySpan => "empty-span",
        }
    }
}

impl core::fmt::Display for EndReason {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The last civil value Occur produces, in the value's own frame.
pub const MAX_CIVIL: DateTime = DateTime {
    date: Date {
        year: 9999,
        month: 12,
        day: 31,
    },
    hour: 23,
    minute: 59,
    second: 59,
};

/// Largest Gregorian year of any produced value.
pub const MAX_YEAR: i32 = 9999;

/// The last instant a zoned value can have: jiff's largest timestamp, in
/// Unix seconds (9999-12-30T22:00:00Z for jiff 1.0).
pub fn max_instant() -> i64 {
    jiff::Timestamp::MAX.as_second()
}

/// The version of the IANA time zone database bundled into this build
/// (ADR-0053). Results for zoned values are deterministic for a given
/// Occur version and `Cargo.lock`; this string names the tzdb they used.
///
/// Only with the `bundled-tzdb` feature (on by default and with `std`;
/// ADR-0002, amended): a no_std build without it bundles no tzdb.
#[cfg(feature = "bundled-tzdb")]
pub fn tzdb_version() -> &'static str {
    jiff_tzdb::VERSION
}
