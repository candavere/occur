// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Strategy 1: generate-and-filter (the oracle, ADR-0011).
//!
//! For each interval period it enumerates every candidate at the finest
//! granularity the rule needs, tests each one against the BYxxx parts as
//! plain predicates, applies BYSETPOS, and only then resolves zones and
//! applies DTSTART, COUNT and UNTIL over a whole window.
//!
//! It shares nothing with `cursor.rs` beyond calendar facts (the
//! [`Calendar`] trait, day numbers, weekday of a day) and the plan's final
//! `materialize` step. Period boundaries, the expand/limit logic, week
//! numbering, ordinal BYDAY and the RFC 7529 SKIP mapping are all written
//! again here as naive scans:
//!
//! * FREQ=YEARLY / MONTHLY periods are scanned as a *virtual* grid of
//!   (month id, day position) pairs, including month ids that do not exist
//!   that year and day positions outside the month, so that RFC 7529 SKIP
//!   can be applied to exactly the invalid dates BYMONTH / BYMONTHDAY name.
//! * Finer periods scan real days.
//! * Times are enumerated hour by hour, minute by minute, second by second,
//!   pruned by each field's predicate. Fields the rule does not name were
//!   already filled from DTSTART by the plan, so the granularity is the
//!   finest unit the FREQ and BYxxx parts actually need.

// ADR-0061: no silent narrowing or sign change in the walks; a cast that
// is justified carries an `#[allow]` with its reason.
#![deny(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::calendar::{CalResult, Calendar, MonthId, OutOfRange};
use crate::civil::{Date, DateTime, Weekday};
use crate::kernels::Skip;
use crate::plan::{Plan, Spec};
use crate::range::{EndReason, MAX_YEAR};
use crate::rule::Freq;
use crate::steps::{self, Meter};
use crate::tz;
use crate::value::{Kind, Occurrence};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// A length as `i64` (lossless on every supported target, ADR-0061).
fn len_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn weekday(z: i64) -> Weekday {
    Date::from_days(z).weekday()
}

/// Week 1 start for Gregorian year `y`, found by walking back from 4 January.
fn scan_week1(y: i32, wkst: Weekday) -> i64 {
    let mut z = crate::civil::days_from_civil(y, 1, 4);
    while weekday(z) != wkst {
        z -= 1;
    }
    z
}

fn matches_signed(n: i64, value: i64, total: i64) -> bool {
    if n > 0 {
        n == value
    } else {
        total + 1 + n == value
    }
}

/// Month and year bounds found by scanning, memoised for one walk. The
/// scans are pure functions of the calendar and the day's year or month,
/// and a period walk asks for the same bounds again for every candidate
/// day it tests (a YEARLY grid tests each day of the year, and each test
/// rescanned the whole year). Keeping the bounds found earlier in the
/// walk removes those rescans; the bounds returned are the same.
#[derive(Debug, Default)]
struct ScanCache {
    years: BTreeMap<i32, (i64, i64)>,
    months: BTreeMap<(i32, MonthId), (i64, i64)>,
}

/// First and one-past-last day of the calendar month holding day `z`,
/// found by scanning.
/// A day outside the calendar's range belongs to no month, so the scans
/// stop there (ADR-0052); a month cut by the range is reported as out of
/// range by the caller's next calendar operation.
fn scan_month(cal: &dyn Calendar, z: i64, cache: &mut ScanCache) -> CalResult<(i64, i64)> {
    let cd = cal.date_from_days(z)?;
    if let Some(bounds) = cache.months.get(&(cd.year, cd.month)) {
        return Ok(*bounds);
    }
    let same =
        |x: i64| matches!(cal.date_from_days(x), Ok(d) if d.month == cd.month && d.year == cd.year);
    let mut lo = z;
    while same(lo - 1) {
        lo -= 1;
    }
    let mut hi = z + 1;
    while same(hi) {
        hi += 1;
    }
    // The scan stops at the range end as well as at the month's end. Only a
    // month the range cuts is out of range: the last month of the range is
    // complete even though the day after it is not representable (F1).
    let complete = cal.month_start(cd.year, cd.month)? == Some(lo)
        && cal.days_in_month(cd.year, cd.month)?.map(i64::from) == Some(hi - lo);
    if !complete {
        return Err(OutOfRange);
    }
    cache.months.insert((cd.year, cd.month), (lo, hi));
    Ok((lo, hi))
}

