// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Closed-form `nth` for uniform rules (ADR-0036).
//!
//! A rule is *uniform* when every period yields the same number of
//! instances, none is ever dropped (no invalid dates, no DST-gap Skip, no
//! fold collapsing distinct candidates) and none is ever duplicated. Only
//! three shapes are recognised; everything else uses forward iteration.
//!
//! * U1: FREQ in {SECONDLY, MINUTELY, HOURLY, DAILY} with no BYxxx part
//!   other than the time fields DTSTART supplies. Instance `n` is DTSTART
//!   plus `n x INTERVAL` units of civil time. Zoned DTSTART is allowed only
//!   for DAILY under the Shift gap policy: each civil day then yields
//!   exactly one instant, and distinct days give strictly increasing
//!   instants (a gap shift moves an instance later within its own day by
//!   less than a day). That holds only while the zone skips no whole day: a
//!   gap of 24 hours or more (Pacific/Apia, 2011-12-30) merges two days, so
//!   the closed forms check the zone's transitions up to the answer and
//!   fall back to iteration when one is found (end-state amendment, found
//!   by the independent oracle). Sub-daily zoned rules are excluded because
//!   a fold maps two civil times to one walk position and a gap can merge
//!   two.
//! * U2: FREQ=WEEKLY with a plain (ordinal-free) BYDAY and no other BYxxx
//!   part, same zone condition as DAILY. The first week is listed
//!   explicitly (DTSTART is always instance 0, ADR-0009); every later week
//!   yields exactly |BYDAY| instances in WKST order.
//!
//! * U3 (end state, build step 3): FREQ=DAILY with a plain BYDAY and no
//!   other BYxxx part, same zone condition. DTSTART is instance 0; period
//!   `k` hits when day `d0 + k x INTERVAL` has a listed weekday, which
//!   repeats every 7 periods (every period when INTERVAL is a multiple of
//!   7), so instance `n` is found by cycle arithmetic
//!   (`kernels::daily_byday_day`).
//!
//! * U4 (end state, build step 3b): FREQ=MONTHLY whose BYMONTHDAY values
//!   (or DTSTART's day, when there is no day part) all lie in 1..=28, with
//!   no other BYxxx part, same zone condition. Every month has those days,
//!   so every period after the first yields exactly |BYMONTHDAY| instances
//!   in day order; the first period yields DTSTART and the listed days
//!   after it.
//!
//! All four are verified against forward iteration by `tests/access.rs`
//! and against the independent oracle (`tests/independent_oracle/`).

// ADR-0061: no silent narrowing or sign change in the walks; a cast that
// is justified carries an `#[allow]` with its reason.
#![deny(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::calendar::MonthId;
use crate::civil::{Date, DateTime, Weekday};
use crate::cursor::Gen;
use crate::kernels::{self, Skip};
use crate::plan::{GapPolicy, MAX_YEAR, Plan, Spec};
use crate::range::{EndReason, MAX_CIVIL};
use crate::rule::Freq;
use crate::value::{Kind, Occurrence};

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

/// ADR-0036 (amended in the end state): the DAILY and WEEKLY closed forms
/// assume every civil day gives its own instant. A gap of a day or more
/// (a skipped calendar day: Pacific/Apia and Pacific/Fakaofo on
/// 2011-12-30, Kwajalein in 1993, or a VTIMEZONE that defines one) shifts
/// one day's instance onto the next day's, and the two are one member.
/// True when no transition of a zoned DTSTART's zone in `[from, to]` (Unix
/// seconds) opens such a gap. Cost: one step per transition in the window.
/// Found by the independent oracle (tests/independent_oracle/).
fn no_day_long_gap(p: &Plan, from: i64, to: i64) -> bool {
    let Kind::Zoned(tz) = &p.kind else {
        return true;
    };
    let Ok(start) = jiff::Timestamp::from_second(from.saturating_sub(1)) else {
        return false;
    };
    for tr in tz.following(start) {
        let t = tr.timestamp().as_second();
        if t > to {
            return true;
        }
        let Ok(just_before) = jiff::Timestamp::from_second(t - 1) else {
            return false;
        };
        let jump =
            i64::from(tr.offset().seconds()) - i64::from(tz.to_offset(just_before).seconds());
        if jump >= 86_400 {
            return false;
        }
    }
    true
}

