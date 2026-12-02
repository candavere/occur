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
                DayTarget::InMonth(d) => assert!(d >= 1 && d <= dim),
                DayTarget::Omit => assert!(skip == Skip::Omit),
                DayTarget::NextMonthFirst => assert!(skip == Skip::Forward && n > 0),
                DayTarget::PrevMonthLast => assert!(skip == Skip::Backward && n < 0),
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
}
