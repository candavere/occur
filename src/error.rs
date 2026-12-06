// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Error type.

use alloc::string::String;
use core::fmt;

/// Everything that can go wrong while parsing or expanding.
///
/// `Display` is one plain line for people (A-PD 5), with no RFC section
/// numbers. [`Error::details`] returns the rest: the property, the rule part
/// position and the RFC reference. `Debug` shows the full message too.
///
/// ```
/// let e = occur::next("FREQ=DAILY;;COUNT=3", "20260105T090000", 3).unwrap_err();
/// assert_eq!(e.to_string(), "invalid RRULE: empty part (two semicolons in a row?)");
/// let d = e.details();
/// assert_eq!(d.property, Some("RRULE"));
/// assert_eq!(d.position, Some(2));
/// assert_eq!(d.rfc.as_deref(), Some("RFC 5545 §3.3.10"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The RRULE value is malformed or violates a MUST / MUST NOT of
    /// RFC 5545 §3.3.10 or RFC 7529 §4.
    Rule(Message),
    /// A DTSTART, RDATE, EXDATE, RECURRENCE-ID, UNTIL or VTIMEZONE value is
    /// malformed or of the wrong type.
    Value(Message),
    /// Well-formed input that Occur does not support (for example an
    /// RSCALE calendar with no provider installed).
    Unsupported(Message),
    /// The operation needs a bounded set (COUNT or UNTIL), e.g. `iter_rev`.
    Unbounded,
    /// A value lies past the end of the supported range (ADR-0052): for
    /// example a zoned DTSTART whose instant is after jiff's largest
    /// timestamp, or a DTSTART outside its RSCALE calendar's years.
    OutOfRange(Message),
    /// The call needed more steps than its budget allows (ADR-0063). A step
    /// is one period visited; `steps` is the budget that was spent
    /// ([`Options::step_budget`](crate::options::Options::step_budget)). Not
    /// an end of the set: the answer was not computed. Raise the budget to
    /// get it.
    StepBudgetExceeded { steps: u64 },
}

/// The message inside an [`Error`]: the full technical text (with its RFC
/// and ADR references) plus what is known about where the problem is.
/// Dereferences to the full text; `Display` writes the plain form, without
/// the references. Layer 2 ([`crate::diagnostics`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    text: String,
    property: Option<&'static str>,
    position: Option<usize>,
    rfc: Option<&'static str>,
}

impl Message {
    /// The full technical text, references included.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The text without its parenthesised RFC, section and ADR
    /// references: what `Display` writes.
    pub fn plain(&self) -> String {
        split_refs(&self.text).0
    }
}

impl core::ops::Deref for Message {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl From<String> for Message {
    fn from(text: String) -> Message {
        Message {
            text,
            property: None,
            position: None,
            rfc: None,
        }
    }
}

impl From<&str> for Message {
    fn from(text: &str) -> Message {
        Message::from(String::from(text))
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.plain())
    }
}

/// Where an [`Error`] comes from, for tools and for readers who want more
/// than the one-line `Display`. Returned by [`Error::details`]. Layer 2
/// ([`crate::diagnostics`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Details<'a> {
    /// The kind of the error.
    pub kind: ErrorKind,
    /// The full technical message, RFC and ADR references included
    /// (empty for [`Error::Unbounded`] and [`Error::StepBudgetExceeded`]).
    pub message: &'a str,
    /// The iCalendar property the error is about (`"RRULE"`, `"DTSTART"`,
    /// `"RDATE"`, `"EXDATE"`, `"RECURRENCE-ID"`, `"VTIMEZONE"`, `"TZID"`),
    /// when it is known.
    pub property: Option<&'a str>,
    /// For an error inside an RRULE value: the 1-based number of the rule
    /// part (`FREQ=DAILY;;COUNT=3` has its empty part at 2). `None` when no
    /// position is recorded.
    pub position: Option<usize>,
    /// The RFC section the rule comes from (`"RFC 5545 §3.3.10"`), when
    /// the message names one or the error is in an RRULE.
    pub rfc: Option<String>,
}

