// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The independent oracle (end state, ADR-0011 amended): a naive RFC 5545
//! recurrence-set expander written from the RFC text, sharing no code with
//! the library. It has its own content-line and RRULE parser, its own
//! proleptic Gregorian arithmetic (days from civil, weekday, week numbers)
//! and its own expand/limit logic. Only time-zone lookups and the
//! local-to-instant conversion use jiff directly. The test
//! `oracle_shares_no_code_with_occur` (main.rs) fails if this file names
//! the library crate.
//!
//! What it implements, and where each rule comes from:
//!
//! * Periods (RFC 5545 §3.3.10 "FREQ", "INTERVAL"): YEARLY, MONTHLY,
//!   WEEKLY, DAILY periods are calendar years, months, weeks starting on
//!   WKST (ADR-0049) and days, every INTERVAL-th one from DTSTART's.
//!   HOURLY, MINUTELY and SECONDLY periods step DTSTART's wall-clock time
//!   by INTERVAL units (ADR-0007: civil time, so a repeated hour appears
//!   once).
//! * Candidates per period: the BYxxx expand/limit table of §3.3.10 with
//!   errata 3747 (Note 2), 1913 and 3779 (numbered BYDAY scope), read as
//!   an intersection of day-level conditions over the days of the period,
//!   times the cartesian product of the time parts. Missing time parts
//!   coarser than FREQ take DTSTART's value; a rule with no day-level part
//!   takes DTSTART's day of month (and month, YEARLY) or weekday (WEEKLY)
//!   (ADR-0024). BYWEEKNO (YEARLY) keeps the days of the calendar year
//!   whose week number, in their own week-numbering year (week 1 starts on
//!   the WKST day on or before 4 January), is listed (§3.3.10, ADR-0023 as
//!   amended in the end state; this oracle first used the whole
//!   week-numbering year as the period and disagreed, see the list of
//!   disagreements in docs/testing.md). Invalid dates are never generated
//!   (ADR-0008).
//! * BYSETPOS (§3.3.10) on the sorted candidates of one period, before
//!   DTSTART filtering, COUNT and UNTIL (ADR-0027).
//! * DTSTART is the first instance and counts toward COUNT even when it does
//!   not match the rule (§3.8.5.3 "The "DTSTART" property defines the first
//!   instance", ADR-0009); candidates whose instant is before DTSTART's are
//!   dropped (see `rule_members`).
//! * Local times are resolved per §3.3.5 as amended by erratum 4271: a time
//!   in a gap uses the offset before the gap (ADR-0005, gap Shift), a
//!   repeated time the earlier offset (ADR-0006). Two candidates that land
//!   on the same instant are one member, counted once.
//! * COUNT counts members in instant order (civil order for floating and
//!   DATE values); UNTIL is inclusive and compared as an instant for UTC and zoned DTSTART, as
//!   civil time for floating and as a date for DATE (ADR-0012).
//! * The set is (RRULE members, DTSTART included) plus RDATE minus EXDATE,
//!   compared by instant, or by civil time for floating and DATE values
//!   (§3.8.5.1, §3.8.5.2, ADR-0013).
//! * RECURRENCE-ID overrides (§3.8.4.4, ADR-0037): a THISINSTANCE override
//!   replaces the instance it names with its new start (or removes it when
//!   cancelled); a THISANDFUTURE override moves its instance and every later
//!   one by the wall-clock difference between its new start and its
//!   RECURRENCE-ID in DTSTART's zone, the latest such override governing
//!   (ADR-0056 for the wall-clock reading); instances are ordered by start,
//!   then RECURRENCE-ID (ADR-0063 B5).
//!
//! Not implemented (excluded from the comparison, see main.rs): RSCALE and
//! non-Gregorian calendars, RFC 7529 SKIP, VTIMEZONE, GapPolicy::Skip,
//! multiple RRULEs, BYSECOND=60 and leap seconds, RDATE periods.

use jiff::tz::{AmbiguousOffset, TimeZone};

// ---- proleptic Gregorian arithmetic ------------------------------------------

/// Days from 1970-01-01 (H. Hinnant's days_from_civil).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day number.
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Weekday of a day number, Monday = 0 (1970-01-01 was a Thursday).
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// A civil date-time as seconds from 1970-01-01T00:00:00 on the civil line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Civil(pub i64);

