// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! JSCalendar (RFC 8984 §4.3.3) `RecurrenceRule` objects for the RECUR
//! value only (end state, build step 4). Occur stays an expansion engine:
//! this converts one rule object to and from an RRULE value, and parses no
//! JSCalendar `Event`, `Task` or `Group` (no VEVENT or VCALENDAR either).
//!
//! The JSON members map to the rule parts as RFC 8984 §4.3.3 says, with
//! these choices:
//!
//! - `until` is a `LocalDateTime` (no `Z`, no offset) "interpreted in the
//!   time zone specified in the JSCalendar object's timeZone property"
//!   (RFC 8984 §4.3.3). The event's time zone is DTSTART's, so a UTC UNTIL
//!   is converted to the local time of that instant in DTSTART's zone
//!   (owner decision of 2026-12-03): give [`to_jscal`] the DTSTART line
//!   with the RRULE, or call [`to_jscal_json_for`]. A UTC DTSTART is the
//!   zone `Etc/UTC`, so the UNTIL keeps its digits. With a floating or
//!   DATE DTSTART there is no time zone, and with no DTSTART none is
//!   known, so a UTC UNTIL is rejected then. A DATE UNTIL becomes midnight
//!   of that day. An UNTIL in the second pass of a repeated hour (a fold)
//!   gets the local time both passes share, which a reader resolves to the
//!   first pass (RFC 5545 §3.3.5), so it bounds the set up to an hour
//!   earlier than the UTC value did.
//!   [`from_jscal`] writes a floating UNTIL, which
//!   [`UntilPolicy::LocalInStartZone`](crate::options::UntilPolicy::LocalInStartZone)
//!   (part of `Compat::rfc8984`) reads in DTSTART's zone, as RFC 8984 says.
//! - `rscale` defaults to `"gregorian"` in RFC 8984, so a `skip` without
//!   `rscale` becomes `RSCALE=GREGORIAN` (RFC 7529 needs RSCALE before SKIP).
//! - Members whose name contains `:` are vendor extensions (RFC 8984 §3.3)
//!   and are ignored; any other unknown member is an error, as are a wrong
//!   `@type`, an empty array and a value of the wrong JSON type.
//! - [`to_jscal`] leaves out members at their default (`interval` 1,
//!   `firstDayOfWeek` `"mo"`).
//!
//! The rule is checked with Occur's strict parser on the way in and out.

use super::jcal::Json;
use crate::error::Error;
use crate::rule::{Rule, Skip, Until};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

fn ints<T: Copy + Into<i64>>(v: &[T]) -> Json {
    Json::Arr(v.iter().map(|&x| Json::Int(x.into())).collect())
}

/// An RRULE value (with or without `RRULE:`) as a JSCalendar
/// `RecurrenceRule` object. The input may start with a DTSTART line
/// (`DTSTART;TZID=Europe/Berlin:20260301T090000`, a newline, then the
/// RRULE); a UTC UNTIL is then written as the local time of that instant
/// in DTSTART's zone, as [`to_jscal_json_for`] does.
///
/// ```
/// use occur::spec::codec::jscal::{from_jscal, to_jscal};
///
/// let j = to_jscal("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3")?;
/// assert_eq!(
///     j,
///     r#"{"@type":"RecurrenceRule","frequency":"monthly","byDay":[{"@type":"NDay","day":"fr","nthOfPeriod":-1}],"count":3}"#
/// );
/// assert_eq!(from_jscal(&j)?, "FREQ=MONTHLY;COUNT=3;BYDAY=-1FR");
/// # Ok::<(), occur::Error>(())
/// ```
pub fn to_jscal(rrule: &str) -> Result<String, Error> {
    let mut start = None;
    let mut rule = None;
    for line in rrule.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("DTSTART") {
            if start.is_some() {
                return Err(Error::value("more than one DTSTART"));
            }
            start = Some(crate::value::parse_dtstart(line)?);
        } else if rule.is_some() {
            return Err(Error::value(
                "to_jscal takes one RRULE value, after an optional DTSTART line",
            ));
        } else {
            rule = Some(Rule::parse(line)?);
        }
    }
    let rule = rule.ok_or_else(|| Error::value("to_jscal needs an RRULE value"))?;
    let mut out = String::new();
    to_jscal_with(&rule, start.as_ref())?.write(&mut out);
    Ok(out)
}

