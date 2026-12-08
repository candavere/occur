// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The independent oracle (ADR-0011): a naive RFC 5545 / RFC 7529 /
//! RFC 8984 recurrence-set expander written from the specifications,
//! sharing no code with the library under test. It has its own
//! content-line, VTIMEZONE and RRULE/EXRULE parser, its own proleptic
//! Gregorian and arithmetic RSCALE calendars, and its own expand/limit
//! logic. Only IANA time-zone lookups and local-to-instant conversion use
//! jiff directly. The test `oracle_shares_no_code_with_occur` (main.rs)
//! verifies this file never names the library crate.

use jiff::tz::{AmbiguousOffset, TimeZone};
use std::collections::{BTreeMap, BTreeSet};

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

// ---- independent arithmetic RSCALE calendars ----------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RscaleCal {
    Gregorian,
    Buddhist,
    Roc,
    Ethiopic,
    Ethioaa,
    Coptic,
    IslamicCivil,
    IslamicTbla,
    Hebrew,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalMonth {
    pub num: i64,
    pub leap: bool,
}

impl CalMonth {
    pub fn regular(num: i64) -> CalMonth {
        CalMonth { num, leap: false }
    }
    pub fn leap_of(num: i64) -> CalMonth {
        CalMonth { num, leap: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    Omit,
    Backward,
    Forward,
}

impl RscaleCal {
    pub fn parse(name: &str) -> Option<RscaleCal> {
        Some(match name.to_ascii_uppercase().as_str() {
            "GREGORY" | "GREGORIAN" | "ISO8601" => RscaleCal::Gregorian,
            "BUDDHIST" => RscaleCal::Buddhist,
            "ROC" => RscaleCal::Roc,
            "ETHIOPIC" => RscaleCal::Ethiopic,
            "ETHIOAA" => RscaleCal::Ethioaa,
            "COPTIC" => RscaleCal::Coptic,
            "ISLAMIC-CIVIL" | "ISLAMICC" => RscaleCal::IslamicCivil,
            "ISLAMIC-TBLA" => RscaleCal::IslamicTbla,
            "HEBREW" => RscaleCal::Hebrew,
            _ => return None,
        })
    }

    pub fn is_gregorian(self) -> bool {
        matches!(self, RscaleCal::Gregorian)
    }
}

fn ethiopic_year_start(y: i64) -> i64 {
    -716_367 + 365 * (y - 1) + y.div_euclid(4)
}

fn islamic_year_start(epoch: i64, y: i64) -> i64 {
    epoch + 354 * (y - 1) + (3 + 11 * y).div_euclid(30)
}

fn islamic_is_leap(y: i64) -> bool {
    (11 * y + 14).rem_euclid(30) < 11
}

fn hebrew_is_leap(y: i64) -> bool {
    (7 * y + 1).rem_euclid(19) < 7
}

fn hebrew_elapsed_days(y: i64) -> i64 {
    let months = (235 * y - 234).div_euclid(19);
    let parts = 204 + 793 * months.rem_euclid(1080);
    let hours = 5 + 12 * months + 793 * months.div_euclid(1080) + parts.div_euclid(1080);
    let conj_parts = 1080 * hours.rem_euclid(24) + parts.rem_euclid(1080);
    let day = 1 + 29 * months + hours.div_euclid(24);
    let alt_day = if conj_parts >= 19_440
        || (conj_parts >= 9_924 && day.rem_euclid(7) == 2 && !hebrew_is_leap(y))
        || (conj_parts >= 16_789 && day.rem_euclid(7) == 1 && hebrew_is_leap(y - 1))
    {
        day + 1
    } else {
        day
    };
    if matches!(alt_day.rem_euclid(7), 0 | 3 | 5) {
        alt_day + 1
    } else {
        alt_day
    }
}

fn hebrew_year_start(y: i64) -> i64 {
    -2_092_591 + hebrew_elapsed_days(y)
}

/// Every `(month, start_day, len)` of calendar year `y`.
pub fn cal_year_months(cal: RscaleCal, y: i64) -> Vec<(CalMonth, i64, i64)> {
    match cal {
        RscaleCal::Gregorian => (1..=12)
            .map(|m| {
                let s = days_from_civil(y, m, 1);
                (CalMonth::regular(m), s, days_in_month(y, m))
            })
            .collect(),
        RscaleCal::Buddhist => {
            let gy = y - 543;
            (1..=12)
                .map(|m| {
                    let s = days_from_civil(gy, m, 1);
                    (CalMonth::regular(m), s, days_in_month(gy, m))
                })
                .collect()
        }
        RscaleCal::Roc => {
            let gy = y + 1911;
            (1..=12)
                .map(|m| {
                    let s = days_from_civil(gy, m, 1);
                    (CalMonth::regular(m), s, days_in_month(gy, m))
                })
                .collect()
        }
        RscaleCal::Ethiopic | RscaleCal::Ethioaa | RscaleCal::Coptic => {
            let ey = match cal {
                RscaleCal::Ethiopic => y,
                RscaleCal::Ethioaa => y - 5500,
                _ => y + 276,
            };
            let s0 = ethiopic_year_start(ey);
            let s1 = ethiopic_year_start(ey + 1);
            let mut out = Vec::with_capacity(13);
            for m in 1..=12 {
                out.push((CalMonth::regular(m), s0 + 30 * (m - 1), 30));
            }
            out.push((CalMonth::regular(13), s0 + 360, s1 - (s0 + 360)));
            out
        }
        RscaleCal::IslamicCivil | RscaleCal::IslamicTbla => {
            let epoch = if cal == RscaleCal::IslamicCivil {
                -492_148
            } else {
                -492_149
            };
            let mut s = islamic_year_start(epoch, y);
            let leap = islamic_is_leap(y);
            let mut out = Vec::with_capacity(12);
            for m in 1..=12 {
                let dim = if m % 2 == 1 || (m == 12 && leap) {
                    30
                } else {
                    29
                };
                out.push((CalMonth::regular(m), s, dim));
                s += dim;
            }
            out
        }
        RscaleCal::Hebrew => {
            let s0 = hebrew_year_start(y);
            let s1 = hebrew_year_start(y + 1);
            let ylen = s1 - s0;
            let leap = hebrew_is_leap(y);
            let cheshvan = if ylen % 10 == 5 { 30 } else { 29 };
            let kislev = if ylen % 10 == 3 { 29 } else { 30 };
            let mut specs = vec![
                (CalMonth::regular(1), 30),
                (CalMonth::regular(2), cheshvan),
                (CalMonth::regular(3), kislev),
                (CalMonth::regular(4), 29),
                (CalMonth::regular(5), 30),
            ];
            if leap {
                specs.push((CalMonth::leap_of(5), 30));
            }
            specs.extend([
                (CalMonth::regular(6), 29),
                (CalMonth::regular(7), 30),
                (CalMonth::regular(8), 29),
                (CalMonth::regular(9), 30),
                (CalMonth::regular(10), 29),
                (CalMonth::regular(11), 30),
                (CalMonth::regular(12), 29),
            ]);
            let mut s = s0;
            let mut out = Vec::with_capacity(specs.len());
            for (cm, dim) in specs {
                out.push((cm, s, dim));
                s += dim;
            }
            out
        }
    }
}

pub fn cal_year_bounds(cal: RscaleCal, y: i64) -> (i64, i64) {
    let ms = cal_year_months(cal, y);
    let lo = ms[0].1;
    let last = ms[ms.len() - 1];
    (lo, last.1 + last.2)
}

pub fn cal_date_from_day(cal: RscaleCal, z: i64) -> (i64, CalMonth, i64) {
    match cal {
        RscaleCal::Gregorian => {
            let (y, m, d) = civil_from_days(z);
            (y, CalMonth::regular(m), d)
        }
        RscaleCal::Buddhist => {
            let (y, m, d) = civil_from_days(z);
            (y + 543, CalMonth::regular(m), d)
        }
        RscaleCal::Roc => {
            let (y, m, d) = civil_from_days(z);
            (y - 1911, CalMonth::regular(m), d)
        }
        RscaleCal::Ethiopic | RscaleCal::Ethioaa | RscaleCal::Coptic => {
            let off = match cal {
                RscaleCal::Ethiopic => 0,
                RscaleCal::Ethioaa => 5500,
                _ => -276,
            };
            let mut ey = ((z + 716_367) * 4).div_euclid(1461) + 1;
            while ethiopic_year_start(ey + 1) <= z {
                ey += 1;
            }
            while ethiopic_year_start(ey) > z {
                ey -= 1;
            }
            let doy = z - ethiopic_year_start(ey);
            let m = doy / 30 + 1;
            let d = doy % 30 + 1;
            (ey + off, CalMonth::regular(m), d)
        }
        RscaleCal::IslamicCivil | RscaleCal::IslamicTbla => {
            let epoch = if cal == RscaleCal::IslamicCivil {
                -492_148
            } else {
                -492_149
            };
            let mut y = ((z - epoch) * 30).div_euclid(10_631) + 1;
            while islamic_year_start(epoch, y + 1) <= z {
                y += 1;
            }
            while islamic_year_start(epoch, y) > z {
                y -= 1;
            }
            for (cm, s, dim) in cal_year_months(cal, y) {
                if z >= s && z < s + dim {
                    return (y, cm, z - s + 1);
                }
            }
            unreachable!()
        }
        RscaleCal::Hebrew => {
            let mut y = ((z + 2_092_591) * 19).div_euclid(6939) + 1;
            while hebrew_year_start(y + 1) <= z {
                y += 1;
            }
            while hebrew_year_start(y) > z {
                y -= 1;
            }
            for (cm, s, dim) in cal_year_months(cal, y) {
                if z >= s && z < s + dim {
                    return (y, cm, z - s + 1);
                }
            }
            unreachable!()
        }
    }
}

fn cal_month_lookup(cal: RscaleCal, y: i64, cm: CalMonth) -> Option<(i64, i64)> {
    cal_year_months(cal, y)
        .into_iter()
        .find(|(m, _, _)| *m == cm)
        .map(|(_, s, dim)| (s, dim))
}

fn cal_step_month(cal: RscaleCal, y0: i64, m0: CalMonth, step: i64) -> (i64, CalMonth, i64, i64) {
    let mut y = y0;
    let ms0 = cal_year_months(cal, y0);
    let idx0 = ms0.iter().position(|(m, _, _)| *m == m0).unwrap() as i64;
    let mut rem = idx0 + step;
    while rem < 0 {
        y -= 1;
        rem += cal_year_months(cal, y).len() as i64;
    }
    loop {
        let ms = cal_year_months(cal, y);
        let len = ms.len() as i64;
        if rem < len {
            let (cm, s, dim) = ms[rem as usize];
            return (y, cm, s, dim);
        }
        rem -= len;
        y += 1;
    }
}

// ---- compatibility policy (independent mirror of Compat) ----------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UntilMode {
    Strict,
    LocalInStartZone,
    Lenient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub dtstart_only_if_matching: bool,
    pub inference_rfc8984: bool,
    pub no_second_60: bool,
    pub until: UntilMode,
    pub exrule_exclude: bool,
    pub gap_skip: bool,
    pub multiple_rrules_union: bool,
    pub empty_parts_ignore: bool,
    pub week_numbering_year: bool,
    pub rscale_skip_without_rscale: bool,
    pub ignore_unknown: bool,
}

impl Default for Policy {
    fn default() -> Policy {
        Policy::strict()
    }
}

impl Policy {
    pub const fn strict() -> Policy {
        Policy {
            dtstart_only_if_matching: false,
            inference_rfc8984: false,
            no_second_60: false,
            until: UntilMode::Strict,
            exrule_exclude: false,
            gap_skip: false,
            multiple_rrules_union: false,
            empty_parts_ignore: false,
            week_numbering_year: false,
            rscale_skip_without_rscale: false,
            ignore_unknown: false,
        }
    }
    pub const fn libical() -> Policy {
        Policy {
            dtstart_only_if_matching: true,
            empty_parts_ignore: true,
            week_numbering_year: true,
            until: UntilMode::Lenient,
            exrule_exclude: true,
            inference_rfc8984: true,
            multiple_rrules_union: true,
            ..Policy::strict()
        }
    }
    pub const fn dateutil() -> Policy {
        Policy {
            dtstart_only_if_matching: true,
            until: UntilMode::Lenient,
            exrule_exclude: true,
            multiple_rrules_union: true,
            ..Policy::strict()
        }
    }
    pub const fn rust_rrule() -> Policy {
        Policy::dateutil()
    }
    pub const fn rrule_js() -> Policy {
        Policy::dateutil()
    }
    pub const fn shipmonk() -> Policy {
        Policy {
            inference_rfc8984: true,
            no_second_60: true,
            rscale_skip_without_rscale: true,
            ..Policy::strict()
        }
    }
    pub const fn rfc8984() -> Policy {
        Policy {
            exrule_exclude: true,
            inference_rfc8984: true,
            until: UntilMode::LocalInStartZone,
            no_second_60: true,
            multiple_rrules_union: true,
            rscale_skip_without_rscale: true,
            ..Policy::strict()
        }
    }
    pub fn from_name(name: &str) -> Option<Policy> {
        Some(match name.to_ascii_lowercase().replace('_', "-").as_str() {
            "strict" => Policy::strict(),
            "libical" => Policy::libical(),
            "dateutil" => Policy::dateutil(),
            "rust-rrule" => Policy::rust_rrule(),
            "rrule-js" => Policy::rrule_js(),
            "shipmonk" => Policy::shipmonk(),
            "rfc8984" => Policy::rfc8984(),
            _ => return None,
        })
    }
    pub const NAMES: [&'static str; 7] = [
        "strict",
        "libical",
        "dateutil",
        "rust-rrule",
        "rrule-js",
        "shipmonk",
        "rfc8984",
    ];
}

// ---- VTIMEZONE (independent transition table & resolver) ----------------------

#[derive(Clone, Debug)]
struct VtzObs {
    dtstart: Civil,
    off_from: i32,
    off_to: i32,
    rrule: Option<Rule>,
    rdates: Vec<Civil>,
    exdates: Vec<Civil>,
}

#[derive(Clone, Debug)]
pub struct VtzZone {
    pub tzid: String,
    initial_off: i32,
    transitions: Vec<(i64, i32, i32)>,
}

impl VtzZone {
    fn resolve(&self, c: Civil, gap_skip: bool) -> Option<Member> {
        let mut matches: Vec<(i64, i32)> = Vec::new();
        let n = self.transitions.len();
        for i in 0..=n {
            let (utc_lo, off) = if i == 0 {
                (i64::MIN / 4, self.initial_off)
            } else {
                (self.transitions[i - 1].0, self.transitions[i - 1].2)
            };
            let utc_hi = if i < n {
                self.transitions[i].0
            } else {
                i64::MAX / 4
            };
            let cand = c.0 - i64::from(off);
            if cand >= utc_lo && cand < utc_hi {
                matches.push((cand, off));
            }
        }
        if let Some(&(utc, off)) = matches.first() {
            return Some(Member {
                key: utc,
                local: c,
                offset: Some(off),
                is_date: false,
            });
        }
        if gap_skip {
            return None;
        }
        // Local time lies in a spring-forward gap: find the transition whose
        // [t_utc + off_before, t_utc + off_after) brackets `c.0`.
        for &(utc_t, off_before, off_after) in &self.transitions {
            let loc_lo = utc_t + i64::from(off_before);
            let loc_hi = utc_t + i64::from(off_after);
            if loc_lo < loc_hi && c.0 >= loc_lo && c.0 < loc_hi {
                let key = c.0 - i64::from(off_before);
                let local = Civil(key + i64::from(off_after));
                return Some(Member {
                    key,
                    local,
                    offset: Some(off_after),
                    is_date: false,
                });
            }
        }
        None
    }