/// The kind of an [`Error`], without its message: what a caller (or a
/// binding) branches on. Returned by [`Error::kind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// [`Error::Rule`]: a malformed RRULE or a MUST / MUST NOT violation.
    Rule,
    /// [`Error::Value`]: a malformed or mistyped DATE / DATE-TIME value,
    /// property or VTIMEZONE.
    Value,
    /// [`Error::Unsupported`]: well-formed input Occur does not support.
    Unsupported,
    /// [`Error::Unbounded`]: the operation needs COUNT or UNTIL.
    Unbounded,
    /// [`Error::OutOfRange`]: past the supported range (ADR-0052).
    OutOfRange,
    /// [`Error::StepBudgetExceeded`]: the step budget was spent (ADR-0063).
    StepBudgetExceeded,
}

impl ErrorKind {
    /// A stable lower-case name (`"rule"`, `"value"`, `"unsupported"`,
    /// `"unbounded"`, `"out-of-range"`, `"step-budget-exceeded"`), for
    /// bindings and machine-readable output.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::Rule => "rule",
            ErrorKind::Value => "value",
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::Unbounded => "unbounded",
            ErrorKind::OutOfRange => "out-of-range",
            ErrorKind::StepBudgetExceeded => "step-budget-exceeded",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error {
    /// The kind of this error.
    pub fn kind(&self) -> ErrorKind {
        match self {
            Error::Rule(_) => ErrorKind::Rule,
            Error::Value(_) => ErrorKind::Value,
            Error::Unsupported(_) => ErrorKind::Unsupported,
            Error::Unbounded => ErrorKind::Unbounded,
            Error::OutOfRange(_) => ErrorKind::OutOfRange,
            Error::StepBudgetExceeded { .. } => ErrorKind::StepBudgetExceeded,
        }
    }

    /// The property, rule part position and RFC reference of this error,
    /// with its full technical message (A-PD 5).
    pub fn details(&self) -> Details<'_> {
        let kind = self.kind();
        let Some(m) = self.message() else {
            return Details {
                kind,
                message: "",
                property: None,
                position: None,
                rfc: None,
            };
        };
        let found = split_refs(&m.text).1;
        let rfc = m.rfc.map(String::from).or(found).or_else(|| {
            // Every RRULE grammar rule is in RFC 5545 §3.3.10.
            (kind == ErrorKind::Rule).then(|| String::from("RFC 5545 §3.3.10"))
        });
        let property = m.property.or_else(|| {
            if kind == ErrorKind::Rule {
                Some("RRULE")
            } else {
                property_in(&m.text)
            }
        });
        Details {
            kind,
            message: &m.text,
            property,
            position: m.position,
            rfc,
        }
    }

    fn message(&self) -> Option<&Message> {
        match self {
            Error::Rule(m) | Error::Value(m) | Error::Unsupported(m) | Error::OutOfRange(m) => {
                Some(m)
            }
            Error::Unbounded | Error::StepBudgetExceeded { .. } => None,
        }
    }

    fn message_mut(&mut self) -> Option<&mut Message> {
        match self {
            Error::Rule(m) | Error::Value(m) | Error::Unsupported(m) | Error::OutOfRange(m) => {
                Some(m)
            }
            Error::Unbounded | Error::StepBudgetExceeded { .. } => None,
        }
    }

    /// Record that this error is about rule part `part` (1-based) of an
    /// RRULE, unless a position is already recorded.
    pub(crate) fn in_rule_part(mut self, part: usize) -> Error {
        if let Some(m) = self.message_mut() {
            m.property.get_or_insert("RRULE");
            m.position.get_or_insert(part);
        }
        self
    }

    /// Record the RFC section this error comes from.
    pub(crate) fn with_rfc(mut self, rfc: &'static str) -> Error {
        if let Some(m) = self.message_mut() {
            m.rfc = Some(rfc);
        }
        self
    }

    pub(crate) fn rule(s: impl Into<String>) -> Error {
        Error::Rule(Message::from(s.into()))
    }
    pub(crate) fn value(s: impl Into<String>) -> Error {
        Error::Value(Message::from(s.into()))
    }
    pub(crate) fn unsupported(s: impl Into<String>) -> Error {
        Error::Unsupported(Message::from(s.into()))
    }
    pub(crate) fn out_of_range(s: impl Into<String>) -> Error {
        Error::OutOfRange(Message::from(s.into()))
    }
}