/// First and one-past-last day of the calendar year holding day `z`,
/// found by scanning day by day.
fn scan_year(cal: &dyn Calendar, z: i64, cache: &mut ScanCache) -> CalResult<(i64, i64)> {
    let y = cal.date_from_days(z)?.year;
    if let Some(bounds) = cache.years.get(&y) {
        return Ok(*bounds);
    }
    let same = |x: i64| matches!(cal.date_from_days(x), Ok(d) if d.year == y);
    let mut lo = z;
    while same(lo - 1) {
        lo -= 1;
    }
    let mut hi = z + 1;
    while same(hi) {
        hi += 1;
    }
    // As in scan_month: only a year the range cuts is out of range (F1).
    if cal.year_start(y)? != lo || cal.year_len(y)? != hi - lo {
        return Err(OutOfRange);
    }
    cache.years.insert(y, (lo, hi));
    Ok((lo, hi))
}

/// Predicates that do not depend on how the day was produced.
fn day_ok_common(s: &Spec, z: i64, cache: &mut ScanCache) -> CalResult<bool> {
    let cal = s.cal.as_ref();
    if !s.by_year_day.is_empty() {
        let (lo, hi) = scan_year(cal, z, cache)?;
        if !s
            .by_year_day
            .iter()
            .any(|&n| matches_signed(n as i64, z - lo + 1, hi - lo))
        {
            return Ok(false);
        }
    }
    if !s.by_week_no.is_empty() {
        // Gregorian only (ADR-0033).
        let y = Date::from_days(z).year;
        let mut wy = y + 1;
        while scan_week1(wy, s.wkst) > z {
            wy -= 1;
        }
        let w1 = scan_week1(wy, s.wkst);
        let wn = (z - w1) / 7 + 1;
        let total = (scan_week1(wy + 1, s.wkst) - w1) / 7;
        if !s
            .by_week_no
            .iter()
            .any(|&n| matches_signed(n as i64, wn, total))
        {
            return Ok(false);
        }
    }
    if !s.by_day.is_empty() {
        let wd = weekday(z);
        let mut any = false;
        for e in &s.by_day {
            if e.weekday != wd {
                continue;
            }
            match e.ordinal {
                None => any = true,
                Some(n) => {
                    // Scope: the month for MONTHLY, or for YEARLY with
                    // BYMONTH; otherwise the year (erratum 3779).
                    let (lo, hi) = if s.freq == Freq::Monthly || !s.by_month.is_empty() {
                        scan_month(cal, z, cache)?
                    } else {
                        scan_year(cal, z, cache)?
                    };
                    let same: Vec<i64> = (lo..hi).filter(|&x| weekday(x) == wd).collect();
                    // `z` is in `lo..hi` with weekday `wd`, so it is in `same`.
                    let pos = len_i64(same.iter().position(|&x| x == z).ok_or(OutOfRange)?) + 1;
                    if matches_signed(i64::from(n), pos, len_i64(same.len())) {
                        any = true;
                    }
                }
            }
        }
        if !any {
            return Ok(false);
        }
    }
    Ok(true)
}

