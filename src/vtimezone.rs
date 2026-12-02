// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! VTIMEZONE compilation (RFC 5545 §3.6.5, ADR-0035).
//!
//! A VTIMEZONE's STANDARD and DAYLIGHT observances are expanded with
//! Occur's own recurrence engine into a list of UTC onsets, which are
//! written out as a TZif (RFC 8536) blob and loaded with jiff's
//! `TimeZone::tzif`. The result is an ordinary jiff `TimeZone`, so gap and
//! fold resolution go through exactly the same code as bundled IANA zones.
//!
//! RFC 5545 §3.6.5: the onset of an observance is its DTSTART, a local
//! time "specified as a date with local time value" in the offset in force
//! before the onset (TZOFFSETFROM); "The "UNTIL" rule part MUST be
//! specified as a date with UTC time" in an observance's RRULE.

use crate::calendar::Gregorian;
use crate::civil::DateTime;
use crate::cursor::Cursor;
use crate::error::Error;
use crate::plan::{GapPolicy, MAX_YEAR, Plan};
use crate::rule::{Rule, Until};
use crate::value::{ContentLine, Occurrence, Stamp, parse_date_time_raw};
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use jiff::tz::TimeZone;

/// One STANDARD or DAYLIGHT sub-component, built by
/// [`VTimeZone::parse_lines`].
#[derive(Clone, Debug)]
pub struct Observance {
    pub daylight: bool,
    pub dtstart: DateTime,
    pub offset_from: i32,
    pub offset_to: i32,
    pub rrule: Option<Rule>,
    pub rdates: Vec<DateTime>,
    /// EXDATE local times. RFC 5545 §3.8.5.1 allows EXDATE in STANDARD and
    /// DAYLIGHT ("Conformance: ... as well as in the "STANDARD" and
    /// "DAYLIGHT" sub-components"), though the §3.6.5 ABNF omits it
    /// (erratum 8398, Reported, not applied; the conformance text suffices).
    pub exdates: Vec<DateTime>,
    pub tzname: Option<String>,
}

/// A parsed VTIMEZONE, built by [`VTimeZone::parse_lines`].
#[derive(Clone, Debug)]
pub struct VTimeZone {
    pub tzid: String,
    pub observances: Vec<Observance>,
}

/// `-0500`, `+0530`, `+053000` (RFC 5545 §3.3.14 UTC-OFFSET).
fn parse_offset(s: &str) -> Result<i32, Error> {
    let bad = || Error::value(format!("bad UTC-OFFSET '{s}'"));
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'+') => (1, &s[1..]),
        Some(b'-') => (-1, &s[1..]),
        _ => return Err(bad()),
    };
    if !(rest.len() == 4 || rest.len() == 6) || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    let h: i32 = rest[0..2].parse().map_err(|_| bad())?;
    let m: i32 = rest[2..4].parse().map_err(|_| bad())?;
    let sec: i32 = if rest.len() == 6 {
        rest[4..6].parse().map_err(|_| bad())?
    } else {
        0
    };
    if m > 59 || sec > 59 {
        return Err(bad());
    }
    // §3.3.14: "The value of "-0000" and "-000000" are not allowed."
    if sign < 0 && h == 0 && m == 0 && sec == 0 {
        return Err(bad());
    }
    Ok(sign * (h * 3600 + m * 60 + sec))
}