/// `Some(result)` when a closed form applies, `None` otherwise. The result
/// is the instance, or why the set ends before it (ADR-0052).
pub(crate) fn nth_uniform(p: &Plan, n: u64) -> Option<Result<Occurrence, EndReason>> {
    // End state, build step 4: closed forms assume the default semantics.
    if !p.closed_forms_ok() {
        return None;
    }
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
        // End state, build step 3 (ADR-0036 tier 1): DAILY with a plain
        // BYDAY and nothing else. DTSTART is instance 0 (ADR-0009); the
        // later instances follow the weekday cycle of the period days,
        // proved by the Kani harness `daily_byday_closed_form_is_exact`.
        Freq::Daily if daily_plain_byday(s) => {
            if !time_is_dtstart(p, true, true) || !zone_ok(p, false) {
                return None;
            }
            let d0 = s.start.date.days();
            let mask = weekday_index_mask(s);
            if kernels::daily_byday_cycle(d0, s.interval, mask).0 == 0 {
                // No period ever hits: forward iteration reports the end.
                return None;
            }
            let t = s.start.civil_seconds() - d0 * 86_400;
            let day = match n {
                0 => Some(d0),
                n => kernels::daily_byday_day(d0, s.interval, mask, n - 1),
            };
            day.and_then(|z| z.checked_mul(86_400)?.checked_add(t))
        }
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
            let mask = weekday_mask(s);
            // Week 0: DTSTART, then the BYDAY days after it (the offsets
            // above DTSTART's). End state, build step 3: a bitmask, no Vec.
            let after = first_week_after_mask(mask, d0 - ws0);
            let first_len = 1 + u64::from(after.count_ones());
            // ADR-0060: checked arithmetic throughout; `n` may be up to u64::MAX.
            let t = s.start.civil_seconds() - d0 * 86_400;
            let day = if n == 0 {
                Some(d0)
            } else if n < first_len {
                u32::try_from(n - 1)
                    .ok()
                    .and_then(|i| kernels::nth_offset(after, i))
                    .map(|o| ws0 + o)
            } else {
                // Past the first week: the arithmetic proved by the Kani
                // harness `weekly_closed_form_is_exact` (kernels.rs).
                kernels::weekly_day_after_first_week(ws0, s.interval, mask, n - first_len)
            };
            day.and_then(|z| z.checked_mul(86_400)?.checked_add(t))
        }
        Freq::Monthly if monthly_day_mask(s).is_some() => {
            let mask = monthly_day_mask(s)?;
            if !time_is_dtstart(p, true, true) || !zone_ok(p, false) {
                return None;
            }
            let (first, per) = monthly_counts(s, mask);
            let t = s.start.civil_seconds() - s.start.date.days() * 86_400;
            let day = if n == 0 {
                Some(s.start.date.days())
            } else if n < first {
                // The listed days after DTSTART's, in DTSTART's month.
                let after = days_after(mask, s.start.date.day);
                u32::try_from(n - 1)
                    .ok()
                    .and_then(|i| nth_set_bit(after, i))
                    .and_then(|d| month_day(s, 0, d))
            } else {
                let j = n - first;
                // `per` >= 1: the mask is not empty.
                let k = (j / per).checked_add(1);
                let i = u32::try_from(j % per).ok();
                match (k, i) {
                    (Some(k), Some(i)) => nth_set_bit(mask, i).and_then(|d| month_day(s, k, d)),
                    _ => None,
                }
            };
            day.and_then(|z| z.checked_mul(86_400)?.checked_add(t))
        }
        // End state, build step 3c: the period forms (constant-count
        // MONTHLY and YEARLY shapes).
        Freq::Monthly | Freq::Yearly => period_form(p, n)?,
    };
    finish(p, n, civil)
}

/// The common end of the closed forms: instance `n` at civil time `civil`
/// (`None` past the supported range) as forward iteration reports it, with
/// the range, a skipped calendar day and UNTIL checked.
fn finish(p: &Plan, n: u64, civil: Option<i64>) -> Option<Result<Occurrence, EndReason>> {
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
    // ADR-0036 (amended): a skipped calendar day before this instance
    // merges two days; forward iteration counts that correctly.
    if !no_day_long_gap(p, p.dtstart_key, occ.key()) {
        return None;
    }
    if n != 0 && p.until_key.is_some_and(|u| occ.key() > u) {
        return Some(Err(EndReason::Until));
    }
    Some(Ok(occ))
}