/// A parsed [`Rule`] as a JSCalendar `RecurrenceRule` object, without
/// DTSTART: a UTC UNTIL is rejected, since no time zone is known to write
/// it in (use [`to_jscal_json_for`]).
pub fn to_jscal_json(r: &Rule) -> Result<Json, Error> {
    to_jscal_with(r, None)
}

/// A parsed [`Rule`] of an event that starts at `dtstart`, as a JSCalendar
/// `RecurrenceRule` object. A UTC UNTIL becomes the local time of that
/// instant in DTSTART's zone (RFC 8984 §4.3.3: `until` is read in the
/// event's `timeZone`); it is an error with a floating or DATE DTSTART,
/// which has no time zone.
///
/// ```
/// use occur::builder::Rule;
/// use occur::sets::parse_dtstart;
/// use occur::spec::codec::jscal::to_jscal_json_for;
///
/// let rule = Rule::parse("FREQ=DAILY;UNTIL=20260310T130000Z")?;
/// let start = parse_dtstart("DTSTART;TZID=America/New_York:20260301T090000")?;
/// let mut j = String::new();
/// to_jscal_json_for(&rule, &start)?.write(&mut j);
/// // 13:00 UTC is 09:00 in New York after the 8 March DST change.
/// assert!(j.contains(r#""until":"2026-03-10T09:00:00""#));
/// # Ok::<(), occur::Error>(())
/// ```
pub fn to_jscal_json_for(r: &Rule, dtstart: &crate::value::Stamp) -> Result<Json, Error> {
    to_jscal_with(r, Some(dtstart))
}

/// The local time in DTSTART's zone of a UTC UNTIL.
fn until_in_start_zone(
    utc: &crate::civil::DateTime,
    dtstart: Option<&crate::value::Stamp>,
) -> Result<crate::civil::DateTime, Error> {
    use crate::value::Stamp;
    let tz = match dtstart {
        Some(Stamp::Zoned(_, tz)) => tz.clone(),
        Some(Stamp::Utc(_)) => return Ok(*utc),
        Some(Stamp::Floating(_) | Stamp::Date(_)) => {
            return Err(Error::value(
                "a UTC UNTIL has no JSCalendar form with a floating or DATE DTSTART: the \
                 event has no timeZone to write it in (RFC 8984 §4.3.3: until is a \
                 LocalDateTime in the event's timeZone)",
            ));
        }
        None => {
            return Err(Error::value(
                "a UTC UNTIL needs DTSTART's time zone for its JSCalendar form \
                 (RFC 8984 §4.3.3: until is a LocalDateTime in the event's timeZone); \
                 give the DTSTART line too",
            ));
        }
    };
    let ts = jiff::Timestamp::from_second(utc.civil_seconds())
        .map_err(|e| Error::out_of_range(format!("UNTIL {utc}: {e}")))?;
    let local = ts.to_zoned_datetime(tz).datetime();
    crate::civil::DateTime::new(
        crate::civil::Date::new(
            i32::from(local.year()),
            local.month() as u8,
            local.day() as u8,
        )
        .ok_or_else(|| Error::out_of_range(format!("UNTIL {utc} in DTSTART's zone")))?,
        local.hour() as u8,
        local.minute() as u8,
        local.second() as u8,
    )
    .ok_or_else(|| Error::out_of_range(format!("UNTIL {utc} in DTSTART's zone")))
}