impl VTimeZone {
    /// Parse the unfolded content lines between `BEGIN:VTIMEZONE` and
    /// `END:VTIMEZONE` (exclusive).
    pub fn parse_lines(lines: &[String]) -> Result<VTimeZone, Error> {
        let mut tzid = None;
        let mut observances = Vec::new();
        let mut cur: Option<(bool, Vec<&String>)> = None;
        for l in lines {
            let up = l.to_ascii_uppercase();
            match up.as_str() {
                "BEGIN:STANDARD" | "BEGIN:DAYLIGHT" => {
                    if cur.is_some() {
                        return Err(Error::value("nested observance in VTIMEZONE"));
                    }
                    cur = Some((up == "BEGIN:DAYLIGHT", Vec::new()));
                }
                "END:STANDARD" | "END:DAYLIGHT" => {
                    let (daylight, body) = cur
                        .take()
                        .ok_or_else(|| Error::value("unbalanced END in VTIMEZONE"))?;
                    if daylight != (up == "END:DAYLIGHT") {
                        return Err(Error::value("mismatched END in VTIMEZONE"));
                    }
                    observances.push(Observance::parse(daylight, &body)?);
                }
                _ => match &mut cur {
                    Some((_, body)) => body.push(l),
                    None => {
                        let cl = ContentLine::parse(l)?;
                        match cl.name.as_str() {
                            "TZID" => tzid = Some(cl.value.clone()),
                            // Informational properties of the VTIMEZONE.
                            "LAST-MODIFIED" | "TZURL" => {}
                            n if n.starts_with("X-") => {}
                            other => {
                                return Err(Error::value(format!(
                                    "unsupported VTIMEZONE property '{other}'"
                                )));
                            }
                        }
                    }
                },
            }
        }
        if cur.is_some() {
            return Err(Error::value("unterminated observance in VTIMEZONE"));
        }
        let tzid = tzid.ok_or_else(|| Error::value("VTIMEZONE without TZID"))?;
        if observances.is_empty() {
            // §3.6.5: at least one STANDARD or DAYLIGHT is required.
            return Err(Error::value(
                "VTIMEZONE needs at least one STANDARD or DAYLIGHT",
            ));
        }
        Ok(VTimeZone { tzid, observances })
    }

    /// All onsets as (UTC seconds, observance index), sorted, one per
    /// instant (the first observance listed wins a tie).
    ///
    /// ADR-0063 (B3): an observance RRULE finer than DAILY is rejected, and
    /// at most [`MAX_ONSETS`] onsets are collected, so memory is bounded
    /// whatever the input.
    pub fn onsets(&self) -> Result<Vec<(i64, usize)>, Error> {
        let mut all: BTreeSet<(i64, usize)> = BTreeSet::new();
        let too_many = || {
            Error::unsupported(format!(
                "VTIMEZONE has more than {MAX_ONSETS} onsets (ADR-0063)"
            ))
        };
        for (idx, o) in self.observances.iter().enumerate() {
            let from = i64::from(o.offset_from);
            let mut out: Vec<(i64, usize)> = Vec::new();
            out.push((o.dtstart.civil_seconds() - from, idx));
            for r in &o.rdates {
                out.push((r.civil_seconds() - from, idx));
            }
            if let Some(rule) = &o.rrule {
                if rule.freq < crate::rule::Freq::Daily {
                    return Err(Error::unsupported(format!(
                        "VTIMEZONE {}: an observance RRULE with FREQ={} (finer than DAILY) \
                         is not supported (ADR-0063)",
                        self.tzid,
                        rule.freq.as_str()
                    )));
                }
                // UNTIL is UTC (§3.6.5) while DTSTART is local, so the rule is
                // expanded without UNTIL and each onset compared in UTC.
                let until = match rule.until {
                    None => None,
                    Some(Until::Utc(u)) => Some(u.civil_seconds()),
                    Some(_) => {
                        return Err(Error::value(
                            "an observance RRULE UNTIL MUST be a UTC DATE-TIME (§3.6.5)",
                        ));
                    }
                };
                let mut r = rule.clone();
                r.until = None;
                let plan = Plan::new(
                    &r,
                    &Stamp::Floating(o.dtstart),
                    GapPolicy::Shift,
                    Arc::new(Gregorian),
                )?;
                for occ in Cursor::new(plan) {
                    // INVARIANT: the plan's DTSTART is floating, so every
                    // occurrence the cursor yields is floating.
                    let Occurrence::Floating(local) = occ else {
                        unreachable!("floating DTSTART")
                    };
                    if local.date.year > MAX_YEAR {
                        break;
                    }
                    let utc = local.civil_seconds() - from;
                    if until.is_some_and(|u| utc > u) {
                        break;
                    }
                    if all.len() + out.len() >= MAX_ONSETS {
                        return Err(too_many());
                    }
                    out.push((utc, idx));
                }
            }
            let ex: BTreeSet<i64> = o.exdates.iter().map(|e| e.civil_seconds() - from).collect();
            all.extend(out.into_iter().filter(|(t, _)| !ex.contains(t)));
            if all.len() > MAX_ONSETS {
                return Err(too_many());
            }
        }
        if all.is_empty() {
            return Err(Error::value("VTIMEZONE has no onsets"));
        }
        let mut out: Vec<(i64, usize)> = all.into_iter().collect();
        out.dedup_by_key(|(t, _)| *t);
        Ok(out)
    }

