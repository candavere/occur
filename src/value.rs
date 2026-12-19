// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! DATE / DATE-TIME values and the DTSTART, RDATE, EXDATE and
//! RECURRENCE-ID properties.

use crate::civil::{Date, DateTime};
use crate::error::Error;
use crate::tz::{self, Zones};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use jiff::tz::TimeZone;

/// The form of a DATE-TIME (RFC 5545 §3.3.5) or a DATE (§3.3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stamp {
    /// `VALUE=DATE:19970902`
    Date(Date),
    /// FORM #1, "date with local time" (floating): `19970902T090000`
    Floating(DateTime),
    /// FORM #2, "date with UTC time": `19970902T130000Z`
    Utc(DateTime),
    /// FORM #3, "date with local time and time zone reference":
    /// `TZID=America/New_York:19970902T090000`
    Zoned(DateTime, TimeZone),
}

/// The kind of value DTSTART has; every RDATE/EXDATE and UNTIL must be
/// compatible with it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    Date,
    Floating,
    /// UTC; compared by instant with zoned values (ADR-0013).
    Utc,
    /// Zoned; compared by instant with UTC values.
    Zoned(TimeZone),
}

// `Hash` for the two types holding a jiff `TimeZone`, which has `Eq` but
// not `Hash`. jiff's zone equality resolves IANA aliases (`US/Eastern`
// equals `America/New_York` when the data match), so no zone property that
// is cheap to read is a safe hash input; the zone is left out. Equal values
// still hash equally; values that differ only in their zone collide.
impl core::hash::Hash for Stamp {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
        match self {
            Stamp::Date(d) => d.hash(state),
            Stamp::Floating(dt) | Stamp::Utc(dt) | Stamp::Zoned(dt, _) => dt.hash(state),
        }
    }
}

impl core::hash::Hash for Kind {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
    }
}

impl Kind {
    /// Same value type in the sense of RFC 5545 §3.8.5 (ADR-0013): DATE
    /// with DATE, floating with floating, UTC or zoned with UTC or zoned.
    pub fn compatible(&self, other: &Kind) -> bool {
        matches!(
            (self, other),
            (Kind::Date, Kind::Date)
                | (Kind::Floating, Kind::Floating)
                | (Kind::Utc | Kind::Zoned(_), Kind::Utc | Kind::Zoned(_))
        )
    }

    pub fn is_absolute(&self) -> bool {
        matches!(self, Kind::Utc | Kind::Zoned(_))
    }
}

impl Stamp {
    pub fn civil(&self) -> DateTime {
        match self {
            Stamp::Date(d) => DateTime::midnight(*d),
            Stamp::Floating(dt) | Stamp::Utc(dt) | Stamp::Zoned(dt, _) => *dt,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Stamp::Date(_) => Kind::Date,
            Stamp::Floating(_) => Kind::Floating,
            Stamp::Utc(_) => Kind::Utc,
            Stamp::Zoned(_, tz) => Kind::Zoned(tz.clone()),
        }
    }

    /// Resolve an explicit value to an occurrence. Explicit DATE-TIME values
    /// (DTSTART, RDATE, EXDATE, RECURRENCE-ID) are always resolved per
    /// §3.3.5 (ADR-0005, ADR-0006): a
    /// nonexistent local time uses the offset before the gap, an ambiguous
    /// one refers to the first occurrence.
    pub fn to_occurrence(&self) -> Result<Occurrence, Error> {
        Ok(match self {
            Stamp::Date(d) => Occurrence::Date(*d),
            Stamp::Floating(dt) => Occurrence::Floating(*dt),
            Stamp::Utc(dt) => Occurrence::Utc(*dt),
            Stamp::Zoned(dt, z) => Occurrence::Zoned(tz::resolve(*dt, z)?.zoned),
        })
    }
}

/// One member of a recurrence set.
///
/// `Eq` and `Hash` follow jiff for a zoned value: two zoned occurrences are
/// equal when they are the same instant, whatever their zones.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Occurrence {
    Date(Date),
    Floating(DateTime),
    Utc(DateTime),
    Zoned(jiff::ZonedDateTime),
}

impl Occurrence {
    /// The kind of value this occurrence is (for RECURRENCE-ID checks).
    pub fn is_absolute(&self) -> bool {
        matches!(self, Occurrence::Utc(_) | Occurrence::Zoned(_))
    }