    fn wall_in(&self, key: i64) -> Civil {
        let mut off = self.initial_off;
        for &(utc_t, _, after) in &self.transitions {
            if utc_t <= key {
                off = after;
            } else {
                break;
            }
        }
        Civil(key + i64::from(off))
    }
}

fn parse_utc_offset(s: &str) -> Result<i32, String> {
    let s = s.trim();
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'+') => (1, &s[1..]),
        Some(b'-') => (-1, &s[1..]),
        _ => return Err(format!("bad UTC-OFFSET '{s}'")),
    };
    if !(rest.len() == 4 || rest.len() == 6) || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("bad UTC-OFFSET '{s}'"));
    }
    let h: i32 = rest[0..2].parse().map_err(|_| s.to_string())?;
    let m: i32 = rest[2..4].parse().map_err(|_| s.to_string())?;
    let sec: i32 = if rest.len() == 6 {
        rest[4..6].parse().map_err(|_| s.to_string())?
    } else {
        0
    };
    if m > 59 || sec > 59 || (sign < 0 && h == 0 && m == 0 && sec == 0) {
        return Err(format!("bad UTC-OFFSET '{s}'"));
    }
    Ok(sign * (h * 3600 + m * 60 + sec))
}

fn compile_vtz(lines: &[&str]) -> Result<VtzZone, String> {
    let mut tzid: Option<String> = None;
    let mut obs_list: Vec<VtzObs> = Vec::new();
    let mut cur: Option<(bool, Vec<&str>)> = None;
    for &l in lines {
        let up = l.to_ascii_uppercase();
        match up.as_str() {
            "BEGIN:STANDARD" | "BEGIN:DAYLIGHT" => {
                if cur.is_some() {
                    return Err("nested observance".to_string());
                }
                cur = Some((up == "BEGIN:DAYLIGHT", Vec::new()));
            }
            "END:STANDARD" | "END:DAYLIGHT" => {
                let (is_day, body) = cur.take().ok_or_else(|| "unbalanced END".to_string())?;
                if is_day != (up == "END:DAYLIGHT") {
                    return Err("mismatched END".to_string());
                }
                let mut dtstart = None;
                let mut off_from = None;
                let mut off_to = None;
                let mut rrule = None;
                let mut rdates = Vec::new();
                let mut exdates = Vec::new();
                for ol in body {
                    let (name, _params, val) = try_split_line(ol)?;
                    match name.as_str() {
                        "DTSTART" => {
                            let v = try_parse_value(val.trim(), None, false)?;
                            if !matches!(v.kind, Kind::Floating) {
                                return Err("VTIMEZONE DTSTART must be floating".to_string());
                            }
                            dtstart = Some(v.civil);
                        }
                        "TZOFFSETFROM" => off_from = Some(parse_utc_offset(&val)?),
                        "TZOFFSETTO" => off_to = Some(parse_utc_offset(&val)?),
                        "RRULE" => {
                            if rrule.is_some() {
                                return Err("multiple RRULE in observance".to_string());
                            }
                            rrule = Some(try_parse_rule(&val, &Policy::strict())?);
                        }
                        "RDATE" => {
                            for item in val.split(',') {
                                let v = try_parse_value(item.trim(), None, false)?;
                                rdates.push(v.civil);
                            }
                        }
                        "EXDATE" => {
                            for item in val.split(',') {
                                let v = try_parse_value(item.trim(), None, false)?;
                                exdates.push(v.civil);
                            }
                        }
                        _ => {}
                    }
                }
                obs_list.push(VtzObs {
                    dtstart: dtstart.ok_or_else(|| "missing DTSTART".to_string())?,
                    off_from: off_from.ok_or_else(|| "missing TZOFFSETFROM".to_string())?,
                    off_to: off_to.ok_or_else(|| "missing TZOFFSETTO".to_string())?,
                    rrule,
                    rdates,
                    exdates,
                });
            }
            _ => match &mut cur {
                Some((_, body)) => body.push(l),
                None => {
                    let (name, _params, val) = try_split_line(l)?;
                    if name == "TZID" {
                        if val.is_empty() || tzid.is_some() {
                            return Err("bad TZID".to_string());
                        }
                        tzid = Some(val);
                    }
                }
            },
        }
    }
    let tzid = tzid.ok_or_else(|| "VTIMEZONE without TZID".to_string())?;
    if obs_list.is_empty() {
        return Err("empty VTIMEZONE".to_string());
    }
    // Expand observances through year 2300 (covers standard rules + tests)
    // and deduplicate identical UTC instants keeping first listed observance.
    let stop_horizon = Civil::new(2300, 1, 1, 0, 0, 0).0;
    let mut raw: Vec<(i64, usize, i32, i32)> = Vec::new();
    for (idx, o) in obs_list.iter().enumerate() {
        let set = Set {
            dtstart: Value {
                civil: o.dtstart,
                kind: Kind::Floating,
            },
            rules: o.rrule.iter().cloned().collect(),
            exrules: vec![],
            rdates: o
                .rdates
                .iter()
                .map(|&c| Value {
                    civil: c,
                    kind: Kind::Floating,
                })
                .collect(),
            exdates: o
                .exdates
                .iter()
                .map(|&c| Value {
                    civil: c,
                    kind: Kind::Floating,
                })
                .collect(),
            overrides: vec![],
            vtz: None,
        };
        // Observance UNTIL is UTC; adjust floating civil bound if UNTIL is UTC.
        let mut s_adj = set.clone();
        if let Some(r) = s_adj.rules.first_mut()
            && let Some(u) = &mut r.until
            && matches!(u.kind, Kind::Utc)
        {
            u.civil = Civil(u.civil.0 + i64::from(o.off_from));
            u.kind = Kind::Floating;
        }
        let exp = expand_base_with(
            &s_adj,
            stop_horizon + i64::from(o.off_from),
            &Policy::strict(),
        );
        for m in exp.members {
            let utc = m.local.0 - i64::from(o.off_from);
            raw.push((utc, idx, o.off_from, o.off_to));
        }
    }
    raw.sort_by_key(|&(utc, idx, _, _)| (utc, idx));
    let mut transitions: Vec<(i64, i32, i32)> = Vec::new();
    let mut seen_utc = BTreeSet::new();
    for (utc, _, from, to) in raw {
        if seen_utc.insert(utc) {
            transitions.push((utc, from, to));
        }
    }
    let initial_off = transitions.first().map_or(obs_list[0].off_from, |t| t.1);
    Ok(VtzZone {
        tzid,
        initial_off,
        transitions,
    })
}

