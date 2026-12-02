// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Strategy 2: the next-occurrence cursor (the production expander).
//!
//! Each interval period is computed directly from its index `k`, so the
//! cursor can start anywhere and walk in either direction (ADR-0036).
//! Candidate days are built constructively from the BYxxx values following
//! the expand/limit table of RFC 5545 §3.3.10 as corrected by erratum 3747
//! (ADR-0016), with RFC 7529 SKIP applied at the points of §4.1
//! (ADR-0031). Every remaining BYxxx day part is then applied as a limit.
//! Times come from the BYHOUR x BYMINUTE x BYSECOND product (or the period
//! itself for sub-daily frequencies), then BYSETPOS selects within the
//! period (ADR-0027).
//!
//! Candidates are resolved to occurrences and held in a small sorted
//! buffer until no later period can produce an earlier instant, because a
//! gap-shifted instance can land after a later civil time (ADR-0005).

// ADR-0061: no silent narrowing or sign change in the walks; a cast that
// is justified carries an `#[allow]` with its reason.
#![deny(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::calendar::{CalResult, Calendar, MonthId, OutOfRange};
use crate::civil::{Date, DateTime, Weekday, days_from_civil};
use crate::kernels::{self, DayTarget, Skip};
use crate::plan::{Plan, Spec};
use crate::range::{EndReason, MAX_YEAR};
use crate::rule::Freq;
use crate::value::Occurrence;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

// ---- arithmetic helpers (cursor only, ADR-0011) --------------------------

/// A length as `i64` (lossless on every supported target, ADR-0061).
fn len_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// Day number of the `n`th (1-based, negative from the end) `wd` in the
/// day range `[first, first + len)`.
fn nth_weekday(first: i64, len: i64, wd: Weekday, n: i16) -> Option<i64> {
    let wd_of = |z: i64| Weekday::from_index(z + 3).index();
    if n > 0 {
        let f = first + (wd.index() - wd_of(first)).rem_euclid(7);
        let d = f + 7 * (n as i64 - 1);
        (d < first + len).then_some(d)
    } else {
        let last = first + len - 1;
        let l = last - (wd_of(last) - wd.index()).rem_euclid(7);
        let d = l + 7 * (n as i64 + 1);
        (d >= first).then_some(d)
    }
}

/// Every `wd` in `[first, first + len)`.
fn all_weekdays(first: i64, len: i64, wd: Weekday, out: &mut Vec<i64>) {
    let mut z = nth_weekday(first, len, wd, 1);
    while let Some(d) = z {
        out.push(d);
        z = (d + 7 < first + len).then_some(d + 7);
    }
}

/// First day of week 1 of Gregorian `year` (ADR-0023): the WKST-day on or
/// before 4 January (the week holding 4 January is the first with at least
/// four days in the year, §3.3.10 BYWEEKNO).
fn week1_start(year: i32, wkst: Weekday) -> i64 {
    let jan4 = days_from_civil(year, 1, 4);
    jan4 - (Weekday::from_index(jan4 + 3).index() - wkst.index()).rem_euclid(7)
}

fn weeks_in(year: i32, wkst: Weekday) -> i64 {
    (week1_start(year + 1, wkst) - week1_start(year, wkst)) / 7
}

/// (week-numbering year, week number) of day `z` in Gregorian `year`.
fn week_of(z: i64, year: i32, wkst: Weekday) -> (i32, i64) {
    let wy = if z < week1_start(year, wkst) {
        year - 1
    } else if z >= week1_start(year + 1, wkst) {
        year + 1
    } else {
        year
    };
    (wy, (z - week1_start(wy, wkst)) / 7 + 1)
}

/// First day and length of month `(y, m)`. A month the calendar does not
/// have in that year cannot reach here (month lists come from the
/// calendar itself); if one does, it is reported as out of range rather
/// than panicking (ADR-0052).
fn month_span(cal: &dyn Calendar, y: i32, m: MonthId) -> CalResult<(i64, i64)> {
    let first = cal.month_start(y, m)?.ok_or(OutOfRange)?;
    let dim = cal.days_in_month(y, m)?.ok_or(OutOfRange)?;
    Ok((first, dim as i64))
}

fn resolve_signed(n: i64, len: i64) -> Option<i64> {
    let v = if n > 0 { n } else { len + 1 + n };
    (1..=len).contains(&v).then_some(v)
}

/// The start of the week (WKST) holding day `z`. WEEKLY periods are these
/// weeks, counted from the one containing DTSTART (ADR-0049).
fn week_start(z: i64, wkst: Weekday) -> i64 {
    z - (Weekday::from_index(z + 3).index() - wkst.index()).rem_euclid(7)
}

/// Month arithmetic in the rule's calendar, with the months of recently
/// visited years cached (ADR-0055). Gregorian uses the closed form; other
/// calendars step whole years, asking the calendar for each year's months
/// once.
struct MonthWalk {
    cache: RefCell<Vec<(i32, Vec<MonthId>)>>,
}

/// Years of month lists kept by [`MonthWalk`]; enough for a forward and a
/// reverse cursor moving one period at a time.
const MONTH_CACHE_YEARS: usize = 8;

impl MonthWalk {
    fn new() -> MonthWalk {
        MonthWalk {
            cache: RefCell::new(Vec::new()),
        }
    }