    /// Total-order key. Dates and floating times order on the civil time
    /// line; UTC and zoned values order by instant (Unix seconds). A single
    /// recurrence set only ever mixes UTC and zoned values, never these
    /// with dates or floating times.
    pub fn key(&self) -> i64 {
        match self {
            Occurrence::Date(d) => d.days() * 86_400,
            Occurrence::Floating(dt) | Occurrence::Utc(dt) => dt.civil_seconds(),
            Occurrence::Zoned(z) => z.timestamp().as_second(),
        }
    }

    /// The local civil date-time of this occurrence (after any gap shift).
    pub fn local(&self) -> DateTime {
        match self {
            Occurrence::Date(d) => DateTime::midnight(*d),
            Occurrence::Floating(dt) | Occurrence::Utc(dt) => *dt,
            Occurrence::Zoned(z) => {
                let d = z.datetime();
                // INVARIANT: every jiff civil datetime is a valid date and time
                // with second 0..=59, so both constructors succeed.
                DateTime::new(
                    Date::new(d.year() as i32, d.month() as u8, d.day() as u8).expect("valid"),
                    d.hour() as u8,
                    d.minute() as u8,
                    d.second() as u8,
                )
                .expect("valid")
            }
        }
    }

    /// UTC offset in seconds (0 for UTC; `None` for dates and floating).
    pub fn offset_seconds(&self) -> Option<i32> {
        match self {
            Occurrence::Date(_) | Occurrence::Floating(_) => None,
            Occurrence::Utc(_) => Some(0),
            Occurrence::Zoned(z) => Some(z.offset().seconds()),
        }
    }
}

fn fmt_offset(s: i32) -> String {
    let sign = if s < 0 { '-' } else { '+' };
    let a = s.unsigned_abs();
    if !a.is_multiple_of(60) {
        format!("{sign}{:02}:{:02}:{:02}", a / 3600, a % 3600 / 60, a % 60)
    } else {
        format!("{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)
    }
}

impl core::fmt::Display for Occurrence {
    /// RFC 3339 style; zoned values add the zone name in brackets
    /// (ADR-0047).
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Occurrence::Date(d) => write!(f, "{d}"),
            Occurrence::Floating(dt) => write!(f, "{dt}"),
            Occurrence::Utc(dt) => write!(f, "{dt}Z"),
            Occurrence::Zoned(z) => write!(
                f,
                "{}{}[{}]",
                self.local(),
                fmt_offset(z.offset().seconds()),
                z.time_zone().iana_name().unwrap_or("?")
            ),
        }
    }
}

fn digits(s: &str, what: &str) -> Result<i64, Error> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::value(format!("bad {what} '{s}'")));
    }
    s.parse()
        .map_err(|_| Error::value(format!("bad {what} '{s}'")))
}

/// Parse `YYYYMMDD`.
pub fn parse_date(s: &str) -> Result<Date, Error> {
    // Check ASCII first so the byte slices below are on char boundaries
    // (found by fuzzing).
    if s.len() != 8 || !s.is_ascii() {
        return Err(Error::value(format!("bad DATE '{s}'")));
    }
    let y = digits(&s[0..4], "year")? as i32;
    let m = digits(&s[4..6], "month")? as u8;
    let d = digits(&s[6..8], "day")? as u8;
    Date::new(y, m, d).ok_or_else(|| Error::value(format!("invalid DATE '{s}'")))
}

/// Parse `YYYYMMDDTHHMMSS[Z]`, returning the civil value and whether it was
/// UTC. A second of 60 is read as 59 (§3.3.5).
pub fn parse_date_time_raw(s: &str) -> Result<(DateTime, bool), Error> {
    let (body, utc) = match s.strip_suffix('Z') {
        Some(b) => (b, true),
        None => (s, false),
    };
    let (d, t) = body
        .split_once('T')
        .ok_or_else(|| Error::value(format!("bad DATE-TIME '{s}'")))?;
    let date = parse_date(d)?;
    if t.len() != 6 || !t.is_ascii() {
        return Err(Error::value(format!("bad DATE-TIME '{s}'")));
    }
    let h = digits(&t[0..2], "hour")? as u8;
    let mi = digits(&t[2..4], "minute")? as u8;
    let sec = digits(&t[4..6], "second")? as u8;
    let sec = if sec == 60 { 59 } else { sec };
    let dt = DateTime::new(date, h, mi, sec)
        .ok_or_else(|| Error::value(format!("invalid DATE-TIME '{s}'")))?;
    Ok((dt, utc))
}