// ---- values -------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum Kind {
    Date,
    Floating,
    Utc,
    Zoned(TimeZone),
    Vtz(VtzZone),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Member {
    pub key: i64,
    pub local: Civil,
    pub offset: Option<i32>,
    pub is_date: bool,
}

impl Member {
    pub fn canon(&self) -> String {
        format!("{}|{}|{:?}", self.key, self.local.fmt(), self.offset)
    }
    pub fn short(&self, kind: &Kind) -> String {
        match kind {
            Kind::Date => self.local.fmt()[..10].to_string(),
            Kind::Floating => self.local.fmt(),
            Kind::Utc => format!("{}Z", self.local.fmt()),
            Kind::Zoned(_) | Kind::Vtz(_) => {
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

/// Resolve a local civil time in `kind` under GapPolicy::Shift (default).
pub fn resolve(c: Civil, kind: &Kind) -> Member {
    resolve_with(c, kind, false).expect("Shift never drops")
}

/// Resolve a local civil time in `kind`; returns `None` when `gap_skip` is true
/// and `c` falls in a DST gap.
pub fn resolve_with(c: Civil, kind: &Kind, gap_skip: bool) -> Option<Member> {
    match kind {
        Kind::Date => Some(Member {
            key: c.day() * 86_400,
            local: Civil(c.day() * 86_400),
            offset: None,
            is_date: true,
        }),
        Kind::Floating => Some(Member {
            key: c.0,
            local: c,
            offset: None,
            is_date: false,
        }),
        Kind::Utc => Some(Member {
            key: c.0,
            local: c,
            offset: Some(0),
            is_date: false,
        }),
        Kind::Zoned(tz) => {
            let (y, _, _) = c.ymd();
            if !(-9998..=9998).contains(&y) {
                return None;
            }
            let dt = c.to_jiff();
            let off = match tz.to_ambiguous_timestamp(dt).offset() {
                AmbiguousOffset::Unambiguous { offset } => offset,
                AmbiguousOffset::Gap { before, .. } => {
                    if gap_skip {
                        return None;
                    }
                    before
                }
                AmbiguousOffset::Fold { before, .. } => before,
            };
            let ts = off.to_timestamp(dt).ok()?;
            let z = ts.to_zoned_datetime(tz.clone());
            Some(Member {
                key: ts.as_second(),
                local: Civil::from_jiff(z.datetime()),
                offset: Some(z.offset().seconds()),
                is_date: false,
            })
        }
        Kind::Vtz(vtz) => vtz.resolve(c, gap_skip),
    }
}

fn wall_in(kind: &Kind, m: &Member) -> Civil {
    match kind {
        Kind::Zoned(tz) => {
            if let Ok(ts) = jiff::Timestamp::from_second(m.key) {
                Civil::from_jiff(ts.to_zoned_datetime(tz.clone()).datetime())
            } else {
                m.local
            }
        }
        Kind::Vtz(vtz) => vtz.wall_in(m.key),
        _ => m.local,
    }
}

fn member_from_key_in(key: i64, kind: &Kind) -> Option<Member> {
    match kind {
        Kind::Date => Some(Member {
            key,
            local: Civil(key),
            offset: None,
            is_date: true,
        }),
        Kind::Floating => Some(Member {
            key,
            local: Civil(key),
            offset: None,
            is_date: false,
        }),
        Kind::Utc => Some(Member {
            key,
            local: Civil(key),
            offset: Some(0),
            is_date: false,
        }),
        Kind::Zoned(tz) => {
            let ts = jiff::Timestamp::from_second(key).ok()?;
            let z = ts.to_zoned_datetime(tz.clone());
            Some(Member {
                key,
                local: Civil::from_jiff(z.datetime()),
                offset: Some(z.offset().seconds()),
                is_date: false,
            })
        }
        Kind::Vtz(vtz) => {
            let local = vtz.wall_in(key);
            let offset = vtz.resolve(local, false).and_then(|m| m.offset);
            Some(Member {
                key,
                local,
                offset,
                is_date: false,
            })
        }
    }
}

#[derive(Clone, Debug)]
pub struct Value {
    pub civil: Civil,
    pub kind: Kind,
}

fn try_num(s: &str) -> Result<i64, String> {
    s.parse().map_err(|_| format!("bad number '{s}'"))
}

fn try_parse_value(v: &str, tzid: Option<&str>, is_date: bool) -> Result<Value, String> {
    try_parse_value_with(v, tzid, is_date, None)
}

fn try_parse_value_with(
    v: &str,
    tzid: Option<&str>,
    is_date: bool,
    vtz: Option<&VtzZone>,
) -> Result<Value, String> {
    let v = v.trim();
    if v.len() < 8 || !v[0..8].bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("bad date '{v}'"));
    }
    let (y, m, d) = (try_num(&v[0..4])?, try_num(&v[4..6])?, try_num(&v[6..8])?);
    if !(1..=12).contains(&m) || !(1..=days_in_month(y, m)).contains(&d) {
        return Err(format!("invalid date {y}-{m}-{d}"));
    }
    if is_date || v.len() == 8 {
        if v.len() != 8 {
            return Err(format!("bad DATE '{v}'"));
        }
        return Ok(Value {
            civil: Civil::new(y, m, d, 0, 0, 0),
            kind: Kind::Date,
        });
    }
    if !(v.len() == 15 || (v.len() == 16 && v.ends_with('Z'))) || v.as_bytes()[8] != b'T' {
        return Err(format!("bad DATE-TIME '{v}'"));
    }
    let (h, mi, raw_s) = (
        try_num(&v[9..11])?,
        try_num(&v[11..13])?,
        try_num(&v[13..15])?,
    );
    let s = if raw_s == 60 { 59 } else { raw_s };
    if !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&s) {
        return Err(format!("invalid time {h}:{mi}:{raw_s}"));
    }
    let civil = Civil::new(y, m, d, h, mi, s);
    let kind = if v.ends_with('Z') {
        if tzid.is_some() {
            return Err("TZID on UTC value".to_string());
        }
        Kind::Utc
    } else if let Some(t) = tzid {
        let name = t.strip_prefix('/').unwrap_or(t);
        if let Ok(tz) = jiff::tz::db().get(name) {
            Kind::Zoned(tz)
        } else if let Some(vz) = vtz.filter(|z| {
            let zn = z.tzid.strip_prefix('/').unwrap_or(&z.tzid);
            z.tzid == t || zn == name
        }) {
            Kind::Vtz(vz.clone())
        } else {
            return Err(format!("unknown TZID '{t}'"));
        }
    } else {
        Kind::Floating
    };
    Ok(Value { civil, kind })
}

pub fn parse_value(v: &str, tzid: Option<&str>, is_date: bool) -> Value {
    try_parse_value(v, tzid, is_date).unwrap_or_else(|e| panic!("oracle: {e}"))
}

type SplitLine = (String, Vec<(String, String)>, String);

fn try_split_line(line: &str) -> Result<SplitLine, String> {
    let (head, value) = line
        .split_once(':')
        .ok_or_else(|| "missing ':'".to_string())?;
    let mut it = head.split(';');
    let name = it.next().unwrap().trim().to_ascii_uppercase();
    let params = it
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').ok_or_else(|| "bad param".to_string())?;
            Ok((k.trim().to_ascii_uppercase(), v.trim().to_string()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((name, params, value.to_string()))
}

fn try_values_of(line: &str, vtz: Option<&VtzZone>) -> Result<(String, Vec<Value>), String> {
    let (name, params, value) = try_split_line(line)?;
    let tzid = params
        .iter()
        .find(|(k, _)| k == "TZID")
        .map(|(_, v)| v.as_str());
    let val_type = params
        .iter()
        .find(|(k, _)| k == "VALUE")
        .map(|(_, v)| v.to_ascii_uppercase());
    let is_date = match val_type.as_deref() {
        None | Some("DATE-TIME") => false,
        Some("DATE") => true,
        Some(other) => return Err(format!("unsupported VALUE={other}")),
    };
    let vals = value
        .split(',')
        .map(|s| try_parse_value_with(s.trim(), tzid, is_date, vtz))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((name, vals))
}

// ---- rules ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub by_day: Vec<(i64, i64)>,
    pub by_month_day: Vec<i64>,
    pub by_year_day: Vec<i64>,
    pub by_week_no: Vec<i64>,
    pub by_month: Vec<CalMonth>,
    pub by_set_pos: Vec<i64>,
    pub rscale: Option<RscaleCal>,
    pub skip: Option<Skip>,
    pub non_gregorian: bool,
}

fn try_wd(s: &str) -> Result<i64, String> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
        .iter()
        .position(|w| *w == s)
        .map(|i| i as i64)
        .ok_or_else(|| format!("bad weekday '{s}'"))
}

fn try_month_item(s: &str) -> Result<CalMonth, String> {
    let s = s.trim();
    let (digits, leap) = match s.strip_suffix(['L', 'l']) {
        Some(d) => (d, true),
        None => (s, false),
    };
    let n = try_num(digits)?;
    if n <= 0 {
        return Err(format!("bad BYMONTH '{s}'"));
    }
    Ok(CalMonth { num: n, leap })
}

fn try_list(v: &str) -> Result<Vec<i64>, String> {
    let mut out: Vec<i64> = v.split(',').map(try_num).collect::<Result<Vec<_>, _>>()?;
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn try_parse_rule(text: &str, policy: &Policy) -> Result<Rule, String> {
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
        rscale: None,
        skip: None,
        non_gregorian: false,
    };
    let body = text.split_once(':').map_or(text, |(_, b)| b);
    let mut has_freq = false;
    let mut seen_parts = BTreeSet::new();
    for part in body.split(';') {
        if part.is_empty() {
            if policy.empty_parts_ignore {
                continue;
            }
            return Err("empty rule part".to_string());
        }
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| "bad rule part".to_string())?;
        let ku = k.to_ascii_uppercase();
        if !seen_parts.insert(ku.clone()) {
            return Err(format!("duplicate {ku}"));
        }
        match ku.as_str() {
            "FREQ" => {
                has_freq = true;
                r.freq = match v {
                    "SECONDLY" => Freq::Secondly,
                    "MINUTELY" => Freq::Minutely,
                    "HOURLY" => Freq::Hourly,
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => return Err(format!("bad FREQ {v}")),
                }
            }
            "INTERVAL" => {
                let n = try_num(v)?;
                if n <= 0 {
                    return Err("INTERVAL <= 0".to_string());
                }
                r.interval = n;
            }
            "COUNT" => {
                let n = try_num(v)?;
                if n <= 0 {
                    return Err("COUNT <= 0".to_string());
                }
                r.count = Some(n as u64);
            }
            "UNTIL" => r.until = Some(try_parse_value(v, None, false)?),
            "WKST" => r.wkst = try_wd(v)?,
            "BYSECOND" => r.by_second = try_list(v)?,
            "BYMINUTE" => r.by_minute = try_list(v)?,
            "BYHOUR" => r.by_hour = try_list(v)?,
            "BYMONTHDAY" => r.by_month_day = try_list(v)?,
            "BYYEARDAY" => r.by_year_day = try_list(v)?,
            "BYWEEKNO" => r.by_week_no = try_list(v)?,
            "BYMONTH" => {
                let mut ms: Vec<CalMonth> = v
                    .split(',')
                    .map(try_month_item)
                    .collect::<Result<Vec<_>, _>>()?;
                ms.sort();
                ms.dedup();
                r.by_month = ms;
            }
            "BYSETPOS" => r.by_set_pos = try_list(v)?,
            "BYDAY" => {
                for d in v.split(',') {
                    if d.len() < 2 {
                        return Err(format!("bad BYDAY {d}"));
                    }
                    let (n, w) = d.split_at(d.len() - 2);
                    let n = if n.is_empty() {
                        0
                    } else {
                        try_num(n.trim_start_matches('+'))?
                    };
                    r.by_day.push((n, try_wd(w)?));
                }
                r.by_day.sort();
                r.by_day.dedup();
            }
            "RSCALE" => {
                r.rscale =
                    Some(RscaleCal::parse(v).ok_or_else(|| format!("unsupported RSCALE {v}"))?);
                r.non_gregorian = true;
            }
            "SKIP" => {
                r.skip = Some(match v.to_ascii_uppercase().as_str() {
                    "OMIT" => Skip::Omit,
                    "BACKWARD" => Skip::Backward,
                    "FORWARD" => Skip::Forward,
                    _ => return Err(format!("bad SKIP {v}")),
                });
                r.non_gregorian = true;
            }
            other => return Err(format!("unknown rule part {other}")),
        }
    }
    if !has_freq || (r.count.is_some() && r.until.is_some()) {
        return Err("missing FREQ or both COUNT and UNTIL".to_string());
    }
    if r.skip.is_some() && r.rscale.is_none() {
        if policy.rscale_skip_without_rscale {
            r.rscale = Some(RscaleCal::Gregorian);
        } else {
            return Err("SKIP without RSCALE".to_string());
        }
    }
    let cal = r.rscale.unwrap_or(RscaleCal::Gregorian);
    if !r.by_week_no.is_empty() && (!cal.is_gregorian() || r.freq != Freq::Yearly) {
        return Err("BYWEEKNO outside Gregorian YEARLY".to_string());
    }
    Ok(r)
}