/// All predicates for a real day reached by scanning (WEEKLY and finer).
fn day_ok_scan(s: &Spec, z: i64, cache: &mut ScanCache) -> CalResult<bool> {
    let cal = s.cal.as_ref();
    // The weekday test needs no calendar: a day of a WEEKLY period past the
    // calendar's range that BYDAY rules out is not a candidate, so it cannot
    // end the sequence (ADR-0059).
    if !s.by_day.is_empty() && !s.by_day.iter().any(|e| e.weekday == weekday(z)) {
        return Ok(false);
    }
    let cd = cal.date_from_days(z)?;
    if !s.by_month.is_empty() && !s.by_month.contains(&cd.month) {
        return Ok(false);
    }
    if !s.by_month_day.is_empty() {
        let (lo, hi) = scan_month(cal, z, cache)?;
        if !s
            .by_month_day
            .iter()
            .any(|&n| matches_signed(n as i64, cd.day as i64, hi - lo))
        {
            return Ok(false);
        }
    }
    day_ok_common(s, z, cache)
}

/// The real month a (possibly missing) month id maps to in year `y`, or
/// `None`. Missing months only arise from an explicit BYMONTH value.
fn oracle_month(s: &Spec, y: i32, vm: MonthId) -> CalResult<Option<(i32, MonthId)>> {
    let cal = s.cal.as_ref();
    if cal.month_start(y, vm)?.is_some() {
        return Ok(Some((y, vm)));
    }
    if s.freq != Freq::Yearly {
        return Ok(None);
    }
    let regular = MonthId::new(vm.num);
    let (Some(start), Some(dim)) = (cal.month_start(y, regular)?, cal.days_in_month(y, regular)?)
    else {
        return Ok(None);
    };
    Ok(match s.skip {
        Skip::Omit => None,
        Skip::Backward => Some((y, regular)),
        Skip::Forward => {
            // The month that starts the day after the regular month ends.
            let cd = cal.date_from_days(start + dim as i64)?;
            Some((cd.year, cd.month))
        }
    })
}

/// Candidate days of one YEARLY or MONTHLY period, scanned as a virtual
/// (month, day-position) grid.
fn grid_days(
    s: &Spec,
    y: i32,
    only_month: Option<MonthId>,
    cache: &mut ScanCache,
) -> CalResult<BTreeSet<i64>> {
    let cal = s.cal.as_ref();
    let mut out = BTreeSet::new();
    let expands = s.freq == Freq::Monthly
        || (s.freq == Freq::Yearly && s.by_year_day.is_empty() && s.by_week_no.is_empty());
    for vm in cal.all_month_ids() {
        if let Some(m) = only_month
            && vm != m
        {
            continue;
        }
        let listed = if s.by_month.is_empty() {
            cal.month_start(y, vm)?.is_some()
        } else {
            s.by_month.contains(&vm)
        };
        if !listed {
            continue;
        }
        let Some((ry, rm)) = oracle_month(s, y, vm)? else {
            continue;
        };
        // `oracle_month` returns only months that exist.
        let first = cal.month_start(ry, rm)?.ok_or(OutOfRange)?;
        let dim = cal.days_in_month(ry, rm)?.ok_or(OutOfRange)? as i64;
        for v in -64i64..=64 {
            let selected = if s.by_month_day.is_empty() {
                (1..=dim).contains(&v)
            } else {
                s.by_month_day.iter().any(|&n| {
                    let n = n as i64;
                    if n > 0 { n == v } else { dim + 1 + n == v }
                })
            };
            if !selected {
                continue;
            }
            let z = if (1..=dim).contains(&v) {
                first + v - 1
            } else if !expands {
                continue;
            } else {
                match (s.skip, v > dim) {
                    (Skip::Omit, _) => continue,
                    (Skip::Forward, true) => first + dim,
                    (Skip::Backward, true) => first + dim - 1,
                    (Skip::Forward, false) => first,
                    (Skip::Backward, false) => first - 1,
                }
            };
            if day_ok_common(s, z, cache)? {
                out.insert(z);
            }
        }
    }
    Ok(out)
}

fn listed(list: &[u8], v: u8) -> bool {
    list.is_empty() || list.contains(&v)
}

