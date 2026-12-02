// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! RRULE value parsing (RFC 5545 §3.3.10, RFC 7529 §4) and the checks that
//! do not depend on DTSTART (ADR-0029).

use crate::calendar::MonthId;
use crate::civil::{Date, DateTime, Weekday};
use crate::error::Error;
pub use crate::kernels::Skip;
use crate::value::{parse_date, parse_date_time_raw};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

/// FREQ, ordered from finest to coarsest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Freq {
    Secondly,
    Minutely,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Freq {
    pub fn as_str(self) -> &'static str {
        match self {
            Freq::Secondly => "SECONDLY",
            Freq::Minutely => "MINUTELY",
            Freq::Hourly => "HOURLY",
            Freq::Daily => "DAILY",
            Freq::Weekly => "WEEKLY",
            Freq::Monthly => "MONTHLY",
            Freq::Yearly => "YEARLY",
        }
    }

    fn parse(s: &str) -> Option<Freq> {
        Some(match s {
            "SECONDLY" => Freq::Secondly,
            "MINUTELY" => Freq::Minutely,
            "HOURLY" => Freq::Hourly,
            "DAILY" => Freq::Daily,
            "WEEKLY" => Freq::Weekly,
            "MONTHLY" => Freq::Monthly,
            "YEARLY" => Freq::Yearly,
            _ => return None,
        })
    }
}

/// One BYDAY entry: an optional ordinal (`1FR`, `-2SA`) and a weekday.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ByDay {
    pub ordinal: Option<i16>,
    pub weekday: Weekday,
}

/// The UNTIL value in the form it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Until {
    /// `UNTIL=19971224`
    Date(Date),
    /// `UNTIL=19971224T000000` (local/floating time)
    Floating(DateTime),
    /// `UNTIL=19971224T000000Z`
    Utc(DateTime),
}

/// A checked RRULE. Lists are deduplicated and sorted.
///
/// ADR-0063 (B2): the fields are private, so every `Rule` comes from
/// [`Rule::parse`] or [`RuleBuilder::build`], and both run the full check.
/// An invalid rule (INTERVAL=0, an out-of-range BYxxx value, a MUST NOT of
/// RFC 5545 §3.3.10) cannot be constructed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub(crate) rscale: Option<String>,
    pub(crate) skip: Option<Skip>,
    pub(crate) freq: Freq,
    pub(crate) interval: u32,
    pub(crate) count: Option<u32>,
    pub(crate) until: Option<Until>,
    pub(crate) wkst: Weekday,
    pub(crate) by_second: Vec<u8>,
    pub(crate) by_minute: Vec<u8>,
    pub(crate) by_hour: Vec<u8>,
    pub(crate) by_day: Vec<ByDay>,
    pub(crate) by_month_day: Vec<i16>,
    pub(crate) by_year_day: Vec<i16>,
    pub(crate) by_week_no: Vec<i8>,
    pub(crate) by_month: Vec<MonthId>,
    pub(crate) by_set_pos: Vec<i16>,
}