impl Civil {
    pub fn new(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> Civil {
        Civil(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s)
    }
    pub fn day(self) -> i64 {
        self.0.div_euclid(86_400)
    }
    pub fn secs_of_day(self) -> i64 {
        self.0.rem_euclid(86_400)
    }
    pub fn ymd(self) -> (i64, i64, i64) {
        civil_from_days(self.day())
    }
    pub fn hms(self) -> (i64, i64, i64) {
        let s = self.secs_of_day();
        (s / 3600, s / 60 % 60, s % 60)
    }
    pub fn fmt(self) -> String {
        let (y, m, d) = self.ymd();
        let (h, mi, s) = self.hms();
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}")
    }
    fn to_jiff(self) -> jiff::civil::DateTime {
        let (y, m, d) = self.ymd();
        let (h, mi, s) = self.hms();
        jiff::civil::date(y as i16, m as i8, d as i8).at(h as i8, mi as i8, s as i8, 0)
    }
    fn from_jiff(dt: jiff::civil::DateTime) -> Civil {
        Civil::new(
            dt.year() as i64,
            dt.month() as i64,
            dt.day() as i64,
            dt.hour() as i64,
            dt.minute() as i64,
            dt.second() as i64,
        )
    }
}

// ---- values -------------------------------------------------------------------

/// The value type of DTSTART (and of every value in the set).
#[derive(Clone, Debug)]
pub enum Kind {
    Date,
    Floating,
    Utc,
    Zoned(TimeZone),
}

/// One member: its order key, local civil time and UTC offset. The key is
/// Unix seconds for UTC and zoned values and civil seconds otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Member {
    pub key: i64,
    pub local: Civil,
    pub offset: Option<i32>,
    pub is_date: bool,
}

impl Member {
    /// `key|local|offset`, the form main.rs builds from the library's values.
    pub fn canon(&self) -> String {
        format!("{}|{}|{:?}", self.key, self.local.fmt(), self.offset)
    }
    /// The RFC fixture form: `1997-09-02T09:00:00-04:00`, a bare date, a
    /// floating time, or `...Z`.
    pub fn short(&self, kind: &Kind) -> String {
        match kind {
            Kind::Date => self.local.fmt()[..10].to_string(),
            Kind::Floating => self.local.fmt(),
            Kind::Utc => format!("{}Z", self.local.fmt()),
            Kind::Zoned(_) => {
                let o = self.offset.unwrap_or(0);
                let sign = if o < 0 { '-' } else { '+' };
                let a = o.unsigned_abs();
                if !a.is_multiple_of(60) {
                    format!(
                        "{}{sign}{:02}:{:02}:{:02}",
                        self.local.fmt(),
                        a / 3600,
                        a % 3600 / 60,
                        a % 60
                    )
                } else {
                    format!(
                        "{}{sign}{:02}:{:02}",
                        self.local.fmt(),
                        a / 3600,
                        a % 3600 / 60
                    )
                }
            }
        }
    }
}

/// Resolve a local civil time in `kind` (§3.3.5, erratum 4271 Shift).
pub fn resolve(c: Civil, kind: &Kind) -> Member {
    match kind {
        Kind::Date => Member {
            key: c.day() * 86_400,
            local: Civil(c.day() * 86_400),
            offset: None,
            is_date: true,
        },
        Kind::Floating => Member {
            key: c.0,
            local: c,
            offset: None,
            is_date: false,
        },
        Kind::Utc => Member {
            key: c.0,
            local: c,
            offset: Some(0),
            is_date: false,
        },
        Kind::Zoned(tz) => {
            let dt = c.to_jiff();
            let off = match tz.to_ambiguous_timestamp(dt).offset() {
                AmbiguousOffset::Unambiguous { offset } => offset,
                // Erratum 4271: the offset before the gap.
                AmbiguousOffset::Gap { before, .. } => before,
                // §3.3.5: the first occurrence of a repeated time.
                AmbiguousOffset::Fold { before, .. } => before,
            };
            let ts = off.to_timestamp(dt).expect("in range");
            let z = ts.to_zoned_datetime(tz.clone());
            Member {
                key: ts.as_second(),
                local: Civil::from_jiff(z.datetime()),
                offset: Some(z.offset().seconds()),
                is_date: false,
            }
        }
    }
}