/// The number of instances in periods `0..k0` of a uniform rule, COUNT
/// aside (ADR-0063, B6): one per period for U1, and for U2 the first
/// week's list then |BYDAY| per week. `None` when no closed form applies.
pub(crate) fn instances_before_period(p: &Plan, k0: i64) -> Option<u64> {
    if !p.closed_forms_ok() {
        return None;
    }
    nth_uncounted(p, 0)?.ok()?;
    // ADR-0036 (amended): no skipped calendar day before period k0 (its
    // last day, as a civil bound read as UTC plus a day for any offset).
    let days = match p.spec.freq {
        Freq::Weekly => 7,
        // An upper bound on a month's days (U4 and the period forms).
        Freq::Monthly => 31,
        // A year's (the period forms).
        Freq::Yearly => 366,
        _ => 1,
    };
    let end = k0
        .checked_add(1)
        .and_then(|k| k.checked_mul(p.spec.interval)?.checked_mul(days * 86_400))
        .and_then(|d| {
            p.spec
                .start
                .civil_seconds()
                .checked_add(d)?
                .checked_add(2 * 86_400)
        })?;
    if !no_day_long_gap(p, p.dtstart_key, end) {
        return None;
    }
    let k0 = u64::try_from(k0).ok()?;
    let s = &p.spec;
    if s.freq == Freq::Daily && daily_plain_byday(s) {
        // DTSTART in period 0, then the hits of periods 1..k0.
        if k0 == 0 {
            return Some(0);
        }
        let d0 = s.start.date.days();
        return kernels::daily_byday_hits_through(d0, s.interval, weekday_index_mask(s), k0 - 1)?
            .checked_add(1);
    }
    if matches!(s.freq, Freq::Monthly | Freq::Yearly) && monthly_day_mask(s).is_none() {
        // End state, build step 3c: the period forms.
        if k0 == 0 {
            return Some(0);
        }
        return period_form_before(p, k0);
    }
    if s.freq == Freq::Monthly {
        // U4: the first month's list, then |BYMONTHDAY| per month.
        if k0 == 0 {
            return Some(0);
        }
        let (first, per) = monthly_counts(s, monthly_day_mask(s)?);
        return (k0 - 1).checked_mul(per)?.checked_add(first);
    }
    if s.freq != Freq::Weekly {
        return Some(k0);
    }
    if k0 == 0 {
        return Some(0);
    }
    let d0 = s.start.date.days();
    let ws0 = d0 - (Weekday::from_index(d0 + 3).index() - s.wkst.index()).rem_euclid(7);
    let mask = weekday_mask(s);
    let first = 1 + u64::from(first_week_after_mask(mask, d0 - ws0).count_ones());
    kernels::weekly_instances_before_week(first, mask, k0)
}

/// The offsets of `mask` above `off0` (DTSTART's offset from the week
/// start, 0..=6): the first week's BYDAY days after DTSTART.
fn first_week_after_mask(mask: u8, off0: i64) -> u8 {
    let keep_from = u32::try_from(off0 + 1).unwrap_or(7).min(7);
    // keep_from <= 7, so the low bits fit in a u8.
    mask & !u8::try_from((1u16 << keep_from) - 1).unwrap_or(u8::MAX)
}

/// DAILY with an ordinal-free BYDAY and no other day part, BYSETPOS or
/// time list beyond DTSTART's (checked by the caller).
fn daily_plain_byday(s: &crate::plan::Spec) -> bool {
    !s.by_day.is_empty()
        && s.by_day.iter().all(|d| d.ordinal.is_none())
        && s.by_month.is_empty()
        && s.by_month_day.is_empty()
        && s.by_year_day.is_empty()
        && s.by_week_no.is_empty()
        && s.by_set_pos.is_empty()
}

/// The BYDAY weekdays as a bitmask by weekday index (bit 0 = Monday).
fn weekday_index_mask(s: &crate::plan::Spec) -> u8 {
    s.by_day.iter().fold(0, |m, e| {
        m | 1u8 << u32::try_from(e.weekday.index()).unwrap_or(0)
    })
}