/// Every candidate time on the given days within civil seconds `[ps, pe)`.
fn times(s: &Spec, days: &BTreeSet<i64>, ps: i64, pe: i64) -> Vec<DateTime> {
    let mut out = Vec::new();
    for &z in days {
        let d = Date::from_days(z);
        for h in 0..24u8 {
            let hs = z * 86_400 + h as i64 * 3600;
            if hs + 3600 <= ps || hs >= pe || !listed(&s.hours, h) {
                continue;
            }
            for mi in 0..60u8 {
                let ms = hs + mi as i64 * 60;
                if ms + 60 <= ps || ms >= pe || !listed(&s.minutes, mi) {
                    continue;
                }
                for sec in 0..60u8 {
                    let t = ms + sec as i64;
                    if t < ps || t >= pe || !listed(&s.seconds, sec) {
                        continue;
                    }
                    out.push(DateTime {
                        date: d,
                        hour: h,
                        minute: mi,
                        second: sec,
                    });
                }
            }
        }
    }
    out
}

fn by_set_pos(all: Vec<DateTime>, pos: &[i16]) -> Vec<DateTime> {
    if pos.is_empty() {
        return all;
    }
    let mut keep = BTreeSet::new();
    for &p in pos {
        let picked = if p > 0 {
            usize::try_from(i32::from(p) - 1)
                .ok()
                .and_then(|i| all.get(i))
        } else {
            usize::try_from(-i32::from(p) - 1)
                .ok()
                .and_then(|i| all.iter().rev().nth(i))
        };
        if let Some(c) = picked {
            keep.insert(*c);
        }
    }
    keep.into_iter().collect()
}

/// Lazy period-by-period expansion for Strategy 1 (the oracle, ADR-0011).
///
/// Walks one period at a time up to `horizon` instead of buffering the entire
/// window up front, emitting buffered occurrences as soon as no later period
/// can produce a smaller key.
#[derive(Debug)]
pub(crate) struct OracleStream {
    plan: Plan,
    pending: BTreeMap<i64, Occurrence>,
    floor: i64,
    limit: i64,
    year: i32,
    month_day: i64,
    week: i64,
    day: i64,
    sub: i64,
    unit: i64,
    cache: ScanCache,
    last: bool,
    emitted: u64,
    /// Set once no further periods will be walked; `true` when stopped at
    /// `OutOfRange`, `false` when stopped by `horizon`, `never`, or budget.
    walk_done: Option<bool>,
    end: Option<EndReason>,
    budgeted: bool,
}

impl OracleStream {
    pub(crate) fn new(plan: Plan, horizon: DateTime) -> OracleStream {
        let mut pending = BTreeMap::new();
        if plan.dtstart_always {
            pending.insert(plan.dtstart_key, plan.dtstart.clone());
        }
        let s = &plan.spec;
        let cal = s.cal.as_ref();
        let st = s.start;
        let limit = horizon.civil_seconds();
        let year = if s.week_years {
            let mut wy = st.date.year + 1;
            while scan_week1(wy, s.wkst) > st.date.days() {
                wy -= 1;
            }
            wy
        } else {
            s.start_cal.year
        };
        let mut cache = ScanCache::default();
        let mut range_end = plan.start_out_of_range;
        let month_day = if range_end {
            0
        } else {
            match scan_month(cal, st.date.days(), &mut cache) {
                Ok((lo, _)) => lo,
                Err(OutOfRange) => {
                    range_end = true;
                    0
                }
            }
        };
        let mut week = st.date.days();
        while weekday(week) != s.wkst {
            week -= 1;
        }
        let day = st.date.days();
        let unit = match s.freq {
            Freq::Hourly => 3600,
            Freq::Minutely => 60,
            _ => 1,
        };
        let sub = st.civil_seconds() - st.civil_seconds().rem_euclid(unit);
        let walk_done = if range_end {
            Some(true)
        } else if s.never {
            Some(false)
        } else {
            None
        };
        let floor = if walk_done.is_some() {
            i64::MAX
        } else {
            i64::MIN
        };
        OracleStream {
            plan,
            pending,
            floor,
            limit,
            year,
            month_day,
            week,
            day,
            sub,
            unit,
            cache,
            last: false,
            emitted: 0,
            walk_done,
            end: None,
            budgeted: true,
        }
    }

