// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Layer 3: raw instances (end state, build step 3c).
//!
//! A [`RawOccurrence`] is one instance as three plain values: its key, its
//! local civil time and its UTC offset. It carries no `jiff` value, so the
//! single-stream cursor produces it without building a
//! `jiff::ZonedDateTime`, and inside a stretch of time where the zone's
//! offset does not change it needs no zone lookup at all (`TzCache`,
//! `src/tz.rs`). Bindings and command lines that print keys or parts use it;
//! most programs want [`Occurrence`] instead.

use crate::civil::{Date, DateTime};
use crate::value::Occurrence;

/// One instance as plain values (end state, build step 3c).
///
/// The three getters return exactly what [`Occurrence::key`],
/// [`Occurrence::local`] and [`Occurrence::offset_seconds`] return for
/// the same instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RawOccurrence {
    key: i64,
    local: DateTime,
    offset: Option<i32>,
}

impl RawOccurrence {
    /// A placeholder used to fill fixed-size buffers; never returned.
    pub(crate) const fn placeholder() -> RawOccurrence {
        RawOccurrence {
            key: 0,
            local: DateTime {
                date: Date {
                    year: 1970,
                    month: 1,
                    day: 1,
                },
                hour: 0,
                minute: 0,
                second: 0,
            },
            offset: None,
        }
    }

    /// A date or a floating or UTC time: the key is the civil time itself.
    pub(crate) fn civil(local: DateTime, offset: Option<i32>) -> RawOccurrence {
        RawOccurrence {
            key: local.civil_seconds(),
            local,
            offset,
        }
    }

    /// A zoned instant: Unix seconds, the local time there and the offset.
    pub(crate) fn zoned(key: i64, local: DateTime, offset: i32) -> RawOccurrence {
        RawOccurrence {
            key,
            local,
            offset: Some(offset),
        }
    }

    /// The parts of an [`Occurrence`].
    pub(crate) fn of(o: &Occurrence) -> RawOccurrence {
        RawOccurrence {
            key: o.key(),
            local: o.local(),
            offset: o.offset_seconds(),
        }
    }

    /// Total-order key, as [`Occurrence::key`]: Unix seconds for UTC and
    /// zoned sets, civil seconds since 1970 for dates and floating times.
    pub fn key(&self) -> i64 {
        self.key
    }

    /// The local civil date-time, as [`Occurrence::local`] (midnight for
    /// dates; after any DST-gap shift for zoned values).
    pub fn local(&self) -> DateTime {
        self.local
    }

    /// UTC offset in seconds, as [`Occurrence::offset_seconds`] (0 for UTC;
    /// `None` for dates and floating times).
    pub fn offset_seconds(&self) -> Option<i32> {
        self.offset
    }
}
