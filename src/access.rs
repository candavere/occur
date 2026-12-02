// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Closed-form `nth` for uniform rules (ADR-0036).
//!
//! A rule is *uniform* when every period yields the same number of
//! instances, none is ever dropped (no invalid dates, no DST-gap Skip, no
//! fold collapsing distinct candidates) and none is ever duplicated. Only
//! two shapes are recognised; everything else uses forward iteration.
//!
//! * U1: FREQ in {SECONDLY, MINUTELY, HOURLY, DAILY} with no BYxxx part
//!   other than the time fields DTSTART supplies. Instance `n` is DTSTART
//!   plus `n x INTERVAL` units of civil time. Zoned DTSTART is allowed only
//!   for DAILY under the Shift gap policy: each civil day then yields
//!   exactly one instant, and distinct days give strictly increasing
//!   instants (a gap shift moves an instance later within its own day by
//!   less than a day). Sub-daily zoned rules are excluded because a fold
//!   maps two civil times to one walk position and a gap can merge two.
//! * U2: FREQ=WEEKLY with a plain (ordinal-free) BYDAY and no other BYxxx
//!   part, same zone condition as DAILY. The first week is listed
//!   explicitly (DTSTART is always instance 0, ADR-0009); every later week
//!   yields exactly |BYDAY| instances in WKST order.
//!
//! Both are verified against forward iteration by `tests/access.rs`.

// ADR-0061: no silent narrowing or sign change in the walks; a cast that
// is justified carries an `#[allow]` with its reason.
#![deny(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::civil::{Date, DateTime, Weekday};
use crate::plan::{GapPolicy, MAX_YEAR, Plan};
use crate::range::{EndReason, MAX_CIVIL};
use crate::rule::Freq;
use crate::value::{Kind, Occurrence};
use alloc::vec::Vec;

fn time_is_dtstart(p: &Plan, hours: bool, minutes: bool) -> bool {
    let s = &p.spec;
    let st = s.start;
    (!hours || s.hours == [st.hour])
        && (!minutes || s.minutes == [st.minute])
        && s.seconds == [st.second]
}

fn zone_ok(p: &Plan, sub_daily: bool) -> bool {
    match p.kind {
        Kind::Zoned(_) => !sub_daily && p.gap == GapPolicy::Shift,
        _ => true,
    }
}

/// `Some(result)` when a closed form applies, `None` otherwise. The result
/// is the instance, or why the set ends before it (ADR-0052).
pub(crate) fn nth_uniform(p: &Plan, n: u64) -> Option<Result<Occurrence, EndReason>> {
    // ADR-0061 (B3): COUNT ends the set at instance COUNT only when that
    // many instances fit in the range. The reason is whichever ends the set
    // first, as forward iteration reports it, so it is decided by the last
    // instance COUNT allows, not by comparing `n` with COUNT alone.
    if let Some(cnt) = p.count {
        let cnt = u64::from(cnt);
        if n >= cnt {
            return Some(match nth_uncounted(p, cnt - 1)? {
                Ok(_) => Err(EndReason::Count),
                Err(why) => Err(why),
            });
        }
    }
    nth_uncounted(p, n)
}