/// Wall-clock time of an instant in DTSTART's zone (for THISANDFUTURE).
fn wall_in(kind: &Kind, m: &Member) -> Civil {
    match kind {
        Kind::Zoned(tz) => {
            let ts = jiff::Timestamp::from_second(m.key).expect("in range");
            Civil::from_jiff(ts.to_zoned_datetime(tz.clone()).datetime())
        }
        _ => m.local,
    }
}

/// A parsed DATE / DATE-TIME value.
#[derive(Clone, Debug)]
pub struct Value {
    pub civil: Civil,
    pub kind: Kind,
}

fn num(s: &str) -> i64 {
    s.parse()
        .unwrap_or_else(|_| panic!("oracle: bad number '{s}'"))
}

/// `YYYYMMDD`, `YYYYMMDDTHHMMSS` or `YYYYMMDDTHHMMSSZ`, with the TZID and
/// VALUE parameters of its line.
pub fn parse_value(v: &str, tzid: Option<&str>, is_date: bool) -> Value {
    let v = v.trim();
    let (y, m, d) = (num(&v[0..4]), num(&v[4..6]), num(&v[6..8]));
    if is_date || v.len() == 8 {
        return Value {
            civil: Civil::new(y, m, d, 0, 0, 0),
            kind: Kind::Date,
        };
    }
    let (h, mi, s) = (num(&v[9..11]), num(&v[11..13]), num(&v[13..15]));
    let civil = Civil::new(y, m, d, h, mi, s);
    let kind = if v.ends_with('Z') {
        Kind::Utc
    } else if let Some(t) = tzid {
        Kind::Zoned(jiff::tz::db().get(t).expect("oracle: unknown TZID"))
    } else {
        Kind::Floating
    };
    Value { civil, kind }
}

/// A content line: name, parameters, value.
fn split_line(line: &str) -> (String, Vec<(String, String)>, String) {
    let (head, value) = line.split_once(':').expect("oracle: no ':'");
    let mut it = head.split(';');
    let name = it.next().unwrap().to_ascii_uppercase();
    let params = it
        .map(|p| {
            let (k, v) = p.split_once('=').expect("oracle: bad parameter");
            (k.to_ascii_uppercase(), v.trim_matches('"').to_string())
        })
        .collect();
    (name, params, value.to_string())
}

fn values_of(line: &str) -> (String, Vec<Value>) {
    let (name, params, value) = split_line(line);
    let tzid = params
        .iter()
        .find(|(k, _)| k == "TZID")
        .map(|(_, v)| v.as_str());
    let is_date = params.iter().any(|(k, v)| k == "VALUE" && v == "DATE");
    let vals = value
        .split(',')
        .map(|v| parse_value(v, tzid, is_date))
        .collect();
    (name, vals)
}

// ---- RRULE --------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Freq {
    Secondly,
    Minutely,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub freq: Freq,
    pub interval: i64,
    pub count: Option<u64>,
    pub until: Option<Value>,
    pub wkst: i64,
    pub by_second: Vec<i64>,
    pub by_minute: Vec<i64>,
    pub by_hour: Vec<i64>,
    /// (ordinal or 0, weekday Monday = 0)
    pub by_day: Vec<(i64, i64)>,
    pub by_month_day: Vec<i64>,
    pub by_year_day: Vec<i64>,
    pub by_week_no: Vec<i64>,
    pub by_month: Vec<i64>,
    pub by_set_pos: Vec<i64>,
    /// RSCALE or SKIP present: outside the oracle.
    pub non_gregorian: bool,
}

fn wd(s: &str) -> i64 {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
        .iter()
        .position(|w| *w == s)
        .unwrap_or_else(|| panic!("oracle: bad weekday '{s}'")) as i64
}

fn list(v: &str) -> Vec<i64> {
    let mut out: Vec<i64> = v.split(',').map(num).collect();
    out.sort();
    out.dedup();
    out
}