/// The BYDAY weekdays of a WEEKLY rule as offsets from WKST (a bitmask,
/// `kernels::weekday_offset_mask`).
fn weekday_mask(s: &crate::plan::Spec) -> u8 {
    s.by_day.iter().fold(0, |m, e| {
        m | kernels::weekday_offset_mask(e.weekday.index(), s.wkst.index())
    })
}

/// U4: the BYMONTHDAY days of a MONTHLY rule as a bitmask (bit `d` = day
/// `d`), when every value lies in 1..=28 and there is no other day part,
/// BYMONTH or BYSETPOS. `None` otherwise. Plan::new fills BYMONTHDAY with
/// DTSTART's day when the rule has no day part.
fn monthly_day_mask(s: &crate::plan::Spec) -> Option<u32> {
    let others = s.by_day.is_empty()
        && s.by_month.is_empty()
        && s.by_year_day.is_empty()
        && s.by_week_no.is_empty()
        && s.by_set_pos.is_empty();
    if !others || s.by_month_day.is_empty() {
        return None;
    }
    s.by_month_day.iter().try_fold(0u32, |m, &d| {
        let d = u32::try_from(d).ok().filter(|d| (1..=28).contains(d))?;
        Some(m | 1 << d)
    })
}

/// U4: instances in the first period (DTSTART and the listed days after
/// its day) and in every later period.
fn monthly_counts(s: &crate::plan::Spec, mask: u32) -> (u64, u64) {
    let after = days_after(mask, s.start.date.day);
    (
        1 + u64::from(after.count_ones()),
        u64::from(mask.count_ones()),
    )
}

/// The days of `mask` after `day` (1..=31).
fn days_after(mask: u32, day: u8) -> u32 {
    // Bits 0..=day cleared; computed in u64 so that day 31 does not shift
    // out of range.
    let low = (2u64 << day) - 1;
    mask & !u32::try_from(low).unwrap_or(u32::MAX)
}

/// The position of the `i`-th set bit of `mask` (0-based), if any.
fn nth_set_bit(mut mask: u32, i: u32) -> Option<u32> {
    for _ in 0..i {
        if mask == 0 {
            return None;
        }
        mask &= mask - 1;
    }
    (mask != 0).then(|| mask.trailing_zeros())
}

/// U4: the day number of day `d` (1..=28) in period `k` (the month
/// `k x INTERVAL` months after DTSTART's). `None` past the supported range.
fn month_day(s: &crate::plan::Spec, k: u64, d: u32) -> Option<i64> {
    let m0 = i64::from(s.start.date.year) * 12 + i64::from(s.start.date.month) - 1;
    let m = i64::try_from(k)
        .ok()?
        .checked_mul(s.interval)?
        .checked_add(m0)?;
    let year = i32::try_from(m.div_euclid(12)).ok()?;
    if year > MAX_YEAR {
        return None;
    }
    let month = u8::try_from(m.rem_euclid(12) + 1).ok()?;
    Some(Date::new(year, month, u8::try_from(d).ok()?)?.days())
}

/// The closed form that answers `nth` for one rule (end state, build step
/// 3c), for `RecurrenceSet::access_form`: `"U1"` to `"U4"` and the
/// `"T1-..."` period forms (Tier 1), `"CYCLE"` (Tier 2), or `None` when
/// `nth` walks (Tier 3).
pub(crate) fn form_name(p: &Plan) -> Option<&'static str> {
    if !p.closed_forms_ok() {
        return None;
    }
    if nth_uncounted(p, 0).is_none() {
        // Tier 2, or the walk.
        return cycle_applies(p).then_some("CYCLE");
    }
    let s = &p.spec;
    Some(match s.freq {
        Freq::Daily if daily_plain_byday(s) => "U3",
        Freq::Secondly | Freq::Minutely | Freq::Hourly | Freq::Daily => "U1",
        Freq::Weekly => "U2",
        Freq::Monthly if monthly_day_mask(s).is_some() => "U4",
        Freq::Monthly | Freq::Yearly => match period_shape(s)? {
            PeriodShape::Monthly => "T1-MONTHLY",
            PeriodShape::MonthlySetPos => "T1-MONTHLY-SETPOS",
            PeriodShape::Yearly => "T1-YEARLY",
            PeriodShape::YearDay => "T1-YEARDAY",
        },
    })
}