pub fn parse_rule(text: &str) -> Rule {
    try_parse_rule(text, &Policy::strict()).unwrap_or_else(|e| panic!("oracle: {e}"))
}

#[derive(Clone, Debug)]
pub struct Override {
    pub rid: Value,
    pub start: Option<Value>,
    pub this_and_future: bool,
}

#[derive(Clone, Debug)]
pub struct Set {
    pub dtstart: Value,
    pub rules: Vec<Rule>,
    pub exrules: Vec<Rule>,
    pub rdates: Vec<Value>,
    pub exdates: Vec<Value>,
    pub overrides: Vec<Override>,
    pub vtz: Option<VtzZone>,
}

pub fn parse_set_with(text: &str, policy: &Policy) -> Result<Set, String> {
    let raw_lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    // Unwrap optional VCALENDAR/VEVENT and extract any VTIMEZONE block first.
    let mut vtz: Option<VtzZone> = None;
    let mut body_lines: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < raw_lines.len() {
        let up = raw_lines[i].to_ascii_uppercase();
        if up == "BEGIN:VTIMEZONE" {
            let start = i + 1;
            let mut end = start;
            while end < raw_lines.len() && !raw_lines[end].eq_ignore_ascii_case("END:VTIMEZONE") {
                end += 1;
            }
            if end >= raw_lines.len() {
                return Err("unterminated VTIMEZONE".to_string());
            }
            vtz = Some(compile_vtz(&raw_lines[start..end])?);
            i = end + 1;
            continue;
        }
        if matches!(
            up.as_str(),
            "BEGIN:VCALENDAR" | "END:VCALENDAR" | "BEGIN:VEVENT" | "END:VEVENT"
        ) {
            i += 1;
            continue;
        }
        body_lines.push(raw_lines[i]);
        i += 1;
    }

    let mut dtstart = None;
    let mut rules = Vec::new();
    let mut exrules = Vec::new();
    let mut rdates = Vec::new();
    let mut exdates = Vec::new();
    for line in body_lines {
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("RRULE:") {
            if !rules.is_empty() && !policy.multiple_rrules_union {
                return Err("multiple RRULEs".to_string());
            }
            rules.push(try_parse_rule(line, policy)?);
        } else if upper.starts_with("EXRULE:") {
            if !policy.exrule_exclude {
                return Err("EXRULE rejected".to_string());
            }
            exrules.push(try_parse_rule(line, policy)?);
        } else {
            let (name, vals) = try_values_of(line, vtz.as_ref())?;
            match name.as_str() {
                "DTSTART" => {
                    if dtstart.is_some() {
                        return Err("multiple DTSTART".to_string());
                    }
                    dtstart = vals.into_iter().next();
                }
                "RDATE" => rdates.extend(vals),
                "EXDATE" => exdates.extend(vals),
                other => {
                    if policy.ignore_unknown {
                        continue;
                    }
                    return Err(format!("unsupported property {other}"));
                }
            }
        }
    }
    let dtstart = dtstart.ok_or_else(|| "no DTSTART".to_string())?;
    for r in rules.iter().chain(&exrules) {
        if let Some(u) = &r.until {
            let ok = matches!(
                (&dtstart.kind, &u.kind, policy.until),
                (Kind::Date, Kind::Date, _)
                    | (Kind::Floating, Kind::Floating, _)
                    | (Kind::Utc | Kind::Zoned(_) | Kind::Vtz(_), Kind::Utc, _)
                    | (
                        Kind::Utc | Kind::Zoned(_) | Kind::Vtz(_),
                        Kind::Floating,
                        UntilMode::LocalInStartZone | UntilMode::Lenient,
                    )
                    | (_, _, UntilMode::Lenient)
            );
            if !ok {
                return Err("UNTIL value type mismatch".to_string());
            }
        }
    }
    Ok(Set {
        dtstart,
        rules,
        exrules,
        rdates,
        exdates,
        overrides: vec![],
        vtz,
    })
}