    pub(crate) fn end_reason(&self) -> Option<EndReason> {
        self.end
    }

    pub(crate) fn detach_budget(&mut self, idle: &Meter) {
        self.budgeted = false;
        self.plan.meter = idle.clone();
    }

    fn finish_walk(&mut self, range_end: bool) {
        self.walk_done = Some(range_end);
        self.floor = i64::MAX;
    }

    fn finish(&mut self, why: EndReason) {
        self.walk_done.get_or_insert(false);
        self.floor = i64::MAX;
        self.pending.clear();
        if self.end.is_none() {
            self.end = Some(why);
        }
    }

    fn floor_of(&self, civil: i64) -> i64 {
        match &self.plan.kind {
            Kind::Zoned(tz) => tz::key_floor(tz, civil),
            _ => civil,
        }
    }

    /// Advance one period into `pending` and update `floor`, or set `walk_done`.
    fn step_period(&mut self) {
        if self.last {
            self.finish_walk(true);
            return;
        }
        if self.budgeted {
            if !self.plan.meter.tick() {
                self.finish_walk(false);
                return;
            }
        } else {
            steps::tick();
        }
        let res: CalResult<(i64, i64, BTreeSet<i64>)> = (|| {
            let s = &self.plan.spec;
            let cal = s.cal.as_ref();
            let i = s.interval;
            let st = s.start;
            let cache = &mut self.cache;
            match s.freq {
                Freq::Yearly if s.week_years => {
                    let (lo, hi) = (
                        scan_week1(self.year, s.wkst),
                        scan_week1(self.year + 1, s.wkst),
                    );
                    if lo * 86_400 > self.limit {
                        self.finish_walk(false);
                        return Ok((0, 0, BTreeSet::new()));
                    }
                    let mut d = BTreeSet::new();
                    for z in lo..hi {
                        if day_ok_scan(s, z, cache)? {
                            d.insert(z);
                        }
                    }
                    match i32::try_from(i).ok().and_then(|i| self.year.checked_add(i)) {
                        Some(ny) => self.year = ny,
                        None => self.last = true,
                    }
                    Ok((lo * 86_400, hi * 86_400, d))
                }
                Freq::Yearly => {
                    let inside = if self.year == s.start_cal.year {
                        st.date.days()
                    } else {
                        cal.year_start(self.year)?
                    };
                    let (lo, hi) = scan_year(cal, inside, cache)?;
                    if lo * 86_400 > self.limit {
                        self.finish_walk(false);
                        return Ok((0, 0, BTreeSet::new()));
                    }
                    let d = grid_days(s, self.year, None, cache)?;
                    // ADR-0061 (B1): check the next year after building this one.
                    match i32::try_from(i).ok().and_then(|i| self.year.checked_add(i)) {
                        Some(ny) => self.year = ny,
                        None => self.last = true,
                    }
                    Ok((lo * 86_400, hi * 86_400, d))
                }
                Freq::Monthly => {
                    let (lo, hi) = scan_month(cal, self.month_day, cache)?;
                    if lo * 86_400 > self.limit {
                        self.finish_walk(false);
                        return Ok((0, 0, BTreeSet::new()));
                    }
                    let cd = cal.date_from_days(lo)?;
                    let d = grid_days(s, cd.year, Some(cd.month), cache)?;
                    let mut next = hi;
                    for _ in 1..i {
                        match scan_month(cal, next, cache) {
                            Ok((_, h)) => next = h,
                            Err(OutOfRange) => break,
                        }
                    }
                    self.month_day = next;
                    Ok((lo * 86_400, hi * 86_400, d))
                }
                Freq::Weekly => {
                    let mut d = BTreeSet::new();
                    for z in self.week..self.week + 7 {
                        if day_ok_scan(s, z, cache)? {
                            d.insert(z);
                        }
                    }
                    let r = (self.week * 86_400, (self.week + 7) * 86_400, d);
                    self.week += 7 * i;
                    Ok(r)
                }
                Freq::Daily => {
                    let mut d = BTreeSet::new();
                    if day_ok_scan(s, self.day, cache)? {
                        d.insert(self.day);
                    }
                    let r = (self.day * 86_400, (self.day + 1) * 86_400, d);
                    self.day += i;
                    Ok(r)
                }
                _ => {
                    let z = self.sub.div_euclid(86_400);
                    let mut d = BTreeSet::new();
                    if day_ok_scan(s, z, cache)? {
                        d.insert(z);
                    }
                    let r = (self.sub, self.sub + self.unit, d);
                    self.sub += i * self.unit;
                    Ok(r)
                }
            }
        })();
        if self.walk_done.is_some() {
            return;
        }
        let (ps, pe, days) = match res {
            Ok(v) => v,
            Err(OutOfRange) => {
                self.finish_walk(true);
                return;
            }
        };
        if ps > self.limit {
            self.finish_walk(false);
            return;
        }
        if DateTime::from_civil_seconds(ps).date.year > MAX_YEAR {
            self.finish_walk(true);
            return;
        }
        let s = &self.plan.spec;
        let cal = s.cal.as_ref();
        // ADR-0059: a period with an unrepresentable candidate day is the range end.
        for &z in &days {
            if cal.date_from_days(z).is_err() {
                self.finish_walk(true);
                return;
            }
        }
        let (tlo, thi) = if matches!(s.freq, Freq::Yearly | Freq::Monthly) {
            (i64::MIN, i64::MAX)
        } else {
            (ps, pe)
        };
        for c in by_set_pos(times(s, &days, tlo, thi), &s.by_set_pos) {
            if c.date.year > MAX_YEAR {
                self.finish_walk(true);
                return;
            }
            match self.plan.materialize(c) {
                Ok(Some(o)) => {
                    let k = o.key();
                    if k >= self.plan.dtstart_key {
                        let o = if k == self.plan.dtstart_key {
                            self.plan.dtstart.clone()
                        } else {
                            o
                        };
                        self.pending.entry(k).or_insert(o);
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    self.finish_walk(true);
                    return;
                }
            }
        }
        // Any later period starts at civil time >= `pe` and (with SKIP=BACKWARD
        // on YEARLY/MONTHLY) can emit at earliest 1 day before its start.
        let back = s.skip == Skip::Backward && matches!(s.freq, Freq::Yearly | Freq::Monthly);
        let next_civil = pe.saturating_sub(if back { 86_400 } else { 0 });
        self.floor = self.floor_of(next_civil);
    }
}

impl Iterator for OracleStream {
    type Item = Occurrence;

