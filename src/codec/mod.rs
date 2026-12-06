// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! jCal (RFC 7265 §3.6.10), xCal (RFC 6321 §3.6.10) and JSCalendar
//! (RFC 8984 §4.3.3, `jscal.rs`) codecs for the RECUR value only, with the RFC 7529 §8/§9 extensions (`rscale`, `skip`,
//! string `bymonth` for leap months). ADR-0039. Errata status for RFC 7265, RFC 6321 and RFC 7529: ADR-0046.
//!
//! Conversion goes through [`RecurParts`], the iCalendar rule parts in the
//! order written, so iCalendar -> jCal/xCal -> iCalendar keeps every part
//! and its order. The result of `from_*` is validated with [`Rule::parse`].

pub mod jcal;
// End state, build step 4: RFC 8984 RecurrenceRule objects.
pub mod jscal;
pub mod xcal;

use crate::error::Error;
use crate::rule::Rule;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// How a rule part's value is represented in jCal / xCal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartKind {
    /// freq, wkst, rscale, skip: one string, case preserved.
    Text,
    /// until: a date or date-time in ISO 8601 extended format.
    Until,
    /// count, interval: one number.
    Number,
    /// bysecond ... bysetpos: one or more numbers.
    Numbers,
    /// byday: one or more strings.
    Strings,
    /// bymonth: numbers, or strings for leap months ("5L").
    Months,
}

pub(crate) fn part_kind(lower: &str) -> Option<PartKind> {
    Some(match lower {
        "freq" | "wkst" | "rscale" | "skip" => PartKind::Text,
        "until" => PartKind::Until,
        "count" | "interval" => PartKind::Number,
        "bysecond" | "byminute" | "byhour" | "bymonthday" | "byyearday" | "byweekno"
        | "bysetpos" => PartKind::Numbers,
        "byday" => PartKind::Strings,
        "bymonth" => PartKind::Months,
        _ => return None,
    })
}

/// The rule parts of an iCalendar RECUR value, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecurParts(pub Vec<(String, String)>);

impl RecurParts {
    /// Split an RRULE value (`FREQ=...;...`, optional `RRULE:` prefix).
    ///
    /// The `RRULE:` prefix is matched case-insensitively, and an empty rule
    /// part (`;;`, a leading or trailing `;`) is an error, as in
    /// [`Rule::parse`] (ADR-0029).
    pub fn from_ical(s: &str) -> Result<RecurParts, Error> {
        let mut v = Vec::new();
        for part in crate::rule::split_rule_parts(s)? {
            let (k, val) = part
                .split_once('=')
                .ok_or_else(|| Error::rule(format!("rule part '{part}' has no '='")))?;
            v.push((k.trim().to_ascii_uppercase(), val.trim().to_string()));
        }
        Ok(RecurParts(v))
    }

    pub fn to_ical(&self) -> String {
        self.0
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(";")
    }

    /// Validate as an RRULE (RFC 5545 + RFC 7529 grammar and MUST NOTs).
    pub fn to_rule(&self) -> Result<Rule, Error> {
        Rule::parse(&self.to_ical())
    }
}

/// `19970902` -> `1997-09-02`; `19970902T090000[Z]` -> `1997-09-02T09:00:00[Z]`.
pub(crate) fn until_to_iso(v: &str) -> Result<String, Error> {
    let bad = || Error::value(format!("bad UNTIL '{v}'"));
    let b = v.as_bytes();
    if v.len() == 8 && b.iter().all(u8::is_ascii_digit) {
        return Ok(format!("{}-{}-{}", &v[0..4], &v[4..6], &v[6..8]));
    }
    let (body, z) = match v.strip_suffix('Z') {
        Some(x) => (x, "Z"),
        None => (v, ""),
    };
    if body.len() != 15 || !body.is_ascii() || body.as_bytes()[8] != b'T' {
        return Err(bad());
    }
    let (d, t) = (&body[0..8], &body[9..15]);
    if !d.bytes().chain(t.bytes()).all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    Ok(format!(
        "{}-{}-{}T{}:{}:{}{z}",
        &d[0..4],
        &d[4..6],
        &d[6..8],
        &t[0..2],
        &t[2..4],
        &t[4..6]
    ))
}

/// Inverse of [`until_to_iso`]; rejects reduced-accuracy forms (RFC 7265
/// §3.6.4/§3.6.5: "Other variations ... MUST NOT be used").
pub(crate) fn until_from_iso(v: &str) -> Result<String, Error> {
    let bad = || Error::value(format!("bad until value '{v}'"));
    let b = v.as_bytes();
    let date_ok = |s: &[u8]| s.len() == 10 && s[4] == b'-' && s[7] == b'-';
    if v.len() == 10 {
        if !date_ok(b) {
            return Err(bad());
        }
        let out: String = v.chars().filter(|c| *c != '-').collect();
        return if out.len() == 8 && out.bytes().all(|c| c.is_ascii_digit()) {
            Ok(out)
        } else {
            Err(bad())
        };
    }
    let (body, z) = match v.strip_suffix('Z') {
        Some(x) => (x, "Z"),
        None => (v, ""),
    };
    let bb = body.as_bytes();
    if body.len() != 19
        || !date_ok(&bb[0..10])
        || bb[10] != b'T'
        || bb[13] != b':'
        || bb[16] != b':'
    {
        return Err(bad());
    }
    let out: String = body.chars().filter(|c| *c != '-' && *c != ':').collect();
    if !out
        .bytes()
        .enumerate()
        .all(|(i, c)| i == 8 || c.is_ascii_digit())
    {
        return Err(bad());
    }
    Ok(format!("{out}{z}"))
}