/// [`nth_uniform`] without COUNT: the instance at `n`, or why the set ends
/// before it.
fn nth_uncounted(p: &Plan, n: u64) -> Option<Result<Occurrence, EndReason>> {
    let s = &p.spec;
    // ADR-0052: the closed forms work in Gregorian civil time. An RSCALE
    // calendar can run out of years before the Gregorian range does (the
    // Buddhist calendar's year 9999 ends in Gregorian 9456), so those rules
    // take the iterator, which stops at the calendar's own range end. Found
    // by the range_end fuzz target (fuzz/seeds/range_end/crash-buddhist-daily).
    if p.start_out_of_range || !s.cal.is_native_gregorian() {
        return None;
    }
    let no_days = s.by_day.is_empty()
        && s.by_month.is_empty()
        && s.by_month_day.is_empty()
        && s.by_year_day.is_empty()
        && s.by_week_no.is_empty()
        && s.by_set_pos.is_empty();
    let civil: Option<i64> = match s.freq {
        Freq::Secondly | Freq::Minutely | Freq::Hourly | Freq::Daily => {
            let (unit, times_ok) = match s.freq {
                Freq::Secondly => (
                    1,
                    s.hours.is_empty() && s.minutes.is_empty() && s.seconds.is_empty(),
                ),
                Freq::Minutely => (
                    60,
                    s.hours.is_empty() && s.minutes.is_empty() && time_is_dtstart(p, false, false),
                ),
                Freq::Hourly => (3600, s.hours.is_empty() && time_is_dtstart(p, false, true)),
                _ => (86_400, time_is_dtstart(p, true, true)),
            };
            if !no_days || !times_ok || !zone_ok(p, s.freq != Freq::Daily) {
                return None;
            }
            // ADR-0060 (F2): every step is checked; an index whose instance would lie
            // past i64 (or past the range, below) is the range end, never
            // a wrapped value.
            i64::try_from(n)
                .ok()
                .and_then(|n| s.interval.checked_mul(unit)?.checked_mul(n))
                .and_then(|d| s.start.civil_seconds().checked_add(d))
        }
        Freq::Weekly => {
            let plain_byday = !s.by_day.is_empty() && s.by_day.iter().all(|d| d.ordinal.is_none());
            let others = s.by_month.is_empty()
                && s.by_month_day.is_empty()
                && s.by_year_day.is_empty()
                && s.by_week_no.is_empty()
                && s.by_set_pos.is_empty();
            if !plain_byday || !others || !time_is_dtstart(p, true, true) || !zone_ok(p, false) {
                return None;
            }
            let d0 = s.start.date.days();
            let ws0 = d0 - (Weekday::from_index(d0 + 3).index() - s.wkst.index()).rem_euclid(7);
            let mut offs: Vec<i64> = s
                .by_day
                .iter()
                .map(|e| (e.weekday.index() - s.wkst.index()).rem_euclid(7))
                .collect();
            offs.sort_unstable();
            offs.dedup();
            // Week 0: DTSTART, then the BYDAY days after it.
            let mut first: Vec<i64> = alloc::vec![d0];
            first.extend(offs.iter().map(|o| ws0 + o).filter(|z| *z > d0));
            // ADR-0060: checked arithmetic throughout; `n` may be up to u64::MAX.
            let t = s.start.civil_seconds() - d0 * 86_400;
            let day = match usize::try_from(n).ok().and_then(|i| first.get(i)) {
                Some(&z) => Some(z),
                None => {
                    let k = offs.len() as u64;
                    let m = n - first.len() as u64;
                    let weeks = i64::try_from(1 + m / k).ok();
                    let off = usize::try_from(m % k)
                        .ok()
                        .and_then(|i| offs.get(i))
                        .copied();
                    weeks
                        .and_then(|w| w.checked_mul(7)?.checked_mul(s.interval))
                        .and_then(|d| ws0.checked_add(d)?.checked_add(off?))
                }
            };
            day.and_then(|z| z.checked_mul(86_400)?.checked_add(t))
        }
        _ => return None,
    };
    // Past the supported range: the set ended there, unless an UNTIL inside
    // the range ended it first.
    let range_end = || {
        Err(if p.until_key.is_some_and(|u| u <= p.range_end_key()) {
            EndReason::Until
        } else {
            EndReason::RangeEnd
        })
    };
    let Some(c) = civil else {
        return Some(range_end());
    };
    // ADR-0060: compare before converting; from_civil_seconds wraps the year into
    // i32 for values far past the range.
    if c > MAX_CIVIL.civil_seconds() {
        return Some(range_end());
    }
    let dt = DateTime::from_civil_seconds(c);
    if dt.date.year > MAX_YEAR || Date::new(dt.date.year, dt.date.month, dt.date.day).is_none() {
        return Some(range_end());
    }
    let occ = if n == 0 {
        p.dtstart.clone()
    } else {
        match p.materialize(dt) {
            Ok(Some(o)) => o,
            // A gap-skipped instance cannot occur: zone_ok requires Shift.
            Ok(None) => return None,
            // ADR-0052: materialize fails only past jiff's largest instant.
            Err(_) => return Some(range_end()),
        }
    };
    if n != 0 && p.until_key.is_some_and(|u| occ.key() > u) {
        return Some(Err(EndReason::Until));
    }
    Some(Ok(occ))
}

/// The number of instances in periods `0..k0` of a uniform rule, COUNT
/// aside (ADR-0063, B6): one per period for U1, and for U2 the first
/// week's list then |BYDAY| per week. `None` when no closed form applies.
pub(crate) fn instances_before_period(p: &Plan, k0: i64) -> Option<u64> {
    nth_uncounted(p, 0)?.ok()?;
    let k0 = u64::try_from(k0).ok()?;
    if p.spec.freq != Freq::Weekly {
        return Some(k0);
    }
    if k0 == 0 {
        return Some(0);
    }
    let s = &p.spec;
    let d0 = s.start.date.days();
    let ws0 = d0 - (Weekday::from_index(d0 + 3).index() - s.wkst.index()).rem_euclid(7);
    let mut offs: Vec<i64> = s
        .by_day
        .iter()
        .map(|e| (e.weekday.index() - s.wkst.index()).rem_euclid(7))
        .collect();
    offs.sort_unstable();
    offs.dedup();
    let first = 1 + offs.iter().filter(|o| ws0 + **o > d0).count();
    let per_week = u64::try_from(offs.len()).ok()?;
    u64::try_from(first)
        .ok()?
        .checked_add(per_week.checked_mul(k0 - 1)?)
}