fn int_list<T: core::str::FromStr + Ord + Copy>(
    part: &str,
    v: &str,
    ok: impl Fn(T) -> bool,
) -> Result<Vec<T>, Error> {
    let mut out = Vec::new();
    for item in v.split(',') {
        let item = item.trim();
        let item = item.strip_prefix('+').unwrap_or(item);
        let n: T = item
            .parse()
            .map_err(|_| Error::rule(format!("{part}: '{item}' is not an integer")))?;
        if !ok(n) {
            return Err(Error::rule(format!("{part}: value '{item}' out of range")));
        }
        out.push(n);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

impl Rule {
    /// RFC 7529 RSCALE, as written (case preserved).
    pub fn rscale(&self) -> Option<&str> {
        self.rscale.as_deref()
    }
    /// RFC 7529 SKIP; `None` when absent (which means OMIT).
    pub fn skip(&self) -> Option<Skip> {
        self.skip
    }
    pub fn freq(&self) -> Freq {
        self.freq
    }
    pub fn interval(&self) -> u32 {
        self.interval
    }
    pub fn count(&self) -> Option<u32> {
        self.count
    }
    pub fn until(&self) -> Option<Until> {
        self.until
    }
    pub fn wkst(&self) -> Weekday {
        self.wkst
    }
    pub fn by_second(&self) -> &[u8] {
        &self.by_second
    }
    pub fn by_minute(&self) -> &[u8] {
        &self.by_minute
    }
    pub fn by_hour(&self) -> &[u8] {
        &self.by_hour
    }
    pub fn by_day(&self) -> &[ByDay] {
        &self.by_day
    }
    pub fn by_month_day(&self) -> &[i16] {
        &self.by_month_day
    }
    pub fn by_year_day(&self) -> &[i16] {
        &self.by_year_day
    }
    pub fn by_week_no(&self) -> &[i8] {
        &self.by_week_no
    }
    pub fn by_month(&self) -> &[MonthId] {
        &self.by_month
    }
    pub fn by_set_pos(&self) -> &[i16] {
        &self.by_set_pos
    }

    /// A builder for a rule of frequency `freq` (ADR-0063, B2).
    pub fn builder(freq: Freq) -> RuleBuilder {
        RuleBuilder {
            rule: Rule::empty(freq),
        }
    }

    fn empty(freq: Freq) -> Rule {
        Rule {
            rscale: None,
            skip: None,
            freq,
            interval: 1,
            count: None,
            until: None,
            wkst: Weekday::Mo,
            by_second: vec![],
            by_minute: vec![],
            by_hour: vec![],
            by_day: vec![],
            by_month_day: vec![],
            by_year_day: vec![],
            by_week_no: vec![],
            by_month: vec![],
            by_set_pos: vec![],
        }
    }

    /// Parse an RRULE value (with or without a leading `RRULE:`).
    pub fn parse(s: &str) -> Result<Rule, Error> {
        let s = s.trim();
        let s = s.strip_prefix("RRULE:").unwrap_or(s);
        let mut seen: Vec<String> = Vec::new();
        let mut freq = None;
        let mut rule = Rule::empty(Freq::Daily);
        for part in s.split(';').filter(|p| !p.trim().is_empty()) {
            let (k, v) = part
                .split_once('=')
                .ok_or_else(|| Error::rule(format!("rule part '{part}' has no '='")))?;
            let k = k.trim().to_ascii_uppercase();
            let v = v.trim();
            if seen.contains(&k) {
                // §3.3.10: rule parts "MUST NOT occur more than once".
                return Err(Error::rule(format!("{k} occurs more than once")));
            }
            seen.push(k.clone());
            match k.as_str() {
                "RSCALE" => {
                    if v.is_empty() {
                        return Err(Error::rule("RSCALE is empty"));
                    }
                    rule.rscale = Some(v.to_string())
                }
                "SKIP" => {
                    rule.skip = Some(match v.to_ascii_uppercase().as_str() {
                        "OMIT" => Skip::Omit,
                        "BACKWARD" => Skip::Backward,
                        "FORWARD" => Skip::Forward,
                        _ => return Err(Error::rule(format!("bad SKIP '{v}'"))),
                    })
                }
                "FREQ" => {
                    freq = Some(
                        Freq::parse(&v.to_ascii_uppercase())
                            .ok_or_else(|| Error::rule(format!("unknown FREQ '{v}'")))?,
                    )
                }
                "INTERVAL" => {
                    rule.interval = v
                        .parse()
                        .ok()
                        .filter(|n: &u32| *n >= 1)
                        .ok_or_else(|| Error::rule("INTERVAL must be a positive integer"))?
                }
                "COUNT" => {
                    rule.count = Some(
                        v.parse()
                            .ok()
                            .filter(|n: &u32| *n >= 1)
                            .ok_or_else(|| Error::rule("COUNT must be a positive integer"))?,
                    )
                }
                "UNTIL" => {
                    rule.until = Some(if v.contains('T') {
                        let (dt, utc) = parse_date_time_raw(v)?;
                        if utc {
                            Until::Utc(dt)
                        } else {
                            Until::Floating(dt)
                        }
                    } else {
                        Until::Date(parse_date(v)?)
                    })
                }
                "WKST" => {
                    rule.wkst = Weekday::parse(&v.to_ascii_uppercase())
                        .ok_or_else(|| Error::rule(format!("bad WKST '{v}'")))?
                }
                // §3.3.10: valid values 0 to 60. A second of 60 is read as 59
                // per §3.3.5 ("SHOULD interpret the second 60 as equivalent
                // to the second 59").
                "BYSECOND" => {
                    let mut l: Vec<u8> = int_list(&k, v, |n: u8| n <= 60)?
                        .into_iter()
                        .map(|n| n.min(59))
                        .collect();
                    l.dedup();
                    rule.by_second = l
                }
                "BYMINUTE" => rule.by_minute = int_list(&k, v, |n: u8| n <= 59)?,
                "BYHOUR" => rule.by_hour = int_list(&k, v, |n: u8| n <= 23)?,
                "BYDAY" => {
                    let mut l = Vec::new();
                    for item in v.split(',') {
                        let item = item.trim().to_ascii_uppercase();
                        // ASCII check keeps split_at on a char boundary
                        // (found by fuzzing).
                        if item.len() < 2 || !item.is_ascii() {
                            return Err(Error::rule(format!("bad BYDAY '{item}'")));
                        }
                        let (num, wd) = item.split_at(item.len() - 2);
                        let weekday = Weekday::parse(wd)
                            .ok_or_else(|| Error::rule(format!("bad BYDAY '{item}'")))?;
                        let ordinal = if num.is_empty() {
                            None
                        } else {
                            let n: i16 = num
                                .strip_prefix('+')
                                .unwrap_or(num)
                                .parse()
                                .map_err(|_| Error::rule(format!("bad BYDAY '{item}'")))?;
                            if n == 0 || n.abs() > 53 {
                                return Err(Error::rule(format!(
                                    "BYDAY ordinal out of range in '{item}'"
                                )));
                            }
                            Some(n)
                        };
                        let e = ByDay { ordinal, weekday };
                        if !l.contains(&e) {
                            l.push(e);
                        }
                    }
                    rule.by_day = l
                }
                // With RSCALE the ranges are the calendar's (RFC 7529 §4 item
                // 1); they are checked against it in plan.rs (ADR-0033).
                "BYMONTHDAY" => {
                    rule.by_month_day = int_list(&k, v, |n: i16| n != 0 && (-99..=99).contains(&n))?
                }
                "BYYEARDAY" => {
                    rule.by_year_day =
                        int_list(&k, v, |n: i16| n != 0 && (-999..=999).contains(&n))?
                }
                "BYWEEKNO" => {
                    rule.by_week_no = int_list(&k, v, |n: i8| n != 0 && (-53..=53).contains(&n))?
                }
                "BYMONTH" => {
                    let mut l = Vec::new();
                    for item in v.split(',') {
                        let m = MonthId::parse(item)
                            .ok_or_else(|| Error::rule(format!("bad BYMONTH value '{item}'")))?;
                        l.push(m);
                    }
                    l.sort();
                    l.dedup();
                    rule.by_month = l
                }
                "BYSETPOS" => {
                    rule.by_set_pos = int_list(&k, v, |n: i16| n != 0 && (-999..=999).contains(&n))?
                }
                other => {
                    return Err(Error::rule(format!("unsupported rule part '{other}'")));
                }
            }
        }
        rule.freq = freq.ok_or_else(|| Error::rule("FREQ is required"))?;
        rule.check()?;
        Ok(rule)
    }

    /// The RFC 5545 (Gregorian) ranges, used when RSCALE is absent.
    fn check_gregorian_ranges(&self) -> Result<(), Error> {
        if let Some(m) = self.by_month.iter().find(|m| m.leap) {
            return Err(Error::rule(format!(
                "BYMONTH={m}: a leap month (\"L\" suffix) requires RSCALE (RFC 7529 §4.2)"
            )));
        }
        if self.by_month.iter().any(|m| m.num > 12) {
            return Err(Error::rule("BYMONTH out of range 1..12"));
        }
        if self.by_month_day.iter().any(|n| n.abs() > 31) {
            return Err(Error::rule("BYMONTHDAY out of range"));
        }
        if self.by_year_day.iter().any(|n| n.abs() > 366) {
            return Err(Error::rule("BYYEARDAY out of range"));
        }
        if self.by_set_pos.iter().any(|n| n.abs() > 366) {
            return Err(Error::rule("BYSETPOS out of range"));
        }
        Ok(())
    }

    /// The value ranges the parser enforces part by part, checked again on
    /// the finished rule so that a built rule meets them too (ADR-0063, B2).
    fn check_values(&self) -> Result<(), Error> {
        fn sorted_unique<T: Ord>(v: &[T]) -> bool {
            v.windows(2).all(|w| w[0] < w[1])
        }
        if self.interval == 0 {
            return Err(Error::rule("INTERVAL must be a positive integer"));
        }
        if self.count == Some(0) {
            return Err(Error::rule("COUNT must be a positive integer"));
        }
        if self.by_second.iter().any(|&n| n > 59) {
            return Err(Error::rule("BYSECOND out of range"));
        }
        if self.by_minute.iter().any(|&n| n > 59) {
            return Err(Error::rule("BYMINUTE out of range"));
        }
        if self.by_hour.iter().any(|&n| n > 23) {
            return Err(Error::rule("BYHOUR out of range"));
        }
        if self
            .by_day
            .iter()
            .any(|d| d.ordinal.is_some_and(|n| n == 0 || n.abs() > 53))
        {
            return Err(Error::rule("BYDAY ordinal out of range"));
        }
        if self.by_month_day.iter().any(|&n| n == 0 || n.abs() > 99) {
            return Err(Error::rule("BYMONTHDAY out of range"));
        }
        if self.by_year_day.iter().any(|&n| n == 0 || n.abs() > 999)
            || self.by_set_pos.iter().any(|&n| n == 0 || n.abs() > 999)
        {
            return Err(Error::rule("BYYEARDAY or BYSETPOS out of range"));
        }
        if self.by_week_no.iter().any(|&n| n == 0 || n.abs() > 53) {
            return Err(Error::rule("BYWEEKNO out of range"));
        }
        if let Some(r) = &self.rscale
            && r.is_empty()
        {
            return Err(Error::rule("RSCALE is empty"));
        }
        // INVARIANT relied on by the plan: lists are sorted and unique.
        let unique_days = self
            .by_day
            .iter()
            .enumerate()
            .all(|(i, d)| !self.by_day[..i].contains(d));
        if !(sorted_unique(&self.by_second)
            && sorted_unique(&self.by_minute)
            && sorted_unique(&self.by_hour)
            && sorted_unique(&self.by_month_day)
            && sorted_unique(&self.by_year_day)
            && sorted_unique(&self.by_week_no)
            && sorted_unique(&self.by_month)
            && sorted_unique(&self.by_set_pos)
            && unique_days)
        {
            return Err(Error::rule("rule part lists must be sorted and unique"));
        }
        Ok(())
    }

    /// The MUST/MUST NOT constraints of §3.3.10 that do not depend on DTSTART.
    pub(crate) fn check(&self) -> Result<(), Error> {
        use Freq::*;
        self.check_values()?;
        // RFC 7529 §4: SKIP "MUST NOT be present unless "RSCALE" is present".
        if self.skip.is_some() && self.rscale.is_none() {
            return Err(Error::rule(
                "SKIP MUST NOT be present unless RSCALE is present (RFC 7529 §4)",
            ));
        }
        if self.rscale.is_none() {
            self.check_gregorian_ranges()?;
        } else {
            crate::calendar::canonical_rscale(self.rscale.as_deref().unwrap_or(""))?;
        }
        if self.count.is_some() && self.until.is_some() {
            return Err(Error::rule(
                "UNTIL and COUNT MUST NOT occur in the same RRULE",
            ));
        }
        let has_ordinal = self.by_day.iter().any(|d| d.ordinal.is_some());
        if has_ordinal && !matches!(self.freq, Monthly | Yearly) {
            return Err(Error::rule(
                "BYDAY with a numeric value requires FREQ=MONTHLY or YEARLY",
            ));
        }
        if has_ordinal && self.freq == Yearly && !self.by_week_no.is_empty() {
            return Err(Error::rule(
                "BYDAY with a numeric value MUST NOT be used with FREQ=YEARLY and BYWEEKNO",
            ));
        }
        if !self.by_month_day.is_empty() && self.freq == Weekly {
            return Err(Error::rule("BYMONTHDAY MUST NOT be used with FREQ=WEEKLY"));
        }
        if !self.by_year_day.is_empty() && matches!(self.freq, Daily | Weekly | Monthly) {
            return Err(Error::rule(
                "BYYEARDAY MUST NOT be used with FREQ=DAILY, WEEKLY or MONTHLY",
            ));
        }
        if !self.by_week_no.is_empty() && self.freq != Yearly {
            return Err(Error::rule("BYWEEKNO MUST NOT be used unless FREQ=YEARLY"));
        }
        if !self.by_set_pos.is_empty()
            && self.by_second.is_empty()
            && self.by_minute.is_empty()
            && self.by_hour.is_empty()
            && self.by_day.is_empty()
            && self.by_month_day.is_empty()
            && self.by_year_day.is_empty()
            && self.by_week_no.is_empty()
            && self.by_month.is_empty()
        {
            return Err(Error::rule(
                "BYSETPOS MUST only be used in conjunction with another BYxxx rule part",
            ));
        }
        Ok(())
    }
}

/// Builds a [`Rule`] part by part; [`build`](RuleBuilder::build) runs the
/// same checks as [`Rule::parse`] (ADR-0063, B2). Lists are sorted and
/// deduplicated, and a BYSECOND of 60 is read as 59 (§3.3.5), as the
/// parser does.
#[derive(Clone, Debug)]
pub struct RuleBuilder {
    rule: Rule,
}

fn norm<T: Ord + Copy>(v: &[T]) -> Vec<T> {
    let mut v = v.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

impl RuleBuilder {
    pub fn rscale(mut self, name: &str) -> Self {
        self.rule.rscale = Some(name.to_string());
        self
    }
    pub fn skip(mut self, skip: Skip) -> Self {
        self.rule.skip = Some(skip);
        self
    }
    pub fn interval(mut self, n: u32) -> Self {
        self.rule.interval = n;
        self
    }
    pub fn count(mut self, n: u32) -> Self {
        self.rule.count = Some(n);
        self
    }
    pub fn until(mut self, u: Until) -> Self {
        self.rule.until = Some(u);
        self
    }
    pub fn wkst(mut self, d: Weekday) -> Self {
        self.rule.wkst = d;
        self
    }
    pub fn by_second(mut self, v: &[u8]) -> Self {
        let v: Vec<u8> = v.iter().map(|&n| if n == 60 { 59 } else { n }).collect();
        self.rule.by_second = norm(&v);
        self
    }
    pub fn by_minute(mut self, v: &[u8]) -> Self {
        self.rule.by_minute = norm(v);
        self
    }
    pub fn by_hour(mut self, v: &[u8]) -> Self {
        self.rule.by_hour = norm(v);
        self
    }
    pub fn by_day(mut self, v: &[ByDay]) -> Self {
        let mut l = Vec::new();
        for d in v {
            if !l.contains(d) {
                l.push(*d);
            }
        }
        self.rule.by_day = l;
        self
    }
    pub fn by_month_day(mut self, v: &[i16]) -> Self {
        self.rule.by_month_day = norm(v);
        self
    }
    pub fn by_year_day(mut self, v: &[i16]) -> Self {
        self.rule.by_year_day = norm(v);
        self
    }
    pub fn by_week_no(mut self, v: &[i8]) -> Self {
        self.rule.by_week_no = norm(v);
        self
    }
    pub fn by_month(mut self, v: &[MonthId]) -> Self {
        self.rule.by_month = norm(v);
        self
    }
    pub fn by_set_pos(mut self, v: &[i16]) -> Self {
        self.rule.by_set_pos = norm(v);
        self
    }
    /// The checked rule, or the first constraint it violates.
    pub fn build(self) -> Result<Rule, Error> {
        self.rule.check()?;
        Ok(self.rule)
    }
}

impl fmt::Display for Rule {
    /// Canonical iCalendar form: RSCALE first, then FREQ, then the other
    /// parts in RFC 5545 order, SKIP last.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn join<T: fmt::Display>(v: &[T]) -> String {
            v.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        }
        let mut parts: Vec<String> = vec![];
        if let Some(r) = &self.rscale {
            parts.push(format!("RSCALE={r}"));
        }
        parts.push(format!("FREQ={}", self.freq.as_str()));
        match &self.until {
            Some(Until::Date(d)) => parts.push(format!("UNTIL={}", d.to_string().replace('-', ""))),
            Some(Until::Floating(dt)) => parts.push(format!("UNTIL={}", compact(dt))),
            Some(Until::Utc(dt)) => parts.push(format!("UNTIL={}Z", compact(dt))),
            None => {}
        }
        if let Some(c) = self.count {
            parts.push(format!("COUNT={c}"));
        }
        if self.interval != 1 {
            parts.push(format!("INTERVAL={}", self.interval));
        }
        let lists: [(&str, String); 9] = [
            ("BYSECOND", join(&self.by_second)),
            ("BYMINUTE", join(&self.by_minute)),
            ("BYHOUR", join(&self.by_hour)),
            (
                "BYDAY",
                self.by_day
                    .iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            ("BYMONTHDAY", join(&self.by_month_day)),
            ("BYYEARDAY", join(&self.by_year_day)),
            ("BYWEEKNO", join(&self.by_week_no)),
            ("BYMONTH", join(&self.by_month)),
            ("BYSETPOS", join(&self.by_set_pos)),
        ];
        for (k, v) in lists {
            if !v.is_empty() {
                parts.push(format!("{k}={v}"));
            }
        }
        if self.wkst != Weekday::Mo {
            parts.push(format!("WKST={}", self.wkst.code()));
        }
        if let Some(s) = self.skip {
            parts.push(format!(
                "SKIP={}",
                match s {
                    Skip::Omit => "OMIT",
                    Skip::Backward => "BACKWARD",
                    Skip::Forward => "FORWARD",
                }
            ));
        }
        f.write_str(&parts.join(";"))
    }
}

fn compact(dt: &DateTime) -> String {
    dt.to_string().replace(['-', ':'], "")
}

impl fmt::Display for ByDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(n) = self.ordinal {
            write!(f, "{n}")?;
        }
        f.write_str(self.weekday.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc7529_grammar() {
        let r =
            Rule::parse("RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=8;SKIP=FORWARD").unwrap();
        assert_eq!(r.by_month, vec![MonthId::leap(5)]);
        assert_eq!(r.skip, Some(Skip::Forward));
        assert_eq!(r.rscale.as_deref(), Some("HEBREW"));
        // SKIP without RSCALE, leap month without RSCALE, unknown RSCALE.
        assert!(Rule::parse("FREQ=YEARLY;SKIP=FORWARD").is_err());
        assert!(Rule::parse("FREQ=YEARLY;BYMONTH=5L").is_err());
        assert!(Rule::parse("RSCALE=NOPE;FREQ=YEARLY").is_err());
        assert!(Rule::parse("RSCALE=GREGORIAN;FREQ=YEARLY;SKIP=SIDEWAYS").is_err());
    }

    #[test]
    fn display_round_trips() {
        for s in [
            "FREQ=MONTHLY;COUNT=10;BYDAY=1FR",
            "RSCALE=HEBREW;FREQ=YEARLY;BYMONTHDAY=8;BYMONTH=5L;SKIP=FORWARD",
            "FREQ=WEEKLY;UNTIL=19971224T000000Z;INTERVAL=2;BYDAY=TU,TH;WKST=SU",
        ] {
            let r = Rule::parse(s).unwrap();
            assert_eq!(Rule::parse(&r.to_string()).unwrap(), r, "{s}");
        }
    }

    #[test]
    fn parses_mixed_byday() {
        let r = Rule::parse("FREQ=MONTHLY;BYDAY=MO,1FR,-2SA").unwrap();
        assert_eq!(r.by_day.len(), 3);
        assert_eq!(r.by_day[1].ordinal, Some(1));
        assert_eq!(r.by_day[2].ordinal, Some(-2));
    }

    #[test]
    fn rejects_must_nots() {
        for bad in [
            "FREQ=DAILY;COUNT=2;UNTIL=20200101",
            "FREQ=WEEKLY;BYDAY=1MO",
            "FREQ=YEARLY;BYWEEKNO=1;BYDAY=1MO",
            "FREQ=WEEKLY;BYMONTHDAY=1",
            "FREQ=MONTHLY;BYYEARDAY=1",
            "FREQ=MONTHLY;BYWEEKNO=1",
            "FREQ=MONTHLY;BYSETPOS=1",
            "FREQ=DAILY;FREQ=DAILY",
            "INTERVAL=2",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=DAILY;BYMONTHDAY=0",
        ] {
            assert!(Rule::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn second_60_reads_as_59() {
        let r = Rule::parse("FREQ=MINUTELY;BYSECOND=59,60").unwrap();
        assert_eq!(r.by_second, vec![59]);
    }
}
