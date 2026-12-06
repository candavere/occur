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
use crate::value::Occurrence;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// A length as `u64` (lossless on every supported target, ADR-0061).
fn len_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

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
#[derive(Default)]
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

/// Expand the RRULE part (DTSTART included) for every period starting at
/// or before `horizon`. Results whose key exceeds
/// `plan.key_floor(horizon.civil_seconds())` may be incomplete. The end
/// reason is `RangeEnd` when a period could not be represented
/// (ADR-0052), `Count` or `Until` when those cut the list, and
/// `Exhausted` when the horizon did.
pub(crate) fn expand(plan: &Plan, horizon: DateTime) -> (Vec<Occurrence>, EndReason) {
    let mut found: BTreeMap<i64, Occurrence> = BTreeMap::new();
    if plan.dtstart_always {
        found.insert(plan.dtstart_key, plan.dtstart.clone());
    }
    let range_end = plan.start_out_of_range || walk(plan, horizon, &mut found).is_err();

    let mut out = Vec::new();
    let mut why = if range_end {
        EndReason::RangeEnd
    } else {
        EndReason::Exhausted
    };
    for (k, o) in found {
        if !plan.until_exempt(k) && plan.until_key.is_some_and(|u| k > u) {
            why = EndReason::Until;
            break;
        }
        if plan
            .count
            .is_some_and(|c| len_u64(out.len()) >= u64::from(c))
        {
            why = EndReason::Count;
            break;
        }
        out.push(o);
    }
    if why == EndReason::RangeEnd {
        if plan
            .count
            .is_some_and(|c| len_u64(out.len()) >= u64::from(c))
        {
            why = EndReason::Count;
        } else if plan.until_key.is_some_and(|u| u <= plan.range_end_key()) {
            why = EndReason::Until;
        }
    }
    (out, why)
}