pub fn parse_rule(text: &str) -> Rule {
    let mut r = Rule {
        freq: Freq::Daily,
        interval: 1,
        count: None,
        until: None,
        wkst: 0,
        by_second: vec![],
        by_minute: vec![],
        by_hour: vec![],
        by_day: vec![],
        by_month_day: vec![],
        by_year_day: vec![],
        by_week_no: vec![],
        by_month: vec![],
        by_set_pos: vec![],
        non_gregorian: false,
    };
    let body = text.split_once(':').map_or(text, |(_, b)| b);
    for part in body.split(';') {
        let (k, v) = part.split_once('=').expect("oracle: bad rule part");
        match k.to_ascii_uppercase().as_str() {
            "FREQ" => {
                r.freq = match v {
                    "SECONDLY" => Freq::Secondly,
                    "MINUTELY" => Freq::Minutely,
                    "HOURLY" => Freq::Hourly,
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => panic!("oracle: bad FREQ {v}"),
                }
            }
            "INTERVAL" => r.interval = num(v),
            "COUNT" => r.count = Some(num(v) as u64),
            "UNTIL" => r.until = Some(parse_value(v, None, false)),
            "WKST" => r.wkst = wd(v),
            "BYSECOND" => r.by_second = list(v),
            "BYMINUTE" => r.by_minute = list(v),
            "BYHOUR" => r.by_hour = list(v),
            "BYMONTHDAY" => r.by_month_day = list(v),
            "BYYEARDAY" => r.by_year_day = list(v),
            "BYWEEKNO" => r.by_week_no = list(v),
            "BYMONTH" => r.by_month = list(v),
            "BYSETPOS" => r.by_set_pos = list(v),
            "BYDAY" => {
                for d in v.split(',') {
                    let (n, w) = d.split_at(d.len() - 2);
                    let n = if n.is_empty() {
                        0
                    } else {
                        num(n.trim_start_matches('+'))
                    };
                    r.by_day.push((n, wd(w)));
                }
                r.by_day.sort();
                r.by_day.dedup();
            }
            "RSCALE" | "SKIP" => r.non_gregorian = true,
            other => panic!("oracle: unknown rule part {other}"),
        }
    }
    r
}

/// A RECURRENCE-ID override.
#[derive(Clone, Debug)]
pub struct Override {
    pub rid: Value,
    /// `None`: cancelled.
    pub start: Option<Value>,
    pub this_and_future: bool,
}

/// One recurrence set.
#[derive(Clone, Debug)]
pub struct Set {
    pub dtstart: Value,
    pub rule: Option<Rule>,
    pub rdates: Vec<Value>,
    pub exdates: Vec<Value>,
    pub overrides: Vec<Override>,
}

/// Parse DTSTART / RRULE / RDATE / EXDATE lines (one RRULE at most).
pub fn parse_set(text: &str) -> Set {
    let mut dtstart = None;
    let mut rule = None;
    let mut rdates = vec![];
    let mut exdates = vec![];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("RRULE") {
            assert!(rule.is_none(), "oracle: one RRULE at most");
            rule = Some(parse_rule(line));
        } else {
            let (name, vals) = values_of(line);
            match name.as_str() {
                "DTSTART" => dtstart = vals.into_iter().next(),
                "RDATE" => rdates.extend(vals),
                "EXDATE" => exdates.extend(vals),
                other => panic!("oracle: unsupported property {other}"),
            }
        }
    }
    Set {
        dtstart: dtstart.expect("oracle: no DTSTART"),
        rule,
        rdates,
        exdates,
        overrides: vec![],
    }
}

// ---- expansion ------------------------------------------------------------------

/// Start (day number) of week 1 of week-numbering year `y` (ADR-0023).
fn week1_start(y: i64, wkst: i64) -> i64 {
    let jan4 = days_from_civil(y, 1, 4);
    jan4 - (weekday(jan4) - wkst).rem_euclid(7)
}