    /// Compile into a jiff `TimeZone` (via a TZif v2 blob).
    pub fn compile(&self) -> Result<TimeZone, Error> {
        let onsets = self.onsets()?;
        let tzif = self.tzif(&onsets)?;
        TimeZone::tzif(&self.tzid, &tzif)
            .map_err(|e| Error::value(format!("VTIMEZONE {}: {e}", self.tzid)))
    }

    fn tzif(&self, onsets: &[(i64, usize)]) -> Result<Vec<u8>, Error> {
        // ADR-0063 (B3): every count and index is checked into its TZif field
        // width; a VTIMEZONE that does not fit is a typed error.
        let fit = |what: &str| {
            let tzid = self.tzid.clone();
            let what = what.to_string();
            move |_| Error::unsupported(format!("VTIMEZONE {tzid}: too many {what} for TZif"))
        };
        // Local time types: index 0 is the offset in force before the first
        // onset (its TZOFFSETFROM).
        // INVARIANT: `onsets` returns an error rather than an empty list, and
        // its indices come from `self.observances`.
        let first = &self.observances[onsets[0].1];
        let mut types: Vec<(i32, bool, String)> = Vec::new();
        let ty =
            |types: &mut Vec<(i32, bool, String)>, t: (i32, bool, String)| -> Result<u8, Error> {
                if let Some(i) = types.iter().position(|x| *x == t) {
                    return u8::try_from(i).map_err(fit("local time types"));
                }
                types.push(t);
                u8::try_from(types.len() - 1).map_err(fit("local time types"))
            };
        ty(
            &mut types,
            (
                first.offset_from,
                false,
                designation(first.offset_from, None),
            ),
        )?;
        let mut times = Vec::new();
        let mut idxs = Vec::new();
        for &(t, i) in onsets {
            let o = &self.observances[i];
            times.push(t);
            idxs.push(ty(
                &mut types,
                (
                    o.offset_to,
                    o.daylight,
                    designation(o.offset_to, o.tzname.as_deref()),
                ),
            )?);
        }
        let mut chars: Vec<u8> = Vec::new();
        let mut desig_idx = Vec::new();
        for (_, _, name) in &types {
            desig_idx.push(u8::try_from(chars.len()).map_err(fit("designation bytes"))?);
            chars.extend_from_slice(name.as_bytes());
            chars.push(0);
        }
        let mut out = Vec::new();
        let header = |out: &mut Vec<u8>, timecnt: u32, typecnt: u32, charcnt: u32| {
            out.extend_from_slice(b"TZif2");
            out.extend_from_slice(&[0u8; 15]);
            for c in [0u32, 0, 0, timecnt, typecnt, charcnt] {
                out.extend_from_slice(&c.to_be_bytes());
            }
        };
        // v1 block: one type, no transitions (v2+ readers use the v2 block).
        // INVARIANT: the first local time type is pushed before this point.
        let first_name = &types[0].2;
        let name_len = u32::try_from(first_name.len() + 1).map_err(fit("designation bytes"))?;
        header(&mut out, 0, 1, name_len);
        out.extend_from_slice(&types[0].0.to_be_bytes());
        out.push(u8::from(types[0].1));
        out.push(0);
        out.extend_from_slice(first_name.as_bytes());
        out.push(0);
        // v2 block.
        header(
            &mut out,
            u32::try_from(times.len()).map_err(fit("transitions"))?,
            u32::try_from(types.len()).map_err(fit("local time types"))?,
            u32::try_from(chars.len()).map_err(fit("designation bytes"))?,
        );
        for t in &times {
            out.extend_from_slice(&t.to_be_bytes());
        }
        out.extend_from_slice(&idxs);
        for (k, (off, dst, _)) in types.iter().enumerate() {
            out.extend_from_slice(&off.to_be_bytes());
            out.push(u8::from(*dst));
            out.push(desig_idx[k]);
        }
        out.extend_from_slice(&chars);
        // Empty footer: no rule beyond the last explicit transition, which
        // is at the end of the supported range (year 9999) for open rules.
        out.extend_from_slice(b"\n\n");
        Ok(out)
    }
}