pub fn parse_set(text: &str) -> Set {
    parse_set_with(text, &Policy::strict()).unwrap_or_else(|e| panic!("oracle: {e}"))
}

// ---- expansion ------------------------------------------------------------------

fn week1_start(y: i64, wkst: i64) -> i64 {
    let jan4 = days_from_civil(y, 1, 4);
    jan4 - (weekday(jan4) - wkst).rem_euclid(7)
}

fn week_year_of(day: i64, y_hint: i64, wkst: i64) -> i64 {
    if day < week1_start(y_hint, wkst) {
        y_hint - 1
    } else if day >= week1_start(y_hint + 1, wkst) {
        y_hint + 1
    } else {
        y_hint
    }
}

fn cal_month_span(cal: RscaleCal, y: i64, m: CalMonth) -> Option<(i64, i64)> {
    if cal == RscaleCal::Gregorian && !m.leap {
        if !(1..=12).contains(&m.num) {
            return None;
        }
        let a = days_from_civil(y, m.num, 1);
        let d = days_in_month(y, m.num);
        return Some((a, d));
    }
    cal_year_months(cal, y)
        .into_iter()
        .find(|(cm, _, _)| *cm == m)
        .map(|(_, a, d)| (a, d))
}

fn day_ok_common(
    r: &Rule,
    dt0: Civil,
    cal: RscaleCal,
    day: i64,
    year_hint: i64,
    eff_by_day: &[(i64, i64)],
) -> bool {
    let (y, m, _) = cal_date_from_day(cal, day);
    let w = weekday(day);
    let need_year = !r.by_year_day.is_empty()
        || (!eff_by_day.is_empty() && !(r.freq == Freq::Monthly || !r.by_month.is_empty()));
    let (ylo, yhi) = if need_year {
        cal_year_bounds(cal, y)
    } else {
        (0, 0)
    };
    if !r.by_week_no.is_empty() {
        let (gy, _, _) = civil_from_days(day);
        let wy = week_year_of(day, gy, r.wkst);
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
    if !r.by_year_day.is_empty() {
        let ylen = yhi - ylo;
        let doy = day - ylo + 1;
        if !r
            .by_year_day
            .iter()
            .any(|&n| if n > 0 { doy == n } else { doy == ylen + 1 + n })
        {
            return false;
        }
    }
    if !eff_by_day.is_empty() {
        let in_month = r.freq == Freq::Monthly || !r.by_month.is_empty();
        let (scope_lo, scope_hi) = if in_month {
            let Some((mlo, dim)) = cal_month_span(cal, y, m) else {
                return false;
            };
            (mlo, mlo + dim)
        } else {
            (ylo, yhi)
        };
        let first_w = scope_lo + (w - weekday(scope_lo)).rem_euclid(7);
        let last_w = scope_hi - 1 - (weekday(scope_hi - 1) - w).rem_euclid(7);
        let total = (last_w - first_w) / 7 + 1;
        let pos = (day - first_w) / 7 + 1;
        if !eff_by_day.iter().any(|&(n, wday)| {
            wday == w && (n == 0 || (n > 0 && pos == n) || (n < 0 && total + 1 + n == pos))
        }) {
            return false;
        }
    }
    let _ = (dt0, year_hint);
    true
}

fn day_ok_scan(
    r: &Rule,
    dt0: Civil,
    cal: RscaleCal,
    day: i64,
    eff_by_month: &[CalMonth],
    eff_by_day: &[(i64, i64)],
) -> bool {
    let (y, m, d) = cal_date_from_day(cal, day);
    if !eff_by_month.is_empty() && !eff_by_month.contains(&m) {
        return false;
    }
    if !r.by_month_day.is_empty() {
        let Some((_, dim)) = cal_month_span(cal, y, m) else {
            return false;
        };
        if !r
            .by_month_day
            .iter()
            .any(|&n| if n > 0 { d == n } else { d == dim + 1 + n })
        {
            return false;
        }
    }
    day_ok_common(r, dt0, cal, day, y, eff_by_day)
}

fn time_list(list: &[i64], dflt: i64, own: Option<i64>, no_second_60: bool) -> Vec<i64> {
    let mut vals: Vec<i64> = list
        .iter()
        .filter_map(|&v| {
            if v == 60 {
                if no_second_60 { None } else { Some(59) }
            } else {
                Some(v)
            }
        })
        .collect();
    vals.sort();
    vals.dedup();
    match own {
        Some(v) => {
            if list.is_empty() || vals.contains(&v) {
                vec![v]
            } else {
                vec![]
            }
        }
        None => {
            if list.is_empty() {
                vec![dflt]
            } else {
                vals
            }
        }
    }
}

type OwnTime = (Option<i64>, Option<i64>, Option<i64>);

fn resolve_month_skip(cal: RscaleCal, y: i64, vm: CalMonth, skip: Skip) -> Option<(i64, i64)> {
    if let Some((s, dim)) = cal_month_lookup(cal, y, vm) {
        return Some((s, dim));
    }
    if !vm.leap {
        return None;
    }
    let reg = CalMonth::regular(vm.num);
    let (s_reg, dim_reg) = cal_month_lookup(cal, y, reg)?;
    match skip {
        Skip::Omit => None,
        Skip::Backward => Some((s_reg, dim_reg)),
        Skip::Forward => {
            let next_day = s_reg + dim_reg;
            let (ny, nm, _) = cal_date_from_day(cal, next_day);
            cal_month_lookup(cal, ny, nm)
        }
    }
}

struct EffParts<'a> {
    months: &'a [CalMonth],
    mdays: &'a [i64],
    byday: &'a [(i64, i64)],
}

