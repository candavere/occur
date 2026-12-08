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
use crate::error::Error;
use crate::kernels::{self, DayTarget, Skip};
use crate::plan::{Plan, Spec};
use crate::range::{EndReason, MAX_YEAR};
use crate::raw::RawOccurrence;
use crate::rule::Freq;
use crate::tz::TzCache;
use crate::value::{Kind, Occurrence};
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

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
#[derive(Debug)]
struct MonthWalk {
    cache: Vec<(i32, Vec<MonthId>)>,
}

/// Years of month lists kept by [`MonthWalk`]; enough for a forward and a
/// reverse cursor moving one period at a time.
const MONTH_CACHE_YEARS: usize = 8;

impl MonthWalk {
    fn new() -> MonthWalk {
        MonthWalk { cache: Vec::new() }
    }

    fn months(&mut self, cal: &dyn Calendar, y: i32) -> CalResult<Vec<MonthId>> {
        let cache = &mut self.cache;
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
    fn add(&mut self, cal: &dyn Calendar, y: i32, m: MonthId, n: i64) -> CalResult<(i32, MonthId)> {
        if cal.is_native_gregorian() {
            // End state, build step 3c: checked, since the Tier 1 period
            // forms ask for a period `k` as large as `n` allows (`nth` near
            // u64::MAX on a rule with UNTIL), and the unchecked sum
            // overflowed (a panic in debug builds; it wraps in release;
            // found by `closed_forms_corpus_long`).
            let idx = kernels::month_index(y, m.num)
                .checked_add(n)
                .ok_or(OutOfRange)?;
            let (yy, mm) = kernels::month_from_index(idx);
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
        &mut self,
        cal: &dyn Calendar,
        (y0, m0): (i32, MonthId),
        (y, m): (i32, MonthId),
    ) -> CalResult<i64> {
        if cal.is_native_gregorian() {
            return Ok(kernels::month_index(y, m.num) - kernels::month_index(y0, m0.num));
        }
        let mut pos = |yy: i32, mm: MonthId| -> CalResult<i64> {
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

    /// Candidate days of week-numbering year `y` (FREQ=YEARLY with
    /// BYWEEKNO under `WeekPolicy::WeekNumberingYear`): the listed weeks of
    /// that week-year, then the other parts as limits, each day by its own
    /// calendar date.
    fn expand_week_year(&self, y: i32) -> CalResult<Vec<Cand>> {
        let nw = weeks_in(y, self.wkst);
        let mut days = Vec::new();
        for &n in &self.by_week_no {
            if let Some(w) = resolve_signed(i64::from(n), nw) {
                let s = week1_start(y, self.wkst) + 7 * (w - 1);
                days.extend((s..s + 7).map(|z| Cand { z, adjusted: false }));
            }
        }
        self.finish(days, None)
    }

    /// First day of the YEARLY period of year `y`: the calendar year, or
    /// the week-numbering year under `WeekPolicy::WeekNumberingYear`.
    fn year_period_start(&self, y: i32) -> CalResult<i64> {
        if self.week_years {
            Ok(week1_start(y, self.wkst))
        } else {
            self.cal.year_start(y)
        }
    }

    /// The YEARLY period index base: DTSTART's calendar year, or its
    /// week-numbering year under `WeekPolicy::WeekNumberingYear`.
    fn year_of(&self, z: i64) -> CalResult<i32> {
        let y = self.cal.date_from_days(z)?.year;
        Ok(if self.week_years {
            week_of(z, y, self.wkst).0
        } else {
            y
        })
    }

    /// Candidate days of calendar year `y` (FREQ=YEARLY).
    fn expand_year(&self, y: i32) -> CalResult<Vec<Cand>> {
        if self.week_years {
            return self.expand_week_year(y);
        }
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

    /// Whether day-based periods are built as a [`DayMask`] (end state,
    /// build step 3c): the native Gregorian calendar without an RFC 7529
    /// SKIP, where every candidate day lies inside its own period and no
    /// day is produced by a skip adjustment.
    fn mask_days(&self) -> bool {
        self.cal.is_native_gregorian() && self.skip == Skip::Omit
    }

    /// Clear the days of `m` that fail the day-level limits, in ascending
    /// order, as [`finish`](Self::finish) does for a list. Without SKIP and
    /// with every day inside the period, the month context `finish` passes
    /// is the same test as BYMONTH itself.
    fn mask_filter(&self, mut m: DayMask) -> CalResult<DayMask> {
        let all = m;
        let mut i = 0;
        while let Some(z) = all.nth(i) {
            if !self.day_passes(Cand { z, adjusted: false }, None)? {
                m.remove(z);
            }
            i += 1;
        }
        Ok(m)
    }

    /// The days of one week as a bitmask (`expand_week` without a Vec).
    fn mask_week(&self, ws: i64) -> CalResult<Option<DayMask>> {
        let Some(mut m) = DayMask::new(ws, 7) else {
            return Ok(None);
        };
        let mut ok = true;
        if self.by_day.is_empty() {
            for z in ws..ws + 7 {
                ok &= m.insert(z);
            }
        } else {
            for e in &self.by_day {
                ok &= m.insert(ws + (e.weekday.index() - self.wkst.index()).rem_euclid(7));
            }
        }
        if !ok {
            return Ok(None);
        }
        self.mask_filter(m).map(Some)
    }

    /// The candidate days of month `(y, m)` as a bitmask (`expand_month`
    /// without a Vec).
    fn mask_month(&self, y: i32, mo: MonthId) -> CalResult<Option<DayMask>> {
        let cal = self.cal.as_ref();
        let (first, dim) = month_span(cal, y, mo)?;
        let Some(mut m) = DayMask::new(first, dim) else {
            return Ok(None);
        };
        if !self.by_month.is_empty() && !self.by_month.contains(&mo) {
            return Ok(Some(m));
        }
        let mut ok = true;
        if !self.by_month_day.is_empty() {
            ok &= self.mask_month_days(first, dim, &mut m);
        } else if !self.by_day.is_empty() {
            for e in &self.by_day {
                match e.ordinal {
                    Some(n) => {
                        if let Some(z) = nth_weekday(first, dim, e.weekday, n) {
                            ok &= m.insert(z);
                        }
                    }
                    None => each_weekday(first, dim, e.weekday, |z| ok &= m.insert(z)),
                }
            }
        } else {
            for z in first..first + dim {
                ok &= m.insert(z);
            }
        }
        if !ok {
            return Ok(None);
        }
        self.mask_filter(m).map(Some)
    }

    /// BYMONTHDAY in one month (`month_days` without SKIP). `false` when a
    /// day cannot be held (never, without SKIP).
    fn mask_month_days(&self, first: i64, dim: i64, m: &mut DayMask) -> bool {
        let Ok(dim8) = u8::try_from(dim) else {
            return false;
        };
        let mut ok = true;
        for &n in &self.by_month_day {
            match kernels::skip_day(n, dim8, Skip::Omit) {
                DayTarget::InMonth(d) => ok &= m.insert(first + i64::from(d) - 1),
                DayTarget::Omit => {}
                DayTarget::NextMonthFirst | DayTarget::PrevMonthLast => ok = false,
            }
        }
        ok
    }

    /// The candidate days of Gregorian year `y` as a bitmask (`expand_year`
    /// without a Vec): BYMONTH gives the months with no SKIP to apply.
    fn mask_year(&self, y: i32) -> CalResult<Option<DayMask>> {
        if self.week_years {
            // Week-numbering-year periods are built as lists.
            return Ok(None);
        }
        let cal = self.cal.as_ref();
        let first = cal.year_start(y)?;
        let len = cal.year_len(y)?;
        let Some(mut m) = DayMask::new(first, len) else {
            return Ok(None);
        };
        let month_in = |n: u8| self.by_month.is_empty() || self.by_month.contains(&MonthId::new(n));
        let mut ok = true;
        if !self.by_year_day.is_empty() {
            for &n in &self.by_year_day {
                if let Some(o) = resolve_signed(i64::from(n), len) {
                    ok &= m.insert(first + o - 1);
                }
            }
        } else if !self.by_month_day.is_empty() {
            for n in (1..=12).filter(|&n| month_in(n)) {
                let (f, dim) = month_span(cal, y, MonthId::new(n))?;
                ok &= self.mask_month_days(f, dim, &mut m);
            }
        } else if !self.by_week_no.is_empty() {
            for wy in [y - 1, y, y + 1] {
                let nw = weeks_in(wy, self.wkst);
                for &n in &self.by_week_no {
                    if let Some(w) = resolve_signed(i64::from(n), nw) {
                        let s = week1_start(wy, self.wkst) + 7 * (w - 1);
                        for z in (s..s + 7).filter(|z| *z >= first && *z < first + len) {
                            ok &= m.insert(z);
                        }
                    }
                }
            }
        } else if !self.by_day.is_empty() {
            let mut scope = |f: i64, l: i64, ok: &mut bool| {
                for e in &self.by_day {
                    match e.ordinal {
                        Some(n) => {
                            if let Some(z) = nth_weekday(f, l, e.weekday, n) {
                                *ok &= m.insert(z);
                            }
                        }
                        None => each_weekday(f, l, e.weekday, |z| *ok &= m.insert(z)),
                    }
                }
            };
            if self.by_month.is_empty() {
                scope(first, len, &mut ok);
            } else {
                for n in (1..=12).filter(|&n| month_in(n)) {
                    let (f, l) = month_span(cal, y, MonthId::new(n))?;
                    scope(f, l, &mut ok);
                }
            }
        } else {
            for n in (1..=12).filter(|&n| month_in(n)) {
                let (f, dim) = month_span(cal, y, MonthId::new(n))?;
                for z in f..f + dim {
                    ok &= m.insert(z);
                }
            }
        }
        if !ok {
            return Ok(None);
        }
        self.mask_filter(m).map(Some)
    }

    /// The number of values a time selector stands for (an empty list
    /// stands for one value, 0, as before build step 3c).
    fn sel_len(&self, sel: Sel) -> u64 {
        match sel {
            Sel::One(_) => 1,
            Sel::Hours => (self.hours.len() as u64).max(1),
            Sel::Minutes => (self.minutes.len() as u64).max(1),
            Sel::Seconds => (self.seconds.len() as u64).max(1),
        }
    }

    /// Value `j` of a time selector.
    fn sel_at(&self, sel: Sel, j: u64) -> u8 {
        let list: &[u8] = match sel {
            Sel::One(v) => return v,
            Sel::Hours => &self.hours,
            Sel::Minutes => &self.minutes,
            Sel::Seconds => &self.seconds,
        };
        usize::try_from(j)
            .ok()
            .and_then(|j| list.get(j))
            .copied()
            .unwrap_or(0)
    }

    /// Times per day of a day-based period: |BYHOUR| x |BYMINUTE| x
    /// |BYSECOND|. Each list is non-empty for FREQ=DAILY and coarser (the
    /// DTSTART defaults fill it, ADR-0024), sorted and de-duplicated
    /// (`Rule::check`).
    #[cfg(test)]
    fn times_per_day(&self) -> u64 {
        self.sel_len(Sel::Hours) * self.sel_len(Sel::Minutes) * self.sel_len(Sel::Seconds)
    }

    /// One period's candidates (end state, build steps 3 and 3c). The days
    /// are sorted and unique, and so are the time lists, so the day x time
    /// product is already in ascending civil order with no duplicates, and
    /// BYSETPOS picks ranks arithmetically (`kernels::set_pos_index`)
    /// instead of materializing, sorting and indexing up to
    /// 390 x 24 x 60 x 61 candidates (ADR-0027 amended). `picks` is a
    /// recycled buffer for those ranks (no allocation once it has the
    /// capacity of the BYSETPOS list, which `Gen::new` reserves).
    fn candidates(&self, days: Days, times: [Sel; 3], mut picks: Vec<u64>) -> Cands {
        let mut c = Cands {
            days,
            times,
            picks: None,
        };
        if self.by_set_pos.is_empty() {
            return c;
        }
        let n = c.product_len(self);
        picks.clear();
        picks.extend(
            self.by_set_pos
                .iter()
                .filter_map(|&p| kernels::set_pos_index(p, n)),
        );
        picks.sort_unstable();
        picks.dedup();
        c.picks = Some(picks);
        c
    }

    /// Reference implementation of a day-based period's candidates before
    /// build step 3: build the whole product, sort it, then apply BYSETPOS
    /// by index. Kept for the equality tests only.
    #[cfg(test)]
    fn day_candidates_reference(&self, days: &[i64]) -> Vec<DateTime> {
        let mut out = Vec::new();
        for &z in days {
            let d = Date::from_days(z);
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
        set_pos(out, &self.by_set_pos)
    }
}

/// Every `wd` in `[first, first + len)`, in order, without a Vec.
fn each_weekday(first: i64, len: i64, wd: Weekday, mut f: impl FnMut(i64)) {
    let mut z = nth_weekday(first, len, wd, 1);
    while let Some(d) = z {
        f(d);
        z = (d + 7 < first + len).then_some(d + 7);
    }
}

/// Up to 384 consecutive days as a bitmask (end state, build step 3c): bit
/// `i` is day `base + i`. Any Gregorian period (a day, a week, a month, a
/// year) fits, so a Gregorian period's days need no heap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DayMask {
    base: i64,
    len: i64,
    bits: [u64; 6],
}

impl DayMask {
    /// An empty mask for the days `[base, base + len)`; `None` past 384.
    fn new(base: i64, len: i64) -> Option<DayMask> {
        (0..=384).contains(&len).then_some(DayMask {
            base,
            len,
            bits: [0; 6],
        })
    }

    /// One day, if it passes; an empty mask otherwise.
    fn single(z: i64, passes: bool) -> DayMask {
        let mut m = DayMask {
            base: z,
            len: 1,
            bits: [0; 6],
        };
        if passes {
            m.bits[0] = 1;
        }
        m
    }

    fn slot(&self, z: i64) -> Option<(usize, u32)> {
        let i = z.checked_sub(self.base)?;
        if !(0..self.len).contains(&i) {
            return None;
        }
        let i = usize::try_from(i).ok()?;
        Some((i / 64, u32::try_from(i % 64).ok()?))
    }

    /// Add day `z`; `false` when it lies outside the mask.
    fn insert(&mut self, z: i64) -> bool {
        match self.slot(z) {
            Some((w, b)) => {
                self.bits[w] |= 1 << b;
                true
            }
            None => false,
        }
    }

    fn remove(&mut self, z: i64) {
        if let Some((w, b)) = self.slot(z) {
            self.bits[w] &= !(1 << b);
        }
    }

    fn count(&self) -> u64 {
        self.bits.iter().map(|w| u64::from(w.count_ones())).sum()
    }

    /// The `i`-th day (0-based, ascending).
    fn nth(&self, mut i: u64) -> Option<i64> {
        for (w, &word) in self.bits.iter().enumerate() {
            let c = u64::from(word.count_ones());
            if i < c {
                let mut x = word;
                for _ in 0..i {
                    x &= x - 1;
                }
                return Some(self.base + len_i64(w * 64) + i64::from(x.trailing_zeros()));
            }
            i -= c;
        }
        None
    }

    /// The first day after `z` (incremental stepping).
    fn next_after(&self, z: i64) -> Option<i64> {
        let mut i = usize::try_from(z.checked_sub(self.base)?.checked_add(1)?).ok()?;
        while i < 384 {
            let (w, b) = (i / 64, i % 64);
            let rest = self.bits[w] >> b;
            if rest != 0 {
                return Some(self.base + len_i64(i) + i64::from(rest.trailing_zeros()));
            }
            i = (w + 1) * 64;
        }
        None
    }
}

/// One period's candidate days, sorted and unique.
#[derive(Debug)]
pub(crate) enum Days {
    /// Native Gregorian without SKIP (end state, build step 3c).
    Mask(DayMask),
    /// Other calendars, and RFC 7529 SKIP.
    List(Vec<i64>),
}

impl Days {
    fn len(&self) -> u64 {
        match self {
            Days::Mask(m) => m.count(),
            Days::List(v) => v.len() as u64,
        }
    }

    fn nth(&self, i: u64) -> Option<i64> {
        match self {
            Days::Mask(m) => m.nth(i),
            Days::List(v) => usize::try_from(i).ok().and_then(|i| v.get(i)).copied(),
        }
    }

    /// Day `i + 1`, given that day `i` is `z`.
    fn step(&self, i: u64, z: i64) -> Option<i64> {
        match self {
            Days::Mask(m) => m.next_after(z),
            Days::List(_) => self.nth(i.checked_add(1)?),
        }
    }
}

/// Where a candidate's hour, minute or second comes from: the rule's list
/// (day-based periods; the finer fields of sub-daily ones) or one value
/// (the period's own field, sub-daily).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Sel {
    Hours,
    Minutes,
    Seconds,
    One(u8),
}

/// The times of a day-based period.
const DAY_TIMES: [Sel; 3] = [Sel::Hours, Sel::Minutes, Sel::Seconds];

/// One period's candidates in ascending civil order, without duplicates
/// (end state, build steps 3 and 3c): every pair of a day and a time, the
/// time split as hour x minute x second, or the BYSETPOS ranks of that
/// product. Candidate `i` is computed from its rank, so a period of 32
/// million candidates (a YEARLY rule with every BYMONTH, BYMONTHDAY,
/// BYHOUR, BYMINUTE and BYSECOND value) is visited lazily and each
/// candidate is metered (SECURITY.md).
#[derive(Debug)]
pub(crate) struct Cands {
    days: Days,
    times: [Sel; 3],
    /// BYSETPOS: the selected ranks of the product, ascending.
    picks: Option<Vec<u64>>,
}

impl Cands {
    /// A period with no candidates.
    fn none() -> Cands {
        Cands {
            days: Days::Mask(DayMask::single(0, false)),
            times: DAY_TIMES,
            picks: None,
        }
    }

    fn product_len(&self, s: &Spec) -> u64 {
        let [h, m, sec] = self.times;
        self.days
            .len()
            .saturating_mul(s.sel_len(h))
            .saturating_mul(s.sel_len(m))
            .saturating_mul(s.sel_len(sec))
    }

    /// Number of candidates.
    pub(crate) fn len(&self, s: &Spec) -> u64 {
        match &self.picks {
            Some(p) => p.len() as u64,
            None => self.product_len(s),
        }
    }

    pub(crate) fn is_empty(&self, s: &Spec) -> bool {
        self.len(s) == 0
    }

    /// Product candidate of rank `r`.
    fn product_at(&self, s: &Spec, r: u64) -> DateTime {
        let [h, m, sec] = self.times;
        let (d, hi, mi, si) = kernels::product_split(r, s.sel_len(h), s.sel_len(m), s.sel_len(sec));
        DateTime {
            date: Date::from_days(self.days.nth(d).unwrap_or(0)),
            hour: s.sel_at(h, hi),
            minute: s.sel_at(m, mi),
            second: s.sel_at(sec, si),
        }
    }

    /// Candidate `i` (`i < len`).
    pub(crate) fn get(&self, s: &Spec, i: u64) -> DateTime {
        match &self.picks {
            Some(p) => {
                let r = usize::try_from(i).ok().and_then(|i| p.get(i)).copied();
                r.map_or(s.start, |r| self.product_at(s, r))
            }
            None => self.product_at(s, i),
        }
    }

    /// Candidates `from..to` in order, stopping when `f` returns `false`.
    /// Without BYSETPOS the walk steps the day, hour, minute and second
    /// indexes like an odometer and computes a date only when the day
    /// changes (incremental civil stepping, end state, build step 3c).
    pub(crate) fn walk(&self, s: &Spec, from: u64, to: u64, mut f: impl FnMut(DateTime) -> bool) {
        if from >= to {
            return;
        }
        if self.picks.is_some() {
            for i in from..to {
                if !f(self.get(s, i)) {
                    return;
                }
            }
            return;
        }
        let [hs, ms, ss] = self.times;
        let (nh, nm, ns) = (s.sel_len(hs), s.sel_len(ms), s.sel_len(ss));
        let (mut d, mut h, mut m, mut sec) = kernels::product_split(from, nh, nm, ns);
        let Some(mut z) = self.days.nth(d) else {
            return;
        };
        let mut date = Date::from_days(z);
        for _ in from..to {
            let c = DateTime {
                date,
                hour: s.sel_at(hs, h),
                minute: s.sel_at(ms, m),
                second: s.sel_at(ss, sec),
            };
            if !f(c) {
                return;
            }
            sec += 1;
            if sec < ns {
                continue;
            }
            sec = 0;
            m += 1;
            if m < nm {
                continue;
            }
            m = 0;
            h += 1;
            if h < nh {
                continue;
            }
            h = 0;
            match self.days.step(d, z) {
                Some(next) => {
                    d += 1;
                    z = next;
                    date = Date::from_days(z);
                }
                None => return,
            }
        }
    }

    /// The first index whose candidate is at or after civil second `c`
    /// (binary search; candidates ascend).
    pub(crate) fn first_at_or_after(&self, s: &Spec, c: i64) -> u64 {
        let (mut lo, mut hi) = (0u64, self.len(s));
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.get(s, mid).civil_seconds() < c {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// The days, as a list (tests).
    #[cfg(test)]
    pub(crate) fn day_list(&self) -> Vec<i64> {
        (0..self.days.len())
            .filter_map(|i| self.days.nth(i))
            .collect()
    }

    /// The BYSETPOS buffer, for reuse by the next period.
    fn into_picks(self) -> Option<Vec<u64>> {
        self.picks
    }
}

/// BYSETPOS over one period's sorted, de-duplicated candidates (ADR-0027):
/// the construction before build step 3, kept for the equality tests.
#[cfg(test)]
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
    pub candidates: Cands,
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
#[derive(Debug)]
pub(crate) struct Gen {
    pub plan: Plan,
    months: MonthWalk,
    /// Year of YEARLY period 0: DTSTART's year in the rule's calendar, or
    /// its week-numbering year under `WeekPolicy::WeekNumberingYear`.
    year0: i32,
    /// Last month period visited: `(k, year, month)`, so consecutive
    /// periods step from their neighbour instead of from DTSTART
    /// (ADR-0055).
    last_month: (i64, i32, MonthId),
    /// The BYSETPOS rank buffer, recycled from period to period (end
    /// state, build step 3c); the cursors reserve its capacity when they
    /// are built ([`Gen::reserve_picks`]).
    spare: Vec<u64>,
    /// Build day-based periods as lists even where a bitmask applies (the
    /// equality tests compare the two).
    #[cfg(test)]
    pub no_mask: bool,
}

impl Gen {
    pub fn new(plan: Plan) -> Gen {
        let s = &plan.spec;
        let last_month = (0, s.start_cal.year, s.start_cal.month);
        let year0 = if s.week_years {
            week_of(s.start.date.days(), s.start.date.year, s.wkst).0
        } else {
            s.start_cal.year
        };
        Gen {
            year0,
            plan,
            months: MonthWalk::new(),
            last_month,
            spare: Vec::new(),
            #[cfg(test)]
            no_mask: false,
        }
    }

    /// Reserve the BYSETPOS buffer's capacity (one allocation, for a rule
    /// with BYSETPOS), so that no later period allocates it.
    pub(crate) fn reserve_picks(mut self) -> Gen {
        self.spare = Vec::with_capacity(self.plan.spec.by_set_pos.len());
        self
    }

    /// The number of candidates a period of this rule holds in month `m`
    /// of year `y` (FREQ=MONTHLY, `m` given) or in year `y` (FREQ=YEARLY,
    /// `m` = `None`), built by the same code as [`period`](Self::period)
    /// (days, then the time product, then BYSETPOS) for any month or year,
    /// not only the rule's own periods. The Tier 1 period forms (end
    /// state, build step 3c, `access.rs`) probe one month or year of every
    /// shape with it.
    pub(crate) fn probe_len(&mut self, y: i32, m: Option<MonthId>) -> CalResult<u64> {
        let mask = self.use_mask();
        let picks = core::mem::take(&mut self.spare);
        let s = &self.plan.spec;
        let list = |v: Vec<Cand>| Days::List(v.into_iter().map(|c| c.z).collect());
        let days = match m {
            Some(m) => match mask.then(|| s.mask_month(y, m)).transpose()?.flatten() {
                Some(md) => Days::Mask(md),
                None => list(s.expand_month(y, m)?),
            },
            None => match mask.then(|| s.mask_year(y)).transpose()?.flatten() {
                Some(md) => Days::Mask(md),
                None => list(s.expand_year(y)?),
            },
        };
        let c = s.candidates(days, DAY_TIMES, picks);
        let n = c.len(s);
        self.recycle(c);
        Ok(n)
    }

    /// Give a finished period's BYSETPOS buffer back for the next one.
    pub(crate) fn recycle(&mut self, c: Cands) {
        if let Some(v) = c.into_picks() {
            self.spare = v;
        }
    }

    fn use_mask(&self) -> bool {
        #[cfg(test)]
        if self.no_mask {
            return false;
        }
        self.plan.spec.mask_days()
    }

    fn month_at(&mut self, k: i64) -> CalResult<(i32, MonthId)> {
        let s = &self.plan.spec;
        let (k0, y0, m0) = self.last_month;
        let n = (k - k0).checked_mul(s.interval).ok_or(OutOfRange)?;
        let (y, m) = self.months.add(s.cal.as_ref(), y0, m0, n)?;
        self.last_month = (k, y, m);
        Ok((y, m))
    }

    fn year_at(&self, k: i64) -> CalResult<i32> {
        let s = &self.plan.spec;
        k.checked_mul(s.interval)
            .and_then(|d| d.checked_add(self.year0 as i64))
            .and_then(|y| i32::try_from(y).ok())
            .ok_or(OutOfRange)
    }

    /// Civil seconds at which period `k` starts.
    pub fn period_start(&mut self, k: i64) -> CalResult<i64> {
        let s = &self.plan.spec;
        let i = s.interval;
        let day = match s.freq {
            Freq::Yearly => s.year_period_start(self.year_at(k)?)?,
            Freq::Monthly => {
                let (y, m) = self.month_at(k)?;
                month_span(self.plan.spec.cal.as_ref(), y, m)?.0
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
    pub fn index_at(&mut self, c: i64) -> CalResult<i64> {
        let s = &self.plan.spec;
        let cal = s.cal.as_ref();
        let i = s.interval;
        let day = c.div_euclid(86_400);
        Ok(match s.freq {
            Freq::Yearly => {
                let y = s.year_of(day)? as i64;
                (y - self.year0 as i64).div_euclid(i)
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
    pub fn last_index_at_or_before(&mut self, c: i64) -> i64 {
        if let Ok(k) = self.index_at(c)
            && self.period_start(k).is_ok()
        {
            return k;
        }
        let mut ok = |k: i64| matches!(self.period_start(k), Ok(st) if st <= c);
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

    pub fn period(&mut self, k: i64) -> CalResult<Period> {
        // The month walk and the period start mutate the month cache, so
        // they are computed before the spec is borrowed for the rest.
        let i = self.plan.spec.interval;
        let (month, start_k) = match self.plan.spec.freq {
            Freq::Yearly => (None, None),
            Freq::Monthly => {
                let (y, m) = self.month_at(k)?;
                let next = self.months.add(self.plan.spec.cal.as_ref(), y, m, i);
                (Some((y, m, next)), None)
            }
            _ => (None, Some(self.period_start(k)?)),
        };
        let mask = self.use_mask();
        let picks = core::mem::take(&mut self.spare);
        let s = &self.plan.spec;
        let cal = s.cal.as_ref();
        let i = s.interval;
        let list = |v: Vec<Cand>| Days::List(v.into_iter().map(|c| c.z).collect());
        let days_period = |days: Days, picks: Vec<u64>, start: i64, next: i64, last: bool| Period {
            start: start * 86_400,
            next_start: next * 86_400,
            candidates: s.candidates(days, DAY_TIMES, picks),
            skip_to: None,
            last,
        };
        match s.freq {
            Freq::Yearly => {
                let y = self.year_at(k)?;
                let start = produced_day(s.year_period_start(y)?)?;
                // The next period's start bounds this one; past the
                // calendar's range, this year is the last one.
                // ADR-0061: an INTERVAL too large to step from this year is
                // the range end after this period, never before it (B1).
                let next = i32::try_from(i)
                    .ok()
                    .and_then(|i| y.checked_add(i))
                    .ok_or(OutOfRange)
                    .and_then(|ny| s.year_period_start(ny));
                let (next, last) = match next {
                    Ok(n) => (n, false),
                    Err(OutOfRange) if s.week_years => (week1_start(y + 1, s.wkst), true),
                    Err(OutOfRange) => (start + cal.year_len(y)?, true),
                };
                let days = match mask.then(|| s.mask_year(y)).transpose()?.flatten() {
                    Some(m) => Days::Mask(m),
                    None => list(s.expand_year(y)?),
                };
                Ok(days_period(days, picks, start, next, last))
            }
            Freq::Monthly => {
                // INVARIANT: computed above for FREQ=MONTHLY.
                let (y, m, next) = month.expect("monthly period");
                let (start, dim) = month_span(cal, y, m)?;
                produced_day(start)?;
                let days = match mask.then(|| s.mask_month(y, m)).transpose()?.flatten() {
                    Some(md) => Days::Mask(md),
                    None => list(s.expand_month(y, m)?),
                };
                let next = next.and_then(|(ny, nm)| month_span(cal, ny, nm));
                let (next, last) = match next {
                    Ok((n, _)) => (n, false),
                    Err(OutOfRange) => (start + dim, true),
                };
                Ok(days_period(days, picks, start, next, last))
            }
            Freq::Weekly => {
                let ws = produced_day(start_k.expect("period start") / 86_400)?;
                let days = match mask.then(|| s.mask_week(ws)).transpose()?.flatten() {
                    Some(m) => Days::Mask(m),
                    None => list(s.expand_week(ws)?),
                };
                Ok(days_period(days, picks, ws, ws + 7 * i, false))
            }
            Freq::Daily => {
                let z = produced_day(start_k.expect("period start") / 86_400)?;
                let passes = s.day_passes(Cand { z, adjusted: false }, None)?;
                // One day at most: a bitmask on every calendar.
                let days = Days::Mask(DayMask::single(z, passes));
                Ok(days_period(days, picks, z, z + i, false))
            }
            Freq::Hourly | Freq::Minutely | Freq::Secondly => {
                // ADR-0007: sub-daily periods step the civil wall clock.
                let unit = unit_secs(s.freq);
                let start = start_k.expect("period start");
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
                        self.spare = picks;
                        (Cands::none(), Some(k + steps))
                    }
                    None => {
                        // End state, build step 3c: the period's one hour
                        // (and minute, and second) times the finer lists, as
                        // a lazy product instead of a Vec.
                        let minute = if s.freq == Freq::Hourly {
                            Sel::Minutes
                        } else {
                            Sel::One(t.minute)
                        };
                        // As the lists before build step 3c: an empty finer
                        // list gave no candidate (Plan::new fills them).
                        let (second, passes) = match s.freq {
                            Freq::Secondly => (
                                Sel::One(t.second),
                                s.seconds.is_empty() || s.seconds.contains(&t.second),
                            ),
                            Freq::Minutely => (Sel::Seconds, !s.seconds.is_empty()),
                            _ => (Sel::Seconds, !s.minutes.is_empty() && !s.seconds.is_empty()),
                        };
                        let days = Days::Mask(DayMask::single(t.date.days(), passes));
                        let times = [Sel::One(t.hour), minute, second];
                        (s.candidates(days, times, picks), None)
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
#[derive(Debug)]
pub(crate) struct Cursor {
    periods: Gen,
    k: i64,
    /// Instances found but not yet returned, as raw parts (end state, build
    /// step 3c): a fixed ring while few are waiting, a map otherwise.
    pending: Pending,
    /// The zone's offset bracket around the current instants (end state,
    /// build step 3c).
    tzc: TzCache,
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
    /// The period whose candidates are being materialized (end state,
    /// build step 3): at most [`CHUNK`] per `advance`, so a period of
    /// millions of candidates is visited lazily.
    open: Option<OpenPeriod>,
    /// Candidates before this civil second are not needed (a seek to the
    /// start of a window, never with COUNT applied): a period skips them by
    /// binary search instead of materializing them.
    skip_below: Option<i64>,
    /// No candidate before this civil second can have a key at or after
    /// DTSTART's.
    civil_from: i64,
    /// Whether this cursor stops advancing when its step budget is spent.
    /// `true` during analysis/construction and metered calls; `false` once
    /// detached for caller-bounded lazy iteration.
    budgeted: bool,
}

/// Candidates materialized per `advance` (and per `retreat`) of a period
/// whose candidates are visited lazily. Since build step 3c the forward
/// cursor also stops a period part-way when its ring of waiting instances
/// is full (see [`Pending`]).
const CHUNK: u64 = 512;

/// Instances the forward cursor holds in its fixed ring before it falls
/// back to a map (end state, build step 3c).
const RING: usize = 64;

/// The forward cursor's buffer of instances found but not yet returned,
/// ordered by key with one instance per key (the first one found wins, as
/// `BTreeMap::entry(..).or_insert` did before build step 3c).
///
/// While no more than [`RING`] wait, they sit in a fixed array, sorted, so
/// a steady walk never allocates; the cursor materializes at most as many
/// candidates as the ring has room for. When more must wait at once (a
/// zoned SECONDLY or MINUTELY rule near a DST transition, whose candidates
/// in the hour after the transition wait for the shifted ones), they move
/// to a map until it empties again.
#[derive(Debug)]
struct Pending {
    ring: [RawOccurrence; RING],
    start: usize,
    len: usize,
    /// Non-empty only while the ring is empty.
    map: BTreeMap<i64, RawOccurrence>,
}

impl Pending {
    fn new() -> Pending {
        Pending {
            ring: [RawOccurrence::placeholder(); RING],
            start: 0,
            len: 0,
            map: BTreeMap::new(),
        }
    }

    /// Room for this many more without allocating.
    fn room(&self) -> u64 {
        if self.map.is_empty() {
            (RING - self.len) as u64
        } else {
            CHUNK
        }
    }

    fn insert(&mut self, r: RawOccurrence) {
        if !self.map.is_empty() {
            self.map.entry(r.key()).or_insert(r);
            return;
        }
        let k = r.key();
        // Most instances arrive in key order, so search from the back.
        let mut p = self.len;
        while p > 0 && self.ring[self.start + p - 1].key() >= k {
            p -= 1;
        }
        if p < self.len && self.ring[self.start + p].key() == k {
            return;
        }
        if self.len == RING {
            for x in &self.ring[self.start..self.start + self.len] {
                self.map.insert(x.key(), *x);
            }
            self.start = 0;
            self.len = 0;
            self.map.entry(k).or_insert(r);
            return;
        }
        if self.start + self.len == RING {
            self.ring.copy_within(self.start..RING, 0);
            self.start = 0;
        }
        let at = self.start + p;
        let end = self.start + self.len;
        self.ring.copy_within(at..end, at + 1);
        self.ring[at] = r;
        self.len += 1;
    }

    fn first_key(&self) -> Option<i64> {
        match self.map.first_key_value() {
            Some((k, _)) => Some(*k),
            None => (self.len > 0).then(|| self.ring[self.start].key()),
        }
    }

    fn pop_first(&mut self) -> Option<RawOccurrence> {
        if let Some((_, v)) = self.map.pop_first() {
            return Some(v);
        }
        if self.len == 0 {
            return None;
        }
        let v = self.ring[self.start];
        self.start += 1;
        self.len -= 1;
        if self.len == 0 {
            self.start = 0;
        }
        Some(v)
    }
}

/// A period part-way through materialization.
#[derive(Debug)]
struct OpenPeriod {
    cands: Cands,
    /// Next candidate index to materialize (forward), or one past it
    /// (reverse: the next is `pos - 1`).
    pos: u64,
    /// One past the last index to visit (forward), or the first (reverse).
    end: u64,
    /// The period's start and the start of the next period (civil seconds).
    start: i64,
    next_start: i64,
    skip_to: Option<i64>,
    last: bool,
    /// Whether the period's first candidate has been charged (it is paid
    /// for by the period's own step).
    charged_first: bool,
}

impl OpenPeriod {
    /// Charge the meter for `n` more materialized candidates: a period
    /// costs one step, or one step per candidate it materializes when that
    /// is more (end state, build step 3). `false` once the budget is spent.
    fn charge(&mut self, meter: &crate::steps::Meter, n: u64, budgeted: bool) -> bool {
        let extra = if self.charged_first || n == 0 {
            n
        } else {
            self.charged_first = true;
            n - 1
        };
        if budgeted {
            meter.charge(extra)
        } else {
            if extra > 0 {
                crate::steps::add(extra);
            }
            true
        }
    }
}

/// The raw parts of the instance a rule candidate produces, or `None` when
/// a DST gap and [`GapPolicy::Skip`](crate::tz::GapPolicy::Skip) drop it.
/// The same answer as [`Plan::materialize`], with no zone lookup inside the
/// cache's bracket (end state, build step 3c).
fn raw_of(plan: &Plan, tzc: &mut TzCache, c: DateTime) -> Result<Option<RawOccurrence>, Error> {
    Ok(Some(match &plan.kind {
        Kind::Date => RawOccurrence::civil(DateTime::midnight(c.date), None),
        Kind::Floating => RawOccurrence::civil(c, None),
        Kind::Utc => RawOccurrence::civil(c, Some(0)),
        Kind::Zoned(tz) => match tzc.interior(tz, c.civil_seconds()) {
            Some((key, off)) => RawOccurrence::zoned(key, c, off),
            None => match plan.materialize(c)? {
                Some(o) => RawOccurrence::of(&o),
                None => return Ok(None),
            },
        },
    }))
}

/// [`Plan::key_floor`] through the cache.
fn floor_of(plan: &Plan, tzc: &mut TzCache, c: i64) -> i64 {
    match &plan.kind {
        Kind::Zoned(tz) => tzc.key_floor(tz, c),
        _ => c,
    }
}

impl Cursor {
    pub(crate) fn new(plan: Plan) -> Cursor {
        Cursor::starting_at(plan, 0, true)
    }

    /// Start at period `k0` (>= 0). DTSTART is always buffered so that it
    /// is emitted if it falls in the caller's window. COUNT is only applied
    /// when starting from period 0.
    pub(crate) fn starting_at(plan: Plan, k0: i64, apply_count: bool) -> Cursor {
        let mut pending = Pending::new();
        // ADR-0009, §3.8.5.3: "The "DTSTART" property defines the first
        // instance in the recurrence set." It is always emitted and counted,
        // unless a compatibility policy says otherwise (build step 4).
        if plan.dtstart_always {
            pending.insert(RawOccurrence::of(&plan.dtstart));
        }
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
        let civil_from = plan.civil_window(plan.dtstart_key, plan.dtstart_key).0;
        Cursor {
            periods: Gen::new(plan).reserve_picks(),
            k: k0.max(0),
            pending,
            tzc: TzCache::new(),
            emitted: 0,
            floor: i64::MIN,
            finished,
            end: None,
            empty_run: 0,
            apply_count: apply_count && k0 <= 0,
            open: None,
            skip_below: None,
            civil_from,
            budgeted: true,
        }
    }

    pub(crate) fn detach_budget(&mut self, idle: &crate::steps::Meter) {
        self.budgeted = false;
        self.periods.plan.meter = idle.clone();
    }

    /// Skip candidates before civil second `c` without materializing them
    /// (a window start; end state, build step 3). Only for a cursor that
    /// does not apply COUNT, since skipped candidates are not counted.
    pub(crate) fn skipping_below(mut self, c: i64) -> Cursor {
        if !self.apply_count {
            self.skip_below = Some(c);
        }
        self
    }

    /// Start at period `k0` (>= 1) of a rule whose periods before `k0` hold
    /// exactly `before` instances (DTSTART among them), applying COUNT from
    /// there (ADR-0063, B6). DTSTART is emitted first and counted as one of
    /// `before`.
    pub(crate) fn starting_counted(plan: Plan, k0: i64, before: u64) -> Cursor {
        let always = plan.dtstart_always;
        let mut c = Cursor::starting_at(plan, k0, false);
        c.apply_count = true;
        c.emitted = if always {
            before.saturating_sub(1)
        } else {
            before
        };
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

    /// Visit the next period, or the next [`CHUNK`] candidates of the
    /// period being visited (fewer when the ring of waiting instances has
    /// less room), adding its occurrences to the buffer. Returns the key
    /// floor below which buffered values are final.
    fn advance(&mut self) -> i64 {
        if self.open.is_none() {
            // ADR-0063: a spent step budget stops the walk; the public call
            // that owns the meter reports it as an error, never as this end.
            if self.budgeted {
                if !self.periods.plan.meter.tick() {
                    self.finish(EndReason::Exhausted);
                    return self.floor;
                }
            } else {
                crate::steps::tick();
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
            let spec = &self.periods.plan.spec;
            if p.candidates.is_empty(spec) {
                self.empty_run = self
                    .empty_run
                    .saturating_add(u64::try_from(self.k - k).unwrap_or(u64::MAX));
            } else {
                self.empty_run = 0;
            }
            let end = p.candidates.len(spec);
            // Candidates whose key cannot reach DTSTART's are dropped
            // anyway (and never counted), and a seek may skip more: a large
            // period starts at the first candidate that can matter.
            let pos = if end > CHUNK {
                let c = self
                    .skip_below
                    .map_or(self.civil_from, |c| c.max(self.civil_from));
                p.candidates.first_at_or_after(spec, c)
            } else {
                0
            };
            self.open = Some(OpenPeriod {
                cands: p.candidates,
                pos,
                end,
                start: p.start,
                next_start: p.next_start,
                skip_to: p.skip_to,
                last: p.last,
                charged_first: false,
            });
        }
        // INVARIANT: opened above.
        let mut open = self.open.take().expect("open period");
        // End state, build step 3c: no more than the ring has room for, so
        // a steady walk never moves to the map (at least one, so the walk
        // always moves).
        let step = CHUNK.min(self.pending.room().max(1));
        let upto = open.end.min(open.pos.saturating_add(step));
        // End state, build step 3: candidates inside a period are metered,
        // so one huge period cannot run past the budget (SECURITY.md).
        if !open.charge(&self.periods.plan.meter, upto - open.pos, self.budgeted) {
            self.finish(EndReason::Exhausted);
            return self.floor;
        }
        // End state, build step 3c: a period that is the last one the range
        // allows ends the rule only once all its candidates are visited
        // (before, a last period of more than CHUNK candidates lost the
        // rest; found by the limits differential once periods were visited
        // in ring-sized parts).
        let mut range_end = false;
        {
            let plan = &self.periods.plan;
            let pending = &mut self.pending;
            let tzc = &mut self.tzc;
            let mut stopped = false;
            open.cands.walk(&plan.spec, open.pos, upto, |c| {
                if c.date.year > MAX_YEAR {
                    stopped = true;
                    return false;
                }
                match raw_of(plan, tzc, c) {
                    Ok(Some(r)) => {
                        if r.key() >= plan.dtstart_key {
                            pending.insert(r);
                        }
                        true
                    }
                    Ok(None) => true,
                    // ADR-0052: materialize fails only past jiff's largest
                    // instant.
                    Err(_) => {
                        stopped = true;
                        false
                    }
                }
            });
            range_end |= stopped;
        }
        if range_end {
            self.finish(EndReason::RangeEnd);
        }
        open.pos = upto;
        if open.pos < open.end && !range_end {
            // Every candidate not yet materialized, in this period or a
            // later one, is at or after the next one's civil time.
            let c = open.cands.get(&self.periods.plan.spec, open.pos);
            let floor = floor_of(&self.periods.plan, &mut self.tzc, c.civil_seconds());
            self.open = Some(open);
            return floor;
        }
        if open.last {
            self.finish(EndReason::RangeEnd);
        }
        let next = if open.skip_to.is_some() {
            match self.periods.period_start(self.k) {
                Ok(n) => n,
                Err(OutOfRange) => {
                    self.periods.recycle(open.cands);
                    self.finish(EndReason::RangeEnd);
                    return self.floor;
                }
            }
        } else {
            open.next_start
        };
        let start = open.start;
        self.periods.recycle(open.cands);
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
        let past_range = DateTime::from_civil_seconds(start).date.year > MAX_YEAR
            || DateTime::from_civil_seconds(next).date.year > MAX_YEAR;
        let floor = floor_of(&self.periods.plan, &mut self.tzc, next);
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

    /// The next instance as raw parts (end state, build step 3c): the walk
    /// behind [`Iterator::next`], without building an [`Occurrence`].
    pub(crate) fn next_raw(&mut self) -> Option<RawOccurrence> {
        if self.end.is_some() {
            return None;
        }
        loop {
            // Emit the smallest buffered value once no later period can
            // produce anything earlier.
            let ready = match self.pending.first_key() {
                Some(key) => key < self.floor || self.finished.is_some(),
                None => false,
            };
            if ready {
                let plan = &self.periods.plan;
                if self.apply_count && plan.count.is_some_and(|c| self.emitted >= u64::from(c)) {
                    self.end = Some(EndReason::Count);
                    return None;
                }
                // INVARIANT: `ready` is only true when `pending` has a key.
                let r = self.pending.pop_first().expect("non-empty");
                let key = r.key();
                if !plan.until_exempt(key) && plan.until_key.is_some_and(|u| key > u) {
                    self.end = Some(EndReason::Until);
                    return None;
                }
                self.emitted += 1;
                return Some(r);
            }
            if self.finished.is_some() {
                self.end = Some(self.final_reason());
                return None;
            }
            self.floor = self.advance();
        }
    }

    /// The occurrence for raw parts this cursor produced. DTSTART is
    /// returned as given (its key is buffered first, so a rule candidate
    /// with the same key never replaces it); a zoned instance is built from
    /// its instant with one `jiff` call.
    fn occurrence(&self, r: RawOccurrence) -> Occurrence {
        let plan = &self.periods.plan;
        if r.key() == plan.dtstart_key {
            return plan.dtstart.clone();
        }
        let local = r.local();
        match &plan.kind {
            Kind::Date => Occurrence::Date(local.date),
            Kind::Floating => Occurrence::Floating(local),
            Kind::Utc => Occurrence::Utc(local),
            Kind::Zoned(tz) => match jiff::Timestamp::from_second(r.key()) {
                Ok(t) => Occurrence::Zoned(t.to_zoned_datetime(tz.clone())),
                // INVARIANT: the key came from a zoned instant, so it is a
                // valid timestamp; resolving the local time is the fallback.
                Err(_) => crate::tz::resolve(local, tz)
                    .map(|z| Occurrence::Zoned(z.zoned))
                    .unwrap_or_else(|_| plan.dtstart.clone()),
            },
        }
    }
}

impl Iterator for Cursor {
    type Item = Occurrence;

    fn next(&mut self) -> Option<Occurrence> {
        let r = self.next_raw()?;
        Some(self.occurrence(r))
    }
}

/// Reverse iterator over the RRULE part, from period `k_hi` down to period
/// 0, yielding keys `<= hi` in descending order (ADR-0036). COUNT is not
/// applied here; the set layer handles COUNT by forward iteration.
#[derive(Debug)]
pub(crate) struct RevCursor {
    periods: Gen,
    k: i64,
    hi: i64,
    pending: BTreeMap<i64, Occurrence>,
    ceiling: i64,
    finished: bool,
    /// Civil upper bound of `hi`: no candidate after it can have a key at
    /// or below `hi`.
    civil_hi: i64,
    /// The period being visited from its last candidate down (end state,
    /// build step 3), as in [`Cursor`].
    open: Option<OpenPeriod>,
    budgeted: bool,
}

impl RevCursor {
    pub(crate) fn new(plan: Plan, hi_key: i64) -> RevCursor {
        let hi = match plan.until_key {
            Some(u) => hi_key.min(u.max(plan.dtstart_key)),
            None => hi_key,
        };
        let (_, civil_hi) = plan.civil_window(hi, hi);
        let mut periods = Gen::new(plan).reserve_picks();
        // ADR-0052: `hi` may lie past the supported range; start from the
        // last period that can be represented.
        let k = if periods.plan.start_out_of_range {
            -1
        } else {
            periods.last_index_at_or_before(civil_hi).max(-1)
        };
        let mut pending = BTreeMap::new();
        if periods.plan.dtstart_always && periods.plan.dtstart_key <= hi {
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
            civil_hi,
            open: None,
            budgeted: true,
        }
    }

    pub(crate) fn detach_budget(&mut self, idle: &crate::steps::Meter) {
        self.budgeted = false;
        self.periods.plan.meter = idle.clone();
    }

    fn retreat(&mut self) {
        let old_k = self.k;
        if self.open.is_none() {
            // ADR-0063: see Cursor::advance.
            if self.budgeted {
                if !self.periods.plan.meter.tick() {
                    self.finished = true;
                    return;
                }
            } else {
                crate::steps::tick();
            }
            match self.periods.period(old_k) {
                Ok(p) => {
                    let spec = &self.periods.plan.spec;
                    let len = p.candidates.len(spec);
                    // End state, build step 3: candidates after `hi`, or
                    // whose key cannot reach DTSTART's, are not members; a
                    // large period skips them by binary search.
                    let (top, bottom) = if len > CHUNK {
                        let plan = &self.periods.plan;
                        let from = plan.civil_window(plan.dtstart_key, plan.dtstart_key).0;
                        let bottom = p.candidates.first_at_or_after(spec, from);
                        let top = p
                            .candidates
                            .first_at_or_after(spec, self.civil_hi.saturating_add(1));
                        (top.max(bottom), bottom)
                    } else {
                        (len, 0)
                    };
                    self.open = Some(OpenPeriod {
                        cands: p.candidates,
                        pos: top,
                        end: bottom,
                        start: p.start,
                        next_start: p.next_start,
                        skip_to: p.skip_to,
                        last: p.last,
                        charged_first: false,
                    });
                }
                Err(OutOfRange) => {
                    self.close_period(old_k, None);
                    return;
                }
            }
        }
        // INVARIANT: opened above.
        let mut open = self.open.take().expect("open period");
        let from = open.pos.saturating_sub(CHUNK).max(open.end);
        if !open.charge(&self.periods.plan.meter, open.pos - from, self.budgeted) {
            self.finished = true;
            return;
        }
        {
            let plan = &self.periods.plan;
            for i in from..open.pos {
                let c = open.cands.get(&plan.spec, i);
                if c.date.year > MAX_YEAR {
                    continue;
                }
                if let Ok(Some(o)) = plan.materialize(c) {
                    let key = o.key();
                    if key >= plan.dtstart_key && key <= self.hi {
                        if let Some(u) = plan.until_key
                            && key > u
                            && !plan.until_exempt(key)
                        {
                            continue;
                        }
                        // DTSTART is returned as given, also when only the
                        // rule produces it (build step 4).
                        let o = if key == plan.dtstart_key {
                            plan.dtstart.clone()
                        } else {
                            o
                        };
                        self.pending.entry(key).or_insert(o);
                    }
                }
            }
        }
        open.pos = from;
        if open.pos > open.end {
            // Every candidate not yet materialized, in this period or an
            // earlier one, is at or before the previous one's civil time.
            let c = open.cands.get(&self.periods.plan.spec, open.pos - 1);
            self.ceiling = self.periods.plan.key_ceiling(c.civil_seconds());
            self.open = Some(open);
            return;
        }
        let start = open.start;
        self.periods.recycle(open.cands);
        self.close_period(old_k, Some(start));
    }

    /// Step below period `old_k` once its candidates are all buffered.
    fn close_period(&mut self, old_k: i64, start: Option<i64>) {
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
            Ok(ns) => self.periods.plan.key_ceiling(ns - 1),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Gregorian;
    use crate::plan::GapPolicy;
    use crate::rule::Rule;
    use crate::value::parse_dtstart;
    use alloc::string::String;
    use alloc::sync::Arc;

    fn make_gen(dtstart: &str, rule: &str) -> Gen {
        let r = Rule::parse(rule).unwrap();
        let d = parse_dtstart(dtstart).unwrap();
        Gen::new(Plan::new(&r, &d, GapPolicy::Shift, Arc::new(Gregorian)).unwrap())
    }

    /// End state, build step 3: the lazy product and the arithmetic
    /// BYSETPOS give exactly the candidates the pre-step-3 code built
    /// (whole product, sorted, de-duplicated, then indexed), period by
    /// period, including periods far larger than a chunk.
    #[test]
    fn day_candidates_equal_the_materialized_reference() {
        let mins = (0..60).map(|m| m.to_string()).collect::<Vec<_>>().join(",");
        let hours = (0..24).map(|h| h.to_string()).collect::<Vec<_>>().join(",");
        let rules: Vec<String> = alloc::vec![
            "FREQ=DAILY".into(),
            "FREQ=DAILY;BYHOUR=1,5,23;BYMINUTE=0,59;BYSECOND=0,30,60".into(),
            "FREQ=WEEKLY;BYDAY=MO,FR;BYHOUR=9,17;BYSETPOS=-1,1,2,-2".into(),
            alloc::format!("FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2,3;BYMINUTE={mins}"),
            alloc::format!(
                "FREQ=MONTHLY;BYMONTHDAY=1,-1,15;BYHOUR={hours};BYMINUTE={mins};BYSETPOS=-366,-1,1,2,100,366"
            ),
            alloc::format!(
                "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=28,29;BYHOUR={hours};BYMINUTE={mins};BYSECOND=0,59;BYSETPOS=-300,-1,1,7"
            ),
            alloc::format!("FREQ=YEARLY;BYWEEKNO=1,-1;BYDAY=MO;BYHOUR={hours};BYSETPOS=1,-1,3"),
            "FREQ=YEARLY;BYYEARDAY=1,100,-1;BYHOUR=0,12;BYSETPOS=-2,2,9".into(),
            "FREQ=MONTHLY;BYDAY=-1FR;BYSETPOS=2".into(),
        ];
        let mut compared = 0u64;
        for r in &rules {
            for dt in [
                "DTSTART:20240101T083000",
                "DTSTART;TZID=America/New_York:20250301T000000",
            ] {
                let mut g = make_gen(dt, r);
                let mut plain_spec = (*g.plan.spec).clone();
                plain_spec.by_set_pos.clear();
                let plain_plan = Plan {
                    spec: Arc::new(plain_spec),
                    ..g.plan.clone()
                };
                let mut plain = Gen::new(plain_plan.clone());
                // The day lists as built before build step 3c.
                let mut listed = Gen::new(plain_plan);
                listed.no_mask = true;
                for k in 0..30 {
                    let got = g.period(k).unwrap();
                    let days = listed.period(k).unwrap().candidates.day_list();
                    // Build step 3c: the bitmask holds the same days.
                    assert_eq!(
                        plain.period(k).unwrap().candidates.day_list(),
                        days,
                        "{r} {k}"
                    );
                    let want = g.plan.spec.day_candidates_reference(&days);
                    let s = &g.plan.spec;
                    let got_v: Vec<DateTime> = (0..got.candidates.len(s))
                        .map(|i| got.candidates.get(s, i))
                        .collect();
                    assert_eq!(got_v, want, "{r} from {dt}, period {k}");
                    // Build step 3c: the incremental walk gives the same.
                    let mut walked = Vec::new();
                    got.candidates.walk(s, 0, got.candidates.len(s), |c| {
                        walked.push(c);
                        true
                    });
                    assert_eq!(walked, want, "walk: {r} from {dt}, period {k}");
                    compared += days.len() as u64 * s.times_per_day();
                }
            }
        }
        // Product candidates the picks were made from.
        assert!(compared > 500_000, "{compared} candidates compared");
    }

    /// The binary search the cursors use to skip candidates outside a
    /// window agrees with a linear scan.
    #[test]
    fn first_at_or_after_matches_a_scan() {
        let mut g = make_gen(
            "DTSTART:20250301T000000",
            "FREQ=MONTHLY;BYDAY=SU,MO;BYHOUR=1,2,3;BYMINUTE=0,7,30,59;BYSECOND=0,1",
        );
        let p = g.period(0).unwrap();
        let s = &g.plan.spec;
        let all: Vec<i64> = (0..p.candidates.len(s))
            .map(|i| p.candidates.get(s, i).civil_seconds())
            .collect();
        assert!(all.windows(2).all(|w| w[0] < w[1]), "ascending, unique");
        let lo = all[0] - 5;
        let hi = all[all.len() - 1] + 5;
        let mut c = lo;
        while c <= hi {
            let want = all.iter().position(|&x| x >= c).unwrap_or(all.len()) as u64;
            assert_eq!(p.candidates.first_at_or_after(s, c), want, "c = {c}");
            c += 97;
        }
    }
}
