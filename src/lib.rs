// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! # Occur
//!
//! Occur expands iCalendar recurrence rules (RFC 5545 `RRULE`) into the
//! dates and times they describe, with a defined answer for every DST gap
//! and overlap.
//!
//! ## Layer 1: one call
//!
//! Give [`parse`] a rule and its start (`DTSTART`). The start is required:
//! Occur never assumes "now" or any other default.
//!
//! ```
//! for t in occur::parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=3", "20260105T090000")? {
//!     println!("{t}");
//! }
//! // 2026-01-05T09:00:00, 2026-01-07T09:00:00, 2026-01-12T09:00:00
//!
//! let first = occur::next("FREQ=DAILY", "TZID=America/New_York:20260307T023000", 3)?;
//! // 8 March 2026 02:30 does not exist in New York; the default is to
//! // shift it forward by the length of the gap (ADR-0005).
//! assert_eq!(first[1].to_string(), "2026-03-08T03:30:00-04:00[America/New_York]");
//! # Ok::<(), occur::Error>(())
//! ```
//!
//! The start is anything that implements [`IntoDtstart`]: a `DTSTART`
//! content line or its value as a string (`"20260105T090000"`,
//! `"TZID=Europe/Berlin:20260105T090000"`, `"VALUE=DATE:20260105"`,
//! `"DTSTART;TZID=Europe/Berlin:20260105T090000"`), a
//! [`sets::Stamp`], a [`civil::Date`] (an all-day start) or a
//! [`civil::DateTime`] (a floating local time). Errors are an [`Error`]:
//! `Display` is one plain line, [`Error::details`] has the property,
//! position and RFC reference.
//!
//! ## Layer 2: common tasks
//!
//! Named modules, each for one job:
//!
//! - [`sets`]: a whole recurrence set (`RDATE`, `EXDATE`, several content
//!   lines, `RECURRENCE-ID` overrides) with [`sets::RecurrenceSet`].
//! - [`query`]: what the set methods return (`nth`, `between`, reverse
//!   iteration, end reasons).
//! - [`builder`]: build a rule in code ([`builder::Rule::builder`]).
//! - [`tz`]: time zones, the DST-gap policy and the tzdb version.
//! - [`civil`]: dates and times without a zone.
//! - [`options`]: parsing and compatibility options and the step budget.
//! - [`diagnostics`]: the parts of an [`Error`].
//!
//! ## Layer 3: the specification
//!
//! [`spec`] has the raw property and RFC 7529 types: calendars for
//! `RSCALE`, `SKIP`, `VTIMEZONE`, the jCal and xCal codecs, raw value
//! parsers and the range constants. `BYSETPOS` and the other rule parts are
//! methods of [`builder::Rule`] and [`builder::RuleBuilder`].
//!
//! The table of every public item and its layer is
//! [docs/API_LAYERS.md](https://github.com/candavere/occur/blob/main/docs/API_LAYERS.md).
//!
//! Expansion uses a lazy next-occurrence cursor. A bounded
//! generate-and-filter oracle, kept for verification and not part of the
//! public API, must agree with it (ADR-0011); the test suite requires it.
//!
//! ## Cargo features
//!
//! - `std` (default): implies `alloc` and `bundled-tzdb`.
//! - `alloc`: the no_std core (ADR-0040).
//! - `bundled-tzdb` (default, and with `std`): jiff's bundled IANA tzdb and
//!   `tz::tzdb_version()` (ADR-0002). A no_std build may leave it out; IANA
//!   TZIDs are then found only in a database passed with
//!   [`options::Options::with_tzdb`].
//! - `serde`: `Serialize` / `Deserialize` for [`builder::Rule`],
//!   [`builder::Freq`], [`civil::Weekday`], [`builder::ByDay`],
//!   [`builder::MonthId`], [`civil::Date`], [`civil::DateTime`] and
//!   [`sets::Stamp`], each as one string.
//! - `chrono`, `time`: conversions between [`civil::Date`],
//!   [`civil::DateTime`], [`sets::Stamp`] and [`Occurrence`] and those
//!   crates' date and time types.

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