    fn next(&mut self) -> Option<Occurrence> {
        if self.end.is_some() {
            return None;
        }
        loop {
            let ready = self
                .pending
                .first_key_value()
                .is_some_and(|(&k, _)| k < self.floor || self.walk_done.is_some());
            if ready {
                let (&k, _) = self.pending.first_key_value().expect("non-empty");
                if !self.plan.until_exempt(k) && self.plan.until_key.is_some_and(|u| k > u) {
                    self.finish(EndReason::Until);
                    return None;
                }
                if self
                    .plan
                    .count
                    .is_some_and(|c| self.emitted >= u64::from(c))
                {
                    self.finish(EndReason::Count);
                    return None;
                }
                let (_, o) = self.pending.pop_first().expect("non-empty");
                self.emitted += 1;
                return Some(o);
            }
            if let Some(range_end) = self.walk_done {
                let mut why = if range_end {
                    EndReason::RangeEnd
                } else {
                    EndReason::Exhausted
                };
                if why == EndReason::RangeEnd {
                    if self
                        .plan
                        .count
                        .is_some_and(|c| self.emitted >= u64::from(c))
                    {
                        why = EndReason::Count;
                    } else if self
                        .plan
                        .until_key
                        .is_some_and(|u| u <= self.plan.range_end_key())
                    {
                        why = EndReason::Until;
                    }
                }
                self.finish(why);
                return None;
            }
            self.step_period();
        }
    }
}