fn to_jscal_with(r: &Rule, dtstart: Option<&crate::value::Stamp>) -> Result<Json, Error> {
    let mut m: Vec<(String, Json)> = Vec::new();
    let mut put = |k: &str, v: Json| m.push((k.to_string(), v));
    put("@type", Json::Str("RecurrenceRule".into()));
    put(
        "frequency",
        Json::Str(r.freq().as_str().to_ascii_lowercase()),
    );
    if r.interval() != 1 {
        put("interval", Json::Int(i64::from(r.interval())));
    }
    if let Some(s) = r.rscale() {
        put("rscale", Json::Str(s.to_ascii_lowercase()));
    }
    if let Some(s) = r.skip() {
        let v = match s {
            Skip::Omit => "omit",
            Skip::Backward => "backward",
            Skip::Forward => "forward",
        };
        put("skip", Json::Str(v.into()));
    }
    if r.wkst() != crate::civil::Weekday::Mo {
        put(
            "firstDayOfWeek",
            Json::Str(r.wkst().code().to_ascii_lowercase()),
        );
    }
    if !r.by_day().is_empty() {
        let days = r
            .by_day()
            .iter()
            .map(|d| {
                let mut o = alloc::vec![
                    ("@type".to_string(), Json::Str("NDay".into())),
                    (
                        "day".to_string(),
                        Json::Str(d.weekday().code().to_ascii_lowercase()),
                    ),
                ];
                if let Some(n) = d.ordinal() {
                    o.push(("nthOfPeriod".to_string(), Json::Int(i64::from(n))));
                }
                Json::Obj(o)
            })
            .collect();
        put("byDay", Json::Arr(days));
    }
    if !r.by_month_day().is_empty() {
        put("byMonthDay", ints(r.by_month_day()));
    }
    if !r.by_month().is_empty() {
        put(
            "byMonth",
            Json::Arr(
                r.by_month()
                    .iter()
                    .map(|m| Json::Str(m.to_string()))
                    .collect(),
            ),
        );
    }
    if !r.by_year_day().is_empty() {
        put("byYearDay", ints(r.by_year_day()));
    }
    if !r.by_week_no().is_empty() {
        put("byWeekNo", ints(r.by_week_no()));
    }
    if !r.by_hour().is_empty() {
        put("byHour", ints(r.by_hour()));
    }
    if !r.by_minute().is_empty() {
        put("byMinute", ints(r.by_minute()));
    }
    if !r.by_second().is_empty() {
        put("bySecond", ints(r.by_second()));
    }
    if !r.by_set_pos().is_empty() {
        put("bySetPosition", ints(r.by_set_pos()));
    }
    if let Some(c) = r.count() {
        put("count", Json::Int(i64::from(c)));
    }
    match r.until() {
        None => {}
        Some(Until::Floating(dt)) => put("until", Json::Str(local_date_time(&dt))),
        Some(Until::Date(d)) => put(
            "until",
            Json::Str(local_date_time(&crate::civil::DateTime::midnight(d))),
        ),
        Some(Until::Utc(dt)) => put(
            "until",
            Json::Str(local_date_time(&until_in_start_zone(&dt, dtstart)?)),
        ),
    }
    Ok(Json::Obj(m))
}

fn local_date_time(dt: &crate::civil::DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        dt.date.year, dt.date.month, dt.date.day, dt.hour, dt.minute, dt.second
    )
}

/// A JSCalendar `RecurrenceRule` object as an RRULE value in Occur's
/// canonical form (no `RRULE:` prefix).
pub fn from_jscal(json: &str) -> Result<String, Error> {
    Ok(from_jscal_json(&Json::parse(json)?)?.to_string())
}