/// Does `day` satisfy every day-level part of the rule, for a period of
/// `freq` whose (YEARLY) year is `year`?
fn day_ok(r: &Rule, dt0: Civil, day: i64, year: i64) -> bool {
    let (y, m, d) = civil_from_days(day);
    let w = weekday(day);
    let dim = days_in_month(y, m);
    let ylen = if is_leap(y) { 366 } else { 365 };
    let doy = day - days_from_civil(y, 1, 1) + 1;
    if !r.by_month.is_empty() && !r.by_month.contains(&m) {
        return false;
    }
    if !r.by_week_no.is_empty() {
        // ADR-0023 as the library reads it (and as python-dateutil does):
        // the YEARLY period is calendar year `year`, and each of its days
        // carries the week number of its own week-numbering year, which for
        // the last days of December can be week 1 of the next year and for
        // the first days of January the last week of the previous one.
        // Negative values count from the end of that week-numbering year.
        let wy = if day < week1_start(year, r.wkst) {
            year - 1
        } else if day >= week1_start(year + 1, r.wkst) {
            year + 1
        } else {
            year
        };
        let w1 = week1_start(wy, r.wkst);
        let weeks = (week1_start(wy + 1, r.wkst) - w1) / 7;
        let wk = (day - w1).div_euclid(7) + 1;
        if !r
            .by_week_no
            .iter()
            .any(|&n| if n > 0 { wk == n } else { wk == weeks + 1 + n })
        {
            return false;
        }
    }
    if !r.by_year_day.is_empty()
        && !r
            .by_year_day
            .iter()
            .any(|&n| if n > 0 { doy == n } else { doy == ylen + 1 + n })
    {
        return false;
    }
    if !r.by_month_day.is_empty()
        && !r
            .by_month_day
            .iter()
            .any(|&n| if n > 0 { d == n } else { d == dim + 1 + n })
    {
        return false;
    }
    if !r.by_day.is_empty() {
        // Errata 1913, 3779: a numbered BYDAY counts within the month for
        // MONTHLY, and for YEARLY with BYMONTH; within the year otherwise.
        let in_month = r.freq == Freq::Monthly || !r.by_month.is_empty();
        let (pos, len) = if in_month { (d, dim) } else { (doy, ylen) };
        let nth_from_start = (pos - 1) / 7 + 1;
        let nth_from_end = (len - pos) / 7 + 1;
        if !r.by_day.iter().any(|&(n, wday)| {
            wday == w && (n == 0 || (n > 0 && nth_from_start == n) || (n < 0 && nth_from_end == -n))
        }) {
            return false;
        }
    }
    let has_day_part = !r.by_day.is_empty()
        || !r.by_month_day.is_empty()
        || !r.by_year_day.is_empty()
        || !r.by_week_no.is_empty();
    if !has_day_part {
        // ADR-0024: DTSTART-derived day.
        let (_, m0, d0) = dt0.ymd();
        let derived_ok = match r.freq {
            Freq::Yearly => d == d0 && (!r.by_month.is_empty() || m == m0),
            Freq::Monthly => d == d0,
            Freq::Weekly => w == weekday(dt0.day()),
            _ => true,
        };
        if !derived_ok {
            return false;
        }
    }
    true
}

/// Time-of-day parts for a period: expanded lists for units coarser than
/// FREQ (DTSTART's value when absent), the period's own value filtered by
/// the list otherwise.
fn time_list(list: &[i64], dflt: i64, own: Option<i64>) -> Vec<i64> {
    match own {
        Some(v) => {
            if list.is_empty() || list.contains(&v) {
                vec![v]
            } else {
                vec![]
            }
        }
        None => {
            if list.is_empty() {
                vec![dflt]
            } else {
                list.to_vec()
            }
        }
    }
}

/// The hour, minute and second a sub-daily period fixes (None: expanded).
type OwnTime = (Option<i64>, Option<i64>, Option<i64>);