// ---- Tier 1, constant-count periods (end state, build step 3c) ----------

/// The MONTHLY and YEARLY shapes the period forms take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PeriodShape {
    /// FREQ=MONTHLY with BYDAY and/or BYMONTHDAY (not U4), no BYMONTH,
    /// BYYEARDAY, BYWEEKNO or BYSETPOS.
    Monthly,
    /// The same with BYSETPOS (applied to each month's candidates).
    MonthlySetPos,
    /// FREQ=YEARLY with no BYYEARDAY, BYWEEKNO or BYSETPOS (BYMONTH,
    /// BYMONTHDAY and BYDAY in any combination, or DTSTART's month and day).
    Yearly,
    /// FREQ=YEARLY with BYYEARDAY, no BYWEEKNO or BYSETPOS.
    YearDay,
}

/// The period form a rule's day parts allow, before the count is proved
/// constant ([`constant_per_period`]); `None` for any other shape.
fn period_shape(s: &Spec) -> Option<PeriodShape> {
    if !s.cal.is_native_gregorian() || s.skip != Skip::Omit || !s.by_week_no.is_empty() {
        return None;
    }
    match s.freq {
        Freq::Monthly
            if monthly_day_mask(s).is_none()
                && s.by_month.is_empty()
                && s.by_year_day.is_empty() =>
        {
            Some(if s.by_set_pos.is_empty() {
                PeriodShape::Monthly
            } else {
                PeriodShape::MonthlySetPos
            })
        }
        Freq::Yearly if s.by_set_pos.is_empty() => Some(if s.by_year_day.is_empty() {
            PeriodShape::Yearly
        } else {
            PeriodShape::YearDay
        }),
        _ => None,
    }
}

/// The number of candidates in every period of a rule of a
/// [`period_shape`], when it is the same for every period; `None`
/// otherwise.
///
/// Proof. With native Gregorian days, no SKIP and no BYWEEKNO, the
/// candidate days of a MONTHLY period with no BYMONTH depend only on the
/// month's shape: its length (28 to 31) and the weekday of its first day;
/// BYSETPOS then picks by rank from those days, so the picks too. Those of
/// a YEARLY period depend only on the year's shape: leap or not, and the
/// weekday of 1 January (BYMONTH, BYMONTHDAY, BYDAY in the month or the
/// year and BYYEARDAY are all fixed by it). Months of all 28 shapes and
/// years of all 14 occur in 2000 to 2027 (February has 29 days in 2000,
/// 2004, ..., 2024, whose first weekdays are all seven). The engine's own
/// period builder ([`Gen::probe_len`]) is run on one month or year of each
/// shape, and the count is constant when the counts agree. The caller also
/// checks the count of the one period it builds.
fn constant_per_period(p: &Plan, g: &mut Gen) -> Option<u64> {
    let shape = period_shape(&p.spec)?;
    let yearly = matches!(shape, PeriodShape::Yearly | PeriodShape::YearDay);
    let mut seen: u32 = 0;
    let mut count = None;
    for y in 2000..2028 {
        for m in 1..=12u8 {
            let first = Date::new(y, m, 1)?;
            let bit = if yearly {
                if m != 1 {
                    continue;
                }
                i64::from(crate::civil::is_leap(y)) * 7 + first.weekday().index()
            } else {
                let dim = i64::from(crate::civil::days_in_month(y, m));
                (dim - 28) * 7 + first.weekday().index()
            };
            let bit = 1u32 << u32::try_from(bit).ok()?;
            if seen & bit != 0 {
                continue;
            }
            seen |= bit;
            let c = if yearly {
                g.probe_len(y, None).ok()?
            } else {
                g.probe_len(y, Some(MonthId::new(m))).ok()?
            };
            if *count.get_or_insert(c) != c {
                return None;
            }
        }
    }
    // Every shape probed, and at least one candidate per period.
    let all = if yearly { (1 << 14) - 1 } else { (1 << 28) - 1 };
    (seen == all).then_some(count?).filter(|&c| c > 0)
}

