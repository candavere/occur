// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Small, isolated arithmetic kernels with Kani proof harnesses (ADR-0034).
//!
//! Only these functions are model-checked; the expanders that call them
//! are covered by tests, not proofs. Each kernel is pure and has no
//! dependencies, so `cargo kani` can verify it in isolation.

use crate::rule::Freq;

/// Gregorian leap-year rule.
pub const fn gregorian_is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Days in Gregorian month `m` (1..=12) of year `y`; 0 for other `m`.
pub const fn gregorian_days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if gregorian_is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Civil date validity (ADR-0008: invalid dates are omitted, never moved,
/// unless RFC 7529 SKIP says otherwise).
pub const fn gregorian_date_valid(y: i32, m: u8, d: u8) -> bool {
    m >= 1 && m <= 12 && d >= 1 && d <= gregorian_days_in_month(y, m)
}

/// Gregorian month index (months since year 0, January = 0) and back.
/// Used by the cursor to locate MONTHLY periods (ADR-0010, ADR-0036).
pub const fn month_index(y: i32, m: u8) -> i64 {
    y as i64 * 12 + m as i64 - 1
}

pub const fn month_from_index(i: i64) -> (i64, u8) {
    (i.div_euclid(12), (i.rem_euclid(12) + 1) as u8)
}

/// Where an RFC 7529 SKIP adjustment puts a day-of-month value `n`
/// (positive or negative, never 0) in a month of `dim` days (ADR-0031).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DayTarget {
    /// The value names day `d` of this month (1..=dim).
    InMonth(u8),
    /// SKIP=FORWARD past the end: the first day of the next month.
    NextMonthFirst,
    /// SKIP=BACKWARD before the start: the last day of the previous month.
    PrevMonthLast,
    /// SKIP=OMIT (or RFC 5545 without RSCALE): the value produces nothing.
    Omit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Skip {
    Omit,
    Backward,
    Forward,
}

/// RFC 7529 §4.1 day-of-month skip for one BYMONTHDAY value.
pub fn skip_day(n: i16, dim: u8, skip: Skip) -> DayTarget {
    let dim_i = dim as i16;
    // Position of the value counted from day 1; may be < 1 or > dim.
    let pos = if n > 0 { n } else { dim_i + 1 + n };
    if pos >= 1 && pos <= dim_i {
        return DayTarget::InMonth(pos as u8);
    }
    match (skip, pos > dim_i) {
        (Skip::Omit, _) => DayTarget::Omit,
        // Past the end of the month.
        (Skip::Forward, true) => DayTarget::NextMonthFirst,
        (Skip::Backward, true) => DayTarget::InMonth(dim),
        // Before the start of the month (negative value out of range).
        (Skip::Forward, false) => DayTarget::InMonth(1),
        (Skip::Backward, false) => DayTarget::PrevMonthLast,
    }
}

/// Number of consecutive periods that span 400 x INTERVAL Gregorian years,
/// whatever the INTERVAL (ADR-0010): a period is INTERVAL units long, so
/// 400 x INTERVAL years hold `units_per_400_years(freq)` periods.
pub const fn empty_period_limit(freq: Freq) -> u64 {
    const DAYS: u64 = 146_097;
    match freq {
        Freq::Yearly => 400,
        Freq::Monthly => 4_800,
        Freq::Weekly => DAYS / 7, // 20871
        Freq::Daily => DAYS,
        Freq::Hourly => DAYS * 24,
        Freq::Minutely => DAYS * 1_440,
        Freq::Secondly => DAYS * 86_400,
    }
}

/// True once `empty` consecutive periods without a civil candidate have
/// been seen (ADR-0010).
pub const fn exhausted(empty: u64, freq: Freq) -> bool {
    empty > empty_period_limit(freq)
}

/// For a sub-daily rule with no day-level BYxxx part, the civil candidates
/// of a period depend only on its start's time of day, which repeats every
/// `86400 / gcd(step, 86400)` periods (`step` = INTERVAL x unit seconds).
/// An empty run that long can never end (ADR-0010). Found by fuzzing:
/// FREQ=MINUTELY;INTERVAL=72;BYHOUR=4,16 never matches and the 400-year
/// limit alone took minutes to reach.
pub const fn time_of_day_cycle(step_seconds: u64) -> u64 {
    time_of_day_cycle_of_residue((step_seconds % 86_400) as u32) as u64
}

/// The cycle depends only on `step mod 86400`. 86400 = 2^7 x 3^3 x 5^2, so
/// the cycle is the product of p^(e - a) with a = min(e, multiplicity of p
/// in the residue). This uses only division by constants and at most 12
/// loop iterations, which keeps the Kani harness small (ADR-0034). The
/// unit test `time_of_day_cycle_is_minimal_for_every_residue` checks the
/// return-to-start and minimality properties for all 86400 residues.
pub const fn time_of_day_cycle_of_residue(mut r: u32) -> u32 {
    if r == 0 {
        return 1;
    }
    let mut c = 1u32;
    let mut k = 0;
    while k < 7 {
        if r.is_multiple_of(2) {
            r /= 2;
        } else {
            c *= 2;
        }
        k += 1;
    }
    k = 0;
    while k < 3 {
        if r.is_multiple_of(3) {
            r /= 3;
        } else {
            c *= 3;
        }
        k += 1;
    }
    k = 0;
    while k < 2 {
        if r.is_multiple_of(5) {
            r /= 5;
        } else {
            c *= 5;
        }
        k += 1;
    }
    c
}

/// Bitmask of the BYDAY weekdays of a WEEKLY rule as offsets from the
/// week start: bit `i` is set when the day `i` days after WKST is listed
/// (ADR-0049). Used by the closed-form `nth` (ADR-0036).
pub const fn weekday_offset_mask(weekday_index: i64, wkst_index: i64) -> u8 {
    1 << (weekday_index - wkst_index).rem_euclid(7)
}

/// The `i`th set bit (0-based, from bit 0) of a weekday-offset mask, or
/// `None` when the mask has `i` or fewer bits.
pub const fn nth_offset(mask: u8, i: u32) -> Option<i64> {
    let mut seen = 0;
    let mut b = 0;
    while b < 7 {
        if mask & (1 << b) != 0 {
            if seen == i {
                return Some(b as i64);
            }
            seen += 1;
        }
        b += 1;
    }
    None
}

/// Closed-form WEEKLY `nth` past the first week (ADR-0036, ADR-0049): the
/// day number of the `m`th instance (0-based) after the first week's, for
/// a rule with weekday offsets `mask` (from [`weekday_offset_mask`], not 0),
/// whose first week starts on day `ws0` and whose weeks are `interval`
/// weeks apart. Instance `m` lies in week `1 + m / k` and on the
/// `(m % k)`th listed offset, `k` = the number of offsets. `None` when the
/// day number would overflow `i64`.
const fn checked_mul_0_to_7(x: u64, d: u32) -> Option<u64> {
    match d {
        0 => Some(0),
        1 => Some(x),
        2 => x.checked_mul(2),
        3 => x.checked_mul(3),
        4 => x.checked_mul(4),
        5 => x.checked_mul(5),
        6 => x.checked_mul(6),
        _ => x.checked_mul(7),
    }
}

/// Split `n` by `1..=7` so callers use constant-divisor arithmetic.
const fn div_rem_1_to_7(n: u64, d: u32) -> (u64, u32) {
    match d {
        1 => (n, 0),
        2 => (n >> 1, (n & 1) as u32),
        3 => (n / 3, (n % 3) as u32),
        4 => (n >> 2, (n & 3) as u32),
        5 => (n / 5, (n % 5) as u32),
        6 => (n / 6, (n % 6) as u32),
        _ => (n / 7, (n % 7) as u32),
    }
}

pub fn weekly_day_after_first_week(ws0: i64, interval: i64, mask: u8, m: u64) -> Option<i64> {
    let k32 = mask.count_ones();
    if k32 == 0 {
        return None;
    }
    let (q, rem) = div_rem_1_to_7(m, k32);
    let week = i64::try_from(1 + q).ok()?;
    let off = nth_offset(mask, rem)?;
    let span = 7i64.checked_mul(interval)?;
    week.checked_mul(span)
        .and_then(|d| ws0.checked_add(d)?.checked_add(off))
}

/// The inverse count (ADR-0063, B6): instances before week `k0` (k0 >= 1)
/// when the first week holds `first` instances and each later week
/// `mask.count_ones()`. `None` on overflow.
pub fn weekly_instances_before_week(first: u64, mask: u8, k0: u64) -> Option<u64> {
    first.checked_add(checked_mul_0_to_7(k0.checked_sub(1)?, mask.count_ones())?)
}

/// Checks shared by the Kani harnesses and the unit tests: the closed-form
/// weekly arithmetic is exact. For instance `m` after the first week: it
/// lies in week `1 + m / k` on a listed offset, the next instance is
/// strictly later, and the first instance of week `w` is the one
/// [`weekly_instances_before_week`] counts to.
#[cfg(any(kani, test))]
pub(crate) fn check_weekly_closed_form(ws0: i64, interval: i64, mask: u8, m: u64, first: u64) {
    let k = mask.count_ones() as u64;
    if k == 0 {
        assert!(weekly_day_after_first_week(ws0, interval, mask, m).is_none());
        return;
    }
    let (Some(d), Some(next)) = (
        weekly_day_after_first_week(ws0, interval, mask, m),
        weekly_day_after_first_week(ws0, interval, mask, m + 1),
    ) else {
        return;
    };
    // Distances are taken as u64 (`abs_diff`): `d - ws0` is the checked
    // product `week x 7 x interval` plus an offset up to 6, so it can exceed
    // i64::MAX when ws0 < 0 (Kani counterexample of 2026-12-03: ws0 = -2,
    // interval = 31252369, mask = 0b110, m = 84321580656 gives
    // d = i64::MAX - 1, and `d - ws0` overflowed). It always fits u64.
    assert!(d > ws0);
    let span = 7 * interval as u64;
    let rel = d.abs_diff(ws0);
    let (q, rem) = div_rem_1_to_7(m, mask.count_ones());
    let w = 1 + q;
    let off = nth_offset(mask, rem).unwrap() as u64;
    // Exact decomposition (Euclidean uniqueness since 0 <= off < 7 <= span).
    assert!(off < 7 && off < span && rel == w * span + off);
    #[cfg(not(kani))]
    {
        assert!(rel / span == w);
        assert!(rel % span == off);
    }
    // Strictly increasing, and within one period of the previous instance.
    assert!(next > d);
    assert!(next.abs_diff(d) <= span);
    // The count of instances before week w = 1 + m / k, minus `first`, is
    // the index of the week's first instance; that instance is on the
    // lowest listed offset of week w.
    if let Some(before) = weekly_instances_before_week(first, mask, w) {
        let j = before - first;
        assert!(j == (w - 1) * k);
        assert!(j <= m && m < j + k);
        let start = weekly_day_after_first_week(ws0, interval, mask, j).unwrap();
        assert!(start > ws0);
        assert!(start.abs_diff(ws0) == w * span + nth_offset(mask, 0).unwrap() as u64);
    }
}

/// Checks shared by the Kani harnesses and the unit tests: the civil day
/// arithmetic is a bijection on the supported range and the 400-year
/// Gregorian cycle is exactly 146097 days (the super-cycle the access
/// tiers rely on).
#[cfg(any(kani, test))]
pub(crate) fn check_civil_day(z: i64) {
    use crate::civil::{civil_from_days, days_from_civil};
    let (y, m, d) = civil_from_days(z);
    assert!((1..=12).contains(&m));
    assert!(d >= 1 && d <= gregorian_days_in_month(y, m));
    assert!(days_from_civil(y, m, d) == z);
    // Successor: the next day number is the next calendar day.
    let (y2, m2, d2) = civil_from_days(z + 1);
    if d < gregorian_days_in_month(y, m) {
        assert!((y2, m2, d2) == (y, m, d + 1));
    } else if m < 12 {
        assert!((y2, m2, d2) == (y, m + 1, 1));
    } else {
        assert!((y2, m2, d2) == (y + 1, 1, 1));
    }
    // 400 Gregorian years are 146097 days, from any date.
    assert!(days_from_civil(y + 400, m, d) == z + 146_097);
}

/// Checks shared by the Kani harnesses and the unit tests: civil seconds
/// round-trip through `DateTime`.
#[cfg(any(kani, test))]
pub(crate) fn check_civil_seconds(s: i64) {
    let dt = crate::civil::DateTime::from_civil_seconds(s);
    assert!(dt.civil_seconds() == s);
    assert!(dt.hour() < 24 && dt.minute() < 60 && dt.second() < 60);
}

/// The time-of-day cycle is minimal (stronger than
/// `time_of_day_cycle_is_bounded`): c periods of residue r return to the
/// same time of day, and c / p periods do not, for every prime p of 86400
/// dividing c.
#[cfg(any(kani, test))]
pub(crate) fn check_time_of_day_cycle(r: u32) {
    let c = time_of_day_cycle_of_residue(r) as u64;
    let r = r as u64;
    assert!(86_400u64.is_multiple_of(c));
    assert!((c * r).is_multiple_of(86_400));
    for p in [2u64, 3, 5] {
        if c.is_multiple_of(p) {
            assert!(!((c / p) * r).is_multiple_of(86_400));
        }
    }
}

/// Weekday index (0 = Monday) of day number `z` (days since 1970-01-01,
/// a Thursday). Total on i64: the residue is taken before the +3 shift, so
/// a day number near i64::MAX (which `daily_byday_day` can return just
/// below its overflow check) no longer overflows (Kani counterexample of
/// 2026-12-03: d0 = 1, interval = 4294967294, mask = 127, j = 2^31 gives
/// day i64::MAX, and `z + 3` overflowed). Same value as `(z + 3) mod 7`
/// wherever that does not overflow.
pub const fn weekday_index_of_day(z: i64) -> i64 {
    (z.rem_euclid(7) + 3) % 7
}

/// Closed-form DAILY with a plain BYDAY (end state, build step 3; ADR-0036
/// tier 1). Period `k` of a rule starting on day `d0` is day
/// `d0 + k x interval`, and its weekday repeats every `c` periods (`c` = 1
/// when `interval` is a multiple of 7, otherwise 7, since 7 is prime).
/// Returns `(hits, c)`: bit `k - 1` of `hits` is set when period `k`
/// (1..=c) falls on a weekday of `mask` (bit `w` = weekday index `w`).
pub const fn daily_byday_cycle(d0: i64, interval: i64, mask: u8) -> (u8, u64) {
    let step = interval.rem_euclid(7);
    let c: i64 = if step == 0 { 1 } else { 7 };
    let mut day_mod = d0.rem_euclid(7);
    let mut hits = 0u8;
    let mut k = 1;
    while k <= c {
        day_mod += step;
        if day_mod >= 7 {
            day_mod -= 7;
        }
        let w = if day_mod >= 4 {
            day_mod - 4
        } else {
            day_mod + 3
        };
        if mask & (1 << w) != 0 {
            hits |= 1 << (k - 1);
        }
        k += 1;
    }
    (hits, c as u64)
}

/// The day of the `j`th (0-based) instance after period 0 of a DAILY rule
/// with plain BYDAY weekdays `mask`: it lies in cycle `j / m` on the
/// `(j % m)`th hit of the cycle, `m` = hits per cycle. `None` when no
/// period hits or the day would overflow `i64`.
pub fn daily_byday_day(d0: i64, interval: i64, mask: u8, j: u64) -> Option<i64> {
    let (hits, c) = daily_byday_cycle(d0, interval, mask);
    let m32 = hits.count_ones();
    if m32 == 0 {
        return None;
    }
    let (cyc, idx) = if j <= u32::MAX as u64 {
        let j32 = j as u32;
        let (q, r) = div_rem_1_to_7(j32 as u64, m32);
        (q, r)
    } else {
        div_rem_1_to_7(j, m32)
    };
    let off = nth_offset(hits, idx)? + 1;
    let k = i64::try_from(cyc)
        .ok()?
        .checked_mul(c as i64)?
        .checked_add(off)?;
    // `k x interval` is taken in u64 (both are positive): with d0 < 0 the
    // day can fit i64 while the product alone does not (Kani counterexample
    // of 2026-12-03: d0 = -4371586, interval = 1935682948, mask = 3,
    // j = 1361405366 is day 9223372036853640698, which `checked_mul` in i64
    // reported as None). `interval` is at least 1 (RFC 5545 INTERVAL).
    let step = u64::try_from(k)
        .ok()?
        .checked_mul(u64::try_from(interval).ok()?)?;
    d0.checked_add_unsigned(step)
}

/// Hits in periods `1..=k` given cycle bitmask `hits` and length `c` (1 or 7).
const fn daily_byday_hits_in_cycle(hits: u8, c: u64, k: u64) -> Option<u64> {
    let m32 = hits.count_ones();
    let (full, r) = if c == 1 {
        (k, 0u32)
    } else {
        div_rem_1_to_7(k, 7)
    };
    let partial = (hits & ((1u16 << r) - 1) as u8).count_ones() as u64;
    match checked_mul_0_to_7(full, m32) {
        Some(v) => v.checked_add(partial),
        None => None,
    }
}

/// The inverse count (ADR-0063, B6): instances in periods `1..=k` of that
/// rule. `None` on overflow.
pub fn daily_byday_hits_through(d0: i64, interval: i64, mask: u8, k: u64) -> Option<u64> {
    let (hits, c) = daily_byday_cycle(d0, interval, mask);
    daily_byday_hits_in_cycle(hits, c, k)
}

/// Checks shared by the Kani harnesses and the unit tests: the DAILY
/// BYDAY closed form is exact. Instance `j` is a whole number `k >= 1` of
/// periods after `d0`, on a listed weekday, and exactly `j` instances lie
/// in periods `1..k` (so none is skipped and the sequence increases).
#[cfg(any(kani, test))]
pub(crate) fn check_daily_byday_closed_form(d0: i64, interval: i64, mask: u8, j: u64) {
    let (hits, c) = daily_byday_cycle(d0, interval, mask);
    let m32 = hits.count_ones();
    let Some(z) = daily_byday_day(d0, interval, mask, j) else {
        // Only when no period hits, or when the day overflows i64.
        if m32 != 0 {
            let (cyc, idx) = div_rem_1_to_7(j, m32);
            let off = (nth_offset(hits, idx).unwrap() + 1) as u64;
            let overflow = match cyc.checked_mul(c).and_then(|v| v.checked_add(off)) {
                None => true,
                Some(k) => match k.checked_mul(interval as u64) {
                    None => true,
                    Some(step) => d0.checked_add_unsigned(step).is_none(),
                },
            };
            assert!(overflow);
        }
        return;
    };
    // As u64: with d0 < 0 the distance can exceed i64::MAX.
    assert!(z > d0);
    let rel = z.abs_diff(d0);
    let (cyc, idx) = div_rem_1_to_7(j, m32);
    let off = (nth_offset(hits, idx).unwrap() + 1) as u64;
    let k = cyc * c + off;
    assert!(rel == k * interval as u64);
    #[cfg(not(kani))]
    {
        assert!(rel % interval as u64 == 0);
        assert!(rel / interval as u64 == k);
    }
    assert!(mask & (1 << weekday_index_of_day(z)) != 0);
    assert!(daily_byday_hits_through(d0, interval, mask, k - 1) == Some(j));
    assert!(daily_byday_hits_through(d0, interval, mask, k) == Some(j + 1));
}

/// Arithmetic BYSETPOS (end state, build step 3; ADR-0027 amended): the
/// 0-based index that BYSETPOS value `p` (1-based from the start, negative
/// from the end, never 0) selects among `n` sorted candidates, or `None`
/// when it selects nothing. The cursor applies it to a period's candidate
/// index before any candidate is built.
pub const fn set_pos_index(p: i16, n: u64) -> Option<u64> {
    if p > 0 {
        let i = p as u64 - 1;
        if i < n { Some(i) } else { None }
    } else if p < 0 {
        let back = p.unsigned_abs() as u64;
        if back <= n { Some(n - back) } else { None }
    } else {
        None
    }
}

/// Candidate `i` of a period's day x BYHOUR x BYMINUTE x BYSECOND product
/// (end state, build step 3): with `nh`, `nm` and `ns` time values (none
/// 0) and `T = nh x nm x ns` times per day, candidate `i` is day `i / T`
/// and time `i % T`, the time split in (hour, minute, second) order. With
/// sorted, de-duplicated days and time lists the candidates are then in
/// ascending civil order, so `i` is the candidate's rank (ADR-0027) and
/// the product never has to be built or sorted. Returns the positions
/// (day, hour, minute, second) in their lists.
macro_rules! div_rem_table {
    ($x:expr, $d:expr, $last:expr; $($k:expr),+ $(,)?) => {
        match $d {
            $($k => ($x / $k, $x % $k),)+
            _ => ($x / $last, $x % $last),
        }
    };
}

const fn div_rem_1_8(x: u32, d: u32) -> (u32, u32) {
    if d <= 1 {
        (x, 0)
    } else {
        div_rem_table!(x, d, 8; 2, 3, 4, 5, 6, 7)
    }
}
const fn div_rem_9_16(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 16; 9, 10, 11, 12, 13, 14, 15)
}
const fn div_rem_17_24(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 24; 17, 18, 19, 20, 21, 22, 23)
}
const fn div_rem_25_32(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 32; 25, 26, 27, 28, 29, 30, 31)
}
const fn div_rem_33_40(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 40; 33, 34, 35, 36, 37, 38, 39)
}
const fn div_rem_41_48(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 48; 41, 42, 43, 44, 45, 46, 47)
}
const fn div_rem_49_55(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 55; 49, 50, 51, 52, 53, 54)
}
const fn div_rem_56_61(x: u32, d: u32) -> (u32, u32) {
    div_rem_table!(x, d, 61; 56, 57, 58, 59, 60)
}