/// The sorted civil candidates of period `k`, after BYSETPOS, and the
/// period's first civil second (for stopping).
fn period(r: &Rule, dt0: Civil, kind: &Kind, k: i64) -> (Civil, Vec<Civil>) {
    let (y0, m0, _) = dt0.ymd();
    let (h0, mi0, s0) = dt0.hms();
    let step = k * r.interval;
    // (days of the period, the period's own hour / minute / second for
    // sub-daily rules, period start)
    let (days, own, start): (Vec<i64>, OwnTime, Civil) = match r.freq {
        Freq::Yearly => {
            let y = y0 + step;
            let (a, b) = (days_from_civil(y, 1, 1), days_from_civil(y + 1, 1, 1));
            let days = (a..b).filter(|&d| day_ok(r, dt0, d, y)).collect();
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Monthly => {
            let mi = (y0 * 12 + m0 - 1) + step;
            let (y, m) = (mi.div_euclid(12), mi.rem_euclid(12) + 1);
            let a = days_from_civil(y, m, 1);
            let b = a + days_in_month(y, m);
            let days = (a..b).filter(|&d| day_ok(r, dt0, d, y)).collect();
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Weekly => {
            let d0 = dt0.day();
            let a = d0 - (weekday(d0) - r.wkst).rem_euclid(7) + 7 * step;
            let days = (a..a + 7)
                .filter(|&d| day_ok(r, dt0, d, civil_from_days(d).0))
                .collect();
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Daily => {
            let d = dt0.day() + step;
            let ok = day_ok(r, dt0, d, civil_from_days(d).0);
            (
                if ok { vec![d] } else { vec![] },
                (None, None, None),
                Civil(d * 86_400),
            )
        }
        Freq::Hourly | Freq::Minutely | Freq::Secondly => {
            let unit = match r.freq {
                Freq::Hourly => 3600,
                Freq::Minutely => 60,
                _ => 1,
            };
            let t = Civil(dt0.0 - dt0.0.rem_euclid(unit) + step * unit);
            let d = t.day();
            let (h, mi, s) = t.hms();
            let own = match r.freq {
                Freq::Hourly => (Some(h), None, None),
                Freq::Minutely => (Some(h), Some(mi), None),
                _ => (Some(h), Some(mi), Some(s)),
            };
            let ok = day_ok(r, dt0, d, civil_from_days(d).0);
            (if ok { vec![d] } else { vec![] }, own, t)
        }
    };
    let mut out = Vec::new();
    if matches!(kind, Kind::Date) {
        out.extend(days.iter().map(|&d| Civil(d * 86_400)));
    } else {
        let hs = time_list(&r.by_hour, h0, own.0);
        let ms = time_list(&r.by_minute, mi0, own.1);
        let ss = time_list(&r.by_second, s0, own.2);
        for &d in &days {
            for &h in &hs {
                for &m in &ms {
                    for &s in &ss {
                        out.push(Civil(d * 86_400 + h * 3600 + m * 60 + s));
                    }
                }
            }
        }
    }
    if !r.by_set_pos.is_empty() {
        let n = out.len() as i64;
        let mut picked: Vec<Civil> = r
            .by_set_pos
            .iter()
            .filter_map(|&p| {
                let i = if p > 0 { p - 1 } else { n + p };
                (0..n).contains(&i).then(|| out[i as usize])
            })
            .collect();
        picked.sort();
        picked.dedup();
        out = picked;
    }
    (start, out)
}

/// The UNTIL bound as a key (inclusive), in DTSTART's key space.
fn until_key(u: &Value, kind: &Kind) -> i64 {
    match (kind, &u.kind) {
        (Kind::Date, _) => u.civil.day() * 86_400,
        // ADR-0012: floating UNTIL compares as civil time; UTC as an instant.
        _ => u.civil.0,
    }
}

/// Result of an expansion.
#[derive(Debug)]
pub struct Expansion {
    /// Every member with key below the horizon, ordered by key.
    pub members: Vec<Member>,
    /// True when the whole set is known (COUNT reached, UNTIL passed, or no
    /// RRULE) and lies below the horizon, so `members` is the complete set.
    pub finished: bool,
}

/// The RRULE members (DTSTART included), ordered by key, until COUNT,
/// UNTIL, or periods starting after `stop` civil seconds.
///
/// Candidates are generated in civil time; after resolution a candidate
/// earlier than DTSTART's instant is dropped and COUNT takes the first
/// members by instant. Both comparisons are by instant (by civil time for
/// floating and DATE values), as UNTIL, RDATE and EXDATE are (ADR-0012,
/// ADR-0013); they differ from civil-time comparisons only for times in a
/// gap, which resolve to a later instant than their civil order suggests.
/// The oracle first compared with DTSTART in civil time and disagreed with
/// the library on a gap time before DTSTART's civil time but after its
/// instant (Pacific/Chatham, see the list in docs/testing.md).
fn rule_members(s: &Set, stop: Civil) -> (Vec<Member>, bool) {
    let kind = &s.dtstart.kind;
    let dt0 = s.dtstart.civil;
    let first = resolve(dt0, kind);
    let Some(r) = &s.rule else {
        return (vec![first], true);
    };
    let mut found = std::collections::BTreeMap::new();
    found.insert(first.key, first.clone());
    let until = r.until.as_ref().map(|u| until_key(u, kind));
    // Civil start of the period in which COUNT was first reached. Periods
    // starting 26 hours later can only add later instants (a zone's offset
    // changes by at most a day, Pacific/Apia in 2011), so the first COUNT
    // members are final; without a zone, any later period.
    let mut count_mark: Option<i64> = None;
    let margin = if matches!(kind, Kind::Zoned(_)) {
        26 * 3600
    } else {
        0
    };
    let mut k = 0i64;
    let finished = loop {
        let (start, cands) = period(r, dt0, kind, k);
        // Periods start no earlier than this, so nothing later can be at or
        // before UNTIL once a period starts two days after it (any offset
        // is under a day).
        if let Some(u) = until
            && start.0 > u + 2 * 86_400
        {
            break true;
        }
        if count_mark.is_some_and(|m| start.0 > m + margin) {
            break true;
        }
        // Every candidate lies inside its period, which starts after `stop`.
        if start.0 > stop.0.saturating_add(8 * 86_400) {
            break false;
        }
        for c in cands {
            let m = resolve(c, kind);
            if m.key < first.key || until.is_some_and(|u| m.key > u) {
                continue;
            }
            found.entry(m.key).or_insert(m);
        }
        if count_mark.is_none() && r.count.is_some_and(|n| found.len() as u64 >= n) {
            count_mark = Some(start.0);
        }
        k += 1;
    };
    let mut out: Vec<Member> = found.into_values().collect();
    if let Some(n) = r.count {
        out.truncate(n as usize);
    }
    (out, finished)
}

/// The set without overrides: every member with key below `horizon`.
pub fn expand_base(s: &Set, horizon: i64) -> Expansion {
    let kind = &s.dtstart.kind;
    // The civil bound up to which periods are generated: the horizon plus
    // the largest UTC offset, so every member below it is found.
    let (rule, finished) = rule_members(s, Civil(horizon.saturating_add(86_400)));
    // Each EXDATE in its own value type: a UTC EXDATE of a zoned set is an
    // instant (ADR-0013).
    let ex: std::collections::HashSet<i64> = s
        .exdates
        .iter()
        .map(|v| resolve(v.civil, &v.kind).key)
        .collect();
    let mut all: Vec<Member> = rule;
    all.extend(s.rdates.iter().map(|v| resolve(v.civil, kind)));
    all.retain(|m| !ex.contains(&m.key));
    all.sort_by_key(|m| m.key);
    all.dedup_by_key(|m| m.key);
    let before = all.len();
    all.retain(|m| m.key < horizon);
    Expansion {
        finished: finished && all.len() == before,
        members: all,
    }
}

/// One instance: its start and its RECURRENCE-ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inst {
    pub start: Member,
    pub rid: Member,
}

/// The set with overrides: every instance whose start is below `horizon`,
/// ordered by (start, RECURRENCE-ID). `finished` as in [`Expansion`].
pub fn expand_instances(s: &Set, horizon: i64) -> (Vec<Inst>, bool) {
    let kind = &s.dtstart.kind;
    let mut singles = std::collections::HashSet::new();
    let mut moved = vec![];
    let mut shifts: Vec<(i64, i64)> = vec![];
    for o in &s.overrides {
        let rid = resolve(o.rid.civil, kind);
        match &o.start {
            None => {
                singles.insert(rid.key);
            }
            Some(st) => {
                let start = resolve(st.civil, kind);
                if o.this_and_future {
                    let delta = wall_in(kind, &start).0 - wall_in(kind, &rid).0;
                    shifts.push((rid.key, delta));
                } else {
                    singles.insert(rid.key);
                    moved.push(Inst { start, rid });
                }
            }
        }
    }
    shifts.sort();
    let reach = shifts.iter().map(|s| s.1.abs()).max().unwrap_or(0) + 2 * 86_400;
    let base = expand_base(s, horizon.saturating_add(reach));
    let mut out: Vec<Inst> = moved;
    for m in base.members {
        if singles.contains(&m.key) {
            continue;
        }
        let start = match shifts.iter().rev().find(|(from, _)| *from <= m.key) {
            Some(&(_, delta)) => resolve(Civil(wall_in(kind, &m).0 + delta), kind),
            None => m.clone(),
        };
        out.push(Inst { start, rid: m });
    }
    let before = out.len();
    out.retain(|i| i.start.key < horizon);
    out.sort_by_key(|i| (i.start.key, i.rid.key));
    let finished = base.finished && out.len() == before;
    (out, finished)
}
