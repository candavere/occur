// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! # Occur
//!
//! A recurrence engine for iCalendar recurrence sets: DTSTART, RRULE,
//! RDATE and EXDATE as specified in RFC 5545 §3.3.10 and §3.8.5 with its
//! verified errata, the RFC 7529 RSCALE and SKIP extensions, VTIMEZONE
//! definitions for non-IANA TZIDs, RECURRENCE-ID overrides, and jCal /
//! xCal codecs for the RECUR value. Occur is not a VCALENDAR toolkit
//! (ADR-0001).
//!
//! ```
//! use occur::RecurrenceSet;
//!
//! let set = RecurrenceSet::parse(
//!     "DTSTART;TZID=America/New_York:20250307T023000\n\
//!      RRULE:FREQ=DAILY;COUNT=5",
//! ).unwrap();
//! let v: Vec<String> = set.iter().unwrap().map(|o| o.to_string()).collect();
//! // 2025-03-09 02:30 does not exist in New York; per RFC 5545 §3.3.5 and
//! // erratum 4271 it is interpreted with the offset before the gap
//! // (ADR-0005), and it counts toward COUNT (ADR-0008).
//! assert_eq!(v[2], "2025-03-09T03:30:00-04:00[America/New_York]");
//! assert_eq!(v.len(), 5);
//! ```
//!
//! The two expansion strategies that must agree (ADR-0011) are a lazy
//! next-occurrence [`Strategy::Cursor`] (the default) and a bounded
//! generate-and-filter [`Strategy::Oracle`]. The test suite requires them
//! to agree.

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

// ADR-0040: the Gregorian core needs only `alloc`.
extern crate alloc;

mod access;
// ADR-0050: the Rust example in README.md is compiled and run as a doc-test.
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
pub mod calendar;
pub mod civil;
pub mod codec;
mod cursor;
mod error;
// Internal period kernels, public only for the Kani harnesses and fuzz targets.
#[doc(hidden)]
pub mod kernels;
mod oracle;
mod plan;
pub mod range;
pub mod rule;
mod set;
// ADR-0061: step counting for cost bounds in tests.
#[cfg_attr(not(feature = "step-count"), allow(dead_code))]
#[doc(hidden)]
pub mod steps;
pub mod tz;
pub mod value;
pub mod vtimezone;

pub use calendar::{
    BuiltinCalendars, CalDate, CalResult, Calendar, CalendarProvider, Gregorian, MonthId,
    OutOfRange,
};
pub use error::Error;
pub use plan::GapPolicy;
pub use range::{EndReason, tzdb_version};
pub use rule::{ByDay, Freq, Rule, RuleBuilder, Skip, Until};
pub use steps::DEFAULT_STEP_BUDGET;
// S3: Occur's zoned values are jiff types; re-exported so callers use the
// same version.
pub use jiff;
pub use set::{
    Instance, Instances, Iter, MultipleRrules, Nth, Options, Override, Range, RecurrenceSet,
    SetIter, Strategy,
};
pub use value::{Occurrence, Stamp};