/// One content line for a DATE / DATE-TIME property (`NAME;VALUE=DATE:..`,
/// `NAME:..`, `NAME:..Z`, `NAME;TZID=..:..`), for
/// [`RecurrenceSet::to_ics_lines`](crate::sets::RecurrenceSet::to_ics_lines).
pub(crate) fn content_line(name: &str, v: &Stamp) -> Result<String, Error> {
    let compact = |dt: &DateTime| dt.to_string().replace(['-', ':'], "");
    Ok(match v {
        Stamp::Date(d) => format!("{name};VALUE=DATE:{}", d.to_string().replace('-', "")),
        Stamp::Floating(dt) => format!("{name}:{}", compact(dt)),
        Stamp::Utc(dt) => format!("{name}:{}Z", compact(dt)),
        Stamp::Zoned(dt, tz) => {
            let id = tz.iana_name().ok_or_else(|| {
                Error::unsupported(format!("{name}: the zone has no name to write as a TZID"))
            })?;
            // A TZID with ';', ':' or ',' is quoted (RFC 5545 §3.1).
            if id.contains([';', ':', ',']) {
                format!("{name};TZID=\"{id}\":{}", compact(dt))
            } else {
                format!("{name};TZID={id}:{}", compact(dt))
            }
        }
    })
}