// ADR-0040: the Gregorian core needs only `alloc`.
extern crate alloc;

mod access;
// ADR-0050, A-PD 6: the Rust examples in README.md and in the Common tasks
// and Guide pages are compiled and run as doc-tests.
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/common-tasks.md")]
struct CommonTasksDoctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/guide.md")]
struct GuideDoctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/cookbook.md")]
struct CookbookDoctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/compat.md")]
struct CompatDoctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/migration/rust-rrule.md")]
struct MigrationRustRruleDoctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/migration/rfc8984.md")]
struct MigrationRfc8984Doctests;
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../docs/recipes/rust-calendar-parsers.md")]
struct RecipeCalendarParsersDoctests;
mod calendar;
pub mod civil;
mod codec;
mod compat;
mod cursor;
mod error;
// Optional `serde`, `chrono` and `time` trait implementations.
mod interop;
// Internal period kernels, public only for the Kani harnesses and fuzz targets.
#[doc(hidden)]
pub mod kernels;
mod layer1;
mod oracle;
mod plan;
mod range;
mod raw;
mod rule;
mod set;
// ADR-0061: step counting for cost bounds in tests.
#[cfg_attr(not(feature = "step-count"), allow(dead_code))]
#[doc(hidden)]
pub mod steps;
mod text;
pub mod tz;
mod value;
mod vtimezone;

// ---- Layer 1 (A-PD 1): the crate root ----------------------------------

pub use error::{Error, ErrorKind};
pub use layer1::{IntoDtstart, next, parse};
// S3: Occur's zoned values are jiff types; re-exported so callers use the
// same version.
pub use jiff;
pub use value::Occurrence;

// ---- Layer 2 (A-PD 1): named modules ----------------------------------
// `civil` and `tz` are file modules; the rest re-export items defined in
// private modules, so every public item has exactly one public path.

/// Layer 2: build an RRULE in code instead of parsing a string.
///
/// ```
/// use occur::builder::{Freq, Rule};
///
/// let r = Rule::builder(Freq::Weekly).count(3).build()?;
/// assert_eq!(r.to_string(), "FREQ=WEEKLY;COUNT=3");
/// # Ok::<(), occur::Error>(())
/// ```
pub mod builder {
    pub use crate::calendar::MonthId;
    pub use crate::rule::{ByDay, Freq, Rule, RuleBuilder, Until};
}

/// Layer 2: whole recurrence sets. DTSTART, RRULE, RDATE and EXDATE
/// content lines, RECURRENCE-ID overrides, and the DATE / DATE-TIME values
/// they hold.
///
/// ```
/// use occur::sets::RecurrenceSet;
///
/// let set = RecurrenceSet::parse(
///     "DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE:20260106T090000",
/// )?;
/// assert_eq!(set.iter()?.count(), 2);
/// # Ok::<(), occur::Error>(())
/// ```
pub mod sets {
    pub use crate::set::{Instance, Override, Range, RecurrenceSet};
    pub use crate::value::{Kind, Stamp, parse_date_list, parse_dtstart};
}

/// Layer 2: what the access methods of
/// [`RecurrenceSet`](crate::sets::RecurrenceSet) return: iterators (forward,
/// reverse, with RECURRENCE-IDs), `nth_or_end` results and end reasons.
pub mod query {
    pub use crate::range::EndReason;
    pub use crate::set::{Instances, InstancesRev, Iter, Nth, RevIter, SetIter};
}

/// Layer 2: parsing and compatibility options and the step budget
/// (ADR-0038, ADR-0063), and the compatibility policies with their presets
/// ([`Compat`](options::Compat), end state, build step 4).
pub mod options {
    pub use crate::compat::{
        Compat, DtstartPolicy, EmptyPartsPolicy, ExrulePolicy, LeapSecondPolicy, UntilPolicy,
        WeekPolicy,
    };
    pub use crate::set::{DEFAULT_COLLECTION_LIMIT, MultipleRrules, Options, UnknownProperties};
    pub use crate::steps::DEFAULT_STEP_BUDGET;
}

/// Layer 2: the parts of an [`Error`], returned by
/// [`Error::details`](crate::Error::details) (A-PD 5).
pub mod diagnostics {
    pub use crate::error::{Details, Message};
}