/// Exact Euclidean division when the divisor is in `1..=61`: dispatches
/// constant divisors in 8-entry buckets so Kani verifies each bucket cleanly.
pub(crate) const fn div_rem_le_61(x: u32, d: u32) -> (u32, u32) {
    if d <= 8 {
        div_rem_1_8(x, d)
    } else if d <= 16 {
        div_rem_9_16(x, d)
    } else if d <= 24 {
        div_rem_17_24(x, d)
    } else if d <= 32 {
        div_rem_25_32(x, d)
    } else if d <= 40 {
        div_rem_33_40(x, d)
    } else if d <= 48 {
        div_rem_41_48(x, d)
    } else if d <= 55 {
        div_rem_49_55(x, d)
    } else {
        div_rem_56_61(x, d)
    }
}

pub const fn product_split(i: u64, nh: u64, nm: u64, ns: u64) -> (u64, u64, u64, u64) {
    if i <= u32::MAX as u64 && nh <= 61 && nm <= 61 && ns <= 61 {
        let (q1, s) = div_rem_le_61(i as u32, ns as u32);
        let (q2, m) = div_rem_le_61(q1, nm as u32);
        let (d, h) = div_rem_le_61(q2, nh as u32);
        return (d as u64, h as u64, m as u64, s as u64);
    }
    let q1 = i / ns;
    let s = i % ns;
    let q2 = q1 / nm;
    let m = q1 % nm;
    let d = q2 / nh;
    let h = q2 % nh;
    (d, h, m, s)
}