/// A content line split into name, parameters and value. Internal: reached
/// as `occur::__internal::ContentLine`, not part of the stable API.
#[doc(hidden)]
pub struct ContentLine {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl ContentLine {
    pub fn parse(line: &str) -> Result<ContentLine, Error> {
        // Find the first ':' that is not inside a quoted parameter value.
        let mut in_q = false;
        let mut colon = None;
        for (i, c) in line.char_indices() {
            match c {
                '"' => in_q = !in_q,
                ':' if !in_q => {
                    colon = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let colon = colon.ok_or_else(|| Error::value(format!("no ':' in line '{line}'")))?;
        let (head, value) = (&line[..colon], &line[colon + 1..]);
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or("").trim().to_ascii_uppercase();
        let mut params = Vec::new();
        for p in parts {
            let (k, v) = p
                .split_once('=')
                .ok_or_else(|| Error::value(format!("bad parameter '{p}'")))?;
            let v = v.trim().trim_matches('"').to_string();
            params.push((k.trim().to_ascii_uppercase(), v));
        }
        Ok(ContentLine {
            name,
            params,
            value: value.trim().to_string(),
        })
    }

    pub fn param(&self, k: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
}

/// Parse one DATE or DATE-TIME token given the line's VALUE and TZID.
pub(crate) fn parse_stamp(
    token: &str,
    value_type: &str,
    tzid: Option<&str>,
    zones: &Zones,
) -> Result<Stamp, Error> {
    match value_type {
        "DATE" => {
            if tzid.is_some() {
                // TZID has no meaning on a DATE; RFC 5545 does not define it.
                return Err(Error::value("TZID MUST NOT be applied to DATE values"));
            }
            Ok(Stamp::Date(parse_date(token)?))
        }
        "DATE-TIME" => {
            let (dt, utc) = parse_date_time_raw(token)?;
            match (utc, tzid) {
                (true, Some(_)) => Err(Error::value(
                    "a UTC DATE-TIME ('Z') MUST NOT carry a TZID (§3.3.5)",
                )),
                (true, None) => Ok(Stamp::Utc(dt)),
                (false, Some(t)) => Ok(Stamp::Zoned(dt, zones.lookup(t)?)),
                (false, None) => Ok(Stamp::Floating(dt)),
            }
        }
        other => Err(Error::value(format!("unsupported VALUE={other}"))),
    }
}

/// Parse a DTSTART line (`DTSTART;TZID=...:...` or just its value part).
pub fn parse_dtstart(line: &str) -> Result<Stamp, Error> {
    parse_single(line, "DTSTART", &Zones::default())
}

/// Parse a single-valued DATE / DATE-TIME property (DTSTART,
/// RECURRENCE-ID) with the given zone table.
pub(crate) fn parse_single(line: &str, name: &str, zones: &Zones) -> Result<Stamp, Error> {
    let cl = ContentLine::parse(&ensure_name(line, name))?;
    let vt = cl
        .param("VALUE")
        .unwrap_or("DATE-TIME")
        .to_ascii_uppercase();
    if cl.value.contains(',') {
        return Err(Error::value(format!("{name} takes a single value")));
    }
    if name == "DTSTART"
        && cl.param("VALUE").is_none()
        && cl.param("TZID").is_none()
        && cl.value.len() == 8
        && parse_date(&cl.value).is_ok()
    {
        return Err(Error::value(format!(
            "DTSTART date-only value '{}' requires VALUE=DATE; \
             use 'DTSTART;VALUE=DATE:{}'",
            cl.value, cl.value
        ))
        .with_rfc("RFC 5545 §3.2.20"));
    }
    parse_stamp(&cl.value, &vt, cl.param("TZID"), zones)
}

/// Parse an RDATE or EXDATE line into its list of values. For
/// `RDATE;VALUE=PERIOD` only the start of each period is kept: the
/// recurrence set is a set of start DATE-TIME values (§3.8.5.3).
pub fn parse_date_list(line: &str, name: &str) -> Result<Vec<Stamp>, Error> {
    parse_date_list_in(line, name, &Zones::default())
}

/// [`parse_date_list`] with a zone table (ADR-0014: PERIOD keeps its start).
pub(crate) fn parse_date_list_in(
    line: &str,
    name: &str,
    zones: &Zones,
) -> Result<Vec<Stamp>, Error> {
    let cl = ContentLine::parse(&ensure_name(line, name))?;
    let vt = cl
        .param("VALUE")
        .unwrap_or("DATE-TIME")
        .to_ascii_uppercase();
    let mut out = Vec::new();
    for token in cl.value.split(',').map(str::trim) {
        // ADR-0029: RFC 5545 §3.8.5.1/§3.8.5.2 values are
        // `value *("," value)`; an empty token (`a,,b`, a leading or trailing
        // ',', or an empty value) is malformed, not skipped.
        if token.is_empty() {
            return Err(Error::value(format!(
                "{name}: empty value in the list ('{}')",
                cl.value
            )));
        }
        if vt == "PERIOD" {
            if name != "RDATE" {
                return Err(Error::value("VALUE=PERIOD is only defined for RDATE"));
            }
            let start = token
                .split_once('/')
                .map(|(s, _)| s)
                .ok_or_else(|| Error::value(format!("bad PERIOD '{token}'")))?;
            out.push(parse_stamp(start, "DATE-TIME", cl.param("TZID"), zones)?);
        } else {
            out.push(parse_stamp(token, &vt, cl.param("TZID"), zones)?);
        }
    }
    Ok(out)
}

/// Accept both `DTSTART;TZID=X:v` and the bare `TZID=X:v` / `v` forms.
pub(crate) fn ensure_name(line: &str, name: &str) -> String {
    let t = line.trim();
    let upper = t.to_ascii_uppercase();
    if upper.starts_with(&format!("{name}:")) || upper.starts_with(&format!("{name};")) {
        t.to_string()
    } else if t.contains(':') {
        format!("{name};{t}")
    } else {
        format!("{name}:{t}")
    }
}

// ---- S3: primitive getters and jiff conversions ------------------------------

impl Occurrence {
    /// The local calendar year (Gregorian).
    pub fn year(&self) -> i32 {
        self.local().date.year
    }
    /// The local month, 1 to 12.
    pub fn month(&self) -> u8 {
        self.local().date.month
    }
    /// The local day of the month, 1 to 31.
    pub fn day(&self) -> u8 {
        self.local().date.day
    }
    /// The local hour, 0 to 23 (0 for a DATE value).
    pub fn hour(&self) -> u8 {
        self.local().hour
    }
    /// The local minute, 0 to 59 (0 for a DATE value).
    pub fn minute(&self) -> u8 {
        self.local().minute
    }
    /// The local second, 0 to 59 (0 for a DATE value).
    pub fn second(&self) -> u8 {
        self.local().second
    }
    /// The time zone of a zoned value; `None` for DATE, floating and UTC.
    pub fn time_zone(&self) -> Option<&jiff::tz::TimeZone> {
        match self {
            Occurrence::Zoned(z) => Some(z.time_zone()),
            _ => None,
        }
    }
    /// The IANA name of a zoned value's zone, when it has one (a zone
    /// compiled from a VTIMEZONE has none).
    pub fn zone_name(&self) -> Option<&str> {
        self.time_zone().and_then(|tz| tz.iana_name())
    }
    /// The instant of a UTC or zoned value; `None` for DATE and floating
    /// values, which are not instants.
    pub fn timestamp(&self) -> Option<jiff::Timestamp> {
        match self {
            Occurrence::Utc(dt) => jiff::Timestamp::from_second(dt.civil_seconds()).ok(),
            Occurrence::Zoned(z) => Some(z.timestamp()),
            _ => None,
        }
    }
}

impl TryFrom<Date> for jiff::civil::Date {
    type Error = Error;
    /// Fails only for a year jiff cannot represent.
    fn try_from(d: Date) -> Result<Self, Error> {
        let y = i16::try_from(d.year).map_err(|_| Error::out_of_range("year"))?;
        let m = i8::try_from(d.month).map_err(|_| Error::value("month"))?;
        let dd = i8::try_from(d.day).map_err(|_| Error::value("day"))?;
        jiff::civil::Date::new(y, m, dd).map_err(|e| Error::value(format!("{e}")))
    }
}

impl From<jiff::civil::Date> for Date {
    fn from(d: jiff::civil::Date) -> Date {
        // INVARIANT: a jiff date is a valid proleptic Gregorian date, so its
        // parts are in range and Date::new accepts them.
        Date::new(
            i32::from(d.year()),
            d.month().unsigned_abs(),
            d.day().unsigned_abs(),
        )
        .expect("a jiff date is a valid Gregorian date")
    }
}

impl TryFrom<DateTime> for jiff::civil::DateTime {
    type Error = Error;
    /// Fails only for a year jiff cannot represent.
    fn try_from(dt: DateTime) -> Result<Self, Error> {
        crate::tz::to_jiff(dt)
    }
}

impl From<jiff::civil::DateTime> for DateTime {
    /// Sub-second precision is dropped (iCalendar has none).
    fn from(d: jiff::civil::DateTime) -> DateTime {
        // INVARIANT: a jiff civil datetime has second 0..=59.
        DateTime::new(
            Date::from(d.date()),
            d.hour().unsigned_abs(),
            d.minute().unsigned_abs(),
            d.second().unsigned_abs(),
        )
        .expect("a jiff time is a valid time of day")
    }
}

impl From<jiff::ZonedDateTime> for Stamp {
    /// A zoned DTSTART, RDATE, EXDATE or query value. Sub-second precision
    /// is dropped.
    fn from(z: jiff::ZonedDateTime) -> Stamp {
        Stamp::Zoned(DateTime::from(z.datetime()), z.time_zone().clone())
    }
}

impl From<jiff::Timestamp> for Stamp {
    /// A UTC value. Sub-second precision is dropped.
    fn from(t: jiff::Timestamp) -> Stamp {
        Stamp::Utc(DateTime::from(
            t.to_zoned_datetime(jiff::tz::TimeZone::UTC).datetime(),
        ))
    }
}

impl From<jiff::civil::DateTime> for Stamp {
    /// A floating value.
    fn from(d: jiff::civil::DateTime) -> Stamp {
        Stamp::Floating(DateTime::from(d))
    }
}

impl From<jiff::civil::Date> for Stamp {
    /// A DATE value.
    fn from(d: jiff::civil::Date) -> Stamp {
        Stamp::Date(Date::from(d))
    }
}

impl TryFrom<&Occurrence> for jiff::ZonedDateTime {
    type Error = Error;
    /// A zoned value as is, a UTC value in UTC; DATE and floating values
    /// are not instants and fail.
    fn try_from(o: &Occurrence) -> Result<Self, Error> {
        match o {
            Occurrence::Zoned(z) => Ok(z.clone()),
            Occurrence::Utc(_) => o
                .timestamp()
                .map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::UTC))
                .ok_or_else(|| Error::out_of_range("instant")),
            _ => Err(Error::value(
                "a DATE or floating occurrence is not an instant",
            )),
        }
    }
}

impl TryFrom<&Occurrence> for jiff::civil::DateTime {
    type Error = Error;
    /// The local civil date-time (midnight for a DATE value).
    fn try_from(o: &Occurrence) -> Result<Self, Error> {
        crate::tz::to_jiff(o.local())
    }
}