    fn months(&self, cal: &dyn Calendar, y: i32) -> CalResult<Vec<MonthId>> {
        let mut cache = self.cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(yy, _)| *yy == y) {
            return Ok(cache[i].1.clone());
        }
        let ms = cal.months(y)?;
        if ms.is_empty() {
            return Err(OutOfRange);
        }
        if cache.len() >= MONTH_CACHE_YEARS {
            cache.remove(0);
        }
        cache.push((y, ms.clone()));
        Ok(ms)
    }

    /// `n` months after `(y, m)` (n may be negative).
    fn add(&self, cal: &dyn Calendar, y: i32, m: MonthId, n: i64) -> CalResult<(i32, MonthId)> {
        if cal.is_native_gregorian() {
            let (yy, mm) = kernels::month_from_index(kernels::month_index(y, m.num) + n);
            let yy = i32::try_from(yy).map_err(|_| OutOfRange)?;
            return Ok((yy, MonthId::new(mm)));
        }
        let (mut y, mut n) = (y, n);
        let mut months = self.months(cal, y)?;
        let mut pos = len_i64(months.iter().position(|x| *x == m).unwrap_or(0));
        loop {
            let target = pos + n;
            if let Some(&t) = usize::try_from(target).ok().and_then(|t| months.get(t)) {
                return Ok((y, t));
            }
            if target >= len_i64(months.len()) {
                n -= len_i64(months.len()) - pos;
                y = y.checked_add(1).ok_or(OutOfRange)?;
                months = self.months(cal, y)?;
                pos = 0;
            } else {
                n += pos + 1;
                y = y.checked_sub(1).ok_or(OutOfRange)?;
                months = self.months(cal, y)?;
                pos = len_i64(months.len()) - 1;
            }
        }
    }

    /// Number of months from `(y0, m0)` to `(y, m)`.
    fn between(
        &self,
        cal: &dyn Calendar,
        (y0, m0): (i32, MonthId),
        (y, m): (i32, MonthId),
    ) -> CalResult<i64> {
        if cal.is_native_gregorian() {
            return Ok(kernels::month_index(y, m.num) - kernels::month_index(y0, m0.num));
        }
        let pos = |yy: i32, mm: MonthId| -> CalResult<i64> {
            Ok(len_i64(
                self.months(cal, yy)?
                    .iter()
                    .position(|x| *x == mm)
                    .unwrap_or(0),
            ))
        };
        let mut total = pos(y, m)? - pos(y0, m0)?;
        if y >= y0 {
            for yy in y0..y {
                total += len_i64(self.months(cal, yy)?.len());
            }
        } else {
            for yy in y..y0 {
                total -= len_i64(self.months(cal, yy)?.len());
            }
        }
        Ok(total)
    }
}

/// A candidate day; `adjusted` marks a day produced by an RFC 7529 SKIP
/// adjustment, which BYMONTH / BYMONTHDAY limits must not reject.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cand {
    z: i64,
    adjusted: bool,
}

impl Spec {
    /// Whether day `z` passes the day-level parts as a sub-daily period
    /// sees it (no month list, no skip adjustment).
    pub(crate) fn sub_daily_day_passes(&self, z: i64) -> CalResult<bool> {
        self.day_passes(Cand { z, adjusted: false }, None)
    }

    /// Scope of an ordinal BYDAY for day `z` (ADR-0015, erratum 3779):
    /// within the month for MONTHLY, and for YEARLY when BYMONTH is
    /// present; otherwise within the year.
    fn ordinal_scope(&self, z: i64) -> CalResult<(i64, i64)> {
        let cal = self.cal.as_ref();
        let cd = cal.date_from_days(z)?;
        Ok(if self.freq == Freq::Monthly || !self.by_month.is_empty() {
            month_span(cal, cd.year, cd.month)?
        } else {
            (cal.year_start(cd.year)?, cal.year_len(cd.year)?)
        })
    }