/// Is `c`, the text inside one pair of parentheses, a reference
/// (`§3.3.5`, `RFC 7529 §4.2`, `ADR-0035`) rather than prose?
fn is_ref(c: &str) -> bool {
    let c = c.trim();
    c.starts_with('§') || c.starts_with("RFC ") || c.starts_with("ADR-")
}

/// Split a technical message into its plain text (the parenthesised
/// references removed) and the first RFC reference it names. A bare
/// section (`§3.3.5`) is an RFC 5545 section.
fn split_refs(text: &str) -> (String, Option<String>) {
    let mut plain = String::with_capacity(text.len());
    let mut rfc = None;
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let after = &rest[open + 2..];
        match after.find(')') {
            Some(close) if is_ref(&after[..close]) => {
                let r = after[..close].trim();
                if rfc.is_none() && !r.starts_with("ADR-") {
                    rfc = Some(if r.starts_with('§') {
                        alloc::format!("RFC 5545 {r}")
                    } else {
                        String::from(r)
                    });
                }
                plain.push_str(&rest[..open]);
                rest = &after[close + 1..];
            }
            _ => {
                plain.push_str(&rest[..open + 2]);
                rest = after;
            }
        }
    }
    plain.push_str(rest);
    (plain, rfc)
}

/// The first iCalendar property named in `text`, as a whole word. UNTIL
/// is a rule part of RRULE.
fn property_in(text: &str) -> Option<&'static str> {
    const NAMES: [(&str, &str); 8] = [
        ("DTSTART", "DTSTART"),
        ("RRULE", "RRULE"),
        ("RDATE", "RDATE"),
        ("EXDATE", "EXDATE"),
        ("RECURRENCE-ID", "RECURRENCE-ID"),
        ("VTIMEZONE", "VTIMEZONE"),
        ("TZID", "TZID"),
        ("UNTIL", "RRULE"),
    ];
    let word = |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-');
    let bytes = text.as_bytes();
    let mut best: Option<(usize, &'static str)> = None;
    for (name, prop) in NAMES {
        let mut from = 0;
        while let Some(i) = text[from..].find(name) {
            let at = from + i;
            let end = at + name.len();
            if !word(at.checked_sub(1).and_then(|j| bytes.get(j))) && !word(bytes.get(end)) {
                if best.is_none_or(|(b, _)| at < b) {
                    best = Some((at, prop));
                }
                break;
            }
            from = end;
        }
    }
    best.map(|(_, p)| p)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_drops_references_and_details_keep_them() {
        let e = Error::value("a UTC DATE-TIME ('Z') MUST NOT carry a TZID (§3.3.5)");
        assert_eq!(
            e.to_string(),
            "invalid value: a UTC DATE-TIME ('Z') MUST NOT carry a TZID"
        );
        let d = e.details();
        assert_eq!(d.rfc.as_deref(), Some("RFC 5545 §3.3.5"));
        assert_eq!(d.property, Some("TZID"));
        assert_eq!(d.position, None);
        let e =
            Error::rule("BYMONTH=5L: a leap month (\"L\" suffix) requires RSCALE (RFC 7529 §4.2)");
        assert_eq!(
            e.to_string(),
            "invalid RRULE: BYMONTH=5L: a leap month (\"L\" suffix) requires RSCALE"
        );
        assert_eq!(e.details().rfc.as_deref(), Some("RFC 7529 §4.2"));
        let e = Error::value("VTIMEZONE has more than 100000 onsets (ADR-0063)");
        assert_eq!(
            e.to_string(),
            "invalid value: VTIMEZONE has more than 100000 onsets"
        );
        assert_eq!(e.details().rfc, None);
        assert_eq!(e.details().property, Some("VTIMEZONE"));
        let e = Error::rule("unknown FREQ 'X'");
        assert_eq!(e.details().rfc.as_deref(), Some("RFC 5545 §3.3.10"));
        assert_eq!(Error::Unbounded.details().message, "");
        // The full text is still there for code that matched on it.
        if let Error::Rule(m) = Error::rule("x (§1)") {
            assert!(m.contains("(§1)"));
        }
    }
}