// ---- Layer 3 (A-PD 1): the specification -----------------------------

/// Layer 3: raw property types and RFC 7529 details. Calendars for
/// `RSCALE`, `SKIP`, `VTIMEZONE`, the jCal and xCal codecs (RFC 7265,
/// RFC 6321), raw DATE / DATE-TIME parsers and the supported-range
/// constants. Most programs never need this module.
pub mod spec {
    /// RFC 7529 `SKIP`.
    pub use crate::rule::Skip;

    /// How missing rule parts are derived from DTSTART: ADR-0024 or
    /// RFC 8984 §4.3.3.1 (a field of
    /// [`Compat`](crate::options::Compat), end state, build step 4).
    pub use crate::compat::InferencePolicy;

    /// RFC 7529 calendar systems for `RSCALE` (ADR-0030).
    pub mod calendar {
        pub use crate::calendar::{
            BuiltinCalendars, CLDR_CALENDARS, CalDate, CalResult, Calendar, CalendarProvider,
            CldrCalendar, GREGORIAN_YEARS, Gregorian, OutOfRange, canonical_rscale, resolve,
        };
    }

    /// jCal (RFC 7265) and xCal (RFC 6321) codecs for the RECUR value
    /// (ADR-0039).
    pub mod codec {
        pub use crate::codec::RecurParts;
        /// jCal (RFC 7265 §3.6.10).
        pub mod jcal {
            pub use crate::codec::jcal::{
                Json, from_jcal, from_json, to_jcal, to_jcal_property, to_json,
            };
        }
        /// JSCalendar `RecurrenceRule` objects (RFC 8984 §4.3.3; end
        /// state, build step 4). One rule object only: Occur parses no
        /// JSCalendar `Event`, `Task` or `Group`.
        pub mod jscal {
            pub use crate::codec::jscal::{
                from_jscal, from_jscal_json, to_jscal, to_jscal_json, to_jscal_json_for,
            };
        }
        /// xCal (RFC 6321 §3.6.10).
        pub mod xcal {
            pub use crate::codec::xcal::{NS, from_xcal, to_xcal};
        }
    }

    /// Raw instances for bindings and command lines (end state, build step
    /// 3c): key, local time and offset, with no `jiff` value. Returned by
    /// [`RecurrenceSet::iter_parts`](crate::sets::RecurrenceSet::iter_parts),
    /// [`iter_keys`](crate::sets::RecurrenceSet::iter_keys),
    /// [`between_parts`](crate::sets::RecurrenceSet::between_parts) and
    /// [`between_keys_fast`](crate::sets::RecurrenceSet::between_keys_fast).
    pub mod raw {
        pub use crate::raw::RawOccurrence;
        pub use crate::set::{RawIter, RawKeys};
    }

    /// VTIMEZONE definitions for TZIDs that are not IANA names (ADR-0035).
    pub mod vtimezone {
        pub use crate::vtimezone::{MAX_ONSETS, Observance, VTimeZone};
    }

    /// Raw DATE and DATE-TIME value parsers (RFC 5545 §3.3.4, §3.3.5).
    pub mod value {
        pub use crate::value::{parse_date, parse_date_time_raw};
    }

    /// The supported range (ADR-0052).
    pub mod range {
        pub use crate::range::{MAX_CIVIL, MAX_YEAR, max_instant};
    }
}

/// Verification scaffolding: the oracle strategy, the period kernels the
/// Kani harnesses prove, per-thread step counting, the content-line
/// splitter and the zone key bounds. Used by Occur's own tests, fuzz
/// targets, benchmarks and command line; not part of the stable API, in no
/// layer, and exempt from semver.
#[doc(hidden)]
pub mod __internal {
    pub use crate::kernels;
    pub use crate::set::Strategy;
    pub use crate::steps;
    pub use crate::value::ContentLine;
    /// Key and civil bounds of a zone (ADR-0052, ADR-0063).
    pub mod tz {
        pub use crate::tz::{civil_ceiling, civil_floor, key_ceiling, key_floor};
    }
}