/// Checks shared by the Kani harnesses and the unit tests: `product_split`
/// is the exact mixed-radix decomposition (it recomposes to `i` with every
/// position in range) and is strictly increasing in lexicographic order,
/// so index order is candidate order.
#[cfg(any(kani, test))]
pub(crate) fn check_product_split(i: u64, j: u64, nh: u64, nm: u64, ns: u64) {
    let (d, h, m, s) = product_split(i, nh, nm, ns);
    assert!(h < nh && m < nm && s < ns);
    assert!(((d * nh + h) * nm + m) * ns + s == i);
    if i < j {
        assert!(product_split(i, nh, nm, ns) < product_split(j, nh, nm, ns));
    }
}

/// Checks shared by the Kani harnesses and the unit tests: `set_pos_index`
/// selects the `p`th candidate from the start (`p > 0`) or the end
/// (`p < 0`), and nothing exactly when `|p|` exceeds `n`.
#[cfg(any(kani, test))]
pub(crate) fn check_set_pos_index(p: i16, n: u64) {
    match set_pos_index(p, n) {
        Some(i) => {
            assert!(i < n);
            if p > 0 {
                assert!(i + 1 == p as u64);
            } else {
                assert!(p < 0 && i + u64::from(p.unsigned_abs()) == n);
            }
        }
        None => {
            assert!(p == 0 || u64::from(p.unsigned_abs()) > n);
        }
    }
}