/// The period walk. Returns `Err` when it stopped at the supported range.
fn walk(plan: &Plan, horizon: DateTime, found: &mut BTreeMap<i64, Occurrence>) -> CalResult<()> {
    let s = &plan.spec;
    // End state, build step 4: no candidate can match.
    if s.never {
        return Ok(());
    }
    let cal = s.cal.as_ref();
    let i = s.interval;
    let st = s.start;
    let limit = horizon.civil_seconds();

    // Period walkers for the oracle's expansion strategy. Under
    // WeekPolicy::WeekNumberingYear a YEARLY period is a week-numbering
    // year, found here by scanning week starts.
    let mut year = if s.week_years {
        let mut wy = st.date.year + 1;
        while scan_week1(wy, s.wkst) > st.date.days() {
            wy -= 1;
        }
        wy
    } else {
        s.start_cal.year
    };
    let mut cache = ScanCache::default();
    let mut month_day = {
        // Day 1 of DTSTART's calendar month, by scanning.
        scan_month(cal, st.date.days(), &mut cache)?.0
    };
    let mut week = st.date.days();
    while weekday(week) != s.wkst {
        week -= 1;
    }
    let mut day = st.date.days();
    let unit = match s.freq {
        Freq::Hourly => 3600,
        Freq::Minutely => 60,
        _ => 1,
    };
    let mut sub = st.civil_seconds() - st.civil_seconds().rem_euclid(unit);

    // Set when the next period cannot be represented: this one is the last.
    let mut last = false;
    loop {
        if last {
            return Err(OutOfRange);
        }
        // ADR-0063: a spent step budget stops the walk; the caller reports it.
        if !plan.meter.tick() {
            return Ok(());
        }
        let (ps, pe, days): (i64, i64, BTreeSet<i64>) = match s.freq {
            Freq::Yearly if s.week_years => {
                let (lo, hi) = (scan_week1(year, s.wkst), scan_week1(year + 1, s.wkst));
                if lo * 86_400 > limit {
                    return Ok(());
                }
                let mut d = BTreeSet::new();
                for z in lo..hi {
                    if day_ok_scan(s, z, &mut cache)? {
                        d.insert(z);
                    }
                }
                match i32::try_from(i).ok().and_then(|i| year.checked_add(i)) {
                    Some(ny) => year = ny,
                    None => last = true,
                }
                (lo * 86_400, hi * 86_400, d)
            }
            Freq::Yearly => {
                // The year's first day: scan back from a day inside it.
                let inside = if year == s.start_cal.year {
                    st.date.days()
                } else {
                    cal.year_start(year)?
                };
                let (lo, hi) = scan_year(cal, inside, &mut cache)?;
                if lo * 86_400 > limit {
                    return Ok(());
                }
                let d = grid_days(s, year, None, &mut cache)?;
                // ADR-0061 (B1): the next year is computed after this one is
                // built, with checked arithmetic. A step past i32 ends the
                // walk after this period, not before it.
                match i32::try_from(i).ok().and_then(|i| year.checked_add(i)) {
                    Some(ny) => year = ny,
                    None => last = true,
                }
                (lo * 86_400, hi * 86_400, d)
            }
            Freq::Monthly => {
                let (lo, hi) = scan_month(cal, month_day, &mut cache)?;
                if lo * 86_400 > limit {
                    return Ok(());
                }
                let cd = cal.date_from_days(lo)?;
                let d = grid_days(s, cd.year, Some(cd.month), &mut cache)?;
                // Step INTERVAL months ahead. A step that leaves the range
                // ends the walk after this period, not before it (F1): the
                // next loop's scan_month reports the range end.
                let mut next = hi;
                for _ in 1..i {
                    match scan_month(cal, next, &mut cache) {
                        Ok((_, h)) => next = h,
                        Err(OutOfRange) => break,
                    }
                }
                month_day = next;
                (lo * 86_400, hi * 86_400, d)
            }
            Freq::Weekly => {
                let mut d = BTreeSet::new();
                for z in week..week + 7 {
                    if day_ok_scan(s, z, &mut cache)? {
                        d.insert(z);
                    }
                }
                let r = (week * 86_400, (week + 7) * 86_400, d);
                week += 7 * i;
                r
            }
            Freq::Daily => {
                let mut d = BTreeSet::new();
                if day_ok_scan(s, day, &mut cache)? {
                    d.insert(day);
                }
                let r = (day * 86_400, (day + 1) * 86_400, d);
                day += i;
                r
            }
            _ => {
                let z = sub.div_euclid(86_400);
                let mut d = BTreeSet::new();
                if day_ok_scan(s, z, &mut cache)? {
                    d.insert(z);
                }
                let r = (sub, sub + unit, d);
                sub += i * unit;
                r
            }
        };
        if ps > limit {
            return Ok(());
        }
        if DateTime::from_civil_seconds(ps).date.year > MAX_YEAR {
            return Err(OutOfRange);
        }
        // ADR-0059: a period with a candidate day the calendar cannot
        // represent (SKIP=FORWARD past its last day) is the range end; none
        // of its instances are emitted, since BYSETPOS and SKIP select over
        // the whole period.
        for &z in &days {
            cal.date_from_days(z)?;
        }
        // Grid days may lie outside [ps, pe) after a SKIP adjustment; the
        // time scan for YEARLY/MONTHLY therefore covers all of them.
        let (tlo, thi) = if matches!(s.freq, Freq::Yearly | Freq::Monthly) {
            (i64::MIN, i64::MAX)
        } else {
            (ps, pe)
        };
        for c in by_set_pos(times(s, &days, tlo, thi), &s.by_set_pos) {
            if c.date.year > MAX_YEAR {
                return Err(OutOfRange);
            }
            match plan.materialize(c) {
                Ok(Some(o)) => {
                    let k = o.key();
                    if k >= plan.dtstart_key {
                        let o = if k == plan.dtstart_key {
                            plan.dtstart.clone()
                        } else {
                            o
                        };
                        found.entry(k).or_insert(o);
                    }
                }
                Ok(None) => {}
                Err(_) => return Err(OutOfRange),
            }
        }
    }
}
