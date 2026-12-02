// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Error type.

use alloc::string::String;
use core::fmt;

/// Everything that can go wrong while parsing or expanding.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The RRULE value is malformed or violates a MUST / MUST NOT of
    /// RFC 5545 §3.3.10 or RFC 7529 §4.
    Rule(String),
    /// A DTSTART, RDATE, EXDATE, RECURRENCE-ID, UNTIL or VTIMEZONE value is
    /// malformed or of the wrong type.
    Value(String),
    /// Well-formed input that Occur does not support (for example an
    /// RSCALE calendar with no provider installed).
    Unsupported(String),
    /// The operation needs a bounded set (COUNT or UNTIL), e.g. `iter_rev`.
    Unbounded,
    /// A value lies past the end of the supported range (ADR-0052): for
    /// example a zoned DTSTART whose instant is after jiff's largest
    /// timestamp, or a DTSTART outside its RSCALE calendar's years.
    OutOfRange(String),
    /// The call needed more steps than its budget allows (ADR-0063). A step
    /// is one period visited; `steps` is the budget that was spent
    /// ([`Options::step_budget`](crate::Options::step_budget)). Not an end
    /// of the set: the answer was not computed. Raise the budget to get it.
    StepBudgetExceeded { steps: u64 },
}

impl Error {
    pub(crate) fn rule(s: impl Into<String>) -> Error {
        Error::Rule(s.into())
    }
    pub(crate) fn value(s: impl Into<String>) -> Error {
        Error::Value(s.into())
    }
    pub(crate) fn unsupported(s: impl Into<String>) -> Error {
        Error::Unsupported(s.into())
    }
    pub(crate) fn out_of_range(s: impl Into<String>) -> Error {
        Error::OutOfRange(s.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Rule(s) => write!(f, "invalid RRULE: {s}"),
            Error::Value(s) => write!(f, "invalid value: {s}"),
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
            Error::Unbounded => write!(f, "the recurrence set is unbounded (no COUNT or UNTIL)"),
            Error::OutOfRange(s) => write!(f, "outside the supported range: {s}"),
            Error::StepBudgetExceeded { steps } => write!(
                f,
                "step budget of {steps} periods spent before the answer was found \
                 (raise Options::step_budget)"
            ),
        }
    }
}

impl core::error::Error for Error {}