/// Tier 1 (end state, build step 3c): instance `n` of a MONTHLY or YEARLY
/// rule whose periods all hold [`constant_per_period`] candidates, as a
/// civil time. DTSTART is instance 0 (ADR-0009); period 0's candidates on
/// later days follow; instance `n` past those lies in period `1 + j / per`
/// at rank `j % per`, and only that period is built (`Gen::period`).
/// `None` when the form does not apply; `Some(None)` past the supported
/// range. DTSTART's time alone (one candidate per day, so ranks are day
/// order) and the zone conditions of U1 DAILY are required, as for U4.
fn period_form(p: &Plan, n: u64) -> Option<Option<i64>> {
    let s = &p.spec;
    if !time_is_dtstart(p, true, true) || !zone_ok(p, false) {
        return None;
    }
    // One generator for the proof and the periods; its BYSETPOS buffer is
    // reserved once (the only allocation, for a rule with BYSETPOS).
    let mut g = Gen::new(p.clone()).reserve_picks();
    let per = constant_per_period(p, &mut g)?;
    let p0 = g.period(0).ok()?;
    let from = p0
        .candidates
        .first_at_or_after(s, (s.start.date.days() + 1) * 86_400);
    let f0 = p0.candidates.len(s) - from;
    if n == 0 {
        return Some(Some(s.start.civil_seconds()));
    }
    if n <= f0 {
        return Some(Some(p0.candidates.get(s, from + n - 1).civil_seconds()));
    }
    let j = n - 1 - f0;
    // The BYSETPOS buffer goes back for the next period.
    g.recycle(p0.candidates);
    let Some(k) = i64::try_from(j / per).ok().and_then(|k| k.checked_add(1)) else {
        return Some(None);
    };
    let Ok(pk) = g.period(k) else {
        return Some(None);
    };
    if pk.candidates.len(s) != per {
        // Not reached when the proof holds; iteration answers instead.
        return None;
    }
    Some(Some(pk.candidates.get(s, j % per).civil_seconds()))
}

/// [`period_form`]'s instances before period `k0 >= 1`: DTSTART, period
/// 0's candidates on later days, then `per` for each period in between.
fn period_form_before(p: &Plan, k0: u64) -> Option<u64> {
    let s = &p.spec;
    if !time_is_dtstart(p, true, true) || !zone_ok(p, false) {
        return None;
    }
    let mut g = Gen::new(p.clone()).reserve_picks();
    let per = constant_per_period(p, &mut g)?;
    let p0 = g.period(0).ok()?;
    let f0 = p0.candidates.len(s)
        - p0.candidates
            .first_at_or_after(s, (s.start.date.days() + 1) * 86_400);
    (k0 - 1).checked_mul(per)?.checked_add(f0)?.checked_add(1)
}

// ---- Tier 2, the 400-year cycle (end state, build step 3c) --------------

/// Periods in one cycle of a rule's candidates and the cycle's length in
/// days. The Gregorian calendar repeats every 146,097 days (400 years,
/// exactly 20,871 weeks, 4,800 months), weekdays included, so the
/// candidates of periods `k` and `k + L` are the same civil times `D` days
/// apart once `L` periods span a whole number of 400-year cycles: `L` is
/// the smallest such count for the rule's FREQ and INTERVAL.
fn cycle(s: &Spec) -> Option<(i64, i64)> {
    let gcd = |mut a: i64, mut b: i64| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let (unit_per_cycle, unit_days) = match s.freq {
        Freq::Yearly => (400, None),
        Freq::Monthly => (4_800, None),
        Freq::Weekly => (20_871, Some(7)),
        Freq::Daily => (146_097, Some(1)),
        _ => return None,
    };
    let i = s.interval;
    let l = unit_per_cycle / gcd(unit_per_cycle, i);
    // L x INTERVAL units are a whole number of cycles.
    let cycles = l.checked_mul(i)? / unit_per_cycle;
    let d = match unit_days {
        Some(u) => l.checked_mul(i)?.checked_mul(u)?,
        None => cycles.checked_mul(146_097)?,
    };
    Some((l, d))
}