    /// BYxxx day parts as limits (cursor implementation). `months` is the
    /// set of (year, month) the period's BYMONTH expansion produced, when
    /// it expanded.
    fn day_passes(&self, c: Cand, months: Option<&[(i32, MonthId)]>) -> CalResult<bool> {
        let z = c.z;
        let cal = self.cal.as_ref();
        // ADR-0059, ADR-0061 (B2): the weekday test needs no calendar, so it
        // runs first, as in the oracle. A day past the calendar's range that
        // BYDAY rules out is not a candidate and cannot end the sequence.
        if !self.by_day.is_empty() {
            let wd = Weekday::from_index(z + 3);
            if !self.by_day.iter().any(|e| e.weekday == wd) {
                return Ok(false);
            }
        }
        let cd = cal.date_from_days(z)?;
        if !c.adjusted {
            let month_ok = match months {
                Some(ms) => ms.contains(&(cd.year, cd.month)),
                None => self.by_month.is_empty() || self.by_month.contains(&cd.month),
            };
            if !month_ok {
                return Ok(false);
            }
            if !self.by_month_day.is_empty() {
                let dim = month_span(cal, cd.year, cd.month)?.1;
                if !self
                    .by_month_day
                    .iter()
                    .any(|&n| resolve_signed(n as i64, dim) == Some(cd.day as i64))
                {
                    return Ok(false);
                }
            }
            if !self.by_year_day.is_empty() {
                let len = cal.year_len(cd.year)?;
                let ord = z - cal.year_start(cd.year)? + 1;
                if !self
                    .by_year_day
                    .iter()
                    .any(|&n| resolve_signed(n as i64, len) == Some(ord))
                {
                    return Ok(false);
                }
            }
            if !self.by_week_no.is_empty() {
                // ADR-0033: BYWEEKNO is only accepted with the native
                // Gregorian calendar, so `cd.year` is a Gregorian year.
                let (wy, wn) = week_of(z, cd.year, self.wkst);
                let nw = weeks_in(wy, self.wkst);
                if !self
                    .by_week_no
                    .iter()
                    .any(|&n| resolve_signed(n as i64, nw) == Some(wn))
                {
                    return Ok(false);
                }
            }
        }
        if !self.by_day.is_empty() {
            let wd = Weekday::from_index(z + 3);
            // ADR-0004: BYDAY entries are a union: a day passes if ANY entry
            // selects it.
            let mut hit = false;
            for e in &self.by_day {
                if e.weekday != wd {
                    continue;
                }
                hit = match e.ordinal {
                    None => true,
                    Some(n) => {
                        let (first, len) = self.ordinal_scope(z)?;
                        nth_weekday(first, len, e.weekday, n) == Some(z)
                    }
                };
                if hit {
                    break;
                }
            }
            if !hit {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The months BYMONTH produces for calendar year `y`, with the RFC 7529
    /// month skip applied (ADR-0031, ADR-0032).
    fn year_months(&self, y: i32) -> CalResult<Vec<(i32, MonthId)>> {
        let cal = self.cal.as_ref();
        let real = cal.months(y)?;
        if self.by_month.is_empty() {
            return Ok(real.into_iter().map(|m| (y, m)).collect());
        }
        let mut out = Vec::new();
        for &m in &self.by_month {
            if real.contains(&m) {
                out.push((y, m));
                continue;
            }
            if !self.month_skip_applies() {
                continue; // OMIT, or RFC 5545 without RSCALE.
            }
            // Only a leap month can be missing from a year.
            let regular = MonthId::new(m.num);
            let pos = real.iter().position(|x| *x == regular);
            match (self.skip, pos) {
                (Skip::Backward, Some(_)) => out.push((y, regular)),
                (Skip::Forward, Some(p)) if p + 1 < real.len() => out.push((y, real[p + 1])),
                (Skip::Forward, Some(_)) => {
                    let ny = y.checked_add(1).ok_or(OutOfRange)?;
                    let first = *cal.months(ny)?.first().ok_or(OutOfRange)?;
                    out.push((ny, first))
                }
                _ => {}
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// Candidate days for BYMONTHDAY in one month, with the RFC 7529 day
    /// skip when BYMONTHDAY expands (ADR-0031).
    fn month_days(&self, y: i32, m: MonthId, out: &mut Vec<Cand>) -> CalResult<()> {
        let cal = self.cal.as_ref();
        let (first, dim) = month_span(cal, y, m)?;
        let dim = u8::try_from(dim).map_err(|_| OutOfRange)?;
        let skip = if self.monthday_expands() {
            self.skip
        } else {
            Skip::Omit
        };
        for &n in &self.by_month_day {
            match kernels::skip_day(n, dim, skip) {
                DayTarget::InMonth(d) => {
                    let raw = if n > 0 { n } else { dim as i16 + 1 + n };
                    out.push(Cand {
                        z: first + d as i64 - 1,
                        adjusted: raw != d as i16,
                    })
                }
                DayTarget::NextMonthFirst => out.push(Cand {
                    z: first + dim as i64,
                    adjusted: true,
                }),
                DayTarget::PrevMonthLast => out.push(Cand {
                    z: first - 1,
                    adjusted: true,
                }),
                DayTarget::Omit => {}
            }
        }
        Ok(())
    }

    /// Candidate days of calendar year `y` (FREQ=YEARLY).
    fn expand_year(&self, y: i32) -> CalResult<Vec<Cand>> {
        let cal = self.cal.as_ref();
        let first = cal.year_start(y)?;
        let len = cal.year_len(y)?;
        let months = self.year_months(y)?;
        let plain = |z: i64| Cand { z, adjusted: false };
        let mut days: Vec<Cand> = Vec::new();
        if !self.by_year_day.is_empty() {
            for &n in &self.by_year_day {
                if let Some(o) = resolve_signed(n as i64, len) {
                    days.push(plain(first + o - 1));
                }
            }
        } else if !self.by_month_day.is_empty() {
            for &(yy, m) in &months {
                self.month_days(yy, m, &mut days)?;
            }
        } else if !self.by_week_no.is_empty() {
            for wy in [y - 1, y, y + 1] {
                let nw = weeks_in(wy, self.wkst);
                for &n in &self.by_week_no {
                    if let Some(w) = resolve_signed(n as i64, nw) {
                        let s = week1_start(wy, self.wkst) + 7 * (w - 1);
                        days.extend(
                            (s..s + 7)
                                .filter(|z| *z >= first && *z < first + len)
                                .map(plain),
                        );
                    }
                }
            }
        } else if !self.by_day.is_empty() {
            let scopes: Vec<(i64, i64)> = if self.by_month.is_empty() {
                vec![(first, len)]
            } else {
                months
                    .iter()
                    .map(|&(yy, m)| month_span(cal, yy, m))
                    .collect::<CalResult<_>>()?
            };
            let mut zs = Vec::new();
            for (f, l) in scopes {
                for e in &self.by_day {
                    match e.ordinal {
                        Some(n) => zs.extend(nth_weekday(f, l, e.weekday, n)),
                        None => all_weekdays(f, l, e.weekday, &mut zs),
                    }
                }
            }
            days.extend(zs.into_iter().map(plain));
        } else {
            for &(yy, m) in &months {
                let (f, dim) = month_span(cal, yy, m)?;
                days.extend((f..f + dim).map(plain));
            }
        }
        let months_ctx = (!self.by_month.is_empty()).then_some(months);
        self.finish(days, months_ctx.as_deref())
    }

    /// Candidate days of month `(y, m)` (FREQ=MONTHLY). BYMONTH limits.
    fn expand_month(&self, y: i32, m: MonthId) -> CalResult<Vec<Cand>> {
        if !self.by_month.is_empty() && !self.by_month.contains(&m) {
            return Ok(vec![]);
        }
        let cal = self.cal.as_ref();
        let (first, dim) = month_span(cal, y, m)?;
        let mut days: Vec<Cand> = Vec::new();
        if !self.by_month_day.is_empty() {
            self.month_days(y, m, &mut days)?;
        } else if !self.by_day.is_empty() {
            let mut zs = Vec::new();
            for e in &self.by_day {
                match e.ordinal {
                    Some(n) => zs.extend(nth_weekday(first, dim, e.weekday, n)),
                    None => all_weekdays(first, dim, e.weekday, &mut zs),
                }
            }
            days.extend(zs.into_iter().map(|z| Cand { z, adjusted: false }));
        } else {
            days.extend((first..first + dim).map(|z| Cand { z, adjusted: false }));
        }
        self.finish(days, Some(&[(y, m)]))
    }

    fn expand_week(&self, ws: i64) -> CalResult<Vec<Cand>> {
        let days: Vec<Cand> = if self.by_day.is_empty() {
            (ws..ws + 7).map(|z| Cand { z, adjusted: false }).collect()
        } else {
            self.by_day
                .iter()
                .map(|e| Cand {
                    z: ws + (e.weekday.index() - self.wkst.index()).rem_euclid(7),
                    adjusted: false,
                })
                .collect()
        };
        self.finish(days, None)
    }

    fn finish(
        &self,
        mut days: Vec<Cand>,
        months: Option<&[(i32, MonthId)]>,
    ) -> CalResult<Vec<Cand>> {
        days.sort();
        // A day reached both directly and by a SKIP adjustment is one day.
        days.dedup_by(|a, b| {
            if a.z == b.z {
                b.adjusted &= a.adjusted;
                true
            } else {
                false
            }
        });
        let mut out = Vec::with_capacity(days.len());
        for c in days {
            if self.day_passes(c, months)? {
                out.push(c);
            }
        }
        Ok(out)
    }

    fn times_for(&self, days: &[Cand]) -> Vec<DateTime> {
        let mut out = Vec::new();
        for c in days {
            let d = Date::from_days(c.z);
            for &h in &self.hours {
                for &mi in &self.minutes {
                    for &s in &self.seconds {
                        out.push(DateTime {
                            date: d,
                            hour: h,
                            minute: mi,
                            second: s,
                        });
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

/// BYSETPOS over one period's sorted, de-duplicated candidates (ADR-0027).
fn set_pos(c: Vec<DateTime>, pos: &[i16]) -> Vec<DateTime> {
    if pos.is_empty() {
        return c;
    }
    let n = len_i64(c.len());
    let mut out: Vec<DateTime> = pos
        .iter()
        .filter_map(|&p| {
            let i = if p > 0 {
                i64::from(p) - 1
            } else {
                n + i64::from(p)
            };
            usize::try_from(i).ok().and_then(|i| c.get(i)).copied()
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// One period of the rule.
pub(crate) struct Period {
    /// Civil seconds at which this period starts.
    pub start: i64,
    /// Civil seconds at which the next period starts.
    pub next_start: i64,
    pub candidates: Vec<DateTime>,
    /// For sub-daily frequencies: the next period index worth visiting.
    pub skip_to: Option<i64>,
    /// The next period lies past the end of the supported range
    /// (ADR-0052): this is the last period the rule can have.
    pub last: bool,
}

/// Days in one 400-year Gregorian cycle.
const DAYS_PER_CYCLE: i64 = 146_097;

fn unit_secs(freq: Freq) -> i64 {
    match freq {
        Freq::Secondly => 1,
        Freq::Minutely => 60,
        Freq::Hourly => 3600,
        _ => 86_400,
    }
}

/// Out of range unless day `z` is in a Gregorian year Occur produces.
fn produced_day(z: i64) -> CalResult<i64> {
    if Date::from_days(z).year > MAX_YEAR {
        Err(OutOfRange)
    } else {
        Ok(z)
    }
}

/// Random-access period generator shared by the forward and reverse
/// cursors. Every method reports [`OutOfRange`] for a period the calendar
/// or the supported range cannot represent (ADR-0052).
pub(crate) struct Gen {
    pub plan: Plan,
    months: MonthWalk,
    /// Last month period visited: `(k, year, month)`, so consecutive
    /// periods step from their neighbour instead of from DTSTART
    /// (ADR-0055).
    last_month: RefCell<(i64, i32, MonthId)>,
}

impl Gen {
    pub fn new(plan: Plan) -> Gen {
        let s = &plan.spec;
        let last_month = RefCell::new((0, s.start_cal.year, s.start_cal.month));
        Gen {
            plan,
            months: MonthWalk::new(),
            last_month,
        }
    }

    fn month_at(&self, k: i64) -> CalResult<(i32, MonthId)> {
        let s = &self.plan.spec;
        let (k0, y0, m0) = *self.last_month.borrow();
        let n = (k - k0).checked_mul(s.interval).ok_or(OutOfRange)?;
        let (y, m) = self.months.add(s.cal.as_ref(), y0, m0, n)?;
        *self.last_month.borrow_mut() = (k, y, m);
        Ok((y, m))
    }

    fn year_at(&self, k: i64) -> CalResult<i32> {
        let s = &self.plan.spec;
        k.checked_mul(s.interval)
            .and_then(|d| d.checked_add(s.start_cal.year as i64))
            .and_then(|y| i32::try_from(y).ok())
            .ok_or(OutOfRange)
    }

    /// Civil seconds at which period `k` starts.
    pub fn period_start(&self, k: i64) -> CalResult<i64> {
        let s = &self.plan.spec;
        let cal = s.cal.as_ref();
        let i = s.interval;
        let day = match s.freq {
            Freq::Yearly => cal.year_start(self.year_at(k)?)?,
            Freq::Monthly => {
                let (y, m) = self.month_at(k)?;
                month_span(cal, y, m)?.0
            }
            Freq::Weekly => week_start(s.start.date.days(), s.wkst)
                .checked_add(i.checked_mul(7 * k).ok_or(OutOfRange)?)
                .ok_or(OutOfRange)?,
            _ => {
                let unit = unit_secs(s.freq);
                let u = s
                    .start
                    .civil_seconds()
                    .div_euclid(unit)
                    .checked_add(i.checked_mul(k).ok_or(OutOfRange)?)
                    .ok_or(OutOfRange)?;
                let c = u.checked_mul(unit).ok_or(OutOfRange)?;
                produced_day(c.div_euclid(86_400))?;
                return Ok(c);
            }
        };
        Ok(produced_day(day)? * 86_400)
    }

    /// Largest period index whose period starts at or before civil time
    /// `c` (may be negative).
    pub fn index_at(&self, c: i64) -> CalResult<i64> {
        let s = &self.plan.spec;
        let cal = s.cal.as_ref();
        let i = s.interval;
        let day = c.div_euclid(86_400);
        Ok(match s.freq {
            Freq::Yearly => {
                let y = cal.date_from_days(day)?.year as i64;
                (y - s.start_cal.year as i64).div_euclid(i)
            }
            Freq::Monthly => {
                let cd = cal.date_from_days(day)?;
                self.months
                    .between(
                        cal,
                        (s.start_cal.year, s.start_cal.month),
                        (cd.year, cd.month),
                    )?
                    .div_euclid(i)
            }
            Freq::Weekly => (day - week_start(s.start.date.days(), s.wkst)).div_euclid(7 * i),
            _ => {
                let unit = unit_secs(s.freq);
                (c.div_euclid(unit) - s.start.civil_seconds().div_euclid(unit)).div_euclid(i)
            }
        })
    }

    /// Largest period index whose start is representable and at or before
    /// civil time `c`; -1 when there is none. Used by the reverse cursor,
    /// whose upper bound may lie past the supported range.
    pub fn last_index_at_or_before(&self, c: i64) -> i64 {
        if let Ok(k) = self.index_at(c)
            && self.period_start(k).is_ok()
        {
            return k;
        }
        let ok = |k: i64| matches!(self.period_start(k), Ok(st) if st <= c);
        if !ok(0) {
            return -1;
        }
        // Exponential then binary search for the last k with `ok(k)`.
        let (mut lo, mut hi) = (0i64, 1i64);
        while hi < i64::MAX / 4 && ok(hi) {
            lo = hi;
            hi *= 2;
        }
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if ok(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// For a sub-daily period starting at civil second `start` that fails a
    /// day-, hour- or minute-level part, the last civil second before the
    /// run of periods that fail the same way (ADR-0036). `None` when the
    /// period's day, hour and minute pass, or for FREQ of a day or more.
    pub fn rev_jump(&self, start: i64) -> CalResult<Option<i64>> {
        let s = &self.plan.spec;
        if s.freq >= Freq::Daily {
            return Ok(None);
        }
        let t = DateTime::from_civil_seconds(start);
        let z0 = t.date.days();
        let day_start = z0 * 86_400;
        Ok(if !s.sub_daily_day_passes(z0)? {
            let mut z = z0 - 1;
            while z0 - z < DAYS_PER_CYCLE && !s.sub_daily_day_passes(z)? {
                z -= 1;
            }
            Some((z + 1) * 86_400 - 1)
        } else if !s.hours.is_empty() && !s.hours.contains(&t.hour) {
            Some(day_start + t.hour as i64 * 3600 - 1)
        } else if s.freq < Freq::Hourly && !s.minutes.is_empty() && !s.minutes.contains(&t.minute) {
            Some(day_start + t.hour as i64 * 3600 + t.minute as i64 * 60 - 1)
        } else {
            None
        })
    }

    pub fn period(&self, k: i64) -> CalResult<Period> {
        let s = &self.plan.spec;
        let cal = s.cal.as_ref();
        let i = s.interval;
        let days_period = |days: Vec<Cand>, start: i64, next: i64, last: bool| Period {
            start: start * 86_400,
            next_start: next * 86_400,
            candidates: set_pos(s.times_for(&days), &s.by_set_pos),
            skip_to: None,
            last,
        };
        match s.freq {
            Freq::Yearly => {
                let y = self.year_at(k)?;
                let start = produced_day(cal.year_start(y)?)?;
                // The next period's start bounds this one; past the
                // calendar's range, this year is the last one.
                // ADR-0061: an INTERVAL too large to step from this year is
                // the range end after this period, never before it (B1).
                let next = i32::try_from(i)
                    .ok()
                    .and_then(|i| y.checked_add(i))
                    .ok_or(OutOfRange)
                    .and_then(|ny| cal.year_start(ny));
                let (next, last) = match next {
                    Ok(n) => (n, false),
                    Err(OutOfRange) => (start + cal.year_len(y)?, true),
                };
                Ok(days_period(s.expand_year(y)?, start, next, last))
            }
            Freq::Monthly => {
                let (y, m) = self.month_at(k)?;
                let (start, dim) = month_span(cal, y, m)?;
                produced_day(start)?;
                let days = s.expand_month(y, m)?;
                let next = self
                    .months
                    .add(cal, y, m, i)
                    .and_then(|(ny, nm)| month_span(cal, ny, nm));
                let (next, last) = match next {
                    Ok((n, _)) => (n, false),
                    Err(OutOfRange) => (start + dim, true),
                };
                Ok(days_period(days, start, next, last))
            }
            Freq::Weekly => {
                let ws = produced_day(self.period_start(k)? / 86_400)?;
                Ok(days_period(s.expand_week(ws)?, ws, ws + 7 * i, false))
            }
            Freq::Daily => {
                let z = produced_day(self.period_start(k)? / 86_400)?;
                let c = Cand { z, adjusted: false };
                let days = if s.day_passes(c, None)? {
                    vec![c]
                } else {
                    vec![]
                };
                Ok(days_period(days, z, z + i, false))
            }
            Freq::Hourly | Freq::Minutely | Freq::Secondly => {
                // ADR-0007: sub-daily periods step the civil wall clock.
                let unit = unit_secs(s.freq);
                let start = self.period_start(k)?;
                let u = start.div_euclid(unit);
                let t = DateTime::from_civil_seconds(start);
                // Jump target (in civil seconds) when a coarser field fails.
                let day_start = t.date.days() * 86_400;
                let fail_until = if !s.sub_daily_day_passes(t.date.days())? {
                    // ADR-0010: jump straight to the next day that passes the
                    // day-level parts (at most one 400-year cycle ahead).
                    let z0 = t.date.days();
                    let mut z = z0 + 1;
                    while z - z0 < DAYS_PER_CYCLE && !s.sub_daily_day_passes(z)? {
                        z += 1;
                    }
                    Some(z * 86_400)
                } else if !s.hours.is_empty() && !s.hours.contains(&t.hour) {
                    Some(day_start + (t.hour as i64 + 1) * 3600)
                } else if s.freq < Freq::Hourly
                    && !s.minutes.is_empty()
                    && !s.minutes.contains(&t.minute)
                {
                    Some(day_start + t.hour as i64 * 3600 + (t.minute as i64 + 1) * 60)
                } else {
                    None
                };
                let (candidates, skip_to) = match fail_until {
                    Some(target) => {
                        let target_u = target.div_euclid(unit);
                        let steps = ((target_u - u) + i - 1).div_euclid(i).max(1);
                        (vec![], Some(k + steps))
                    }
                    None => {
                        let mins: Vec<u8> = if s.freq == Freq::Hourly {
                            s.minutes.clone()
                        } else {
                            vec![t.minute]
                        };
                        let secs: Vec<u8> = if s.freq == Freq::Secondly {
                            if s.seconds.is_empty() || s.seconds.contains(&t.second) {
                                vec![t.second]
                            } else {
                                vec![]
                            }
                        } else {
                            s.seconds.clone()
                        };
                        let mut c = Vec::new();
                        for &mi in &mins {
                            for &sec in &secs {
                                c.push(DateTime {
                                    date: t.date,
                                    hour: t.hour,
                                    minute: mi,
                                    second: sec,
                                });
                            }
                        }
                        (set_pos(c, &s.by_set_pos), None)
                    }
                };
                Ok(Period {
                    start,
                    next_start: start + i * unit,
                    candidates,
                    skip_to,
                    last: false,
                })
            }
        }
    }
}

/// Lazy iterator over the RRULE part of a recurrence set (DTSTART included,
/// RDATE/EXDATE not applied).
pub(crate) struct Cursor {
    periods: Gen,
    k: i64,
    pending: BTreeMap<i64, Occurrence>,
    /// Instances returned so far. `u64`, so it cannot wrap before the
    /// range ends (2^32 SECONDLY instances is about 136 years; B4).
    emitted: u64,
    floor: i64,
    /// Why no further period will be visited, once that is known.
    finished: Option<EndReason>,
    /// The reason reported after the last value (ADR-0052).
    end: Option<EndReason>,
    /// Consecutive periods without a civil candidate (ADR-0010).
    empty_run: u64,
    apply_count: bool,
}

impl Cursor {
    pub(crate) fn new(plan: Plan) -> Cursor {
        Cursor::starting_at(plan, 0, true)
    }

    /// Start at period `k0` (>= 0). DTSTART is always buffered so that it
    /// is emitted if it falls in the caller's window. COUNT is only applied
    /// when starting from period 0.
    pub(crate) fn starting_at(plan: Plan, k0: i64, apply_count: bool) -> Cursor {
        let mut pending = BTreeMap::new();
        // ADR-0009, §3.8.5.3: "The "DTSTART" property defines the first
        // instance in the recurrence set." It is always emitted and counted.
        pending.insert(plan.dtstart_key, plan.dtstart.clone());
        // ADR-0010: a BYSETPOS no period can satisfy, or a time-of-day
        // filter no reachable period start can pass, ends the rule at once.
        // ADR-0052: a DTSTART outside the rule calendar's years leaves only
        // DTSTART.
        let finished = if plan.start_out_of_range {
            Some(EndReason::RangeEnd)
        } else if plan.set_pos_unreachable() || plan.sub_daily_unreachable() {
            Some(EndReason::EmptySpan)
        } else {
            None
        };
        Cursor {
            periods: Gen::new(plan),
            k: k0.max(0),
            pending,
            emitted: 0,
            floor: i64::MIN,
            finished,
            end: None,
            empty_run: 0,
            apply_count: apply_count && k0 <= 0,
        }
    }

    /// Start at period `k0` (>= 1) of a rule whose periods before `k0` hold
    /// exactly `before` instances (DTSTART among them), applying COUNT from
    /// there (ADR-0063, B6). DTSTART is emitted first and counted as one of
    /// `before`.
    pub(crate) fn starting_counted(plan: Plan, k0: i64, before: u64) -> Cursor {
        let mut c = Cursor::starting_at(plan, k0, false);
        c.apply_count = true;
        c.emitted = before.saturating_sub(1);
        c
    }

    /// Why the cursor ended, once it has returned `None`.
    pub(crate) fn end_reason(&self) -> Option<EndReason> {
        self.end
    }

    fn finish(&mut self, why: EndReason) {
        if self.finished.is_none() {
            self.finished = Some(why);
        }
    }

    /// Visit the next period, adding its occurrences to the buffer.
    /// Returns the key floor below which buffered values are final.
    fn advance(&mut self) -> i64 {
        // ADR-0063: a spent step budget stops the walk; the public call
        // that owns the meter reports it as an error, never as this end.
        if !self.periods.plan.meter.tick() {
            self.finish(EndReason::Exhausted);
            return self.floor;
        }
        let k = self.k;
        let p = match self.periods.period(k) {
            Ok(p) => p,
            Err(OutOfRange) => {
                // ADR-0052: the period cannot be represented, so the rule
                // ends at the supported range.
                self.finish(EndReason::RangeEnd);
                return self.floor;
            }
        };
        self.k = p.skip_to.unwrap_or(k + 1);
        if p.candidates.is_empty() {
            self.empty_run = self
                .empty_run
                .saturating_add(u64::try_from(self.k - k).unwrap_or(u64::MAX));
        } else {
            self.empty_run = 0;
        }
        let mut range_end = p.last;
        {
            let plan = &self.periods.plan;
            for c in p.candidates {
                if c.date.year > MAX_YEAR {
                    range_end = true;
                    break;
                }
                match plan.materialize(c) {
                    Ok(Some(o)) => {
                        let key = o.key();
                        if key >= plan.dtstart_key {
                            self.pending.entry(key).or_insert(o);
                        }
                    }
                    Ok(None) => {}
                    // ADR-0052: materialize fails only past jiff's largest
                    // instant.
                    Err(_) => {
                        range_end = true;
                        break;
                    }
                }
            }
        }
        if range_end {
            self.finish(EndReason::RangeEnd);
        }
        let next = if p.skip_to.is_some() {
            match self.periods.period_start(self.k) {
                Ok(n) => n,
                Err(OutOfRange) => {
                    self.finish(EndReason::RangeEnd);
                    return self.floor;
                }
            }
        } else {
            p.next_start
        };
        let plan = &self.periods.plan;
        let spec = &plan.spec;
        // ADR-0010: a sub-daily rule with no day-level part sees the same
        // candidates once its period start returns to the same time of day.
        let time_of_day_only = spec.freq < Freq::Daily
            && spec.by_month.is_empty()
            && spec.by_week_no.is_empty()
            && spec.by_year_day.is_empty()
            && spec.by_month_day.is_empty()
            && spec.by_day.is_empty();
        let cycle_exhausted = time_of_day_only
            && self.empty_run
                > kernels::time_of_day_cycle(
                    u64::try_from(spec.interval * unit_secs(spec.freq)).unwrap_or(u64::MAX),
                );
        // ADR-0010, ADR-0054: one empty Gregorian cycle proves exhaustion;
        // RSCALE calendars have no such proof and run to the range end.
        let span_exhausted =
            spec.cal.is_native_gregorian() && kernels::exhausted(self.empty_run, spec.freq);
        let past_range = DateTime::from_civil_seconds(p.start).date.year > MAX_YEAR
            || DateTime::from_civil_seconds(next).date.year > MAX_YEAR;
        let floor = plan.key_floor(next);
        if past_range {
            self.finish(EndReason::RangeEnd);
        } else if span_exhausted || cycle_exhausted {
            self.finish(EndReason::EmptySpan);
        }
        floor
    }

    /// The end reason once every buffered value is out: a COUNT or UNTIL
    /// that was met inside the range is reported as such even when the
    /// next period was also past the range (ADR-0052).
    fn final_reason(&self) -> EndReason {
        let plan = &self.periods.plan;
        let why = self.finished.unwrap_or(EndReason::Exhausted);
        if why == EndReason::RangeEnd {
            if self.apply_count && plan.count.is_some_and(|c| self.emitted >= u64::from(c)) {
                return EndReason::Count;
            }
            if plan.until_key.is_some_and(|u| u <= plan.range_end_key()) {
                return EndReason::Until;
            }
        }
        why
    }
}

impl Iterator for Cursor {
    type Item = Occurrence;

    fn next(&mut self) -> Option<Occurrence> {
        if self.end.is_some() {
            return None;
        }
        loop {
            // Emit the smallest buffered value once no later period can
            // produce anything earlier.
            let ready = match self.pending.keys().next() {
                Some(&key) => key < self.floor || self.finished.is_some(),
                None => false,
            };
            if ready {
                let plan = &self.periods.plan;
                if self.apply_count && plan.count.is_some_and(|c| self.emitted >= u64::from(c)) {
                    self.end = Some(EndReason::Count);
                    return None;
                }
                // INVARIANT: `ready` is only true when `pending` has a key.
                let (key, occ) = self.pending.pop_first().expect("non-empty");
                if key != plan.dtstart_key && plan.until_key.is_some_and(|u| key > u) {
                    self.end = Some(EndReason::Until);
                    return None;
                }
                self.emitted += 1;
                return Some(occ);
            }
            if self.finished.is_some() {
                self.end = Some(self.final_reason());
                return None;
            }
            self.floor = self.advance();
        }
    }
}

/// Reverse iterator over the RRULE part, from period `k_hi` down to period
/// 0, yielding keys `<= hi` in descending order (ADR-0036). COUNT is not
/// applied here; the set layer handles COUNT by forward iteration.
pub(crate) struct RevCursor {
    periods: Gen,
    k: i64,
    hi: i64,
    pending: BTreeMap<i64, Occurrence>,
    ceiling: i64,
    finished: bool,
}

impl RevCursor {
    pub(crate) fn new(plan: Plan, hi_key: i64) -> RevCursor {
        let hi = match plan.until_key {
            Some(u) => hi_key.min(u.max(plan.dtstart_key)),
            None => hi_key,
        };
        let (_, civil_hi) = plan.civil_window(hi, hi);
        let periods = Gen::new(plan);
        // ADR-0052: `hi` may lie past the supported range; start from the
        // last period that can be represented.
        let k = if periods.plan.start_out_of_range {
            -1
        } else {
            periods.last_index_at_or_before(civil_hi).max(-1)
        };
        let mut pending = BTreeMap::new();
        if periods.plan.dtstart_key <= hi {
            pending.insert(periods.plan.dtstart_key, periods.plan.dtstart.clone());
        }
        let finished =
            k < 0 || periods.plan.set_pos_unreachable() || periods.plan.sub_daily_unreachable();
        RevCursor {
            periods,
            k,
            hi,
            pending,
            ceiling: i64::MAX,
            finished,
        }
    }

    fn retreat(&mut self) {
        // ADR-0063: see Cursor::advance.
        if !self.periods.plan.meter.tick() {
            self.finished = true;
            return;
        }
        let old_k = self.k;
        let p = self.periods.period(old_k);
        let plan = &self.periods.plan;
        let mut start = None;
        if let Ok(p) = p {
            start = Some(p.start);
            for c in p.candidates {
                if c.date.year > MAX_YEAR {
                    continue;
                }
                if let Ok(Some(o)) = plan.materialize(c) {
                    let key = o.key();
                    if key >= plan.dtstart_key && key <= self.hi {
                        if let Some(u) = plan.until_key
                            && key > u
                            && key != plan.dtstart_key
                        {
                            continue;
                        }
                        self.pending.entry(key).or_insert(o);
                    }
                }
            }
        }
        // ADR-0036: sub-daily periods whose day, hour or minute fails a
        // BY* part have no candidates; jump over the whole failing run as
        // the forward cursor does, instead of stepping one period at a time.
        let jump = start.and_then(|st| self.periods.rev_jump(st).ok().flatten());
        let k = match jump.map(|c| self.periods.index_at(c)) {
            Some(Ok(j)) => j.min(old_k - 1),
            _ => old_k - 1,
        };
        self.k = k;
        let next_start = if k + 1 == old_k {
            start.ok_or(OutOfRange)
        } else {
            self.periods.period_start(k + 1)
        };
        self.ceiling = match next_start {
            Ok(ns) => plan.key_ceiling(ns - 1),
            Err(OutOfRange) => i64::MAX,
        };
        if self.k < 0 {
            self.finished = true;
        }
    }
}

impl Iterator for RevCursor {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        loop {
            if let Some((&key, _)) = self.pending.last_key_value() {
                if key > self.ceiling || self.finished {
                    return self.pending.pop_last().map(|(_, o)| o);
                }
            } else if self.finished {
                return None;
            }
            self.retreat();
        }
    }
}