fn grid_period_days(
    r: &Rule,
    cal: RscaleCal,
    skip: Skip,
    y: i64,
    only_month: Option<CalMonth>,
    eff: EffParts<'_>,
    dt0: Civil,
) -> Vec<i64> {
    let mut r_eff = r.clone();
    r_eff.by_day = eff.byday.to_vec();
    let expands = r.freq == Freq::Monthly
        || (r.freq == Freq::Yearly && r.by_year_day.is_empty() && r.by_week_no.is_empty());
    let mut out = BTreeSet::new();
    let mut candidates: Vec<CalMonth> = if let Some(m) = only_month {
        if eff.months.is_empty() || eff.months.contains(&m) {
            vec![m]
        } else {
            vec![]
        }
    } else if !eff.months.is_empty() {
        eff.months.to_vec()
    } else {
        cal_year_months(cal, y).into_iter().map(|x| x.0).collect()
    };
    candidates.sort();
    candidates.dedup();
    for vm in candidates {
        let Some((first, dim)) = (if r.freq == Freq::Yearly {
            resolve_month_skip(cal, y, vm, skip)
        } else {
            cal_month_lookup(cal, y, vm)
        }) else {
            continue;
        };
        if eff.mdays.is_empty() {
            for v in 1..=dim {
                let z = first + v - 1;
                if day_ok_common(&r_eff, dt0, cal, z, y, &r_eff.by_day) {
                    out.insert(z);
                }
            }
        } else {
            for &n in eff.mdays {
                let pos = if n > 0 { n } else { dim + 1 + n };
                let z = if (1..=dim).contains(&pos) {
                    first + pos - 1
                } else if !expands {
                    continue;
                } else {
                    match (skip, pos > dim) {
                        (Skip::Omit, _) => continue,
                        (Skip::Forward, true) => first + dim,
                        (Skip::Backward, true) => first + dim - 1,
                        (Skip::Forward, false) => first,
                        (Skip::Backward, false) => first - 1,
                    }
                };
                if day_ok_common(&r_eff, dt0, cal, z, y, &r_eff.by_day) {
                    out.insert(z);
                }
            }
        }
    }
    out.into_iter().collect()
}