/// Whether [`nth_cycle`] applies to the rule: native Gregorian, FREQ of
/// DAILY or coarser, no SKIP, no UNTIL (a rule with UNTIL ends where the
/// walk stops anyway; jumping past it would only cost a cycle), and for a
/// zoned DTSTART the conditions of the Tier 1 forms (DTSTART's time alone,
/// Shift), so that candidates in civil order are members in order.
pub(crate) fn cycle_applies(p: &Plan) -> bool {
    let s = &p.spec;
    if !p.closed_forms_ok()
        || p.start_out_of_range
        || !s.cal.is_native_gregorian()
        || s.skip != Skip::Omit
        || p.until_key.is_some()
    {
        return false;
    }
    if matches!(p.kind, Kind::Zoned(_)) && (!time_is_dtstart(p, true, true) || !zone_ok(p, false)) {
        return false;
    }
    cycle(s).is_some()
}

/// Tier 2 (end state, build step 3c): instance `n` of a rule
/// [`cycle_applies`] to, for `n` below COUNT (the caller answers the rest
/// from COUNT). The periods after period 0 are visited in order, each
/// charged to the step budget as the walk charges it (one step per period,
/// or one per candidate when that is more; the period that holds the
/// answer only up to the answer), counting candidates; an instance inside
/// the first cycle is answered there, as the walk would. Past it, with `C`
/// candidates per cycle, instance `n` lies `q = j / C` cycles later than
/// rank `j % C` of the first cycle, which a second pass finds; its civil
/// time is shifted by `q x D` days. The walk to the same instance passes
/// the first cycle whole and then the same periods of a later cycle, so
/// the charge never exceeds the walk's (DAILY and coarser have no
/// multi-period skip), and it is at most two cycles of periods (292,194 for
/// DAILY) however large `n` is.
///
/// `None` when it does not apply, a cycle holds no candidate, a period
/// cannot be built, or the budget ran out (the caller's walk then reports
/// the end or the budget). In the empty-cycle case the cycle already
/// charged is paid again by the walk's own proof of exhaustion, so that
/// call costs at most about twice the walk's.
pub(crate) fn nth_cycle(p: &Plan, n: u64) -> Option<Result<Occurrence, EndReason>> {
    if !cycle_applies(p) {
        return None;
    }
    let s = &p.spec;
    if n == 0 || p.count.is_some_and(|c| n >= u64::from(c)) || !cycle_applies(p) {
        return None;
    }
    let (l, d) = cycle(s)?;
    let mut g = Gen::new(p.clone()).reserve_picks();
    let p0 = g.period(0).ok()?;
    let len0 = p0.candidates.len(s);
    let from = p0
        .candidates
        .first_at_or_after(s, s.start.civil_seconds().checked_add(1)?);
    let f0 = len0 - from;
    // The period that holds the answer is charged only up to the answer,
    // as the walk charges it (one step per materialized candidate, at
    // least one per period); a period passed whole is charged whole.
    if !p.meter.charge(n.min(f0).max(1)) {
        return None;
    }
    if n <= f0 {
        return finish(
            p,
            n,
            Some(p0.candidates.get(s, from + n - 1).civil_seconds()),
        );
    }
    let j = n - 1 - f0;
    g.recycle(p0.candidates);
    // First pass: one cycle of periods, answering inside it.
    let mut c: u64 = 0;
    for k in 1..=l {
        let pk = g.period(k).ok()?;
        let len = pk.candidates.len(s);
        if !p.meter.charge(len.min(j - c + 1).max(1)) {
            return None;
        }
        if j - c < len {
            return finish(p, n, Some(pk.candidates.get(s, j - c).civil_seconds()));
        }
        // The BYSETPOS buffer goes back for the next period.
        g.recycle(pk.candidates);
        c = c.checked_add(len)?;
    }
    if c == 0 {
        // No candidate in a whole cycle: the walk reports the end.
        return None;
    }
    // Past the first cycle: rank `r` of the first cycle, `q` cycles later.
    let (q, mut r) = (j / c, j % c);
    let mut found = None;
    for k in 1..=l {
        let pk = g.period(k).ok()?;
        let len = pk.candidates.len(s);
        if !p.meter.charge(len.min(r + 1).max(1)) {
            return None;
        }
        if r < len {
            found = Some(pk.candidates.get(s, r).civil_seconds());
            break;
        }
        g.recycle(pk.candidates);
        r -= len;
    }
    // `found` is always set: the second pass visits the same periods.
    let found = found?;
    let civil = i64::try_from(q)
        .ok()
        .and_then(|q| q.checked_mul(d)?.checked_mul(86_400))
        .and_then(|sh| found.checked_add(sh));
    finish(p, n, civil)
}