/// A JSCalendar `RecurrenceRule` object as a [`Rule`].
pub fn from_jscal_json(j: &Json) -> Result<Rule, Error> {
    let Json::Obj(members) = j else {
        return Err(Error::value("a RecurrenceRule must be a JSON object"));
    };
    let bad = |k: &str, what: &str| Error::value(format!("RecurrenceRule {k}: {what}"));
    let mut seen: Vec<&str> = Vec::new();
    let mut ty = None;
    let mut freq = None;
    let mut rscale = None;
    let mut skip = None;
    let mut parts: Vec<String> = Vec::new();
    for (k, v) in members {
        if seen.contains(&k.as_str()) {
            return Err(bad(k, "appears more than once"));
        }
        seen.push(k.as_str());
        let text = |v: &Json| match v {
            Json::Str(s) => Ok(s.clone()),
            _ => Err(bad(k, "must be a string")),
        };
        let int = |v: &Json| match v {
            Json::Int(n) => Ok(*n),
            _ => Err(bad(k, "must be an integer")),
        };
        let list = |v: &Json| -> Result<Vec<Json>, Error> {
            match v {
                Json::Arr(a) if !a.is_empty() => Ok(a.clone()),
                Json::Arr(_) => Err(bad(k, "must have at least one entry")),
                _ => Err(bad(k, "must be an array")),
            }
        };
        let int_list = |v: &Json| -> Result<String, Error> {
            let a = list(v)?;
            let mut s = Vec::new();
            for x in &a {
                s.push(int(x)?.to_string());
            }
            Ok(s.join(","))
        };
        let lower = |s: String| -> Result<String, Error> {
            if s.bytes().any(|b| b.is_ascii_uppercase()) {
                Err(bad(k, "must be lowercase"))
            } else {
                Ok(s)
            }
        };
        match k.as_str() {
            "@type" => ty = Some(text(v)?),
            "frequency" => freq = Some(lower(text(v)?)?),
            "interval" => parts.push(format!("INTERVAL={}", int(v)?)),
            "rscale" => rscale = Some(lower(text(v)?)?),
            "skip" => skip = Some(lower(text(v)?)?),
            "firstDayOfWeek" => parts.push(format!("WKST={}", lower(text(v)?)?)),
            "byDay" => {
                let mut days = Vec::new();
                for d in list(v)? {
                    let Json::Obj(o) = d else {
                        return Err(bad(k, "entries must be NDay objects"));
                    };
                    let (mut t, mut day, mut nth) = (None, None, None);
                    for (dk, dv) in &o {
                        match (dk.as_str(), dv) {
                            ("@type", Json::Str(s)) => t = Some(s.clone()),
                            ("day", Json::Str(s)) => day = Some(s.clone()),
                            ("nthOfPeriod", Json::Int(n)) => nth = Some(*n),
                            (x, _) if x.contains(':') => {}
                            (x, _) => {
                                return Err(bad(k, &format!("NDay member '{x}' is not allowed")));
                            }
                        }
                    }
                    if t.as_deref() != Some("NDay") {
                        return Err(bad(k, "NDay @type must be \"NDay\""));
                    }
                    let day = lower(day.ok_or_else(|| bad(k, "NDay needs a day"))?)?;
                    match nth {
                        Some(0) => return Err(bad(k, "nthOfPeriod must not be zero")),
                        Some(n) => days.push(format!("{n}{day}")),
                        None => days.push(day),
                    }
                }
                parts.push(format!("BYDAY={}", days.join(",")));
            }
            "byMonthDay" => parts.push(format!("BYMONTHDAY={}", int_list(v)?)),
            "byMonth" => {
                let mut ms = Vec::new();
                for x in list(v)? {
                    let m = text(&x)?;
                    // RFC 8984: the leap-month suffix "MUST be uppercase".
                    if m.contains('l') {
                        return Err(bad(k, "the leap month suffix must be an uppercase L"));
                    }
                    ms.push(m);
                }
                parts.push(format!("BYMONTH={}", ms.join(",")));
            }
            "byYearDay" => parts.push(format!("BYYEARDAY={}", int_list(v)?)),
            "byWeekNo" => parts.push(format!("BYWEEKNO={}", int_list(v)?)),
            "byHour" => parts.push(format!("BYHOUR={}", int_list(v)?)),
            "byMinute" => parts.push(format!("BYMINUTE={}", int_list(v)?)),
            "bySecond" => parts.push(format!("BYSECOND={}", int_list(v)?)),
            "bySetPosition" => parts.push(format!("BYSETPOS={}", int_list(v)?)),
            "count" => parts.push(format!("COUNT={}", int(v)?)),
            "until" => {
                let s = text(v)?;
                let b = s.as_bytes();
                let ok = s.len() == 19
                    && s.is_ascii()
                    && b[4] == b'-'
                    && b[7] == b'-'
                    && b[10] == b'T'
                    && b[13] == b':'
                    && b[16] == b':';
                if !ok {
                    return Err(bad(k, "must be a LocalDateTime (YYYY-MM-DDTHH:MM:SS)"));
                }
                let compact: String = s.chars().filter(|c| *c != '-' && *c != ':').collect();
                parts.push(format!("UNTIL={compact}"));
            }
            x if x.contains(':') => {}
            x => return Err(bad(x, "is not a RecurrenceRule member")),
        }
    }
    if ty.as_deref() != Some("RecurrenceRule") {
        return Err(Error::value(
            "RecurrenceRule @type must be \"RecurrenceRule\"",
        ));
    }
    let freq = freq.ok_or_else(|| Error::value("RecurrenceRule frequency is required"))?;
    let mut head = Vec::new();
    // RFC 8984: rscale defaults to "gregorian"; RFC 7529 needs RSCALE
    // before SKIP.
    match (&rscale, &skip) {
        (Some(r), _) => head.push(format!("RSCALE={}", r.to_ascii_uppercase())),
        (None, Some(_)) => head.push("RSCALE=GREGORIAN".to_string()),
        (None, None) => {}
    }
    head.push(format!("FREQ={}", freq.to_ascii_uppercase()));
    if let Some(s) = skip {
        parts.push(format!("SKIP={}", s.to_ascii_uppercase()));
    }
    head.extend(parts);
    let text = head.join(";").to_ascii_uppercase();
    Rule::parse(&text)
}