fn period(r: &Rule, dt0: Civil, kind: &Kind, policy: &Policy, k: i64) -> (Civil, Vec<Civil>) {
    let cal = r.rscale.unwrap_or(RscaleCal::Gregorian);
    let skip = r.skip.unwrap_or(Skip::Omit);
    let (y0, m0, d0) = cal_date_from_day(cal, dt0.day());
    let (h0, mi0, s0) = dt0.hms();
    let step = k * r.interval;

    // Effective derived parts per policy.inference_rfc8984 / ADR-0024.
    let mut eff_months = r.by_month.clone();
    let mut eff_mdays = r.by_month_day.clone();
    let mut eff_byday = r.by_day.clone();
    let has_day_part = !r.by_day.is_empty()
        || !r.by_month_day.is_empty()
        || !r.by_year_day.is_empty()
        || !r.by_week_no.is_empty();
    if r.freq == Freq::Yearly {
        if !has_day_part {
            if eff_months.is_empty() {
                eff_months.push(m0);
            }
            eff_mdays.push(d0);
        } else if policy.inference_rfc8984 && r.by_year_day.is_empty() {
            if (!r.by_month_day.is_empty() || r.by_day.is_empty())
                && r.by_month.is_empty()
                && r.by_week_no.is_empty()
            {
                eff_months.push(m0);
            }
            if !r.by_week_no.is_empty() && r.by_month_day.is_empty() && r.by_day.is_empty() {
                eff_byday.push((0, weekday(dt0.day())));
            }
        }
    } else if r.freq == Freq::Monthly && !has_day_part {
        eff_mdays.push(d0);
    } else if r.freq == Freq::Weekly && !has_day_part {
        eff_byday.push((0, weekday(dt0.day())));
    }

    let (days, own, start): (Vec<i64>, OwnTime, Civil) = match r.freq {
        Freq::Yearly if policy.week_numbering_year && !r.by_week_no.is_empty() => {
            let (gy0, _, _) = civil_from_days(dt0.day());
            let wy0 = week_year_of(dt0.day(), gy0, r.wkst);
            let wy = wy0 + step;
            let a = week1_start(wy, r.wkst);
            let b = week1_start(wy + 1, r.wkst);
            let days = (a..b)
                .filter(|&d| day_ok_scan(r, dt0, cal, d, &eff_months, &eff_byday))
                .collect();
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Yearly if !r.by_year_day.is_empty() || !r.by_week_no.is_empty() => {
            let y = y0 + step;
            let (a, b) = cal_year_bounds(cal, y);
            let days = (a..b)
                .filter(|&d| day_ok_scan(r, dt0, cal, d, &eff_months, &eff_byday))
                .collect();
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Yearly => {
            let y = y0 + step;
            let (a, _) = cal_year_bounds(cal, y);
            let days = grid_period_days(
                r,
                cal,
                skip,
                y,
                None,
                EffParts {
                    months: &eff_months,
                    mdays: &eff_mdays,
                    byday: &eff_byday,
                },
                dt0,
            );
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Monthly => {
            let (y, cm, a, _dim) = cal_step_month(cal, y0, m0, step);
            let days = grid_period_days(
                r,
                cal,
                skip,
                y,
                Some(cm),
                EffParts {
                    months: &eff_months,
                    mdays: &eff_mdays,
                    byday: &eff_byday,
                },
                dt0,
            );
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Weekly => {
            let d0_day = dt0.day();
            let a = d0_day - (weekday(d0_day) - r.wkst).rem_euclid(7) + 7 * step;
            let days = (a..a + 7)
                .filter(|&d| day_ok_scan(r, dt0, cal, d, &eff_months, &eff_byday))
                .collect();
            (days, (None, None, None), Civil(a * 86_400))
        }
        Freq::Daily => {
            let d = dt0.day() + step;
            let ok = day_ok_scan(r, dt0, cal, d, &eff_months, &eff_byday);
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
            let ok = day_ok_scan(r, dt0, cal, d, &eff_months, &eff_byday);
            (if ok { vec![d] } else { vec![] }, own, t)
        }
    };
    let mut out = Vec::new();
    if matches!(kind, Kind::Date) {
        out.extend(days.iter().map(|&d| Civil(d * 86_400)));
    } else {
        let hs = time_list(&r.by_hour, h0, own.0, policy.no_second_60);
        let ms = time_list(&r.by_minute, mi0, own.1, policy.no_second_60);
        let ss = time_list(&r.by_second, s0, own.2, policy.no_second_60);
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

fn until_key(u: &Value, kind: &Kind, mode: UntilMode) -> i64 {
    match (kind, &u.kind, mode) {
        (Kind::Date, _, _) => u.civil.day() * 86_400,
        (
            Kind::Zoned(_) | Kind::Vtz(_),
            Kind::Floating,
            UntilMode::LocalInStartZone | UntilMode::Lenient,
        ) => {
            // Resolved in DTSTART's zone using Shift (erratum 4271).
            resolve(u.civil, kind).key
        }
        (Kind::Zoned(_) | Kind::Vtz(_), Kind::Date, UntilMode::Lenient) => {
            resolve(u.civil, kind).key
        }
        (Kind::Utc, Kind::Date, UntilMode::Lenient) => u.civil.day() * 86_400,
        _ => u.civil.0,
    }
}

#[derive(Debug)]
pub struct Expansion {
    pub members: Vec<Member>,
    pub finished: bool,
}

fn single_rule_members(
    dtstart: &Value,
    r: &Rule,
    stop: Civil,
    policy: &Policy,
    include_dtstart: bool,
) -> (Vec<Member>, bool) {
    let kind = &dtstart.kind;
    let dt0 = dtstart.civil;
    let first = resolve(dt0, kind);
    let mut found = BTreeMap::new();
    if include_dtstart {
        found.insert(first.key, first.clone());
    }
    let until = r.until.as_ref().map(|u| until_key(u, kind, policy.until));
    if include_dtstart
        && let Some(u) = until
        && first.key > u
    {
        // RFC 5545 §3.8.5.3: DTSTART is always first under Strict/Always.
    }
    let mut count_mark: Option<i64> = None;
    let margin = if matches!(kind, Kind::Zoned(_) | Kind::Vtz(_)) {
        26 * 3600
    } else {
        0
    };
    let mut k = 0i64;
    let mut last_produced_sec = dt0.0;
    let cycle_secs: i64 = if r.rscale.is_none() {
        400 * 366 * 86_400
    } else {
        4000 * 366 * 86_400
    };
    let finished = loop {
        let (start, cands) = period(r, dt0, kind, policy, k);
        if let Some(u) = until
            && start.0 > u + 2 * 86_400
        {
            break true;
        }
        if count_mark.is_some_and(|m| start.0 > m + margin) {
            break true;
        }
        if start.0 > stop.0.saturating_add(8 * 86_400) {
            break false;
        }
        let mut produced = false;
        for c in cands {
            let Some(m) = resolve_with(c, kind, policy.gap_skip) else {
                continue;
            };
            if m.key < first.key || until.is_some_and(|u| m.key > u) {
                continue;
            }
            produced = true;
            found.entry(m.key).or_insert(m);
        }
        if produced {
            last_produced_sec = start.0;
        } else if matches!(kind, Kind::Date | Kind::Floating | Kind::Utc)
            && start.0.saturating_sub(last_produced_sec) > cycle_secs
        {
            break true;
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

pub fn expand_base_with(s: &Set, horizon: i64, policy: &Policy) -> Expansion {
    let kind = &s.dtstart.kind;
    let stop = Civil(horizon.saturating_add(86_400));
    let mut all: Vec<Member> = Vec::new();
    let mut finished = true;
    if s.rules.is_empty() {
        all.push(resolve(s.dtstart.civil, kind));
    } else {
        let inc_dt = !policy.dtstart_only_if_matching;
        for r in &s.rules {
            let (ms, fin) = single_rule_members(&s.dtstart, r, stop, policy, inc_dt);
            all.extend(ms);
            finished = finished && fin;
        }
    }
    for v in &s.rdates {
        if let Some(m) = resolve_with(v.civil, &v.kind, false)
            && let Some(in_dt_zone) = member_from_key_in(m.key, kind)
        {
            all.push(in_dt_zone);
        }
    }
    let mut ex: std::collections::HashSet<i64> = s
        .exdates
        .iter()
        .filter_map(|v| resolve_with(v.civil, &v.kind, false).map(|m| m.key))
        .collect();
    for er in &s.exrules {
        let (ems, _efin) = single_rule_members(&s.dtstart, er, stop, policy, false);
        for m in ems {
            ex.insert(m.key);
        }
    }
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

pub fn expand_base(s: &Set, horizon: i64) -> Expansion {
    expand_base_with(s, horizon, &Policy::strict())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inst {
    pub start: Member,
    pub rid: Member,
}

pub fn expand_instances_with(s: &Set, horizon: i64, policy: &Policy) -> (Vec<Inst>, bool) {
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
    let base = expand_base_with(s, horizon.saturating_add(reach), policy);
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

pub fn expand_instances(s: &Set, horizon: i64) -> (Vec<Inst>, bool) {
    expand_instances_with(s, horizon, &Policy::strict())
}