/// Supported civil range in days (years -9999..=9999, ADR-0052), less
/// 400 years so the cycle check stays inside it: the domain of the civil
/// day and civil seconds harnesses.
#[cfg(any(kani, test))]
pub(crate) const DAY_LO: i64 = -4_371_587;
#[cfg(any(kani, test))]
pub(crate) const DAY_HI: i64 = 2_932_896 - 146_097;

/// The civil day harness (civil_day_round_trip_and_cycle) is split into
/// these 13 day ranges (inclusive), which tile `DAY_LO..=DAY_HI` exactly,
/// with no gap and no overlap (checked by the unit test
/// `civil_chunks_tile_the_range`). Each holds at most four 400-year eras of
/// `civil_from_days` (era `e` starts on day `146097 x e - 719468`, 1 March
/// of year `400 x e`), the first and the last cut at `DAY_LO` and `DAY_HI`.
/// One harness over the whole range did not finish within 900 s.
#[cfg(any(kani, test))]
pub(crate) const CIVIL_CHUNKS: [(i64, i64); 13] = [
    (-4_371_587, -3_787_506), // eras -25..=-22
    (-3_787_505, -3_203_118), // eras -21..=-18
    (-3_203_117, -2_618_730), // eras -17..=-14
    (-2_618_729, -2_034_342), // eras -13..=-10
    (-2_034_341, -1_449_954), // eras -9..=-6
    (-1_449_953, -865_566),   // eras -5..=-2
    (-865_565, -281_178),     // eras -1..=2
    (-281_177, 303_210),      // eras 3..=6
    (303_211, 887_598),       // eras 7..=10
    (887_599, 1_471_986),     // eras 11..=14
    (1_471_987, 2_056_374),   // eras 15..=18
    (2_056_375, 2_640_762),   // eras 19..=22
    (2_640_763, 2_786_799),   // eras 23..=23
];

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn valid_dates_have_days_in_range() {
        let y: i32 = kani::any();
        let m: u8 = kani::any();
        let d: u8 = kani::any();
        kani::assume(y > -100_000 && y < 100_000);
        if gregorian_date_valid(y, m, d) {
            assert!((1..=12).contains(&m));
            assert!(d >= 1 && d <= 31);
            assert!(d <= 28 || m != 2 || gregorian_is_leap(y));
        }
    }

    #[kani::proof]
    fn month_index_round_trips() {
        let y: i32 = kani::any();
        let m: u8 = kani::any();
        kani::assume(y > -1_000_000 && y < 1_000_000 && (1..=12).contains(&m));
        let (y2, m2) = month_from_index(month_index(y, m));
        assert!(y2 == y as i64 && m2 == m);
    }

    #[kani::proof]
    fn skip_day_lands_in_month_or_neighbour() {
        let n: i16 = kani::any();
        let dim: u8 = kani::any();
        kani::assume(n != 0 && n >= -31 && n <= 31 && dim >= 28 && dim <= 31);
        for skip in [Skip::Omit, Skip::Backward, Skip::Forward] {
            match skip_day(n, dim, skip) {
                DayTarget::InMonth(d) => {
                    assert!(d >= 1 && d <= dim);
                }
                DayTarget::Omit => {
                    assert!(skip == Skip::Omit);
                }
                DayTarget::NextMonthFirst => {
                    assert!(skip == Skip::Forward && n > 0);
                }
                DayTarget::PrevMonthLast => {
                    assert!(skip == Skip::Backward && n < 0);
                }
            }
        }
        // Valid values never move.
        if n > 0 && (n as u8) <= dim {
            assert!(skip_day(n, dim, Skip::Forward) == DayTarget::InMonth(n as u8));
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn time_of_day_cycle_is_bounded() {
        // Every residue of the step modulo one day: no overflow or panic,
        // and the cycle is between 1 and 86400 periods. Return-to-start and
        // minimality are checked exhaustively by a unit test.
        let r: u32 = kani::any();
        kani::assume(r < 86_400);
        let c = time_of_day_cycle_of_residue(r);
        assert!(c >= 1 && c <= 86_400);
    }

    #[kani::proof]
    fn empty_limit_spans_whole_cycles() {
        // 400 Gregorian years = 146097 days = 20871 weeks = 4800 months.
        assert!(empty_period_limit(Freq::Weekly) * 7 == 146_097);
        assert!(empty_period_limit(Freq::Monthly) == 400 * 12);
        let e: u64 = kani::any();
        assert!(exhausted(e, Freq::Yearly) == (e > 400));
    }

    // ---- full-domain and compositional harnesses -------------------------
    //
    // Nine of the eleven ADR-0034 properties are proven over their full
    // original domains: six unchanged, civil_day_round_trip_and_cycle split
    // into 13 chunks (CIVIL_CHUNKS), civil_seconds_round_trip proven
    // compositionally for both s >= 0 and s < 0, and
    // arithmetic_set_pos_is_exact (set_pos_index plus product_split via
    // div_rem_le_61 buckets, product_split_exact, and radix_step_mono).
    // For weekly_closed_form_is_exact and daily_byday_closed_form_is_exact,
    // all full-domain cycle, indexing, inverse-count, step-bound, and
    // day-addition properties are proven in Kani; only the two whole-word
    // 35x32/40x35 native multiplier miter equations ((a + 1) * b == a * b + b
    // and (a * b) mod 7) exceed CBMC SAT scaling at 12x12+ bits and remain
    // covered by the unit tests `*_sampled` and `closed_form_checks_near_i64_max`.

    /// civil_day_round_trip_and_cycle over chunk `c` of CIVIL_CHUNKS. The
    /// 13 parts together cover the original domain DAY_LO..=DAY_HI exactly.
    /// No unwind bound is needed (no loops).
    fn civil_day_in(c: usize) {
        let (lo, hi) = CIVIL_CHUNKS[c];
        let z: i64 = kani::any();
        kani::assume(z >= lo && z <= hi);
        check_civil_day(z);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part01() {
        civil_day_in(0);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part02() {
        civil_day_in(1);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part03() {
        civil_day_in(2);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part04() {
        civil_day_in(3);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part05() {
        civil_day_in(4);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part06() {
        civil_day_in(5);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part07() {
        civil_day_in(6);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part08() {
        civil_day_in(7);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part09() {
        civil_day_in(8);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part10() {
        civil_day_in(9);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part11() {
        civil_day_in(10);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part12() {
        civil_day_in(11);
    }

    #[kani::proof]
    #[kani::solver(kissat)]
    fn civil_day_round_trip_and_cycle_part13() {
        civil_day_in(12);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn time_of_day_cycle_is_minimal() {
        let r: u32 = kani::any();
        kani::assume(r < 86_400);
        check_time_of_day_cycle(r);
    }

    // civil_seconds_round_trip for s >= 0, proven compositionally. The
    // seconds code reaches the calendar only through Date::from_days
    // (civil_from_days) and Date::days (days_from_civil), composed as
    // days_from_civil(civil_from_days(z)). The stubs below replace that pair
    // by the identity on day numbers (the year field carries z), and the
    // civil_from_days stub asserts that z lies in DAY_LO..=DAY_HI. That
    // range is exactly where the 13 civil_day_round_trip_and_cycle parts
    // prove days_from_civil(civil_from_days(z)) == z, so the stub is sound
    // for this property: every call the seconds code makes is checked to be
    // inside the proven domain, and there the real pair is the identity.
    // Needs `cargo kani -Z stubbing`.

    fn stub_civil_from_days(z: i64) -> (i32, u8, u8) {
        assert!(z >= DAY_LO && z <= DAY_HI);
        (z as i32, 1, 1)
    }

    fn stub_days_from_civil(y: i32, _m: u8, _d: u8) -> i64 {
        y as i64
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::civil::civil_from_days, stub_civil_from_days)]
    #[kani::stub(crate::civil::days_from_civil, stub_days_from_civil)]
    fn civil_seconds_round_trip_non_negative() {
        let s: i64 = kani::any();
        kani::assume(s >= 0 && s <= DAY_HI * 86_400);
        check_civil_seconds(s);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::civil::civil_from_days, stub_civil_from_days)]
    #[kani::stub(crate::civil::days_from_civil, stub_days_from_civil)]
    fn civil_seconds_round_trip_negative() {
        let s: i64 = kani::any();
        kani::assume(s >= DAY_LO * 86_400 && s < 0);
        check_civil_seconds(s);
    }

    #[kani::proof]
    fn arithmetic_set_pos_is_exact_set_pos_index_part() {
        let n: u64 = kani::any();
        kani::assume(n <= 390 * 24 * 60 * 61);
        let p: i16 = kani::any();
        kani::assume(p >= -999 && p <= 999);
        check_set_pos_index(p, n);
    }

    macro_rules! verify_div_rem_arms {
        ($f:ident, $lo:expr, $hi:expr, $last:expr; $($k:expr),+ $(,)?) => {{
            let x: u32 = kani::any();
            let d: u32 = kani::any();
            kani::assume(x < 390 * 24 * 60 * 61 && d >= $lo && d <= $hi);
            let (q, r) = $f(x, d);
            match d {
                $($k => { assert!(q <= x && r < $k && q * $k + r == x); },)+
                _ => { assert!(q <= x && r < $last && q * $last + r == x); },
            }
        }};
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_01_08() {
        verify_div_rem_arms!(div_rem_1_8, 1, 8, 8; 1, 2, 3, 4, 5, 6, 7);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_09_16() {
        verify_div_rem_arms!(div_rem_9_16, 9, 16, 16; 9, 10, 11, 12, 13, 14, 15);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_17_20() {
        verify_div_rem_arms!(div_rem_17_24, 17, 20, 24; 17, 18, 19, 20, 21, 22, 23);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_21_24() {
        verify_div_rem_arms!(div_rem_17_24, 21, 24, 24; 17, 18, 19, 20, 21, 22, 23);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_25_28() {
        verify_div_rem_arms!(div_rem_25_32, 25, 28, 32; 25, 26, 27, 28, 29, 30, 31);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_29_32() {
        verify_div_rem_arms!(div_rem_25_32, 29, 32, 32; 25, 26, 27, 28, 29, 30, 31);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_33_36() {
        verify_div_rem_arms!(div_rem_33_40, 33, 36, 40; 33, 34, 35, 36, 37, 38, 39);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_37_40() {
        verify_div_rem_arms!(div_rem_33_40, 37, 40, 40; 33, 34, 35, 36, 37, 38, 39);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_41_44() {
        verify_div_rem_arms!(div_rem_41_48, 41, 44, 48; 41, 42, 43, 44, 45, 46, 47);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_45_48() {
        verify_div_rem_arms!(div_rem_41_48, 45, 48, 48; 41, 42, 43, 44, 45, 46, 47);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_49_52() {
        verify_div_rem_arms!(div_rem_49_55, 49, 52, 55; 49, 50, 51, 52, 53, 54);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_53_55() {
        verify_div_rem_arms!(div_rem_49_55, 53, 55, 55; 49, 50, 51, 52, 53, 54);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_56_58() {
        verify_div_rem_arms!(div_rem_56_61, 56, 58, 61; 56, 57, 58, 59, 60);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_le_61_59_61() {
        verify_div_rem_arms!(div_rem_56_61, 59, 61, 61; 56, 57, 58, 59, 60);
    }

    fn stub_div_rem_le_61(x: u32, d: u32) -> (u32, u32) {
        assert!(d >= 1 && d <= 61 && x < 390 * 24 * 60 * 61);
        let q: u32 = kani::any();
        let r: u32 = kani::any();
        kani::assume(q <= x && r < d && q * d + r == x);
        (q, r)
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::kernels::div_rem_1_8, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_9_16, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_17_24, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_25_32, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_33_40, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_41_48, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_49_55, stub_div_rem_le_61)]
    #[kani::stub(crate::kernels::div_rem_56_61, stub_div_rem_le_61)]
    fn div_rem_le_61_dispatch() {
        let x: u32 = kani::any();
        let d: u32 = kani::any();
        kani::assume(d >= 1 && d <= 61 && x < 390 * 24 * 60 * 61);
        let (q, r) = div_rem_le_61(x, d);
        assert!(q <= x && r < d && q * d + r == x);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::kernels::div_rem_le_61, stub_div_rem_le_61)]
    fn arithmetic_set_pos_product_split_exact() {
        let nh: u64 = kani::any();
        let nm: u64 = kani::any();
        let ns: u64 = kani::any();
        let nd: u64 = kani::any();
        kani::assume(nh >= 1 && nh <= 24 && nm >= 1 && nm <= 60 && ns >= 1 && ns <= 61);
        kani::assume(nd <= 390);
        let n = nd * nh * nm * ns;
        let i: u64 = kani::any();
        kani::assume(i < n);
        let (d, h, m, s) = product_split(i, nh, nm, ns);
        assert!(h < nh && m < nm && s < ns);
        assert!(((d * nh + h) * nm + m) * ns + s == i);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn arithmetic_set_pos_radix_step_mono() {
        let b: u32 = kani::any();
        kani::assume(b >= 1 && b <= 61);
        let (q1, r1, q2, r2): (u32, u32, u32, u32) =
            (kani::any(), kani::any(), kani::any(), kani::any());
        kani::assume(q1 <= 390 * 24 * 60 && q2 <= 390 * 24 * 60);
        kani::assume(r1 < b && r2 < b);
        if q1 * b + r1 < q2 * b + r2 {
            assert!((q1, r1) < (q2, r2));
        }
    }

    fn mul_1_to_7(x: u64, d: u32) -> u64 {
        match d {
            1 => x,
            2 => x << 1,
            3 => x * 3,
            4 => x << 2,
            5 => x * 5,
            6 => x * 6,
            _ => x * 7,
        }
    }

    fn stub_div_rem_1_to_7(n: u64, d: u32) -> (u64, u32) {
        assert!(n <= (1u64 << 40) && d >= 1 && d <= 7);
        let q: u64 = kani::any();
        let r: u32 = kani::any();
        kani::assume(q <= n && r < d && mul_1_to_7(q, d) + r as u64 == n);
        (q, r)
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    fn div_rem_1_to_7_is_exact() {
        let n: u64 = kani::any();
        let d: u32 = kani::any();
        kani::assume(n <= (1u64 << 40) && d >= 1 && d <= 7);
        let (q, r) = div_rem_1_to_7(n, d);
        assert!(q <= n && r < d && mul_1_to_7(q, d) + r as u64 == n);
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(9)]
    fn weekly_empty_mask_is_none() {
        let ws0: i64 = kani::any();
        let interval: i64 = kani::any();
        let m: u64 = kani::any();
        kani::assume(ws0 >= DAY_LO && ws0 <= DAY_HI);
        kani::assume(interval >= 1 && interval <= u32::MAX as i64);
        kani::assume(m < 1 << 40);
        assert!(weekly_day_after_first_week(ws0, interval, 0, m).is_none());
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::kernels::div_rem_1_to_7, stub_div_rem_1_to_7)]
    #[kani::unwind(9)]
    fn weekly_closed_form_step_full() {
        let ws0: i64 = kani::any();
        let interval: i64 = kani::any();
        let mask: u8 = kani::any();
        let m: u64 = kani::any();
        kani::assume(ws0 >= DAY_LO && ws0 <= DAY_HI);
        kani::assume(interval >= 1 && interval <= u32::MAX as i64);
        kani::assume(mask >= 1 && mask < 128);
        kani::assume(m < 1 << 40);
        let k32 = mask.count_ones();
        let k = k32 as u64;
        let span = 7 * interval as u64;
        let (q, rem) = div_rem_1_to_7(m, k32);
        let off = nth_offset(mask, rem).unwrap() as u64;
        assert!(off < 7 && off < span);
        assert!(mul_1_to_7(q, k32) + rem as u64 == m && (rem as u64) < k);

        // Next instance m + 1 step delta is in 1..=span.
        let (qn, remn) = div_rem_1_to_7(m + 1, k32);
        let offn = nth_offset(mask, remn).unwrap() as u64;
        if rem + 1 < k32 {
            assert!(qn == q && remn == rem + 1 && offn > off && offn - off <= span);
        } else {
            assert!(
                qn == q + 1
                    && remn == 0
                    && offn <= off
                    && span + offn - off >= 1
                    && span + offn - off <= span
            );
        }

        // Signed addition of any in-range positive week step preserves order and abs_diff.
        let step: i64 = kani::any();
        kani::assume(step >= 7);
        if let Some(d) = ws0
            .checked_add(step)
            .and_then(|v| v.checked_add(off as i64))
        {
            assert!(d > ws0);
            assert!(d.abs_diff(ws0) == (step as u64) + off);
        }
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::kernels::div_rem_1_to_7, stub_div_rem_1_to_7)]
    #[kani::unwind(9)]
    fn weekly_closed_form_inverse_full() {
        let mask: u8 = kani::any();
        let m: u64 = kani::any();
        let first: u64 = kani::any();
        kani::assume(mask >= 1 && mask < 128);
        kani::assume(m < 1 << 40);
        kani::assume(first >= 1 && first <= 7);
        let k32 = mask.count_ones();
        let k = k32 as u64;
        let (q, _rem) = div_rem_1_to_7(m, k32);
        let w = 1 + q;
        if let Some(before) = weekly_instances_before_week(first, mask, w) {
            let j = before - first;
            assert!(j == mul_1_to_7(w - 1, k32) && j <= m && m < j + k);
            let (qj, remj) = div_rem_1_to_7(j, k32);
            assert!(qj == q && remj == 0);
        }
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(9)]
    fn daily_byday_empty_cycle_is_none() {
        let d0: i64 = kani::any();
        let interval: i64 = kani::any();
        let j: u64 = kani::any();
        kani::assume(d0 >= DAY_LO && d0 <= DAY_HI);
        kani::assume(interval >= 1 && interval <= u32::MAX as i64);
        kani::assume(j <= u32::MAX as u64);
        assert!(daily_byday_day(d0, interval, 0, j).is_none());
        if interval % 7 == 0 {
            let (hits, c) = daily_byday_cycle(d0, interval, 127 ^ (1 << weekday_index_of_day(d0)));
            assert!(c == 1 && hits == 0);
        }
    }

    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(9)]
    fn daily_byday_cycle_full() {
        let d0: i64 = kani::any();
        let interval: i64 = kani::any();
        let mask: u8 = kani::any();
        kani::assume(d0 >= DAY_LO && d0 <= DAY_HI);
        kani::assume(interval >= 1 && interval <= u32::MAX as i64);
        kani::assume(mask < 128);
        let (hits, c) = daily_byday_cycle(d0, interval, mask);
        let step = interval.rem_euclid(7);
        assert!(c == if step == 0 { 1 } else { 7 });
        assert!((hits as u16) < (1u16 << c));
        let d0r = d0.rem_euclid(7);
        let mut b = 1i64;
        while b <= c as i64 {
            let w = weekday_index_of_day(d0r + b * step);
            assert!(((hits >> (b - 1)) & 1 != 0) == ((mask >> w) & 1 != 0));
            b += 1;
        }
    }

    /// Full-domain DAILY BYDAY inverse hit count and day addition:
    /// hits < 2^c (c in {1, 7}), d0 in DAY_LO..=DAY_HI, j <= u32::MAX, unwind 9.
    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::stub(crate::kernels::div_rem_1_to_7, stub_div_rem_1_to_7)]
    #[kani::unwind(9)]
    fn daily_byday_hits_through_full() {
        let d0: i64 = kani::any();
        let c: u64 = if kani::any() { 1 } else { 7 };
        let hits: u8 = kani::any();
        let j: u64 = kani::any();
        kani::assume(d0 >= DAY_LO && d0 <= DAY_HI);
        kani::assume((hits as u16) < (1u16 << c));
        kani::assume(j <= u32::MAX as u64);

        let m32 = hits.count_ones();
        if m32 == 0 {
            return;
        }
        let (cyc, idx) = div_rem_1_to_7(j, m32);
        assert!(mul_1_to_7(cyc, m32) + idx as u64 == j && idx < m32);
        let off = (nth_offset(hits, idx).unwrap() + 1) as u64;
        assert!(off >= 1 && off <= c);
        let k = if c == 1 { cyc + off } else { cyc * 7 + off };
        assert!(k >= 1);
        assert!(daily_byday_hits_in_cycle(hits, c, k - 1) == Some(j));
        assert!(daily_byday_hits_in_cycle(hits, c, k) == Some(j + 1));

        // Signed addition of any positive step preserves order and abs_diff.
        let step: u64 = kani::any();
        kani::assume(step >= 1);
        if let Some(z) = d0.checked_add_unsigned(step) {
            assert!(z > d0);
            assert!(z.abs_diff(d0) == step);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_day_cases() {
        assert_eq!(skip_day(29, 28, Skip::Forward), DayTarget::NextMonthFirst);
        assert_eq!(skip_day(29, 28, Skip::Backward), DayTarget::InMonth(28));
        assert_eq!(skip_day(29, 28, Skip::Omit), DayTarget::Omit);
        assert_eq!(skip_day(-30, 29, Skip::Forward), DayTarget::InMonth(1));
        assert_eq!(skip_day(-30, 29, Skip::Backward), DayTarget::PrevMonthLast);
        assert_eq!(skip_day(-1, 30, Skip::Omit), DayTarget::InMonth(30));
    }

    #[test]
    fn time_of_day_cycle_is_minimal_for_every_residue() {
        // Steps 1 s ..= 172801 s cover every residue modulo 86400. For each:
        // c divides 86400, c periods return to the same time of day, and
        // removing any prime factor of 86400 (2, 3, 5) from c does not.
        for step in 1u64..=172_801 {
            let c = time_of_day_cycle(step);
            assert!(c >= 1 && 86_400 % c == 0, "step {step}");
            assert_eq!((c * step) % 86_400, 0, "step {step}");
            for p in [2u64, 3, 5] {
                if c.is_multiple_of(p) {
                    assert_ne!(((c / p) * step) % 86_400, 0, "step {step}");
                }
            }
        }
        assert_eq!(time_of_day_cycle(72 * 60), 20);
        assert_eq!(time_of_day_cycle(3600), 24);
        assert_eq!(time_of_day_cycle(7 * 86_400), 1);
    }

    #[test]
    fn cycle_facts() {
        // 400 Gregorian years: 146097 days, an odd number of weeks.
        let days: i64 = (0..400)
            .map(|y| {
                if gregorian_is_leap(2000 + y) {
                    366
                } else {
                    365
                }
            })
            .sum();
        assert_eq!(days, 146_097);
        assert_eq!(days % 7, 0);
        assert_eq!((days / 7) % 2, 1);
        assert_eq!(empty_period_limit(Freq::Weekly), 20_871);
    }

    #[test]
    fn weekly_closed_form_is_exact_sampled() {
        // Every mask, a spread of intervals, indexes and week starts.
        for mask in 0u8..128 {
            for interval in [1i64, 2, 3, 7, 52, 1000, i32::MAX as i64] {
                for m in [0u64, 1, 2, 6, 7, 13, 100, 9_999, 1 << 32] {
                    for ws0 in [-719_468i64, 0, 20_000] {
                        check_weekly_closed_form(ws0, interval, mask, m, 1 + (m % 7));
                    }
                }
            }
        }
        // Overflow is None, never a wrapped day.
        assert_eq!(weekly_day_after_first_week(i64::MAX - 10, 1, 1, 5), None);
        assert_eq!(weekly_day_after_first_week(0, i64::MAX, 1, 5), None);
    }

    #[test]
    fn civil_day_round_trip_and_cycle_sampled() {
        // Every day of 1600..=2400 and a stride through the whole range.
        for z in -135_140i64..=157_419 {
            check_civil_day(z);
        }
        let mut z = -4_371_587i64;
        while z <= 2_932_896 - 146_097 {
            check_civil_day(z);
            check_civil_seconds(z * 86_400 + (z.rem_euclid(86_400)));
            z += 9_973;
        }
    }

    #[test]
    fn civil_chunks_tile_the_range() {
        // The split Kani harnesses cover the original domain exactly.
        assert_eq!(CIVIL_CHUNKS[0].0, DAY_LO);
        assert_eq!(CIVIL_CHUNKS[CIVIL_CHUNKS.len() - 1].1, DAY_HI);
        for (c, w) in CIVIL_CHUNKS.windows(2).enumerate() {
            assert!(w[0].0 <= w[0].1, "chunk {c}");
            assert_eq!(w[0].1 + 1, w[1].0, "chunk {c}");
        }
        for (c, &(lo, hi)) in CIVIL_CHUNKS.iter().enumerate() {
            // Four eras at most, each starting on an era boundary or at DAY_LO.
            assert!(hi - lo < 4 * 146_097, "chunk {c}");
            assert!(
                c == 0 || (lo + 719_468).rem_euclid(146_097) == 0,
                "chunk {c}"
            );
        }
        // Both ends of every chunk, as the harness bodies see them, and the
        // first and last second of each chunk's days.
        for &(lo, hi) in &CIVIL_CHUNKS {
            check_civil_day(lo);
            check_civil_day(hi);
            check_civil_seconds(lo * 86_400);
            check_civil_seconds(hi * 86_400 + 86_399);
        }
        // Around s = 0, where the stubbed seconds harness starts.
        check_civil_seconds(DAY_LO * 86_400);
        check_civil_seconds(-1);
        check_civil_seconds(0);
        check_civil_seconds(DAY_HI * 86_400);
    }

    #[test]
    fn closed_form_checks_near_i64_max() {
        // The counterexamples Kani found on 2026-12-03 (see the comments in
        // check_weekly_closed_form, weekday_index_of_day, daily_byday_day).
        let (iv, w) = (31_252_369i64, 42_160_790_329u64);
        assert_eq!(7 * iv as u64 * w, i64::MAX as u64);
        assert_eq!(
            weekly_day_after_first_week(-2, iv, 0b110, 2 * (w - 1)),
            Some(i64::MAX - 1)
        );
        check_weekly_closed_form(-2, iv, 0b110, 2 * (w - 1), 1);
        assert_eq!(
            daily_byday_day(1, 4_294_967_294, 127, 1 << 31),
            Some(i64::MAX)
        );
        check_daily_byday_closed_form(1, 4_294_967_294, 127, 1 << 31);
        assert_eq!(weekday_index_of_day(i64::MAX), 3);
        assert_eq!(weekday_index_of_day(i64::MIN), 2);
        assert_eq!(
            daily_byday_day(-4_371_586, 1_935_682_948, 3, 1_361_405_366),
            Some(9_223_372_036_853_640_698)
        );
        check_daily_byday_closed_form(-4_371_586, 1_935_682_948, 3, 1_361_405_366);
    }

    #[test]
    fn time_of_day_cycle_is_minimal_all_residues() {
        for r in 0..86_400 {
            check_time_of_day_cycle(r);
        }
    }

    #[test]
    fn daily_byday_closed_form_is_exact_sampled() {
        for mask in 0u8..128 {
            for interval in [1i64, 2, 3, 6, 7, 8, 14, 15, 1000, i32::MAX as i64] {
                for d0 in [-719_468i64, 0, 3, 20_000] {
                    // Against enumeration for the first instances.
                    let mut want = Vec::new();
                    let mut k = 1i64;
                    while want.len() < 30 && k < 400 {
                        let z = d0 + k * interval;
                        if mask & (1 << weekday_index_of_day(z)) != 0 {
                            want.push(z);
                        }
                        k += 1;
                    }
                    for (j, &z) in want.iter().enumerate() {
                        assert_eq!(daily_byday_day(d0, interval, mask, j as u64), Some(z));
                    }
                    for j in [0u64, 1, 5, 6, 7, 13, 100, 99_999, 1 << 30] {
                        check_daily_byday_closed_form(d0, interval, mask, j);
                    }
                }
            }
        }
        assert_eq!(daily_byday_day(i64::MAX - 10, 1, 127, 50), None);
    }

    #[test]
    fn arithmetic_set_pos_is_exact_sampled() {
        // The Kani harness body over a grid of list sizes, every index of
        // the small products and a spread of BYSETPOS values.
        for (nh, nm, ns) in [(1, 1, 1), (2, 3, 1), (1, 1, 61), (24, 60, 61), (5, 7, 11)] {
            for nd in [0u64, 1, 2, 31, 366, 390] {
                let n = nd * nh * nm * ns;
                let mut idx: Vec<u64> = (0..n.min(400)).collect();
                idx.extend([n / 2, n.saturating_sub(1)]);
                for &i in &idx {
                    if i < n {
                        check_product_split(i, (i + 1).min(n - 1), nh, nm, ns);
                    }
                }
                for p in -999i16..=999 {
                    check_set_pos_index(p, n);
                }
            }
        }
    }
}