/// The most onsets one VTIMEZONE may define (ADR-0063, B3): a yearly
/// STANDARD and DAYLIGHT pair from year 1 to 9999 needs 19,998, so this
/// leaves room for monthly rules over several centuries.
pub const MAX_ONSETS: usize = 100_000;

/// A TZif designation: the TZNAME when it is 3..=6 alphanumerics / '+' /
/// '-', otherwise a numeric one such as `-0430`.
fn designation(offset: i32, tzname: Option<&str>) -> String {
    if let Some(n) = tzname
        && (3..=6).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-')
    {
        return n.to_string();
    }
    let sign = if offset < 0 { '-' } else { '+' };
    let a = offset.unsigned_abs();
    format!("{sign}{:02}{:02}", a / 3600, a % 3600 / 60)
}

impl Observance {
    fn parse(daylight: bool, body: &[&String]) -> Result<Observance, Error> {
        let mut dtstart = None;
        let mut from = None;
        let mut to = None;
        let mut rrule = None;
        let mut rdates = Vec::new();
        let mut exdates = Vec::new();
        let mut tzname = None;
        for l in body {
            let cl = ContentLine::parse(l)?;
            match cl.name.as_str() {
                "DTSTART" => {
                    let (dt, utc) = parse_date_time_raw(&cl.value)?;
                    if utc || cl.param("TZID").is_some() {
                        return Err(Error::value(
                            "observance DTSTART MUST be a local time (§3.6.5)",
                        ));
                    }
                    dtstart = Some(dt);
                }
                "TZOFFSETFROM" => from = Some(parse_offset(&cl.value)?),
                "TZOFFSETTO" => to = Some(parse_offset(&cl.value)?),
                "RRULE" => {
                    if rrule.is_some() {
                        return Err(Error::value(
                            "more than one RRULE in an observance (ADR-0035)",
                        ));
                    }
                    rrule = Some(Rule::parse(&cl.value)?);
                }
                "RDATE" => {
                    for tok in cl.value.split(',') {
                        let (dt, utc) = parse_date_time_raw(tok.trim())?;
                        if utc {
                            return Err(Error::value("observance RDATE MUST be a local time"));
                        }
                        rdates.push(dt);
                    }
                }
                "EXDATE" => {
                    for tok in cl.value.split(',') {
                        let (dt, utc) = parse_date_time_raw(tok.trim())?;
                        if utc {
                            return Err(Error::value("observance EXDATE MUST be a local time"));
                        }
                        exdates.push(dt);
                    }
                }
                "TZNAME" => tzname = Some(cl.value.clone()),
                "COMMENT" => {}
                n if n.starts_with("X-") => {}
                other => {
                    return Err(Error::value(format!(
                        "unsupported observance property '{other}'"
                    )));
                }
            }
        }
        Ok(Observance {
            daylight,
            dtstart: dtstart.ok_or_else(|| Error::value("observance without DTSTART"))?,
            offset_from: from.ok_or_else(|| Error::value("observance without TZOFFSETFROM"))?,
            offset_to: to.ok_or_else(|| Error::value("observance without TZOFFSETTO"))?,
            rrule,
            rdates,
            exdates,
            tzname,
        })
    }
}
